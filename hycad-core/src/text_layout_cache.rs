use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use glyphon::{
    Attrs, CadAlignment, CadBuffer, CadSpan, Color as GlyphColor, Family, FontSystem, Metrics,
    Style, Weight,
};
use hycad_core_types::{
    CAD_CJK_FONT_FAMILY, CAD_LATIN_FONT_FAMILY, CAD_SYMBOL_FONT_FAMILY, Color, Entity, EntityId,
    TextAlignment, TextInlineRun, TextStyle, VerticalAlignment,
};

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
// Shape once in a canonical em. The camera only scales these drawing-space
// positions, so alignment, line wrapping and bounds survive continuous zoom.
const LAYOUT_EM_PX: f32 = 128.0;
pub(crate) const MIN_RENDER_FONT_SIZE_PX: f32 = 0.5;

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

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TextLayoutMetrics {
    pub(crate) min_x: f32,
    pub(crate) width: f32,
    pub(crate) top: f32,
    pub(crate) baseline: f32,
    pub(crate) height: f32,
    pub(crate) ink_bounds: Option<[f32; 4]>,
}

struct TextCacheEntry {
    content_hash: u64,
    style_hash: u64,
    height: f32,
    buffer: CadBuffer,
    metrics: TextLayoutMetrics,
    last_used_frame: u64,
}

#[derive(Debug, Clone)]
struct TextPrepareWorkItem<'a> {
    content: &'a str,
    style: &'a TextStyle,
    content_hash: u64,
    style_hash: u64,
    id: EntityId,
    height_f32: f32,
    target_screen_font: f32,
    line_spacing_factor: f32,
    reference_width_px: Option<f32>,
}

struct LoadedFamily {
    name: String,
    id: glyphon::fontdb::ID,
}

/// A view preference. Changing this never edits the document or its styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextDisplayMode {
    #[default]
    Comfort,
    Original,
}

pub struct TextLayoutCache {
    mode: TextDisplayMode,
    entries: HashMap<EntityId, TextCacheEntry>,
    // Tiny, document-scoped culling data must outlive eviction of the much
    // heavier shaped buffers. Otherwise large drawings reshape every offscreen
    // label on every second frame when the drawing exceeds max_entries.
    ink_metrics: HashMap<EntityId, TextLayoutMetrics>,
    outlines: glyphon::SwashCache,
    stats: TextCacheStats,
    frame_index: u64,
    max_entries: usize,
    max_unused_frames: u64,
    min_render_font_size: f32,
    parallel_prep_threshold: usize,
    loaded_face_count: usize,
    loaded_family_names: HashMap<String, LoadedFamily>,
}

impl TextLayoutCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            ink_metrics: HashMap::new(),
            outlines: glyphon::SwashCache::new(),
            stats: TextCacheStats::default(),
            frame_index: 0,
            max_entries: 10_000,
            max_unused_frames: 600, // ~10s at 60fps
            // Below half a physical pixel a label has no stable raster footprint.
            // Culling it preserves CAD model-space semantics without the old 3px
            // minimum-size "billboard" effect and prevents zoomed-out overdraw.
            min_render_font_size: MIN_RENDER_FONT_SIZE_PX,
            loaded_face_count: 0,
            loaded_family_names: HashMap::new(),
            mode: TextDisplayMode::default(),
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

    pub fn get_buffer(&self, entity_id: &EntityId) -> Option<&CadBuffer> {
        self.entries.get(entity_id).map(|entry| &entry.buffer)
    }

    pub(crate) fn layout_metrics(&self, entity_id: &EntityId) -> Option<TextLayoutMetrics> {
        self.entries.get(entity_id).map(|entry| entry.metrics)
    }

    pub(crate) fn cached_ink_metrics(&self, id: &EntityId) -> Option<TextLayoutMetrics> {
        self.ink_metrics.get(id).copied()
    }

    pub(crate) fn invalidate_ink(&mut self) {
        self.ink_metrics.clear();
    }

    pub(crate) fn canonical_scale(height: f64, view_scale: f32) -> f32 {
        (height as f32) * view_scale / LAYOUT_EM_PX
    }

    pub(crate) fn comfort_mode(&self) -> bool {
        self.mode == TextDisplayMode::Comfort
    }

    pub fn set_display_mode(&mut self, mode: TextDisplayMode) {
        if self.mode != mode {
            self.mode = mode;
            self.entries.clear();
            self.invalidate_ink();
        }
    }

    pub fn clear_all(&mut self) {
        self.outlines = glyphon::SwashCache::new();
        self.entries.clear();
        self.invalidate_ink();
        self.stats = TextCacheStats::default();
        self.frame_index = 0;
        self.loaded_face_count = 0;
        self.loaded_family_names.clear();
    }

    pub fn advance_frame(&mut self) {
        self.frame_index += 1;
    }

    pub fn prepare_texts(
        &mut self,
        font_system: &mut FontSystem,
        text_entities: &[Entity],
        view_scale: f32,
        _allow_out_of_range_reuse: bool,
    ) -> Vec<Option<TextRenderParams>> {
        self.advance_frame();
        self.stats.prepare_calls = self.stats.prepare_calls.saturating_add(1);
        self.stats.parallel_threshold = self.parallel_prep_threshold;
        self.refresh_font_inventory(font_system);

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
                        self.min_render_font_size,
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
                        self.min_render_font_size,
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
                    self.min_render_font_size,
                )
            })
            .collect();

        let mut scales = Vec::with_capacity(work_items.len());
        for work in work_items {
            let Some(work) = work else {
                scales.push(None);
                continue;
            };

            let render_scale = work.target_screen_font / LAYOUT_EM_PX;
            if let Some(entry) = self.entries.get_mut(&work.id)
                && entry.content_hash == work.content_hash
                && entry.style_hash == work.style_hash
                && entry.height.to_bits() == work.height_f32.to_bits()
            {
                entry.last_used_frame = self.frame_index;
                self.ink_metrics.entry(work.id).or_insert(entry.metrics);
                self.stats.hits += 1;
                scales.push(Some(TextRenderParams {
                    scale: render_scale,
                    alpha: 1.0,
                    screen_font_size: work.target_screen_font,
                }));
                continue;
            }

            self.record_glyph_miss_candidates(Self::collect_glyph_miss_samples(
                work.content,
                &work.style.font_family,
                &work.style.fallback_chain,
                script_hint_to_string(work.style.script_hint),
            ));

            let active_family =
                self.resolve_family(&work.style.font_family, &work.style.fallback_chain);
            let buffer = self.shape_text(font_system, &work, active_family);
            self.record_glyph_resolve_misses(Self::collect_glyph_resolve_misses(
                &buffer,
                font_system,
                active_family.map_or("sans-serif", |face| &face.name),
                &work.style.fallback_chain,
                script_hint_to_string(work.style.script_hint),
            ));

            let mut metrics =
                Self::measure_layout_metrics(&buffer, font_system, &mut self.outlines)
                    .unwrap_or_default();
            // MTEXT lines already include their offsets inside the attachment
            // box. An oversized indivisible cluster may extend to its left.
            if work.style.is_mtext {
                metrics.min_x = 0.0;
            }
            let entry = TextCacheEntry {
                content_hash: work.content_hash,
                style_hash: work.style_hash,
                height: work.height_f32,
                buffer,
                metrics,
                last_used_frame: self.frame_index,
            };
            self.ink_metrics.insert(work.id, metrics);
            self.entries.insert(work.id, entry);

            self.stats.misses += 1;
            self.stats.rebuilds += 1;
            scales.push(Some(TextRenderParams {
                scale: render_scale,
                alpha: 1.0,
                screen_font_size: work.target_screen_font,
            }));
        }

        // The capacity limits retained layouts. Entries used by this frame
        // stay available until encoding, including frames larger than the cache.
        self.prune_cache();
        scales
    }

    fn measure_layout_metrics(
        buffer: &CadBuffer,
        fonts: &mut FontSystem,
        cache: &mut glyphon::SwashCache,
    ) -> Option<TextLayoutMetrics> {
        let mut has_runs = false;
        let mut min_x = 0.0f32;
        let mut max_x = 0.0f32;
        let mut top = f32::INFINITY;
        let mut bottom = f32::NEG_INFINITY;
        let mut baseline = None::<f32>;

        for run in buffer.layout_runs() {
            has_runs = true;
            top = top.min(run.line_top);
            bottom = bottom.max(run.line_top + run.line_height);
            if baseline.is_none() {
                baseline = Some(run.line_y);
            }

            if run.glyphs.is_empty() {
                max_x = max_x.max(run.line_w);
                continue;
            }

            for glyph in run.glyphs {
                min_x = min_x.min(glyph.x);
                max_x = max_x.max(glyph.x + glyph.w);
            }
        }

        if !has_runs {
            return None;
        }

        let top = if top.is_finite() { top } else { 0.0 };
        let bottom = if bottom.is_finite() {
            bottom.max(top + 1.0)
        } else {
            top + 1.0
        };
        let baseline = baseline.unwrap_or(bottom);

        Some(TextLayoutMetrics {
            min_x,
            width: (max_x - min_x).max(0.0),
            top,
            baseline,
            height: (bottom - top).max(1.0),
            ink_bounds: glyphon::layout_ink_bounds(buffer, fonts, cache),
        })
    }

    fn build_work_item<'a>(
        entity: &'a Entity,
        view_scale: f32,
        default_style: &'a TextStyle,
        min_render_font_size: f32,
    ) -> Option<TextPrepareWorkItem<'a>> {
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
        if !real_font_size.is_finite() || real_font_size < min_render_font_size {
            return None;
        }

        // Screen size is never clamped: model-space text follows the exact same
        // linear zoom transform as geometry. glyphon applies TextArea::scale
        // to the canonical layout at the final physical glyph size.
        let target_screen_font = real_font_size;

        let style = text_style.as_ref().unwrap_or(default_style);
        let content_hash = hash_str(content);
        let style_hash = hash_text_style(style);
        // DXF 44 is a factor of the default 3-on-5 baseline spacing.
        let line_spacing_factor = if style.is_mtext && style.line_spacing_factor.is_finite() {
            style.line_spacing_factor.clamp(0.25, 4.0) * (5.0 / 3.0)
        } else {
            1.0
        };
        let drawing_height = (*height as f32).abs().max(f32::EPSILON);
        let layout_px_per_drawing_unit = LAYOUT_EM_PX / drawing_height;
        let reference_width_px = style
            .reference_width
            .map(|value| value * layout_px_per_drawing_unit)
            .filter(|value| value.is_finite() && *value > 0.0);

        Some(TextPrepareWorkItem {
            content,
            style,
            content_hash,
            style_hash,
            id: *id,
            height_f32: *height as f32,
            target_screen_font,
            line_spacing_factor,
            reference_width_px,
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
        buffer: &CadBuffer,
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

    fn refresh_font_inventory(&mut self, font_system: &FontSystem) {
        let face_count = font_system.db().faces().count();
        if face_count == self.loaded_face_count && !self.loaded_family_names.is_empty() {
            return;
        }

        self.entries.clear();
        self.invalidate_ink();
        self.loaded_family_names.clear();
        for face in font_system.db().faces() {
            let Some((primary, _)) = face.families.first() else {
                continue;
            };
            for name in face
                .families
                .iter()
                .map(|(name, _)| name)
                .chain([&face.post_script_name])
            {
                self.loaded_family_names.insert(
                    crate::normalize_family_name(name),
                    LoadedFamily {
                        name: primary.clone(),
                        id: face.id,
                    },
                );
            }
        }
        self.loaded_face_count = face_count;
    }

    fn loaded_family(&self, source: &str) -> Option<&LoadedFamily> {
        let name = source.trim().rsplit(['/', '\\']).next()?;
        let stem = name
            .rsplit_once('.')
            .filter(|(_, ext)| matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc"))
            .map_or(name, |(stem, _)| stem);
        self.loaded_family_names
            .get(&crate::normalize_family_name(stem))
    }

    fn resolve_family(&self, source: &str, fallback_chain: &[String]) -> Option<&LoadedFamily> {
        self.loaded_family(source).or_else(|| {
            fallback_chain
                .iter()
                .find_map(|name| self.loaded_family(name))
        })
    }

    fn shape_text(
        &self,
        fonts: &mut FontSystem,
        work: &TextPrepareWorkItem,
        active_family: Option<&LoadedFamily>,
    ) -> CadBuffer {
        let mut spans = Vec::new();
        let latin = self.loaded_family(CAD_LATIN_FONT_FAMILY);
        let cjk = self.loaded_family(CAD_CJK_FONT_FAMILY);
        let symbols = self.loaded_family(CAD_SYMBOL_FONT_FAMILY);
        let mut push = |text, run: Option<&TextInlineRun>| {
            let requested = run
                .and_then(|r| r.font_family.as_deref())
                .and_then(|name| self.loaded_family(name))
                .or(active_family);
            let width = run
                .and_then(|r| r.width_factor)
                .unwrap_or(work.style.width_factor);
            let angle = run
                .and_then(|r| r.oblique_angle_deg)
                .unwrap_or(work.style.oblique_angle_deg);
            let scale = run
                .map(|r| r.height_scale)
                .filter(|v| v.is_finite())
                .unwrap_or(1.0)
                .clamp(0.05, 100.0);
            let size = LAYOUT_EM_PX * scale;
            let mut attrs = Attrs::new()
                .weight(Weight(
                    run.and_then(|r| r.font_weight)
                        .unwrap_or(work.style.font_weight)
                        .clamp(100, 900),
                ))
                .style(if run.and_then(|r| r.italic).unwrap_or(work.style.italic) {
                    Style::Italic
                } else {
                    Style::Normal
                })
                .metrics(Metrics::new(size, size * work.line_spacing_factor))
                .letter_spacing(if work.style.tracking.is_finite() {
                    work.style.tracking
                } else {
                    0.0
                });
            if let Some(color) = run.and_then(|r| r.color).and_then(Self::inline_glyph_color) {
                attrs = attrs.color(color);
            }
            // Check the source cmap. A family name alone says nothing about
            // its CJK coverage, especially for local engineering fonts.
            let source = requested
                .filter(|_| self.mode == TextDisplayMode::Original)
                .and_then(|face| fonts.get_font(face.id, attrs.weight));
            let cmap = source.as_ref().map(|font| font.as_swash().charmap());
            for (segment, script) in Self::split_script_runs(text) {
                let supports = cmap.as_ref().is_some_and(|map| {
                    segment
                        .chars()
                        .filter(|ch| !ch.is_whitespace())
                        .all(|ch| map.map(ch) != 0)
                });
                let (segment, family) = if supports {
                    (segment, requested)
                } else {
                    match script {
                        Script::Symbol => (segment, symbols.or(requested)),
                        Script::Cjk => (segment, cjk.or(requested)),
                        Script::Latin => (segment, latin.or(requested)),
                        // The three bundled fonts lack U+2300. Use the CAD
                        // diameter equivalent only in this display buffer.
                        Script::Diameter => ("∅", cjk.or(requested)),
                    }
                };
                spans.push(CadSpan {
                    text: segment,
                    attrs: attrs
                        .clone()
                        .family(family.map_or(Family::SansSerif, |face| Family::Name(&face.name))),
                    width_factor: if width.is_finite() && width > 0.0 {
                        width.clamp(0.01, 100.0)
                    } else {
                        1.0
                    },
                    oblique_degrees: if angle.is_finite() {
                        angle.clamp(-85.0, 85.0)
                    } else {
                        0.0
                    },
                    tracking: run
                        .and_then(|r| r.tracking)
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .unwrap_or(1.0),
                });
            }
        };

        if work.style.inline_matches(work.content) {
            for run in &work.style.inline_runs {
                push(run.content.as_str(), Some(run));
            }
        } else {
            push(work.content, None);
        }

        let alignment = match (work.style.alignment, work.reference_width_px) {
            (TextAlignment::Right, _) => CadAlignment::Right,
            (TextAlignment::Center | TextAlignment::Middle, _) => CadAlignment::Center,
            (TextAlignment::Fit, Some(width)) if !work.style.is_mtext => CadAlignment::Fit(width),
            (TextAlignment::Aligned, Some(width)) if !work.style.is_mtext => {
                CadAlignment::Aligned(width)
            }
            _ => CadAlignment::Left,
        };
        CadBuffer::shape(
            fonts,
            Metrics::new(LAYOUT_EM_PX, LAYOUT_EM_PX * work.line_spacing_factor),
            &spans,
            work.reference_width_px.filter(|_| work.style.is_mtext),
            alignment,
        )
    }

    fn inline_glyph_color(color: Color) -> Option<GlyphColor> {
        let (r, g, b, a) = match color {
            Color::Index(index) => {
                let (r, g, b) = Color::aci_to_rgb(index);
                (r, g, b, 255)
            }
            Color::Rgb(r, g, b) => (r, g, b, 255),
            Color::Rgba(r, g, b, a) => (r, g, b, a),
            Color::ByLayer | Color::ByBlock => return None,
        };
        Some(GlyphColor::rgba(r, g, b, a))
    }

    fn split_script_runs(content: &str) -> Vec<(&str, Script)> {
        let mut chars = content.char_indices();
        let Some((_, first_char)) = chars.next() else {
            return Vec::new();
        };

        let mut spans = Vec::<(&str, Script)>::new();
        let mut span_start = 0usize;
        let mut script = Script::of(first_char);

        for (index, ch) in chars {
            let next = Script::of(ch);
            if next == script && next != Script::Diameter {
                continue;
            }

            spans.push((&content[span_start..index], script));
            span_start = index;
            script = next;
        }

        spans.push((&content[span_start..], script));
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
            .filter(|(_, entry)| entry.last_used_frame != self.frame_index)
            .map(|(id, entry)| (*id, entry.last_used_frame))
            .collect();
        entries.sort_by_key(|(_, last_used)| *last_used);

        // Leave room for labels entering the viewport during a pan.
        let over = self.entries.len().saturating_sub(self.max_entries * 7 / 8);
        for (id, _) in entries.into_iter().take(over) {
            self.entries.remove(&id);
        }
    }
}

fn script_hint_to_string(script_hint: Option<hycad_core_types::TextScript>) -> &'static str {
    match script_hint {
        Some(hycad_core_types::TextScript::Latin) => "latin",
        Some(hycad_core_types::TextScript::Cjk) => "cjk",
        Some(hycad_core_types::TextScript::Symbol) => "symbol",
        None => "unknown",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Script {
    Latin,
    Cjk,
    Symbol,
    Diameter,
}

impl Script {
    fn of(ch: char) -> Self {
        match ch {
            '□' | 'Ⅰ' | 'Ⅱ' | 'Ⅲ' | '∅' | '∠' | '⊥' | '∥' | '↗' | '⌒' | '⊕' | '⊗' | '≡' | '∝'
            | '㎜' | '㎝' | '㎡' | '㎥' => Self::Cjk,
            '⌀' => Self::Diameter,
            '⌖' | '⊙' | '▽' | '▼' | '△' => Self::Symbol,
            _ if is_cjk_char(ch) => Self::Cjk,
            _ => Self::Latin,
        }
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
    // Geometric squares in steel schedules are literal drawing symbols.
    // Missing font coverage is checked separately via glyph_id == 0.
    ch == '\u{FFFD}'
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
    for run in &style.inline_runs {
        run.content.hash(&mut hasher);
        run.font_family.hash(&mut hasher);
        run.font_weight.hash(&mut hasher);
        run.italic.hash(&mut hasher);
        run.width_factor.map(f32::to_bits).hash(&mut hasher);
        run.oblique_angle_deg.map(f32::to_bits).hash(&mut hasher);
        run.tracking.map(f32::to_bits).hash(&mut hasher);
        run.height_scale.to_bits().hash(&mut hasher);
        run.color.hash(&mut hasher);
        run.underline.hash(&mut hasher);
        run.overline.hash(&mut hasher);
        run.strikethrough.hash(&mut hasher);
    }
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
    use hycad_core_types::{LineStyle, Point2D, TextInlineRun};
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
    fn inline_mtext_height_and_color_reach_the_shaping_buffer() {
        let mut font_system = FontSystem::new();
        if font_system.db().faces().count() == 0 {
            font_system.db_mut().load_system_fonts();
        }
        let id = Uuid::new_v4();
        let style = TextStyle::default().with_mtext(true).with_inline_runs(vec![
            TextInlineRun {
                content: "m".to_string(),
                ..TextInlineRun::default()
            },
            TextInlineRun {
                content: "³".to_string(),
                height_scale: 0.7,
                color: Some(Color::Rgb(255, 0, 0)),
                ..TextInlineRun::default()
            },
        ]);
        let entity = Entity::Text {
            id,
            position: Point2D::origin(),
            content: "m³".to_string(),
            height: 2.5,
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
            text_style: Some(style),
        };

        let mut cache = TextLayoutCache::new();
        let params = cache.prepare_texts(&mut font_system, &[entity], 10.0, false);
        assert!(params[0].is_some());
        let buffer = cache.get_buffer(&id).expect("rich text buffer");
        let glyphs = buffer
            .layout_runs()
            .flat_map(|run| run.glyphs.iter())
            .collect::<Vec<_>>();
        assert!(!glyphs.is_empty());
        assert!(glyphs.iter().any(|glyph| glyph.font_size < LAYOUT_EM_PX));
        assert!(
            glyphs
                .iter()
                .any(|glyph| glyph.color_opt == Some(GlyphColor::rgb(255, 0, 0)))
        );
    }

    #[test]
    fn inline_runs_participate_in_text_style_cache_identity() {
        let plain = TextStyle::default();
        let rich = TextStyle::default().with_inline_runs(vec![TextInlineRun {
            content: "x".to_string(),
            height_scale: 0.7,
            ..TextInlineRun::default()
        }]);
        assert_ne!(hash_text_style(&plain), hash_text_style(&rich));
    }

    #[test]
    fn active_layouts_survive_the_cache_limit() {
        let mut cache = TextLayoutCache::new();
        cache.max_entries = 1;
        let mut fonts = crate::font_catalog::create_font_system();
        let ids = [EntityId::new_v4(), EntityId::new_v4()];
        let entities = ids.map(|id| make_text(id, "Label", 2.0));

        for _ in 0..2 {
            let params = cache.prepare_texts(&mut fonts, &entities, 10.0, false);
            assert!(params.iter().all(Option::is_some));
            assert!(ids.iter().all(|id| cache.get_buffer(id).is_some()));
        }
    }

    #[test]
    fn reuses_layout_across_zoom_changes() {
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
        assert_eq!(stats3.misses, stats2.misses);
        assert_eq!(stats3.hits, stats2.hits + 1);
    }

    #[test]
    fn culls_text_only_after_it_becomes_subpixel() {
        let mut font_system = FontSystem::new();
        if font_system.db().faces().count() == 0 {
            font_system.db_mut().load_system_fonts();
        }

        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let entities = vec![make_text(id, "Tiny", 2.0)];

        let params = cache.prepare_texts(&mut font_system, &entities, 0.05, false);
        assert!(params[0].is_none());

        let params = cache.prepare_texts(&mut font_system, &entities, 0.3, false);
        let render = params[0].expect("visible text should produce render params");
        assert!((render.screen_font_size - 0.6).abs() < 1.0e-6);
        assert_eq!(render.alpha, 1.0);
    }

    #[test]
    fn cad_zoom_scales_text_linearly_without_screen_size_clamps() {
        let mut font_system = FontSystem::new();
        let mut cache = TextLayoutCache::new();
        let entities = vec![make_text(Uuid::new_v4(), "Scale", 2.0)];

        let at_one =
            cache.prepare_texts(&mut font_system, &entities, 1.0, false)[0].expect("text at 1x");
        let at_hundred = cache.prepare_texts(&mut font_system, &entities, 100.0, false)[0]
            .expect("text at 100x");

        assert!((at_one.screen_font_size - 2.0).abs() < 1.0e-6);
        assert!((at_hundred.screen_font_size - 200.0).abs() < 1.0e-6);
        assert!((at_hundred.screen_font_size / at_one.screen_font_size - 100.0).abs() < 1.0e-6);
        assert!(
            at_hundred.scale > 1.0,
            "large zoom must use GPU scaling, not a 64px cap"
        );
    }

    fn prepare_label(
        cache: &mut TextLayoutCache,
        fonts: &mut FontSystem,
        id: EntityId,
        text: &str,
        style: TextStyle,
    ) -> TextLayoutMetrics {
        let mut label = make_text(id, text, 1.0);
        if let Entity::Text { text_style, .. } = &mut label {
            *text_style = Some(style);
        }
        cache.prepare_texts(fonts, &[label], 24.0, false);
        cache.layout_metrics(&id).unwrap()
    }

    #[test]
    fn continuous_width_scales_mixed_advances_and_ink_without_changing_height() {
        let mut fonts = crate::create_bundled_font_system();
        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let text = "12cm厚C50钢纤维防水混凝土";
        let style = TextStyle::default().with_tracking(0.03);
        let base = prepare_label(&mut cache, &mut fonts, id, text, style.clone());
        let normal = base.ink_bounds.unwrap();
        for factor in [0.68, 0.70, 0.75, 0.80, 0.82, 1.01, 1.35] {
            let layout = prepare_label(
                &mut cache,
                &mut fonts,
                id,
                text,
                style.clone().with_width_factor(factor),
            );
            assert!((layout.width / base.width - factor).abs() < 1e-5);
            assert_eq!(layout.baseline, base.baseline);
            assert_eq!(layout.height, base.height);
            let ink = layout.ink_bounds.unwrap();
            for i in [0, 2] {
                assert!((ink[i] - normal[i] * factor).abs() < 0.002);
            }
            assert_eq!([ink[1], ink[3]], [normal[1], normal[3]]);
        }
        assert_eq!(cache.stats().rebuilds, 8);
        assert_eq!(cache.stats().glyph_resolve_miss_count, 0);
    }

    #[test]
    fn mtext_uses_per_run_advances_before_wrapping_and_does_not_clip_at_group_43() {
        let mut fonts = crate::create_bundled_font_system();
        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let style = TextStyle::default()
            .with_mtext(true)
            .with_reference_width(Some(1.75))
            .with_reference_height(Some(0.4))
            .with_alignment(TextAlignment::Right);
        prepare_label(&mut cache, &mut fonts, id, "混凝土", style.clone());
        assert_eq!(cache.get_buffer(&id).unwrap().layout_runs().count(), 3);

        let style = style.with_inline_runs(vec![
            TextInlineRun {
                content: "混".into(),
                width_factor: Some(0.68),
                ..Default::default()
            },
            TextInlineRun {
                content: "凝土".into(),
                width_factor: Some(0.82),
                tracking: Some(1.0),
                ..Default::default()
            },
        ]);
        prepare_label(&mut cache, &mut fonts, id, "混凝土", style);
        let lines: Vec<_> = cache.get_buffer(&id).unwrap().layout_runs().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].glyphs.len(), 2);
        assert!((lines[0].line_w / LAYOUT_EM_PX - 1.50).abs() < 1e-5);
        for line in lines {
            let last = line.glyphs.last().unwrap();
            assert!(((last.x + last.w) / LAYOUT_EM_PX - 1.75).abs() < 1e-5);
        }
    }

    #[test]
    fn scoped_width_and_tracking_are_not_swallowed_by_a_latin_ligature() {
        let mut fonts = crate::create_bundled_font_system();
        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let base = TextStyle::default().with_mtext(true);
        let f = prepare_label(&mut cache, &mut fonts, id, "f", base.clone()).width;
        let i = prepare_label(&mut cache, &mut fonts, id, "i", base.clone()).width;
        let style = base.with_inline_runs(vec![
            TextInlineRun {
                content: "f".into(),
                width_factor: Some(0.7),
                ..Default::default()
            },
            TextInlineRun {
                content: "i".into(),
                tracking: Some(1.2),
                ..Default::default()
            },
        ]);
        let fi = prepare_label(&mut cache, &mut fonts, id, "fi", style);
        assert!(
            (fi.width - f * 0.7 - i * 1.2).abs() < 0.01,
            "fi={} f={} i={}",
            fi.width,
            f,
            i
        );
    }

    #[test]
    fn fit_and_aligned_use_the_endpoint_distance_with_distinct_height_rules() {
        let mut fonts = crate::create_bundled_font_system();
        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let base = TextStyle::default().with_reference_width(Some(4.0));
        for (alignment, scale) in [(TextAlignment::Fit, 1.0), (TextAlignment::Aligned, 2.0)] {
            let metrics = prepare_label(
                &mut cache,
                &mut fonts,
                id,
                "结构",
                base.clone().with_alignment(alignment),
            );
            assert!((metrics.width / LAYOUT_EM_PX - 4.0).abs() < 1e-5);
            assert!((metrics.height / LAYOUT_EM_PX - scale).abs() < 1e-5);
        }
    }

    #[test]
    fn switching_modes_rebuilds_faces_without_changing_the_style() {
        let mut fonts = crate::create_bundled_font_system();
        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let style = TextStyle::default()
            .with_source_font("NotoSansSC-Regular.otf")
            .with_width_factor(0.7);
        let text = "C50钢筋 ⅠΦ12 ⅡΦ16 ⅢΦ20 Ø ∅ ± ° m² m³ H₂O ⌖";
        for (mode, expected) in [
            (TextDisplayMode::Comfort, CAD_LATIN_FONT_FAMILY),
            (TextDisplayMode::Original, CAD_CJK_FONT_FAMILY),
        ] {
            cache.set_display_mode(mode);
            assert!(cache.get_buffer(&id).is_none());
            prepare_label(&mut cache, &mut fonts, id, text, style.clone());
            let line = cache.get_buffer(&id).unwrap().layout_runs().next().unwrap();
            let face = |ch| {
                let index = text.find(ch).unwrap();
                let glyph = line.glyphs.iter().find(|g| g.start == index).unwrap();
                TextLayoutCache::face_family_name(&fonts, glyph.font_id, "")
            };
            assert_eq!(face('C'), expected);
            assert_eq!(face('钢'), CAD_CJK_FONT_FAMILY);
            assert_eq!(face('⌖'), CAD_SYMBOL_FONT_FAMILY);
            assert_eq!(cache.stats().glyph_resolve_miss_count, 0);
        }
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

        assert_eq!(samples.len(), 1);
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
        assert_eq!(runs[0], ("CAD", Script::Latin));
        assert_eq!(runs[1], ("图纸", Script::Cjk));
        assert_eq!(runs[2], (" v2", Script::Latin));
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
    fn missing_source_uses_bundled_families_and_keeps_diameter_characters_distinct() {
        let mut fonts = crate::create_bundled_font_system();
        let mut cache = TextLayoutCache::new();
        cache.set_display_mode(TextDisplayMode::Original);
        let id = Uuid::new_v4();
        let style = TextStyle::default().with_source_font("missing.shx");
        prepare_label(&mut cache, &mut fonts, id, "A中⌀⌀16", style);
        let line = cache.get_buffer(&id).unwrap().layout_runs().next().unwrap();
        assert_eq!(line.text, "A中∅∅16");
        assert_eq!(line.glyphs.len(), 6);
        assert_eq!(cache.stats().glyph_resolve_miss_count, 0);
        assert_eq!(
            TextLayoutCache::face_family_name(&fonts, line.glyphs[1].font_id, ""),
            CAD_CJK_FONT_FAMILY
        );
    }

    #[test]
    fn mtext_narrower_than_one_cluster_still_places_each_glyph_once() {
        let mut fonts = crate::create_bundled_font_system();
        let mut cache = TextLayoutCache::new();
        let id = Uuid::new_v4();
        let style = TextStyle::default()
            .with_mtext(true)
            .with_reference_width(Some(0.25))
            .with_alignment(TextAlignment::Center)
            .with_line_spacing_factor(1.2);
        prepare_label(&mut cache, &mut fonts, id, "钢筋", style);
        let lines: Vec<_> = cache.get_buffer(&id).unwrap().layout_runs().collect();
        assert_eq!(lines.len(), 2);
        assert!((lines[1].line_y - lines[0].line_y - 2.0 * LAYOUT_EM_PX).abs() < 0.01);
        for line in lines {
            assert_eq!(line.glyphs.len(), 1);
            assert!((line.glyphs[0].x + 0.375 * LAYOUT_EM_PX).abs() < 0.01);
        }
    }
}
