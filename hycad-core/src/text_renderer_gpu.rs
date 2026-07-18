/// WebGPU text rendering using glyphon
use glyphon::{
    Cache, Color, FontSystem, PrepareError, Resolution, SwashCache, TextArea, TextAtlas,
    TextBounds, TextRenderer, TextTransform, Viewport, fontdb,
};
use hycad_core_types::{Entity, EntityId, TextAlignment, TextStyle, VerticalAlignment};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use wgpu::{Device, MultisampleState, Queue, TextureFormat};

use crate::font_catalog::{
    BUNDLED_FONT_ASSETS, FONT_PROFILE, FONT_PROFILE_VERSION, OPTIONAL_FONT_FAMILIES,
    REQUIRED_FONT_FAMILIES, create_font_system, family_is_loaded, normalize_family_name,
};
use crate::text_layout_cache::{MIN_RENDER_FONT_SIZE_PX, TextLayoutCache, TextRenderParams};

const DENSE_TEXT_FONT_THRESHOLD_PX: f32 = 4.0;
const DENSE_TEXT_CELL_PX: f32 = 6.0;
const TEXT_ATLAS_MIN_BUDGET: usize = 1;
const TEXT_ATLAS_INITIAL_BUDGET: usize = 2048;
const TEXT_ATLAS_MAX_BUDGET: usize = 16384;
const TEXT_ATLAS_RECOVERY_SUCCESS_FRAMES: u32 = 4;
const TEXT_ATLAS_MAX_PREPARE_ATTEMPTS: usize = 24;
const TEXT_ATLAS_MAX_ISOLATED_REJECTIONS: usize = 8;
const TEXT_ATLAS_FAIL_STREAK_ENTER_CRITICAL: u32 = 8;
const TEXT_ATLAS_SUCCESS_STREAK_EXIT_CRITICAL: u32 = 30;
const CRITICAL_TEXT_MODE_MAX_BUDGET: usize = 256;
const KEY_TEXT_CENTER_RADIUS_PX: f32 = 220.0;
const KEY_TEXT_NEAR_SELECTED_RADIUS_PX: f32 = 140.0;
const LARGE_TEXT_PRIORITY_THRESHOLD_PX: f32 = 11.0;
const TEXT_ATLAS_BUDGET_LEVELS: &[usize] = &[
    1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFrameStatus {
    Complete,
    Recoverable,
    Fatal,
}

impl TextFrameStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Recoverable => "recoverable",
            Self::Fatal => "fatal",
        }
    }
}

/// Result of encoding the text pass for one frame.
///
/// `frame_rendered_text_count` in the historical statistics only meant that
/// glyphon accepted an area. This outcome deliberately calls that value
/// `encoded_text_count`; presentation is owned by the outer renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFrameOutcome {
    pub status: TextFrameStatus,
    pub input_text_count: u64,
    pub candidate_text_count: u64,
    pub encoded_text_count: u64,
    pub subpixel_culled_text_count: u64,
    pub invalid_text_count: u64,
    pub offscreen_text_count: u64,
    pub density_culled_text_count: u64,
    pub atlas_rejected_text_count: u64,
    /// True when the atlas/renderer itself failed, as opposed to a successful
    /// but budget-limited partial frame.
    pub hard_failure: bool,
    pub reason: Option<String>,
}

impl TextFrameOutcome {
    fn from_stats(
        status: TextFrameStatus,
        stats: &TextRenderStats,
        hard_failure: bool,
        reason: Option<String>,
    ) -> Self {
        Self {
            status,
            input_text_count: stats.frame_input_text_count,
            candidate_text_count: stats.frame_candidate_text_count,
            encoded_text_count: stats.frame_rendered_text_count,
            subpixel_culled_text_count: stats.frame_too_small_text_count,
            invalid_text_count: stats.frame_invalid_text_count,
            offscreen_text_count: stats.frame_offscreen_text_count,
            density_culled_text_count: stats.frame_dense_deduplicated_count,
            atlas_rejected_text_count: stats.frame_atlas_rejected_text_count,
            hard_failure,
            reason,
        }
    }

    fn complete(stats: &TextRenderStats) -> Self {
        Self::from_stats(TextFrameStatus::Complete, stats, false, None)
    }

    fn recoverable(stats: &TextRenderStats, hard_failure: bool, reason: String) -> Self {
        Self::from_stats(
            TextFrameStatus::Recoverable,
            stats,
            hard_failure,
            Some(reason),
        )
    }

    pub fn requires_retry(&self) -> bool {
        self.status == TextFrameStatus::Recoverable
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum TextPriorityClass {
    Dimension,
    Selected,
    ViewportCenter,
    LargeText,
    Normal,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TextRenderStats {
    pub prepare_ok_frames: u64,
    pub prepare_fail_frames: u64,
    pub atlas_full_events: u64,
    pub atlas_rebuilds: u64,
    pub candidate_text_count: u64,
    pub rendered_text_count: u64,
    pub key_text_rendered_count: u64,
    pub critical_mode_frames: u64,
    pub atlas_fail_streak: u32,
    pub critical_text_mode: bool,
    pub text_overflow_clip_enabled: bool,
    pub frame_input_text_count: u64,
    pub frame_candidate_text_count: u64,
    pub frame_rendered_text_count: u64,
    pub frame_too_small_text_count: u64,
    pub frame_invalid_text_count: u64,
    pub frame_offscreen_text_count: u64,
    pub frame_dense_deduplicated_count: u64,
    pub frame_atlas_rejected_text_count: u64,
    pub zero_output_frames: u64,
}

#[derive(Clone, Copy)]
struct TextAreaCandidate {
    id: EntityId,
    left: f32,
    top: f32,
    scale: f32,
    color: Color,
    screen_font_size: f32,
    bounds_left: i32,
    bounds_top: i32,
    bounds_right: i32,
    bounds_bottom: i32,
    distance_to_center: f32,
    is_selected: bool,
    is_dimension: bool,
    priority_class: TextPriorityClass,
    transform: TextTransform,
}

#[derive(Clone, Copy, Debug, Default)]
struct TextLayoutMetrics {
    min_x: f32,
    width: f32,
    top: f32,
    baseline: f32,
    height: f32,
}

#[derive(Clone, Copy, Debug)]
struct TextViewProjection {
    scale: f32,
    rotation: f32,
    sin_rotation: f32,
    cos_rotation: f32,
    translation_x: f32,
    translation_y: f32,
    center_x: f32,
    center_y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TextScreenPlacement {
    anchor_x: f32,
    anchor_y: f32,
    draw_origin_x: f32,
    draw_origin_y: f32,
    rotation: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TextScreenBox {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl TextViewProjection {
    fn new(
        view_transform: &crate::ViewTransform,
        viewport_width: u32,
        viewport_height: u32,
    ) -> Self {
        let (sin_rotation, cos_rotation) = view_transform.rotation.sin_cos();
        Self {
            scale: view_transform.scale,
            rotation: view_transform.rotation,
            sin_rotation,
            cos_rotation,
            translation_x: view_transform.translation.x,
            translation_y: view_transform.translation.y,
            center_x: viewport_width as f32 * 0.5,
            center_y: viewport_height as f32 * 0.5,
        }
    }

    #[inline]
    fn place_text(
        self,
        world_x: f32,
        world_y: f32,
        entity_rotation: f32,
        local_offset_x: f32,
        local_offset_y: f32,
    ) -> TextScreenPlacement {
        // Canonical camera contract shared with geometry WGSL:
        // P_view = Rotation * P_world + Translation. Convert only the entity
        // insertion point to screen space; alignment offsets stay in the text's
        // local screen basis and are rotated by the glyph vertex transform.
        let rotated_x = world_x * self.cos_rotation - world_y * self.sin_rotation;
        let rotated_y = world_x * self.sin_rotation + world_y * self.cos_rotation;
        let view_x = rotated_x + self.translation_x;
        let view_y = rotated_y + self.translation_y;
        let anchor_x = view_x * self.scale + self.center_x;
        let anchor_y = self.center_y - view_y * self.scale;

        TextScreenPlacement {
            anchor_x,
            anchor_y,
            draw_origin_x: anchor_x + local_offset_x,
            draw_origin_y: anchor_y + local_offset_y,
            // World-positive rotation becomes screen-negative because screen Y
            // points down. Camera rotation participates exactly as it does for
            // geometry, so text never behaves like a screen-space billboard.
            rotation: -(entity_rotation + self.rotation),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FontReadinessProbe {
    pub profile: String,
    pub version: String,
    pub loaded_family_count: usize,
    pub missing_primary: Vec<String>,
    pub missing_fallback: Vec<String>,
    pub ready: bool,
}

/// GPU-based text renderer using glyphon
pub struct GpuTextRenderer {
    font_system: FontSystem,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    texture_format: TextureFormat,
    text_cache: TextLayoutCache,
    frame_index: u64,
    last_trim_frame: u64,
    trim_interval_frames: u64,
    last_trim_rebuilds: u64,
    trim_rebuild_threshold: u64,
    trim_max_deferral_frames: u64,
    text_area_budget: usize,
    last_atlas_warn_frame: u64,
    atlas_warn_interval_frames: u64,
    atlas_fail_streak: u32,
    atlas_success_streak: u32,
    critical_text_mode: bool,
    text_overflow_clip_enabled: bool,
    font_readiness: FontReadinessProbe,
    loaded_font_fingerprints: HashSet<[u8; 32]>,
    render_stats: TextRenderStats,
}

impl GpuTextRenderer {
    /// Create a new GPU text renderer
    pub fn new(device: &Device, queue: &Queue, texture_format: TextureFormat) -> Self {
        // Build one system from the integrity-checked manifest. This performs a
        // single native system scan and adds deterministic WASM-safe fallbacks.
        let font_system = create_font_system();

        // CRITICAL: Compile-time check to verify which code path is being used
        #[cfg(target_arch = "wasm32")]
        log::info!("[GPU-TEXT] ✓ Compiled for WASM32 target");
        #[cfg(not(target_arch = "wasm32"))]
        log::info!("[GPU-TEXT] ✓ Compiled for DESKTOP target");

        let font_count_after = font_system.db().faces().count();
        log::info!(
            "[GPU-TEXT] Font profile {}@{} initialized: {} bundled assets, {} total faces",
            FONT_PROFILE,
            FONT_PROFILE_VERSION,
            BUNDLED_FONT_ASSETS.len(),
            font_count_after,
        );
        if font_count_after == 0 {
            log::error!("[GPU-TEXT] CRITICAL: no fonts available after initialization.");
        }

        let font_readiness = Self::build_font_readiness_probe(&font_system);
        if !font_readiness.ready {
            log::warn!(
                "[GPU-TEXT] CAD_Compat_2026 probe reports missing families: primary={:?}, fallback={:?}",
                font_readiness.missing_primary,
                font_readiness.missing_fallback
            );
        }

        // Create swash cache for rasterizing glyphs
        let swash_cache = SwashCache::new();

        // Create cache for GPU resources
        let cache = Cache::new(device);

        // Create viewport
        let viewport = Viewport::new(device, &cache);

        // Create texture atlas for storing glyphs
        let mut atlas = TextAtlas::new(device, queue, &cache, texture_format);

        // Create text renderer
        let text_renderer =
            TextRenderer::new(&mut atlas, device, MultisampleState::default(), None);

        Self {
            font_system,
            swash_cache,
            viewport,
            atlas,
            text_renderer,
            texture_format,
            text_cache: TextLayoutCache::new(),
            frame_index: 0,
            last_trim_frame: 0,
            trim_interval_frames: 120, // ~2s at 60fps to avoid per-frame trim cost
            last_trim_rebuilds: 0,
            trim_rebuild_threshold: 200,
            trim_max_deferral_frames: 600, // ~10s hard cap to prevent unbounded atlas growth
            text_area_budget: TEXT_ATLAS_INITIAL_BUDGET,
            last_atlas_warn_frame: 0,
            atlas_warn_interval_frames: 120,
            atlas_fail_streak: 0,
            atlas_success_streak: 0,
            critical_text_mode: false,
            text_overflow_clip_enabled: false,
            font_readiness,
            loaded_font_fingerprints: BUNDLED_FONT_ASSETS
                .iter()
                .map(|asset| Self::font_fingerprint(asset.bytes))
                .collect(),
            render_stats: TextRenderStats::default(),
        }
    }

    pub fn text_cache_stats(&self) -> crate::TextCacheStats {
        self.text_cache.stats()
    }

    pub fn text_render_stats(&self) -> TextRenderStats {
        self.render_stats
    }

    pub fn font_readiness_probe(&self) -> FontReadinessProbe {
        self.font_readiness.clone()
    }

    pub fn load_runtime_font_data(&mut self, font_data: &[u8], expected_family: &str) -> bool {
        if font_data.is_empty() {
            log::warn!(
                "[GPU-TEXT] Ignoring empty runtime font payload for '{}'",
                expected_family
            );
            return false;
        }

        let fingerprint = Self::font_fingerprint(font_data);
        if self.loaded_font_fingerprints.contains(&fingerprint) {
            return expected_family.trim().is_empty()
                || family_is_loaded(&self.font_system, expected_family);
        }

        // Validate the payload and expected family before mutating the shared
        // database. Malformed/mislabeled fonts must not poison fallback state.
        let mut probe_db = fontdb::Database::new();
        probe_db.load_font_data(font_data.to_vec());
        let detected_families = probe_db
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.to_string()))
            .collect::<Vec<_>>();
        if detected_families.is_empty() {
            log::warn!(
                "[GPU-TEXT] Runtime font payload for '{}' contains no valid OpenType faces",
                expected_family
            );
            return false;
        }

        let normalized_expected = normalize_family_name(expected_family);
        let family_ready = if normalized_expected.is_empty() {
            true
        } else {
            detected_families.iter().any(|name| {
                let loaded = normalize_family_name(name);
                loaded == normalized_expected
                    || loaded.contains(&normalized_expected)
                    || normalized_expected.contains(&loaded)
            })
        };
        if !family_ready {
            log::warn!(
                "[GPU-TEXT] Runtime font rejected: expected '{}', detected {:?}",
                expected_family,
                detected_families,
            );
            return false;
        }

        let before_faces = self.font_system.db().faces().count();
        self.font_system.db_mut().load_font_data(font_data.to_vec());
        let after_faces = self.font_system.db().faces().count();
        if after_faces <= before_faces {
            return false;
        }
        self.loaded_font_fingerprints.insert(fingerprint);
        self.font_readiness = Self::build_font_readiness_probe(&self.font_system);
        self.text_cache.clear_all();
        self.atlas.trim();

        log::info!(
            "[GPU-TEXT] Runtime font '{}' activated (faces {} -> {})",
            expected_family,
            before_faces,
            after_faces
        );
        true
    }

    fn build_font_readiness_probe(font_system: &FontSystem) -> FontReadinessProbe {
        let mut loaded_families = HashSet::<String>::new();
        for face in font_system.db().faces() {
            for (family, _) in &face.families {
                loaded_families.insert(normalize_family_name(family));
            }
        }

        let missing_primary = REQUIRED_FONT_FAMILIES
            .iter()
            .filter(|family| !loaded_families.contains(&normalize_family_name(family)))
            .map(|family| (*family).to_string())
            .collect::<Vec<_>>();
        let missing_fallback = OPTIONAL_FONT_FAMILIES
            .iter()
            .filter(|family| !loaded_families.contains(&normalize_family_name(family)))
            .map(|family| (*family).to_string())
            .collect::<Vec<_>>();

        FontReadinessProbe {
            profile: FONT_PROFILE.to_string(),
            version: FONT_PROFILE_VERSION.to_string(),
            loaded_family_count: loaded_families.len(),
            // Optional document-specific families may legitimately be absent;
            // readiness only means the deterministic baseline is complete.
            ready: missing_primary.is_empty(),
            missing_primary,
            missing_fallback,
        }
    }

    fn font_fingerprint(font_data: &[u8]) -> [u8; 32] {
        Sha256::digest(font_data).into()
    }

    /// Prepare text buffers from a slice of text entities
    /// Returns per-text render params (scale/alpha) for each text entity.
    pub fn prepare_text(
        &mut self,
        text_entities: &[Entity],
        scale: f32,
        allow_out_of_range_reuse: bool,
    ) -> Vec<Option<TextRenderParams>> {
        self.text_cache.prepare_texts(
            &mut self.font_system,
            text_entities,
            scale,
            allow_out_of_range_reuse,
        )
    }

    fn lower_budget(current: usize, min_budget: usize) -> usize {
        let clamped = current.max(min_budget).min(TEXT_ATLAS_MAX_BUDGET);
        for level in TEXT_ATLAS_BUDGET_LEVELS.iter().rev() {
            if *level < clamped && *level >= min_budget {
                return *level;
            }
        }
        min_budget
    }

    fn higher_budget(current: usize) -> usize {
        let clamped = current
            .max(TEXT_ATLAS_MIN_BUDGET)
            .min(TEXT_ATLAS_MAX_BUDGET);
        for level in TEXT_ATLAS_BUDGET_LEVELS {
            if *level > clamped {
                return *level;
            }
        }
        TEXT_ATLAS_MAX_BUDGET
    }

    #[inline]
    fn isolate_failed_candidate(
        key_take: usize,
        regular_take: usize,
        key_skip: &mut usize,
        regular_skip: &mut usize,
    ) -> bool {
        if key_take > 0 {
            *key_skip = key_skip.saturating_add(1);
            true
        } else if regular_take > 0 {
            *regular_skip = regular_skip.saturating_add(1);
            true
        } else {
            false
        }
    }

    #[inline]
    fn classify_priority(
        is_dimension: bool,
        is_selected_or_near: bool,
        distance_to_center: f32,
        screen_font_size: f32,
    ) -> TextPriorityClass {
        if is_dimension {
            return TextPriorityClass::Dimension;
        }
        if is_selected_or_near {
            return TextPriorityClass::Selected;
        }
        if distance_to_center <= KEY_TEXT_CENTER_RADIUS_PX {
            return TextPriorityClass::ViewportCenter;
        }
        if screen_font_size >= LARGE_TEXT_PRIORITY_THRESHOLD_PX {
            return TextPriorityClass::LargeText;
        }
        TextPriorityClass::Normal
    }

    fn measure_layout_metrics(buffer: &glyphon::Buffer) -> Option<TextLayoutMetrics> {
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
        })
    }

    fn anchor_offsets_px(
        style: &TextStyle,
        layout: TextLayoutMetrics,
        render_scale: f32,
        view_scale: f32,
    ) -> (f32, f32, f32, f32) {
        let measured_width_px = layout.width * render_scale;
        let measured_height_px = layout.height * render_scale;
        let box_width_px = if style.is_mtext {
            style
                .reference_width
                .map(|value| value.abs() * view_scale)
                .unwrap_or(measured_width_px)
        } else {
            measured_width_px
        };
        let box_height_px = if style.is_mtext {
            style
                .reference_height
                .map(|value| value.abs() * view_scale)
                .unwrap_or(measured_height_px)
        } else {
            measured_height_px
        };

        let min_x_px = layout.min_x * render_scale;
        let top_px = layout.top * render_scale;
        let ascent_px = (layout.baseline - layout.top).max(0.0) * render_scale;

        let x_offset_px = match style.alignment {
            TextAlignment::Left => -min_x_px,
            TextAlignment::Center | TextAlignment::Middle => -min_x_px - box_width_px * 0.5,
            TextAlignment::Right => -min_x_px - box_width_px,
            TextAlignment::Aligned | TextAlignment::Fit => -min_x_px,
        };

        let y_offset_px = match style.vertical_alignment {
            VerticalAlignment::Baseline => -ascent_px,
            VerticalAlignment::Top => -top_px,
            VerticalAlignment::Middle => -top_px - box_height_px * 0.5,
            VerticalAlignment::Bottom => -top_px - box_height_px,
        };

        (x_offset_px, y_offset_px, box_width_px, box_height_px)
    }

    #[inline]
    fn rotate_screen_offset(x: f32, y: f32, rotation: f32) -> (f32, f32) {
        let (sin, cos) = rotation.sin_cos();
        (x * cos - y * sin, x * sin + y * cos)
    }

    #[inline]
    fn screen_box_may_be_visible(
        placement: TextScreenPlacement,
        screen_box: TextScreenBox,
        screen_font_size: f32,
        viewport_width: u32,
        viewport_height: u32,
    ) -> bool {
        if !placement.anchor_x.is_finite()
            || !placement.anchor_y.is_finite()
            || !placement.rotation.is_finite()
        {
            return false;
        }

        let width = screen_box.width.abs().max(1.0);
        let height = screen_box.height.abs().max(1.0);
        let corners = [
            (screen_box.left, screen_box.top),
            (screen_box.left + width, screen_box.top),
            (screen_box.left, screen_box.top + height),
            (screen_box.left + width, screen_box.top + height),
        ];
        let mut left = f32::INFINITY;
        let mut top = f32::INFINITY;
        let mut right = f32::NEG_INFINITY;
        let mut bottom = f32::NEG_INFINITY;
        for (x, y) in corners {
            let (rotated_x, rotated_y) = Self::rotate_screen_offset(x, y, placement.rotation);
            let screen_x = placement.anchor_x + rotated_x;
            let screen_y = placement.anchor_y + rotated_y;
            left = left.min(screen_x);
            top = top.min(screen_y);
            right = right.max(screen_x);
            bottom = bottom.max(screen_y);
        }

        // Font overhangs (italic, combining marks, CJK punctuation) can extend
        // beyond logical layout bounds. One text height is deliberately
        // conservative while still allowing reliable offscreen rejection.
        let overhang = screen_font_size.abs().max(4.0);
        right + overhang >= 0.0
            && left - overhang <= viewport_width as f32
            && bottom + overhang >= 0.0
            && top - overhang <= viewport_height as f32
    }

    fn sync_render_runtime_flags(&mut self) {
        self.render_stats.atlas_fail_streak = self.atlas_fail_streak;
        self.render_stats.critical_text_mode = self.critical_text_mode;
        self.render_stats.text_overflow_clip_enabled = self.text_overflow_clip_enabled;
    }

    pub fn set_text_overflow_clip_enabled(&mut self, enabled: bool) {
        self.text_overflow_clip_enabled = enabled;
        self.sync_render_runtime_flags();
    }

    pub fn is_text_overflow_clip_enabled(&self) -> bool {
        self.text_overflow_clip_enabled
    }

    /// Render text to the current render pass
    pub fn render(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport_width: u32,
        viewport_height: u32,
        text_entities: &[Entity],
        view_transform: &crate::ViewTransform,
        allow_out_of_range_reuse: bool,
        selected_text_ids: &HashSet<EntityId>,
        dimension_text_ids: &HashSet<EntityId>,
    ) -> TextFrameOutcome {
        self.frame_index += 1;
        self.render_stats.frame_input_text_count = text_entities.len() as u64;
        self.render_stats.frame_candidate_text_count = 0;
        self.render_stats.frame_rendered_text_count = 0;
        self.render_stats.frame_too_small_text_count = 0;
        self.render_stats.frame_invalid_text_count = 0;
        self.render_stats.frame_offscreen_text_count = 0;
        self.render_stats.frame_dense_deduplicated_count = 0;
        self.render_stats.frame_atlas_rejected_text_count = 0;

        // Prepare text buffers from the provided entities
        let text_scales = self.prepare_text(
            text_entities,
            view_transform.scale,
            allow_out_of_range_reuse,
        );

        if self.critical_text_mode {
            self.render_stats.critical_mode_frames =
                self.render_stats.critical_mode_frames.saturating_add(1);
        }

        // Prepare text area candidates for rendering.
        // We materialize actual glyphon TextArea values later so we can retry with
        // smaller subsets if the glyph atlas runs out of space.
        let mut text_candidates = Vec::new();
        let mut dense_text_cells = HashSet::<(i32, i32)>::new();
        dense_text_cells.reserve(text_entities.len().saturating_div(4));
        let text_projection =
            TextViewProjection::new(view_transform, viewport_width, viewport_height);
        let viewport_center_x = viewport_width as f32 * 0.5;
        let viewport_center_y = viewport_height as f32 * 0.5;
        let default_text_style = TextStyle::default();

        for (i, entity) in text_entities.iter().enumerate() {
            let Some(render_params) = text_scales[i] else {
                match entity {
                    Entity::Text {
                        content, height, ..
                    } if !content.is_empty()
                        && height.is_finite()
                        && *height > 0.0
                        && ((*height as f32) * view_transform.scale).abs()
                            < MIN_RENDER_FONT_SIZE_PX =>
                    {
                        self.render_stats.frame_too_small_text_count = self
                            .render_stats
                            .frame_too_small_text_count
                            .saturating_add(1);
                    }
                    Entity::Text { .. } => {
                        self.render_stats.frame_invalid_text_count =
                            self.render_stats.frame_invalid_text_count.saturating_add(1);
                    }
                    _ => {}
                }
                continue;
            };

            if let Entity::Text {
                id,
                position,
                content: _,
                height: _,
                rotation: entity_rotation,
                style,
                text_style,
                ..
            } = entity
            {
                let Some(buffer) = self.text_cache.get_buffer(id) else {
                    self.render_stats.frame_invalid_text_count =
                        self.render_stats.frame_invalid_text_count.saturating_add(1);
                    continue;
                };
                let style_meta = text_style.as_ref().unwrap_or(&default_text_style);
                let layout_metrics =
                    Self::measure_layout_metrics(buffer).unwrap_or(TextLayoutMetrics::default());
                let view_scale_abs = view_transform.scale.abs().max(1.0e-12);
                let (
                    anchor_offset_x_px,
                    anchor_offset_y_px,
                    anchor_box_width_px,
                    anchor_box_height_px,
                ) = Self::anchor_offsets_px(
                    style_meta,
                    layout_metrics,
                    render_params.scale,
                    view_scale_abs,
                );

                let placement = text_projection.place_text(
                    position.x as f32,
                    position.y as f32,
                    *entity_rotation as f32,
                    anchor_offset_x_px,
                    anchor_offset_y_px,
                );

                if !Self::screen_box_may_be_visible(
                    placement,
                    TextScreenBox {
                        left: anchor_offset_x_px,
                        top: anchor_offset_y_px,
                        width: anchor_box_width_px,
                        height: anchor_box_height_px,
                    },
                    render_params.screen_font_size,
                    viewport_width,
                    viewport_height,
                ) {
                    self.render_stats.frame_offscreen_text_count = self
                        .render_stats
                        .frame_offscreen_text_count
                        .saturating_add(1);
                    continue;
                }

                let mut bounds_left = 0;
                let mut bounds_top = 0;
                let mut bounds_right = viewport_width as i32;
                let mut bounds_bottom = viewport_height as i32;
                if self.text_overflow_clip_enabled
                    && style_meta.is_mtext
                    && placement.rotation.abs() <= 1.0e-6
                {
                    let clip_width = anchor_box_width_px.max(1.0);
                    let clip_height = anchor_box_height_px.max(1.0);
                    bounds_left =
                        (placement.draw_origin_x.floor() as i32).clamp(0, viewport_width as i32);
                    bounds_top =
                        (placement.draw_origin_y.floor() as i32).clamp(0, viewport_height as i32);
                    bounds_right = ((placement.draw_origin_x + clip_width).ceil() as i32)
                        .clamp(0, viewport_width as i32);
                    bounds_bottom = ((placement.draw_origin_y + clip_height).ceil() as i32)
                        .clamp(0, viewport_height as i32);

                    // A completely clipped MTEXT area has no glyph work and
                    // must not construct an invalid TextBounds rectangle.
                    if bounds_right <= bounds_left || bounds_bottom <= bounds_top {
                        continue;
                    }
                }

                // Convert color
                let color = match &style.color {
                    hycad_core_types::Color::Rgba(r, g, b, a) => {
                        let alpha = ((*a as f32) * render_params.alpha).clamp(0.0, 255.0) as u8;
                        Color::rgba(*r, *g, *b, alpha)
                    }
                    _ => {
                        let alpha = (255.0 * render_params.alpha).clamp(0.0, 255.0) as u8;
                        Color::rgba(255, 255, 255, alpha)
                    }
                };

                // When many tiny labels collapse into the same few pixels during zoom-out,
                // render one representative label per small screen-space cell to keep the
                // frame readable and avoid text overdraw storms.
                if render_params.screen_font_size <= DENSE_TEXT_FONT_THRESHOLD_PX {
                    let cell_x = (placement.anchor_x / DENSE_TEXT_CELL_PX).floor() as i32;
                    let cell_y = (placement.anchor_y / DENSE_TEXT_CELL_PX).floor() as i32;
                    if !dense_text_cells.insert((cell_x, cell_y)) {
                        self.render_stats.frame_dense_deduplicated_count = self
                            .render_stats
                            .frame_dense_deduplicated_count
                            .saturating_add(1);
                        continue;
                    }
                }

                let dx = placement.anchor_x - viewport_center_x;
                let dy = placement.anchor_y - viewport_center_y;
                let distance_to_center = (dx * dx + dy * dy).sqrt();
                let is_selected = selected_text_ids.contains(id);
                let is_dimension = dimension_text_ids.contains(id);
                let priority_class = Self::classify_priority(
                    is_dimension,
                    is_selected,
                    distance_to_center,
                    render_params.screen_font_size,
                );

                text_candidates.push(TextAreaCandidate {
                    id: *id,
                    left: placement.draw_origin_x,
                    top: placement.draw_origin_y,
                    scale: render_params.scale,
                    color,
                    screen_font_size: render_params.screen_font_size,
                    bounds_left,
                    bounds_top,
                    bounds_right,
                    bounds_bottom,
                    distance_to_center,
                    is_selected,
                    is_dimension,
                    priority_class,
                    transform: TextTransform::new(
                        [placement.anchor_x, placement.anchor_y],
                        placement.rotation,
                    ),
                });
            }
        }

        self.render_stats.frame_candidate_text_count = text_candidates.len() as u64;
        if text_candidates.is_empty() {
            if !text_entities.is_empty() {
                self.render_stats.zero_output_frames =
                    self.render_stats.zero_output_frames.saturating_add(1);
                if self.frame_index == 1
                    || self.frame_index.saturating_sub(self.last_atlas_warn_frame)
                        >= self.atlas_warn_interval_frames
                {
                    log::info!(
                        "[TEXT] No raster candidates: input={}, too_small={}, invalid={}, offscreen={}, dense_deduplicated={}",
                        self.render_stats.frame_input_text_count,
                        self.render_stats.frame_too_small_text_count,
                        self.render_stats.frame_invalid_text_count,
                        self.render_stats.frame_offscreen_text_count,
                        self.render_stats.frame_dense_deduplicated_count,
                    );
                    self.last_atlas_warn_frame = self.frame_index;
                }
            }
            self.sync_render_runtime_flags();
            return TextFrameOutcome::complete(&self.render_stats);
        }

        self.render_stats.candidate_text_count = self
            .render_stats
            .candidate_text_count
            .saturating_add(text_candidates.len() as u64);

        // If there is selected text in the frame, promote nearby labels.
        let selected_positions: Vec<(f32, f32)> = text_candidates
            .iter()
            .filter(|candidate| candidate.is_selected)
            .map(|candidate| (candidate.left, candidate.top))
            .collect();

        if !selected_positions.is_empty() {
            let near_radius_sq =
                KEY_TEXT_NEAR_SELECTED_RADIUS_PX * KEY_TEXT_NEAR_SELECTED_RADIUS_PX;
            for candidate in text_candidates.iter_mut() {
                if candidate.priority_class <= TextPriorityClass::Selected {
                    continue;
                }

                let mut near_selected = false;
                for (sel_x, sel_y) in &selected_positions {
                    let dx = candidate.left - *sel_x;
                    let dy = candidate.top - *sel_y;
                    if dx * dx + dy * dy <= near_radius_sq {
                        near_selected = true;
                        break;
                    }
                }

                candidate.priority_class = Self::classify_priority(
                    candidate.is_dimension,
                    near_selected,
                    candidate.distance_to_center,
                    candidate.screen_font_size,
                );
            }
        }

        // Priority-first ordering under atlas pressure.
        text_candidates.sort_by(|a, b| {
            a.priority_class
                .cmp(&b.priority_class)
                .then_with(|| {
                    b.screen_font_size
                        .partial_cmp(&a.screen_font_size)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| {
                    a.distance_to_center
                        .partial_cmp(&b.distance_to_center)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });

        let mut key_candidates = Vec::new();
        let mut regular_candidates = Vec::new();
        for candidate in text_candidates.iter().copied() {
            if candidate.priority_class == TextPriorityClass::Normal {
                regular_candidates.push(candidate);
            } else {
                key_candidates.push(candidate);
            }
        }

        let total_candidates = key_candidates.len() + regular_candidates.len();
        let key_candidates_total = key_candidates.len();

        // Update viewport
        self.viewport.update(
            queue,
            Resolution {
                width: viewport_width,
                height: viewport_height,
            },
        );

        // Trim atlas on a cadence to avoid per-frame churn.
        let stats = self.text_cache.stats();
        let rebuilds_since_trim = stats.rebuilds.saturating_sub(self.last_trim_rebuilds);
        let frames_since_trim = self.frame_index.saturating_sub(self.last_trim_frame);

        let trim_due = frames_since_trim >= self.trim_interval_frames;
        let trim_overdue = frames_since_trim >= self.trim_max_deferral_frames;
        let recent_rebuilds_high = rebuilds_since_trim >= self.trim_rebuild_threshold;

        if (trim_due && !recent_rebuilds_high) || trim_overdue {
            self.atlas.trim();
            self.last_trim_frame = self.frame_index;
            self.last_trim_rebuilds = stats.rebuilds;
        }

        let min_budget = TEXT_ATLAS_MIN_BUDGET;
        let initial_budget = self
            .text_area_budget
            .max(min_budget)
            .min(TEXT_ATLAS_MAX_BUDGET)
            .min(total_candidates);
        let mut budget = initial_budget;
        if self.critical_text_mode {
            budget = budget.min(CRITICAL_TEXT_MODE_MAX_BUDGET);
        }
        let mut prepared = false;
        let mut last_prepare_error = String::new();
        let mut saw_atlas_pressure = false;
        let mut prepared_count = 0usize;
        let mut prepared_key_count = 0usize;
        let mut key_skip = 0usize;
        let mut regular_skip = 0usize;
        let mut isolated_rejections = 0usize;

        for _ in 0..TEXT_ATLAS_MAX_PREPARE_ATTEMPTS {
            let key_remaining = key_candidates.len().saturating_sub(key_skip);
            let regular_remaining = regular_candidates.len().saturating_sub(regular_skip);
            let key_take = key_remaining.min(budget);
            let regular_take = if self.critical_text_mode {
                0
            } else {
                regular_remaining.min(budget.saturating_sub(key_take))
            };

            let mut text_areas = Vec::with_capacity(key_take + regular_take);
            let mut key_area_count = 0usize;
            for candidate in key_candidates.iter().skip(key_skip).take(key_take) {
                let Some(buffer) = self.text_cache.get_buffer(&candidate.id) else {
                    continue;
                };
                text_areas.push(TextArea {
                    buffer,
                    left: candidate.left,
                    top: candidate.top,
                    scale: candidate.scale,
                    bounds: TextBounds {
                        left: candidate.bounds_left,
                        top: candidate.bounds_top,
                        right: candidate.bounds_right,
                        bottom: candidate.bounds_bottom,
                    },
                    default_color: candidate.color,
                    custom_glyphs: &[],
                    transform: candidate.transform,
                });
                key_area_count += 1;
            }

            for candidate in regular_candidates
                .iter()
                .skip(regular_skip)
                .take(regular_take)
            {
                let Some(buffer) = self.text_cache.get_buffer(&candidate.id) else {
                    continue;
                };
                text_areas.push(TextArea {
                    buffer,
                    left: candidate.left,
                    top: candidate.top,
                    scale: candidate.scale,
                    bounds: TextBounds {
                        left: candidate.bounds_left,
                        top: candidate.bounds_top,
                        right: candidate.bounds_right,
                        bottom: candidate.bounds_bottom,
                    },
                    default_color: candidate.color,
                    custom_glyphs: &[],
                    transform: candidate.transform,
                });
            }

            let candidate_count_this_attempt = text_areas.len();
            if candidate_count_this_attempt == 0 {
                break;
            }

            match self.text_renderer.prepare(
                device,
                queue,
                &mut self.font_system,
                &mut self.atlas,
                &self.viewport,
                text_areas,
                &mut self.swash_cache,
            ) {
                Ok(()) => {
                    prepared = true;
                    prepared_count = candidate_count_this_attempt;
                    prepared_key_count = key_area_count.min(prepared_count);
                    break;
                }
                Err(e) => {
                    let error_string = format!("{:?}", e);
                    let atlas_full = matches!(e, PrepareError::AtlasFull);
                    last_prepare_error = error_string;

                    if !atlas_full {
                        break;
                    }

                    saw_atlas_pressure = true;
                    self.render_stats.atlas_full_events =
                        self.render_stats.atlas_full_events.saturating_add(1);
                    self.atlas.trim();

                    if budget <= min_budget {
                        // A single pathological label (for example a corrupted
                        // height that rasterizes beyond the device limit) must
                        // never suppress every other label in the frame. Isolate
                        // it and continue with the next priority candidate.
                        if !Self::isolate_failed_candidate(
                            key_take,
                            regular_take,
                            &mut key_skip,
                            &mut regular_skip,
                        ) {
                            break;
                        }
                        isolated_rejections = isolated_rejections.saturating_add(1);
                        self.render_stats.frame_atlas_rejected_text_count =
                            isolated_rejections as u64;

                        let remaining = key_candidates
                            .len()
                            .saturating_sub(key_skip)
                            .saturating_add(regular_candidates.len().saturating_sub(regular_skip));
                        if remaining == 0
                            || isolated_rejections >= TEXT_ATLAS_MAX_ISOLATED_REJECTIONS
                        {
                            break;
                        }

                        budget = initial_budget.min(remaining).max(min_budget);
                        if self.critical_text_mode {
                            budget = budget.min(CRITICAL_TEXT_MODE_MAX_BUDGET);
                        }
                        continue;
                    }

                    budget = Self::lower_budget(budget, min_budget).min(total_candidates);
                    if self.critical_text_mode {
                        budget = budget.min(CRITICAL_TEXT_MODE_MAX_BUDGET);
                    }
                }
            }
        }

        if prepared {
            self.render_stats.prepare_ok_frames =
                self.render_stats.prepare_ok_frames.saturating_add(1);
            self.render_stats.rendered_text_count = self
                .render_stats
                .rendered_text_count
                .saturating_add(prepared_count as u64);
            self.render_stats.key_text_rendered_count = self
                .render_stats
                .key_text_rendered_count
                .saturating_add(prepared_key_count as u64);
            self.render_stats.frame_rendered_text_count = prepared_count as u64;

            self.atlas_fail_streak = 0;

            if saw_atlas_pressure {
                self.atlas_success_streak = 0;
            } else {
                self.atlas_success_streak = self.atlas_success_streak.saturating_add(1);
            }

            if budget < self.text_area_budget {
                self.text_area_budget = budget;
                self.atlas_success_streak = 0;
            } else if !saw_atlas_pressure
                && !self.critical_text_mode
                && self.text_area_budget < TEXT_ATLAS_MAX_BUDGET
                && self.atlas_success_streak >= TEXT_ATLAS_RECOVERY_SUCCESS_FRAMES
            {
                self.text_area_budget = Self::higher_budget(self.text_area_budget);
                self.atlas_success_streak = 0;
            }

            if self.critical_text_mode
                && self.atlas_success_streak >= TEXT_ATLAS_SUCCESS_STREAK_EXIT_CRITICAL
            {
                self.critical_text_mode = false;
                self.atlas_success_streak = 0;
                log::info!("[TEXT] Exit critical text mode after stable recovery");
            }

            if prepared_count < total_candidates
                && self.frame_index.saturating_sub(self.last_atlas_warn_frame)
                    >= self.atlas_warn_interval_frames
            {
                log::warn!(
                    "[TEXT] Atlas pressure: rendering {} / {} labels (key {}/{})",
                    prepared_count,
                    total_candidates,
                    prepared_key_count,
                    key_candidates_total
                );
                self.last_atlas_warn_frame = self.frame_index;
            }
        } else {
            self.render_stats.prepare_fail_frames =
                self.render_stats.prepare_fail_frames.saturating_add(1);
            self.render_stats.zero_output_frames =
                self.render_stats.zero_output_frames.saturating_add(1);

            if saw_atlas_pressure {
                self.atlas_fail_streak = self.atlas_fail_streak.saturating_add(1);
                self.atlas_success_streak = 0;
                self.text_area_budget =
                    Self::lower_budget(self.text_area_budget.max(budget), min_budget);

                if self.atlas_fail_streak >= TEXT_ATLAS_FAIL_STREAK_ENTER_CRITICAL
                    && !self.critical_text_mode
                {
                    self.critical_text_mode = true;
                    log::warn!(
                        "[TEXT] Enter critical text mode after {} consecutive AtlasFull frames",
                        self.atlas_fail_streak
                    );
                }

                if self.frame_index.saturating_sub(self.last_atlas_warn_frame)
                    >= self.atlas_warn_interval_frames
                {
                    log::warn!(
                        "[TEXT] Atlas full at budget {} (key candidates: {}, total candidates: {}, critical_mode={})",
                        self.text_area_budget,
                        key_candidates_total,
                        total_candidates,
                        self.critical_text_mode
                    );
                    self.last_atlas_warn_frame = self.frame_index;
                }

                // Never draw stale glyph vertices after a view or atlas change.
                // The isolation loop above already tried to recover a valid
                // current-frame subset down to one label.
                self.sync_render_runtime_flags();
                return TextFrameOutcome::recoverable(
                    &self.render_stats,
                    true,
                    format!(
                        "Failed to prepare current text frame after isolating {} labels: {}",
                        isolated_rejections, last_prepare_error
                    ),
                );
            } else {
                self.sync_render_runtime_flags();
                return TextFrameOutcome::recoverable(
                    &self.render_stats,
                    true,
                    format!("Failed to prepare text: {}", last_prepare_error),
                );
            }
        }

        self.sync_render_runtime_flags();

        // Render text
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Text Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load, // Don't clear, render on top
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            if let Err(error) =
                self.text_renderer
                    .render(&self.atlas, &self.viewport, &mut render_pass)
            {
                return TextFrameOutcome::recoverable(
                    &self.render_stats,
                    true,
                    format!("Failed to encode text render pass: {:?}", error),
                );
            }
        }

        if prepared_count < total_candidates {
            TextFrameOutcome::recoverable(
                &self.render_stats,
                false,
                format!(
                    "Text frame is budget limited: encoded {} of {} eligible labels",
                    prepared_count, total_candidates
                ),
            )
        } else {
            TextFrameOutcome::complete(&self.render_stats)
        }
    }

    /// Recreate all glyphon GPU resources after repeated recoverable failures.
    /// Layout/font state is intentionally retained so recovery does not trigger
    /// a document reparse or lose runtime fonts.
    pub fn rebuild_gpu_resources(&mut self, device: &Device, queue: &Queue) {
        let cache = Cache::new(device);
        self.viewport = Viewport::new(device, &cache);
        self.atlas = TextAtlas::new(device, queue, &cache, self.texture_format);
        self.text_renderer =
            TextRenderer::new(&mut self.atlas, device, MultisampleState::default(), None);
        self.text_area_budget = TEXT_ATLAS_INITIAL_BUDGET;
        self.atlas_fail_streak = 0;
        self.atlas_success_streak = 0;
        self.critical_text_mode = false;
        self.last_trim_frame = self.frame_index;
        self.last_trim_rebuilds = self.text_cache.stats().rebuilds;
        self.render_stats.atlas_rebuilds = self.render_stats.atlas_rebuilds.saturating_add(1);
        self.sync_render_runtime_flags();
    }

    /// Trim the texture atlas to free unused space
    pub fn trim_atlas(&mut self) {
        self.atlas.trim();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_ladder_degrades_to_floor() {
        assert_eq!(GpuTextRenderer::lower_budget(4096, 16), 2048);
        assert_eq!(GpuTextRenderer::lower_budget(2048, 16), 1024);
        assert_eq!(GpuTextRenderer::lower_budget(32, 16), 16);
        assert_eq!(GpuTextRenderer::lower_budget(16, 16), 16);
        assert_eq!(GpuTextRenderer::lower_budget(2, 1), 1);
        assert_eq!(GpuTextRenderer::lower_budget(1, 1), 1);
    }

    #[test]
    fn atlas_failure_isolates_one_candidate_without_dropping_the_frame() {
        let mut key_skip = 0;
        let mut regular_skip = 0;

        assert!(GpuTextRenderer::isolate_failed_candidate(
            1,
            0,
            &mut key_skip,
            &mut regular_skip
        ));
        assert_eq!((key_skip, regular_skip), (1, 0));

        assert!(GpuTextRenderer::isolate_failed_candidate(
            0,
            1,
            &mut key_skip,
            &mut regular_skip
        ));
        assert_eq!((key_skip, regular_skip), (1, 1));
        assert!(!GpuTextRenderer::isolate_failed_candidate(
            0,
            0,
            &mut key_skip,
            &mut regular_skip
        ));
    }

    #[test]
    fn budget_ladder_recovers_step_by_step() {
        assert_eq!(GpuTextRenderer::higher_budget(16), 32);
        assert_eq!(GpuTextRenderer::higher_budget(128), 256);
        assert_eq!(GpuTextRenderer::higher_budget(4096), 8192);
        assert_eq!(GpuTextRenderer::higher_budget(8192), 16384);
        assert_eq!(GpuTextRenderer::higher_budget(16384), 16384);
    }

    #[test]
    fn priority_class_prefers_dimension_then_selection() {
        let dim = GpuTextRenderer::classify_priority(true, false, 999.0, 4.0);
        let selected = GpuTextRenderer::classify_priority(false, true, 999.0, 4.0);
        let center = GpuTextRenderer::classify_priority(false, false, 10.0, 4.0);
        let large = GpuTextRenderer::classify_priority(false, false, 999.0, 20.0);
        let normal = GpuTextRenderer::classify_priority(false, false, 999.0, 4.0);

        assert_eq!(dim, TextPriorityClass::Dimension);
        assert_eq!(selected, TextPriorityClass::Selected);
        assert_eq!(center, TextPriorityClass::ViewportCenter);
        assert_eq!(large, TextPriorityClass::LargeText);
        assert_eq!(normal, TextPriorityClass::Normal);
    }

    #[test]
    fn screen_box_culling_is_conservative_and_rejects_far_offscreen_text() {
        let placement = |anchor_x, anchor_y, rotation| TextScreenPlacement {
            anchor_x,
            anchor_y,
            draw_origin_x: anchor_x,
            draw_origin_y: anchor_y,
            rotation,
        };
        let screen_box = |left, top, width, height| TextScreenBox {
            left,
            top,
            width,
            height,
        };
        assert!(GpuTextRenderer::screen_box_may_be_visible(
            placement(-20.0, 40.0, 0.0),
            screen_box(0.0, 0.0, 30.0, 12.0),
            12.0,
            800,
            600
        ));
        assert!(GpuTextRenderer::screen_box_may_be_visible(
            placement(820.0, 40.0, 0.0),
            screen_box(-30.0, 0.0, 30.0, 12.0),
            12.0,
            800,
            600
        ));
        assert!(!GpuTextRenderer::screen_box_may_be_visible(
            placement(-200.0, 40.0, 0.0),
            screen_box(0.0, 0.0, 30.0, 12.0),
            12.0,
            800,
            600
        ));
        assert!(!GpuTextRenderer::screen_box_may_be_visible(
            placement(f32::NAN, 40.0, 0.0),
            screen_box(0.0, 0.0, 30.0, 12.0),
            12.0,
            800,
            600
        ));

        // A 90-degree label uses its logical width as vertical extent and must
        // remain eligible when that rotated ink intersects the viewport.
        assert!(GpuTextRenderer::screen_box_may_be_visible(
            placement(400.0, 620.0, -std::f32::consts::FRAC_PI_2),
            screen_box(0.0, 0.0, 80.0, 12.0),
            12.0,
            800,
            600
        ));
    }

    #[test]
    fn text_placement_keeps_alignment_offsets_in_screen_space() {
        let view = crate::ViewTransform::new(glam::Vec2::new(3.0, -4.0), 2.0, 0.0);
        let projection = TextViewProjection::new(&view, 800, 600);
        let placement = projection.place_text(10.0, 20.0, 0.0, -5.0, -8.0);

        assert_eq!(placement.anchor_x, 426.0);
        assert_eq!(placement.anchor_y, 268.0);
        assert_eq!(placement.draw_origin_x, 421.0);
        assert_eq!(placement.draw_origin_y, 260.0);
        assert_eq!(placement.rotation, 0.0);
    }

    #[test]
    fn cad_rotation_is_converted_to_screen_rotation_about_the_anchor() {
        let view = crate::ViewTransform::identity();
        let projection = TextViewProjection::new(&view, 800, 600);
        let placement = projection.place_text(0.0, 0.0, std::f32::consts::FRAC_PI_2, 10.0, 0.0);
        assert!((placement.rotation + std::f32::consts::FRAC_PI_2).abs() < 1.0e-6);

        let (x, y) = GpuTextRenderer::rotate_screen_offset(10.0, 0.0, placement.rotation);
        assert!(x.abs() < 1.0e-5);
        assert!((y + 10.0).abs() < 1.0e-5);
    }
}
