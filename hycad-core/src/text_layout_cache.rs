use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use glyphon::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};
use hycad_core_types::{Entity, EntityId, TextAlignment, TextStyle, VerticalAlignment};

#[cfg(feature = "rayon")]
use rayon::prelude::*;
#[cfg(feature = "rayon")]
use std::sync::OnceLock;

#[cfg(feature = "rayon")]
const PARALLEL_TEXT_PREP_THRESHOLD_FLOOR: usize = 3000;
#[cfg(feature = "rayon")]
const PARALLEL_TEXT_PREP_THRESHOLD_PER_CORE: usize = 1500;

#[cfg(feature = "rayon")]
fn auto_parallel_text_prep_threshold() -> usize {
    let cores = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(4);
    (cores * PARALLEL_TEXT_PREP_THRESHOLD_PER_CORE).max(PARALLEL_TEXT_PREP_THRESHOLD_FLOOR)
}

#[cfg(feature = "rayon")]
fn resolve_parallel_text_prep_threshold() -> usize {
    static THRESHOLD: OnceLock<usize> = OnceLock::new();
    *THRESHOLD.get_or_init(|| {
        std::env::var("HYCAD_TEXT_PREP_THRESHOLD")
            .ok()
            .and_then(|raw| raw.parse::<usize>().ok())
            .filter(|value| *value > 0)
            .unwrap_or_else(auto_parallel_text_prep_threshold)
    })
}

const GLYPH_MISS_SAMPLE_LIMIT: usize = 24;

#[derive(Debug, Clone, Default)]
pub struct GlyphMissSample {
    pub character: String,
    pub codepoint: String,
    pub font_family: String,
    pub fallback_chain: Vec<String>,
    pub script_hint: String,
}

#[derive(Debug, Clone, Default)]
pub struct TextCacheStats {
    pub hits: u64,
    pub misses: u64,
    pub rebuilds: u64,
    pub prepare_calls: u64,
    pub parallel_prepare_calls: u64,
    pub serial_prepare_calls: u64,
    pub parallel_items: u64,
    pub serial_items: u64,
    pub parallel_threshold: usize,
    pub glyph_miss_count: u64,
    pub glyph_resolve_miss_count: u64,
    pub glyph_miss_samples: Vec<GlyphMissSample>,
}

#[derive(Debug, Clone, Copy)]
pub struct TextRenderParams {
    pub scale: f32,
    pub alpha: f32,
    pub screen_font_size: f32,
}

struct TextCacheEntry {
    content_hash: u64,
    style_hash: u64,
    height: f32,
    base_font_size: f32,
    buffer: Buffer,
    last_used_frame: u64,
}

#[derive(Debug, Clone)]
struct TextPrepareWorkItem {
    content: String,
    content_hash: u64,
    style_hash: u64,
    id: EntityId,
    height_f32: f32,
    target_screen_font: f32,
    alpha: f32,
    desired_base: f32,
    font_family: String,
    fallback_chain: Vec<String>,
    script_hint: String,
    line_spacing_factor: f32,
    reference_width_px: Option<f32>,
    reference_height_px: Option<f32>,
}

pub struct TextLayoutCache {
    entries: HashMap<EntityId, TextCacheEntry>,
    stats: TextCacheStats,
    frame_index: u64,
    max_entries: usize,
    max_unused_frames: u64,
    min_layout_font_size: f32,
    min_visible_font_size: f32,
    full_alpha_font_size: f32,
    min_visible_alpha: f32,
    max_font_size: f32,
    reuse_scale_min: f32,
    reuse_scale_max: f32,
    parallel_prep_threshold: usize,
}

impl TextLayoutCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            stats: TextCacheStats::default(),
            frame_index: 0,
            max_entries: 10_000,
            max_unused_frames: 600, // ~10s at 60fps
            // Keep a very small layout floor for cache stability.
            min_layout_font_size: 1.5,
            // Enforce minimum on-screen size so tiny annotations stay visible after zoom.
            min_visible_font_size: 3.0,
            // Reach full opacity once text is comfortably readable.
            full_alpha_font_size: 8.0,
            min_visible_alpha: 0.72,
            max_font_size: 64.0,
            reuse_scale_min: 0.5,
            reuse_scale_max: 2.0,
            parallel_prep_threshold: {
                #[cfg(feature = "rayon")]
                {
                    resolve_parallel_text_prep_threshold()
                }
                #[cfg(not(feature = "rayon"))]
                {
                    0
                }
            },
        }
    }

    pub fn with_parallel_threshold(parallel_prep_threshold: usize) -> Self {
        #[cfg(feature = "rayon")]
        {
            let mut cache = Self::new();
            cache.parallel_prep_threshold = parallel_prep_threshold.max(1);
            return cache;
        }
        #[cfg(not(feature = "rayon"))]
        {
            let _ = parallel_prep_threshold;
            return Self::new();
        }
    }

    pub fn stats(&self) -> TextCacheStats {
        self.stats.clone()
    }

    pub fn get_buffer(&self, entity_id: &EntityId) -> Option<&Buffer> {
        self.entries.get(entity_id).map(|entry| &entry.buffer)
    }

    pub fn clear_all(&mut self) {
        self.entries.clear();
        self.stats = TextCacheStats::default();
        self.frame_index = 0;
    }

    pub fn advance_frame(&mut self) {
        self.frame_index += 1;
    }

    pub fn prepare_texts(
        &mut self,
        font_system: &mut FontSystem,
        text_entities: &[Entity],
        view_scale: f32,
        allow_out_of_range_reuse: bool,
    ) -> Vec<Option<TextRenderParams>> {
        self.advance_frame();
        self.stats.prepare_calls = self.stats.prepare_calls.saturating_add(1);
        self.stats.parallel_threshold = self.parallel_prep_threshold;

        #[cfg(feature = "rayon")]
        let use_parallel = text_entities.len() >= self.parallel_prep_threshold.max(1);
        #[cfg(not(feature = "rayon"))]
        let use_parallel = false;

        if use_parallel {
            self.stats.parallel_prepare_calls = self.stats.parallel_prepare_calls.saturating_add(1);
            self.stats.parallel_items = self
                .stats
                .parallel_items
                .saturating_add(text_entities.len() as u64);
        } else {
            self.stats.serial_prepare_calls = self.stats.serial_prepare_calls.saturating_add(1);
            self.stats.serial_items = self
                .stats
                .serial_items
                .saturating_add(text_entities.len() as u64);
        }

        let default_style = TextStyle::default();
        #[cfg(feature = "rayon")]
        let work_items: Vec<Option<TextPrepareWorkItem>> = if use_parallel {
            text_entities
                .par_iter()
                .map(|entity| {
                    Self::build_work_item(
                        entity,
                        view_scale,
                        &default_style,
                        self.min_visible_font_size,
                        self.full_alpha_font_size,
                        self.min_visible_alpha,
                        self.max_font_size,
                        self.min_layout_font_size,
                    )
                })
                .collect()
        } else {
            text_entities
                .iter()
                .map(|entity| {
                    Self::build_work_item(
                        entity,
                        view_scale,
                        &default_style,
                        self.min_visible_font_size,
                        self.full_alpha_font_size,
                        self.min_visible_alpha,
                        self.max_font_size,
                        self.min_layout_font_size,
                    )
                })
                .collect()
        };

        #[cfg(not(feature = "rayon"))]
        let work_items: Vec<Option<TextPrepareWorkItem>> = text_entities
            .iter()
            .map(|entity| {
                Self::build_work_item(
                    entity,
                    view_scale,
                    &default_style,
                    self.min_visible_font_size,
                    self.full_alpha_font_size,
                    self.min_visible_alpha,
                    self.max_font_size,
                    self.min_layout_font_size,
                )
            })
            .collect();

        let mut scales = Vec::with_capacity(work_items.len());
        for work in work_items {
            let Some(work) = work else {
                scales.push(None);
                continue;
            };

            self.record_glyph_miss_candidates(Self::collect_glyph_miss_samples(
                &work.content,
                &work.font_family,
                &work.fallback_chain,
                &work.script_hint,
            ));

            let mut reuse = false;
            let mut render_scale = 1.0f32;

            if let Some(entry) = self.entries.get_mut(&work.id) {
                let render_scale_candidate = work.target_screen_font / entry.base_font_size;
                let scale_ok = render_scale_candidate >= self.reuse_scale_min
                    && render_scale_candidate <= self.reuse_scale_max;
                let defer_scale_ok = allow_out_of_range_reuse
                    && render_scale_candidate > 0.01
                    && render_scale_candidate < 16.0;

                if entry.content_hash == work.content_hash
                    && entry.style_hash == work.style_hash
                    && (entry.height - work.height_f32).abs() < 1.0e-4
                    && (scale_ok || defer_scale_ok)
                {
                    reuse = true;
                    render_scale = render_scale_candidate;
                    entry.last_used_frame = self.frame_index;
                }
            }

            if reuse {
                self.stats.hits += 1;
                scales.push(Some(TextRenderParams {
                    scale: render_scale,
                    alpha: work.alpha,
                    screen_font_size: work.target_screen_font,
                }));
                continue;
            }

            // Rebuild layout
            let resolved_family =
                Self::resolve_primary_family(font_system, &work.font_family, &work.fallback_chain);
            let mut buffer = Buffer::new(
                font_system,
                Metrics::new(
                    work.desired_base,
                    work.desired_base * work.line_spacing_factor.clamp(0.5, 4.0),
                ),
            );
            let layout_width = work.reference_width_px.unwrap_or_else(|| {
                (work.content.chars().count() as f32 * work.desired_base * 0.6)
                    .max(work.desired_base * 2.0)
            });
            let layout_height = work
                .reference_height_px
                .unwrap_or(work.desired_base * work.line_spacing_factor.max(1.0));
            buffer.set_size(
                font_system,
                Some(layout_width.max(work.desired_base)),
                Some(layout_height.max(work.desired_base)),
            );
            let requested_family =
                (!work.font_family.is_empty()).then_some(work.font_family.as_str());
            let active_family = resolved_family.as_deref().or(requested_family);
            let default_attrs = Self::attrs_for_family(active_family);
            let cjk_run_family =
                Self::resolve_cjk_run_family(font_system, active_family, &work.fallback_chain);

            if let Some(cjk_family) = cjk_run_family.as_deref() {
                let spans = Self::split_script_runs(&work.content);
                if spans.len() > 1 || spans.first().map(|(_, is_cjk)| *is_cjk).unwrap_or(false) {
                    buffer.set_rich_text(
                        font_system,
                        spans.into_iter().map(|(segment, is_cjk)| {
                            let attrs = if is_cjk {
                                Attrs::new().family(Family::Name(cjk_family))
                            } else {
                                default_attrs.clone()
                            };
                            (segment, attrs)
                        }),
                        &default_attrs,
                        Shaping::Advanced,
                        None,
                    );
                } else {
                    buffer.set_text(
                        font_system,
                        &work.content,
                        &default_attrs,
                        Shaping::Advanced,
                        None,
                    );
                }
            } else {
                buffer.set_text(
                    font_system,
                    &work.content,
                    &default_attrs,
                    Shaping::Advanced,
                    None,
                );
            }
            buffer.shape_until_scroll(font_system, false);
            self.record_glyph_resolve_misses(Self::collect_glyph_resolve_misses(
                &buffer,
                font_system,
                active_family.unwrap_or("sans-serif"),
                &work.fallback_chain,
                &work.script_hint,
            ));

            let entry = TextCacheEntry {
                content_hash: work.content_hash,
                style_hash: work.style_hash,
                height: work.height_f32,
                base_font_size: work.desired_base,
                buffer,
                last_used_frame: self.frame_index,
            };
            self.entries.insert(work.id, entry);

            render_scale = work.target_screen_font / work.desired_base;
            self.stats.misses += 1;
            self.stats.rebuilds += 1;
            scales.push(Some(TextRenderParams {
                scale: render_scale,
                alpha: work.alpha,
                screen_font_size: work.target_screen_font,
            }));
        }

        self.prune_cache();

        scales
    }

    fn build_work_item(
        entity: &Entity,
        view_scale: f32,
        default_style: &TextStyle,
        min_visible_font_size: f32,
        full_alpha_font_size: f32,
        min_visible_alpha: f32,
        max_font_size: f32,
        min_layout_font_size: f32,
    ) -> Option<TextPrepareWorkItem> {
        let Entity::Text {
            id,
            content,
            height,
            text_style,
            ..
        } = entity
        else {
            return None;
        };

        if content.is_empty() || *height <= 0.0 {
            return None;
        }

        let real_font_size = ((*height as f32) * view_scale).abs();
        if !real_font_size.is_finite() || real_font_size <= 0.0 {
            return None;
        }

        let target_screen_font = real_font_size.max(min_visible_font_size).min(max_font_size);
        let alpha = if real_font_size >= full_alpha_font_size {
            1.0
        } else {
            let t = (real_font_size / full_alpha_font_size).clamp(0.0, 1.0);
            min_visible_alpha + (1.0 - min_visible_alpha) * t.powf(0.7)
        };

        let style = text_style.as_ref().unwrap_or(default_style);
        let content_hash = hash_str(content);
        let style_hash = hash_text_style(style);
        let desired_base = target_screen_font.clamp(min_layout_font_size, max_font_size);
        let font_family = style.font_family.trim().to_string();
        let fallback_chain = style.fallback_chain.clone();
        let script_hint = script_hint_to_string(style.script_hint);
        let line_spacing_factor = style.line_spacing_factor;
        let reference_width_px = style
            .reference_width
            .map(|value| (value.abs() * view_scale).max(min_visible_font_size));
        let reference_height_px = style
            .reference_height
            .map(|value| (value.abs() * view_scale).max(min_visible_font_size));

        Some(TextPrepareWorkItem {
            content: content.clone(),
            content_hash,
            style_hash,
            id: *id,
            height_f32: *height as f32,
            target_screen_font,
            alpha,
            desired_base,
            font_family,
            fallback_chain,
            script_hint,
            line_spacing_factor,
            reference_width_px,
            reference_height_px,
        })
    }

    fn record_glyph_miss_candidates(&mut self, candidates: Vec<GlyphMissSample>) {
        if candidates.is_empty() {
            return;
        }

        self.stats.glyph_miss_count = self
            .stats
            .glyph_miss_count
            .saturating_add(candidates.len() as u64);

        for candidate in candidates {
            if self.stats.glyph_miss_samples.len() >= GLYPH_MISS_SAMPLE_LIMIT {
                break;
            }

            let already_seen = self.stats.glyph_miss_samples.iter().any(|existing| {
                existing.character == candidate.character
                    && existing.font_family == candidate.font_family
                    && existing.codepoint == candidate.codepoint
            });

            if !already_seen {
                self.stats.glyph_miss_samples.push(candidate);
            }
        }
    }

    fn record_glyph_resolve_misses(&mut self, misses: Vec<GlyphMissSample>) {
        if misses.is_empty() {
            return;
        }

        self.stats.glyph_resolve_miss_count = self
            .stats
            .glyph_resolve_miss_count
            .saturating_add(misses.len() as u64);

        for miss in misses {
            if self.stats.glyph_miss_samples.len() >= GLYPH_MISS_SAMPLE_LIMIT {
                break;
            }

            let already_seen = self.stats.glyph_miss_samples.iter().any(|existing| {
                existing.character == miss.character
                    && existing.font_family == miss.font_family
                    && existing.codepoint == miss.codepoint
            });

            if !already_seen {
                self.stats.glyph_miss_samples.push(miss);
            }
        }
    }

    fn collect_glyph_miss_samples(
        content: &str,
        font_family: &str,
        fallback_chain: &[String],
        script_hint: &str,
    ) -> Vec<GlyphMissSample> {
        let mut samples = Vec::new();

        for ch in content.chars() {
            if !is_glyph_miss_candidate(ch) {
                continue;
            }

            samples.push(GlyphMissSample {
                character: ch.to_string(),
                codepoint: format!("U+{:04X}", ch as u32),
                font_family: font_family.to_string(),
                fallback_chain: fallback_chain.to_vec(),
                script_hint: script_hint.to_string(),
            });

            if samples.len() >= GLYPH_MISS_SAMPLE_LIMIT {
                break;
            }
        }

        samples
    }

    fn collect_glyph_resolve_misses(
        buffer: &Buffer,
        font_system: &FontSystem,
        active_family: &str,
        fallback_chain: &[String],
        script_hint: &str,
    ) -> Vec<GlyphMissSample> {
        let mut samples = Vec::new();

        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                if glyph.glyph_id != 0 {
                    continue;
                }

                let segment = match run.text.get(glyph.start..glyph.end) {
                    Some(value) if !value.is_empty() => value,
                    _ => continue,
                };
                let Some(character) = segment.chars().next() else {
                    continue;
                };

                samples.push(GlyphMissSample {
                    character: character.to_string(),
                    codepoint: format!("U+{:04X}", character as u32),
                    font_family: Self::face_family_name(font_system, glyph.font_id, active_family),
                    fallback_chain: fallback_chain.to_vec(),
                    script_hint: script_hint.to_string(),
                });

                if samples.len() >= GLYPH_MISS_SAMPLE_LIMIT {
                    return samples;
                }
            }
        }

        samples
    }

    fn resolve_primary_family(
        font_system: &FontSystem,
        font_family: &str,
        fallback_chain: &[String],
    ) -> Option<String> {
        let mut candidates = Vec::<String>::new();
        let primary = font_family.trim();
        if !primary.is_empty() {
            candidates.push(primary.to_string());
        }
        for fallback in fallback_chain {
            let candidate = fallback.trim();
            if candidate.is_empty() {
                continue;
            }
            if !candidates
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(candidate))
            {
                candidates.push(candidate.to_string());
            }
        }

        candidates
            .into_iter()
            .find(|candidate| Self::family_exists(font_system, candidate))
    }

    fn family_exists(font_system: &FontSystem, family: &str) -> bool {
        let expected = Self::normalize_family_name(family);
        font_system.db().faces().any(|face| {
            face.families
                .iter()
                .any(|(name, _)| Self::normalize_family_name(name) == expected)
        })
    }

    fn normalize_family_name(name: &str) -> String {
        name.chars()
            .filter(|ch| !ch.is_whitespace() && *ch != '-' && *ch != '_')
            .flat_map(|ch| ch.to_lowercase())
            .collect()
    }

    fn attrs_for_family<'a>(family: Option<&'a str>) -> Attrs<'a> {
        match family.map(str::trim).filter(|family| !family.is_empty()) {
            Some(family) => Attrs::new().family(Family::Name(family)),
            None => Attrs::new().family(Family::SansSerif),
        }
    }

    fn resolve_cjk_run_family(
        font_system: &FontSystem,
        active_family: Option<&str>,
        fallback_chain: &[String],
    ) -> Option<String> {
        let mut candidates = Vec::<String>::new();

        if let Some(active) = active_family
            .map(str::trim)
            .filter(|family| !family.is_empty())
        {
            candidates.push(active.to_string());
        }

        for fallback in fallback_chain {
            let candidate = fallback.trim();
            if candidate.is_empty() {
                continue;
            }
            if !candidates
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(candidate))
            {
                candidates.push(candidate.to_string());
            }
        }

        for fallback in [
            "Noto Sans SC",
            "Noto Serif SC",
            "Noto Sans JP",
            "Noto Serif JP",
            "Noto Sans KR",
            "Noto Serif KR",
            "Noto Sans CJK SC",
            "WenQuanYi Micro Hei",
        ] {
            if !candidates
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(fallback))
            {
                candidates.push(fallback.to_string());
            }
        }

        if let Some(candidate) = candidates.into_iter().find(|candidate| {
            Self::family_looks_cjk(candidate) && Self::family_exists(font_system, candidate)
        }) {
            return Some(candidate);
        }

        // Deterministic safety net: keep Chinese text legible even when source
        // style names are SHX/historical aliases and script hints are noisy.
        [
            "Noto Sans SC",
            "Noto Sans CJK SC",
            "Noto Serif SC",
            "WenQuanYi Micro Hei",
        ]
        .into_iter()
        .find(|candidate| Self::family_exists(font_system, candidate))
        .map(str::to_string)
    }

    fn family_looks_cjk(family: &str) -> bool {
        let normalized = Self::normalize_family_name(family);
        normalized.contains("cjk")
            || normalized.contains("han")
            || normalized.contains("sourcehan")
            || normalized.contains("song")
            || normalized.contains("songti")
            || normalized.contains("hei")
            || normalized.contains("heiti")
            || normalized.contains("kai")
            || normalized.contains("kaiti")
            || normalized.contains("fang")
            || normalized.contains("fangsong")
            || normalized.contains("simsun")
            || normalized.contains("simhei")
            || normalized.contains("yahei")
            || normalized.contains("chinese")
            || normalized.contains("japanese")
            || normalized.contains("korean")
            || normalized.contains("hiragana")
            || normalized.contains("katakana")
            || normalized.contains("hangul")
            || normalized.ends_with("sc")
            || normalized.ends_with("tc")
            || normalized.ends_with("jp")
            || normalized.ends_with("kr")
            || family.chars().any(is_cjk_char)
    }

    fn split_script_runs(content: &str) -> Vec<(&str, bool)> {
        let mut chars = content.char_indices();
        let Some((_, first_char)) = chars.next() else {
            return Vec::new();
        };

        let mut spans = Vec::<(&str, bool)>::new();
        let mut span_start = 0usize;
        let mut span_is_cjk = is_cjk_char(first_char);

        for (index, ch) in chars {
            let is_cjk = is_cjk_char(ch);
            if is_cjk == span_is_cjk {
                continue;
            }

            spans.push((&content[span_start..index], span_is_cjk));
            span_start = index;
            span_is_cjk = is_cjk;
        }

        spans.push((&content[span_start..], span_is_cjk));
        spans
    }

    fn face_family_name(
        font_system: &FontSystem,
        font_id: glyphon::fontdb::ID,
        fallback_family: &str,
    ) -> String {
        if let Some(face) = font_system.db().face(font_id) {
            if let Some((name, _)) = face.families.first() {
                return name.to_string();
            }
        }
        fallback_family.to_string()
    }

    fn prune_cache(&mut self) {
        if self.entries.is_empty() {
            return;
        }

        let frame_index = self.frame_index;
        let max_unused_frames = self.max_unused_frames;
        self.entries.retain(|_, entry| {
            frame_index.saturating_sub(entry.last_used_frame) <= max_unused_frames
        });

        if self.entries.len() <= self.max_entries {
            return;
        }

        // Evict oldest entries if still over capacity
        let mut entries: Vec<(EntityId, u64)> = self
            .entries
            .iter()
            .map(|(id, entry)| (*id, entry.last_used_frame))
            .collect();
        entries.sort_by_key(|(_, last_used)| *last_used);

        let over = self.entries.len().saturating_sub(self.max_entries);
        for (id, _) in entries.into_iter().take(over) {
            self.entries.remove(&id);
        }
    }
}

fn script_hint_to_string(script_hint: Option<hycad_core_types::TextScript>) -> String {
    match script_hint {
        Some(hycad_core_types::TextScript::Latin) => "latin".to_string(),
        Some(hycad_core_types::TextScript::Cjk) => "cjk".to_string(),
        Some(hycad_core_types::TextScript::Symbol) => "symbol".to_string(),
        None => "unknown".to_string(),
    }
}

fn is_cjk_char(ch: char) -> bool {
    matches!(ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x20000..=0x2A6DF
            | 0x2A700..=0x2B73F
            | 0x2B740..=0x2B81F
            | 0x2F800..=0x2FA1F
            | 0x3000..=0x303F
            | 0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0xAC00..=0xD7AF
            | 0xFF00..=0xFFEF)
}

fn is_glyph_miss_candidate(ch: char) -> bool {
    // These characters are strong indicators of upstream encoding/presentation
    // corruption and are safe to flag as glyph miss candidates across platforms.
    matches!(ch, '\u{FFFD}' | '\u{25A1}' | '\u{25AF}' | '\u{25FB}')
}

fn hash_text_style(style: &TextStyle) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    style.font_family.hash(&mut hasher);
    style.fallback_chain.hash(&mut hasher);
    style.font_weight.hash(&mut hasher);
    style.italic.hash(&mut hasher);
    style.width_factor.to_bits().hash(&mut hasher);
    style.oblique_angle_deg.to_bits().hash(&mut hasher);
    style.tracking.to_bits().hash(&mut hasher);
    style.line_spacing_factor.to_bits().hash(&mut hasher);
    style.is_mtext.hash(&mut hasher);
    style
        .reference_width
        .map(|value| value.to_bits())
        .hash(&mut hasher);
    style
        .reference_height
        .map(|value| value.to_bits())
        .hash(&mut hasher);
    style.drawing_direction.hash(&mut hasher);
    style.style_name.hash(&mut hasher);
    style.script_hint.hash(&mut hasher);
    style.is_shx.hash(&mut hasher);
    text_alignment_to_u8(style.alignment).hash(&mut hasher);
    vertical_alignment_to_u8(style.vertical_alignment).hash(&mut hasher);
    hasher.finish()
}

fn text_alignment_to_u8(alignment: TextAlignment) -> u8 {
    match alignment {
        TextAlignment::Left => 0,
        TextAlignment::Center => 1,
        TextAlignment::Right => 2,
        TextAlignment::Aligned => 3,
        TextAlignment::Middle => 4,
        TextAlignment::Fit => 5,
    }
}

fn vertical_alignment_to_u8(vertical: VerticalAlignment) -> u8 {
    match vertical {
        VerticalAlignment::Top => 0,
        VerticalAlignment::Middle => 1,
        VerticalAlignment::Baseline => 2,
        VerticalAlignment::Bottom => 3,
    }
}

fn hash_str(s: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::{LineStyle, Point2D};
    use uuid::Uuid;

    fn make_text(id: EntityId, content: &str, height: f64) -> Entity {
        Entity::Text {
            id,
            position: Point2D::new(0.0, 0.0),
            content: content.to_string(),
            height,
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
            text_style: None,
        }
    }

    #[test]
    fn reuses_layout_for_small_zoom_changes() {
        let mut font_system = FontSystem::new();
        if font_system.db().faces().count() == 0 {
            font_system.db_mut().load_system_fonts();
        }

        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let entities = vec![make_text(id, "Hello", 2.0)];

        let stats0 = cache.stats();
        let _ = cache.prepare_texts(&mut font_system, &entities, 10.0, false);
        let stats1 = cache.stats();
        assert_eq!(stats1.hits, stats0.hits);
        assert_eq!(stats1.misses, stats0.misses + 1);

        let _ = cache.prepare_texts(&mut font_system, &entities, 10.5, false);
        let stats2 = cache.stats();
        assert!(stats2.hits >= stats1.hits + 1);
        assert_eq!(stats2.misses, stats1.misses);

        let _ = cache.prepare_texts(&mut font_system, &entities, 30.0, false);
        let stats3 = cache.stats();
        assert!(stats3.misses >= stats2.misses + 1);
    }

    #[test]
    fn defers_relayout_when_zooming_fast() {
        let mut font_system = FontSystem::new();
        if font_system.db().faces().count() == 0 {
            font_system.db_mut().load_system_fonts();
        }

        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let entities = vec![make_text(id, "Hello", 2.0)];

        let _ = cache.prepare_texts(&mut font_system, &entities, 1.0, false);
        let stats1 = cache.stats();

        let _ = cache.prepare_texts(&mut font_system, &entities, 5.0, true);
        let stats2 = cache.stats();
        assert!(stats2.hits >= stats1.hits + 1);
        assert_eq!(stats2.misses, stats1.misses);

        let _ = cache.prepare_texts(&mut font_system, &entities, 5.0, false);
        let stats3 = cache.stats();
        assert!(stats3.misses >= stats2.misses + 1);
    }

    #[test]
    fn keeps_tiny_text_visible_with_min_screen_size() {
        let mut font_system = FontSystem::new();
        if font_system.db().faces().count() == 0 {
            font_system.db_mut().load_system_fonts();
        }

        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let entities = vec![make_text(id, "Tiny", 2.0)];

        let params = cache.prepare_texts(&mut font_system, &entities, 0.05, false);
        let render = params[0].expect("tiny text should still produce render params");
        assert!(render.scale > 0.0);
        assert!(render.alpha >= 0.7);
    }

    #[test]
    fn tracks_prepare_path_counters() {
        let mut font_system = FontSystem::new();
        if font_system.db().faces().count() == 0 {
            font_system.db_mut().load_system_fonts();
        }

        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let entities = vec![make_text(id, "Counter", 1.5)];

        let _ = cache.prepare_texts(&mut font_system, &entities, 2.0, false);
        let _ = cache.prepare_texts(&mut font_system, &entities, 2.1, false);

        let stats = cache.stats();
        assert_eq!(stats.prepare_calls, 2);
        assert!(stats.serial_prepare_calls >= 2);
        #[cfg(not(feature = "rayon"))]
        assert_eq!(stats.parallel_prepare_calls, 0);
    }

    #[test]
    fn glyph_miss_candidates_are_collected_with_font_context() {
        let samples = TextLayoutCache::collect_glyph_miss_samples(
            "A\u{FFFD}B\u{25A1}",
            "Roboto",
            &[
                "Noto Sans CJK SC".to_string(),
                "Noto Sans Symbols 2".to_string(),
            ],
            "symbol",
        );

        assert_eq!(samples.len(), 2);
        assert_eq!(samples[0].codepoint, "U+FFFD");
        assert_eq!(samples[0].font_family, "Roboto");
        assert_eq!(samples[0].fallback_chain.len(), 2);
        assert_eq!(samples[0].script_hint, "symbol");
    }

    #[test]
    fn script_hint_to_string_is_stable() {
        assert_eq!(
            script_hint_to_string(Some(hycad_core_types::TextScript::Latin)),
            "latin"
        );
        assert_eq!(
            script_hint_to_string(Some(hycad_core_types::TextScript::Cjk)),
            "cjk"
        );
        assert_eq!(
            script_hint_to_string(Some(hycad_core_types::TextScript::Symbol)),
            "symbol"
        );
        assert_eq!(script_hint_to_string(None), "unknown");
    }

    #[test]
    fn split_script_runs_switches_between_latin_and_cjk() {
        let runs = TextLayoutCache::split_script_runs("CAD图纸 v2");
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[0], ("CAD", false));
        assert_eq!(runs[1], ("图纸", true));
        assert_eq!(runs[2], (" v2", false));
    }

    #[test]
    fn cjk_char_detection_covers_extended_planes() {
        assert!(is_cjk_char('图'));
        assert!(is_cjk_char('ひ'));
        assert!(is_cjk_char('한'));
        assert!(is_cjk_char('\u{20000}'));
        assert!(!is_cjk_char('A'));
    }

    #[test]
    fn family_looks_cjk_detects_sc_and_historical_aliases() {
        assert!(TextLayoutCache::family_looks_cjk("Noto Sans SC"));
        assert!(TextLayoutCache::family_looks_cjk("Microsoft YaHei"));
        assert!(TextLayoutCache::family_looks_cjk("宋体"));
        assert!(!TextLayoutCache::family_looks_cjk("Roboto Mono"));
    }
}
