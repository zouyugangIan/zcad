/// WebGPU text rendering using glyphon
use glyphon::{
    Cache, Color, ColorMode, FontSystem, Resolution, SwashCache, TextArea, TextAtlas, TextBounds,
    TextRenderer, TextTransform, Viewport, fontdb,
};
use hycad_core_types::{Entity, EntityId, TextAlignment, TextStyle, VerticalAlignment};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use wgpu::{Device, MultisampleState, Queue, TextureFormat};

use crate::font_catalog::{
    BUNDLED_FONT_ASSETS, FONT_PROFILE, FONT_PROFILE_VERSION, OPTIONAL_FONT_FAMILIES,
    REQUIRED_FONT_FAMILIES, create_font_system, family_is_loaded, normalize_family_name,
};
use crate::text_layout_cache::{
    MIN_RENDER_FONT_SIZE_PX, TextLayoutCache, TextLayoutMetrics, TextRenderParams,
};

// Eight 2048² mask/color pairs reserve at most 160 MiB of resident texels.
const ATLAS_PAGE_SIDE: u32 = 2048;
const ATLAS_PAGE_COUNT: usize = 8;
const KEY_TEXT_CENTER_RADIUS_PX: f32 = 220.0;
const KEY_TEXT_NEAR_SELECTED_RADIUS_PX: f32 = 140.0;
const LARGE_TEXT_PRIORITY_THRESHOLD_PX: f32 = 11.0;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFrameStatus {
    Complete,
    Recoverable,
    Degraded,
    Fatal,
}

impl TextFrameStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Recoverable => "recoverable",
            Self::Degraded => "degraded",
            Self::Fatal => "fatal",
        }
    }
}

/// Result of encoding the text pass. The outer renderer owns presentation.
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
    pub frame_raster_glyph_count: u64,
    pub frame_outline_glyph_count: u64,
    pub frame_empty_text_count: u64,
    pub atlas_pages: u64,
    pub atlas_texture_bytes: u64,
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

// Bounds expressed in the label's baseline axes. Moving the draw origin in
// those axes keeps the rotation pivot, model-space grip and saved text intact.
#[derive(Clone, Copy)]
struct DimensionInk {
    index: usize,
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    angle: f32,
}

fn separate_dimension_numbers(labels: &mut [DimensionInk], areas: &mut [TextAreaCandidate]) {
    // Bound the work for overview frames with thousands of dimensions.
    if labels.len() > 512 {
        return;
    }
    labels.sort_unstable_by(|a, b| {
        (a.right - a.left)
            .total_cmp(&(b.right - b.left))
            .then_with(|| areas[a.index].id.cmp(&areas[b.index].id))
    });
    for i in 0..labels.len() {
        let a = labels[i];
        let gap = (a.bottom - a.top) * 0.12;
        let mut min_shift = -areas[a.index].screen_font_size * 0.5;
        let mut max_shift = -min_shift;
        for b in labels.iter() {
            if b.index == a.index
                || (a.angle - b.angle).abs() > 1e-6
                || b.top >= a.bottom
                || b.bottom <= a.top
            {
                continue;
            }
            if b.left + b.right < a.left + a.right {
                min_shift = min_shift.max(b.right + gap - a.left);
            } else {
                max_shift = max_shift.min(b.left - gap - a.right);
            }
        }
        if min_shift <= max_shift {
            let shift = 0.0_f32.clamp(min_shift, max_shift);
            areas[a.index].left += shift;
            labels[i].left += shift;
            labels[i].right += shift;
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct TextViewProjection {
    scale: f64,
    rotation: f32,
    sin_rotation: f64,
    cos_rotation: f64,
    world_center: glam::DVec2,
    center_x: f64,
    center_y: f64,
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
    fn new(camera: crate::renderer::Camera, viewport_width: u32, viewport_height: u32) -> Self {
        let (sin_rotation, cos_rotation) = camera.rotation.sin_cos();
        Self {
            scale: camera.scale,
            rotation: camera.rotation as f32,
            sin_rotation,
            cos_rotation,
            world_center: camera.center,
            center_x: f64::from(viewport_width) * 0.5,
            center_y: f64::from(viewport_height) * 0.5,
        }
    }

    #[inline]
    fn place_text(
        self,
        world_x: f64,
        world_y: f64,
        entity_rotation: f32,
        local_offset_x: f32,
        local_offset_y: f32,
    ) -> TextScreenPlacement {
        // Apply the same world-relative camera as the geometry shaders.
        let x = world_x - self.world_center.x;
        let y = world_y - self.world_center.y;
        let rotated_x = x * self.cos_rotation - y * self.sin_rotation;
        let rotated_y = x * self.sin_rotation + y * self.cos_rotation;
        let anchor_x = (rotated_x * self.scale + self.center_x) as f32;
        let anchor_y = (self.center_y - rotated_y * self.scale) as f32;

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
    last_atlas_warn_frame: u64,
    atlas_warn_interval_frames: u64,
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
        let mut atlas = TextAtlas::with_pages(
            device,
            queue,
            &cache,
            texture_format,
            ColorMode::Accurate,
            ATLAS_PAGE_SIDE,
            ATLAS_PAGE_COUNT,
        );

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
            last_atlas_warn_frame: 0,
            atlas_warn_interval_frames: 120,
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

    pub(crate) fn clear_document_layouts(&mut self) {
        self.text_cache.clear_all();
    }

    pub(crate) fn invalidate_text_bounds(&mut self) {
        self.text_cache.invalidate_ink();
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
        self.swash_cache = SwashCache::new();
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
                .filter(|value| value.is_finite() && *value > 0.0)
                .map(|value| value * view_scale)
                .unwrap_or(measured_width_px)
        } else {
            measured_width_px
        };
        // Group 43 is a derived height from the source renderer. Reflow
        // can change the line count, so use the current layout for attachment.
        let box_height_px = measured_height_px;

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
        overhang: f32,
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

        right + overhang >= 0.0
            && left - overhang <= viewport_width as f32
            && bottom + overhang >= 0.0
            && top - overhang <= viewport_height as f32
    }

    fn ink_may_be_visible(
        metrics: TextLayoutMetrics,
        scale: f32,
        placement: TextScreenPlacement,
        offset: (f32, f32),
        width: u32,
        height: u32,
    ) -> bool {
        metrics.ink_bounds.is_none_or(|[left, top, right, bottom]| {
            Self::screen_box_may_be_visible(
                placement,
                TextScreenBox {
                    left: offset.0 + left * scale,
                    top: offset.1 + top * scale,
                    width: (right - left) * scale,
                    height: (bottom - top) * scale,
                },
                4.0,
                width,
                height,
            )
        })
    }

    /// Reject only entries whose cached outline bounds still match the entity.
    /// Unknown or edited layouts are passed to shaping.
    pub(crate) fn collect_for_view<'a>(
        &self,
        texts: impl Iterator<Item = &'a Entity>,
        output: &mut Vec<Entity>,
        navigating: bool,
        camera: crate::renderer::Camera,
        width: u32,
        height: u32,
    ) -> (u64, u64) {
        let projection = TextViewProjection::new(camera, width, height);
        let view_scale = camera.scale as f32;
        let default_style = TextStyle::default();
        let mut culled = 0;
        let mut tiny = 0;
        output.clear();
        for entity in texts {
            if let Entity::Text {
                id,
                position,
                height: text_height,
                rotation,
                text_style,
                ..
            } = entity
            {
                let style = text_style.as_ref().unwrap_or(&default_style);
                // Do this before cloning entities or touching the glyph atlas.
                // On large overview frames most labels are just one pixel high.
                let px = (*text_height as f32 * view_scale).abs();
                if px < MIN_RENDER_FONT_SIZE_PX
                    || (navigating
                        && px < 4.0
                        && !style
                            .inline_runs
                            .iter()
                            .any(|run| px * run.height_scale >= 4.0))
                {
                    tiny += 1;
                    continue;
                }
                let scale = TextLayoutCache::canonical_scale(*text_height, view_scale);
                if scale.is_finite()
                    && scale > 0.0
                    && let Some(metrics) = self.text_cache.cached_ink_metrics(id)
                {
                    let (x, y, _, _) =
                        Self::anchor_offsets_px(style, metrics, scale, view_scale.abs());
                    let placement =
                        projection.place_text(position.x, position.y, *rotation as f32, x, y);
                    if placement.anchor_x.is_finite()
                        && placement.anchor_y.is_finite()
                        && placement.rotation.is_finite()
                        && !Self::ink_may_be_visible(
                            metrics,
                            scale,
                            placement,
                            (x, y),
                            width,
                            height,
                        )
                    {
                        culled += 1;
                        continue;
                    }
                }
                output.push(entity.clone());
            }
        }
        (culled, tiny)
    }

    fn sync_render_runtime_flags(&mut self) {
        self.render_stats.atlas_pages = self.atlas.page_count() as u64;
        self.render_stats.atlas_texture_bytes = self.atlas.texture_bytes();
        self.render_stats.text_overflow_clip_enabled = self.text_overflow_clip_enabled;
    }

    pub fn set_text_display_mode(&mut self, mode: crate::TextDisplayMode) {
        self.text_cache.set_display_mode(mode);
    }

    pub fn set_text_overflow_clip_enabled(&mut self, enabled: bool) {
        self.text_overflow_clip_enabled = enabled;
        self.sync_render_runtime_flags();
    }

    pub fn is_text_overflow_clip_enabled(&self) -> bool {
        self.text_overflow_clip_enabled
    }

    /// Render text to the current render pass
    pub(crate) fn render(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport_width: u32,
        viewport_height: u32,
        text_entities: &[Entity],
        (offscreen, tiny): (u64, u64),
        camera: crate::renderer::Camera,
        selected_text_ids: &HashSet<EntityId>,
        dimension_text_ids: &HashSet<EntityId>,
    ) -> TextFrameOutcome {
        self.frame_index += 1;
        self.render_stats.frame_input_text_count = text_entities.len() as u64 + offscreen + tiny;
        self.render_stats.frame_candidate_text_count = 0;
        self.render_stats.frame_rendered_text_count = 0;
        self.render_stats.frame_too_small_text_count = tiny;
        self.render_stats.frame_invalid_text_count = 0;
        self.render_stats.frame_offscreen_text_count = offscreen;
        self.render_stats.frame_dense_deduplicated_count = 0;
        self.render_stats.frame_atlas_rejected_text_count = 0;
        self.render_stats.frame_raster_glyph_count = 0;
        self.render_stats.frame_outline_glyph_count = 0;
        self.render_stats.frame_empty_text_count = 0;

        // Prepare text buffers from the provided entities
        let view_scale = camera.scale as f32;
        let text_scales = self.prepare_text(text_entities, view_scale, false);

        // The layout buffers stay alive through prepare and command encoding.
        let mut text_candidates = Vec::new();
        let mut dimensions = Vec::new();
        let text_projection = TextViewProjection::new(camera, viewport_width, viewport_height);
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
                        && ((*height as f32) * view_scale).abs() < MIN_RENDER_FONT_SIZE_PX =>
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
                content,
                height: _,
                rotation: entity_rotation,
                style,
                text_style,
                ..
            } = entity
            {
                let Some(layout_metrics) = self.text_cache.layout_metrics(id) else {
                    self.render_stats.frame_invalid_text_count += 1;
                    continue;
                };
                let style_meta = text_style.as_ref().unwrap_or(&default_text_style);
                let view_scale_abs = view_scale.abs();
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
                    position.x,
                    position.y,
                    *entity_rotation as f32,
                    anchor_offset_x_px,
                    anchor_offset_y_px,
                );

                if !placement.anchor_x.is_finite()
                    || !placement.anchor_y.is_finite()
                    || !placement.rotation.is_finite()
                {
                    self.render_stats.frame_invalid_text_count += 1;
                    continue;
                }
                if !Self::ink_may_be_visible(
                    layout_metrics,
                    render_params.scale,
                    placement,
                    (anchor_offset_x_px, anchor_offset_y_px),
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

                // Substitute SHX glyphs can collide in tightly staggered chains.
                // Only the comfort view may separate plain numeric labels.
                if is_dimension
                    && self.text_cache.comfort_mode()
                    && style_meta.alignment == TextAlignment::Center
                    && style_meta.vertical_alignment == VerticalAlignment::Middle
                    && render_params.screen_font_size >= 6.0
                    && content.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                    && let Some([l, t, r, b]) = layout_metrics.ink_bounds
                {
                    let scale = render_params.scale;
                    let (sin, cos) = placement.rotation.sin_cos();
                    let x =
                        placement.anchor_x * cos + placement.anchor_y * sin + anchor_offset_x_px;
                    let y =
                        placement.anchor_y * cos - placement.anchor_x * sin + anchor_offset_y_px;
                    dimensions.push(DimensionInk {
                        index: text_candidates.len(),
                        left: x + l * scale,
                        right: x + r * scale,
                        top: y + t * scale,
                        bottom: y + b * scale,
                        angle: placement.rotation,
                    });
                }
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

        separate_dimension_numbers(&mut dimensions, &mut text_candidates);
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

        self.viewport.update(
            queue,
            Resolution {
                width: viewport_width,
                height: viewport_height,
            },
        );
        let areas = text_candidates.iter().filter_map(|candidate| {
            Some(TextArea {
                buffer: self.text_cache.get_buffer(&candidate.id)?,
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
            })
        });
        if let Err(error) = self.text_renderer.prepare(
            device,
            queue,
            &mut self.font_system,
            &mut self.atlas,
            &self.viewport,
            areas,
            &mut self.swash_cache,
        ) {
            self.render_stats.prepare_fail_frames += 1;
            self.sync_render_runtime_flags();
            return TextFrameOutcome::recoverable(&self.render_stats, true, error.to_string());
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

        let prepared = self.text_renderer.prepare_stats();
        self.render_stats.prepare_ok_frames += 1;
        self.render_stats.frame_atlas_rejected_text_count = prepared.rejected_areas as u64;
        self.render_stats.frame_raster_glyph_count = prepared.raster_glyphs as u64;
        self.render_stats.frame_outline_glyph_count = prepared.outline_glyphs as u64;
        self.render_stats.frame_empty_text_count = prepared.empty_areas as u64;
        self.render_stats.frame_offscreen_text_count += prepared.clipped_areas as u64;
        self.render_stats.frame_candidate_text_count -=
            (prepared.clipped_areas + prepared.empty_areas) as u64;
        self.render_stats.frame_rendered_text_count = prepared.areas_with_ink as u64;
        self.render_stats.atlas_full_events += prepared.atlas_full_events as u64;
        self.render_stats.rendered_text_count += prepared.areas_with_ink as u64;
        self.render_stats.key_text_rendered_count += self
            .text_renderer
            .areas_with_ink()
            .iter()
            .filter(|&&index| text_candidates[index].priority_class != TextPriorityClass::Normal)
            .count() as u64;
        if prepared.rejected_areas > 0 {
            return TextFrameOutcome::from_stats(
                TextFrameStatus::Degraded,
                &self.render_stats,
                false,
                Some(format!(
                    "Glyph resources exhausted in {} text areas",
                    prepared.rejected_areas
                )),
            );
        }
        TextFrameOutcome::complete(&self.render_stats)
    }

    /// Recreate all glyphon GPU resources after repeated recoverable failures.
    /// Layout/font state is intentionally retained so recovery does not trigger
    /// a document reparse or lose runtime fonts.
    pub fn rebuild_gpu_resources(&mut self, device: &Device, queue: &Queue) {
        let cache = Cache::new(device);
        self.viewport = Viewport::new(device, &cache);
        self.atlas = TextAtlas::with_pages(
            device,
            queue,
            &cache,
            self.texture_format,
            ColorMode::Accurate,
            ATLAS_PAGE_SIDE,
            ATLAS_PAGE_COUNT,
        );
        self.text_renderer =
            TextRenderer::new(&mut self.atlas, device, MultisampleState::default(), None);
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
        let view = crate::renderer::Camera {
            center: glam::DVec2::new(-3.0, 4.0),
            scale: 2.0,
            rotation: 0.0,
        };
        let projection = TextViewProjection::new(view, 800, 600);
        let placement = projection.place_text(10.0, 20.0, 0.0, -5.0, -8.0);

        assert_eq!(placement.anchor_x, 426.0);
        assert_eq!(placement.anchor_y, 268.0);
        assert_eq!(placement.draw_origin_x, 421.0);
        assert_eq!(placement.draw_origin_y, 260.0);
        assert_eq!(placement.rotation, 0.0);
    }

    #[test]
    fn reflowed_mtext_anchors_to_the_current_height_within_its_reference_width() {
        let style = TextStyle::default()
            .with_mtext(true)
            .with_reference_width(Some(100.0))
            .with_reference_height(Some(1.0))
            .with_alignment(TextAlignment::Center)
            .with_vertical_alignment(VerticalAlignment::Bottom);
        let metrics = TextLayoutMetrics {
            width: 40.0,
            height: 75.0,
            ..Default::default()
        };
        assert_eq!(
            GpuTextRenderer::anchor_offsets_px(&style, metrics, 2.0, 3.0),
            (-150.0, -150.0, 300.0, 150.0)
        );
    }

    #[test]
    fn scaled_advance_keeps_left_center_right_and_baseline_at_the_rotated_anchor() {
        let metrics = TextLayoutMetrics {
            width: 80.0,
            height: 24.0,
            baseline: 19.0,
            ..Default::default()
        };
        for (alignment, anchor_fraction) in [
            (TextAlignment::Left, 0.0),
            (TextAlignment::Center, 0.5),
            (TextAlignment::Right, 1.0),
        ] {
            let style = TextStyle::default()
                .with_width_factor(0.8)
                .with_alignment(alignment);
            let (x, y, width, height) =
                GpuTextRenderer::anchor_offsets_px(&style, metrics, 2.0, 2.0);
            assert_eq!((width, height), (160.0, 48.0));
            let offset = GpuTextRenderer::rotate_screen_offset(
                x + width * anchor_fraction,
                y + metrics.baseline * 2.0,
                0.63,
            );
            assert_eq!(offset, (0.0, 0.0));
        }
    }

    #[test]
    fn cad_rotation_is_converted_to_screen_rotation_about_the_anchor() {
        let projection = TextViewProjection::new(crate::renderer::Camera::default(), 800, 600);
        let placement = projection.place_text(0.0, 0.0, std::f32::consts::FRAC_PI_2, 10.0, 0.0);
        assert!((placement.rotation + std::f32::consts::FRAC_PI_2).abs() < 1.0e-6);

        let (x, y) = GpuTextRenderer::rotate_screen_offset(10.0, 0.0, placement.rotation);
        assert!(x.abs() < 1.0e-5);
        assert!((y + 10.0).abs() < 1.0e-5);
    }
}
