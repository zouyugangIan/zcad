/// WebGPU text rendering using glyphon
use glyphon::{
    Cache, Color, FontSystem, Resolution, SwashCache, TextArea, TextAtlas, TextBounds,
    TextRenderer, Viewport,
};
use hycad_core_types::{Entity, EntityId};
use std::collections::HashSet;
use wgpu::{Device, MultisampleState, Queue, TextureFormat};

use crate::text_layout_cache::{TextLayoutCache, TextRenderParams};

const DENSE_TEXT_FONT_THRESHOLD_PX: f32 = 4.0;
const DENSE_TEXT_CELL_PX: f32 = 6.0;
const TEXT_ATLAS_MIN_BUDGET: usize = 16;
const TEXT_ATLAS_INITIAL_BUDGET: usize = 2048;
const TEXT_ATLAS_MAX_BUDGET: usize = 4096;
const TEXT_ATLAS_RECOVERY_SUCCESS_FRAMES: u32 = 45;
const TEXT_ATLAS_MAX_PREPARE_ATTEMPTS: usize = 5;
const TEXT_ATLAS_FAIL_STREAK_ENTER_CRITICAL: u32 = 8;
const TEXT_ATLAS_SUCCESS_STREAK_EXIT_CRITICAL: u32 = 30;
const CRITICAL_TEXT_MODE_MAX_BUDGET: usize = 256;
const KEY_TEXT_CENTER_RADIUS_PX: f32 = 220.0;
const KEY_TEXT_NEAR_SELECTED_RADIUS_PX: f32 = 140.0;
const LARGE_TEXT_PRIORITY_THRESHOLD_PX: f32 = 11.0;

const TEXT_ATLAS_BUDGET_LEVELS: &[usize] = &[16, 32, 64, 128, 256, 512, 1024, 2048, 4096];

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
    pub candidate_text_count: u64,
    pub rendered_text_count: u64,
    pub key_text_rendered_count: u64,
    pub critical_mode_frames: u64,
    pub atlas_fail_streak: u32,
    pub critical_text_mode: bool,
}

#[derive(Clone, Copy)]
struct TextAreaCandidate {
    id: EntityId,
    left: f32,
    top: f32,
    scale: f32,
    color: Color,
    screen_font_size: f32,
    distance_to_center: f32,
    is_selected: bool,
    is_dimension: bool,
    priority_class: TextPriorityClass,
}

// Embed fonts for WASM environments where system fonts aren't available
// Using Roboto for Latin text and WenQuanYi Micro Hei for Chinese text
// Both are open source (Apache License 2.0 / GPL v3)
#[cfg(target_arch = "wasm32")]
const ROBOTO_FONT: &[u8] = include_bytes!("../assets/fonts/Roboto-Regular.ttf");

// WenQuanYi Micro Hei - lightweight open source Chinese font (~5MB)
#[cfg(target_arch = "wasm32")]
const CHINESE_FONT: &[u8] = include_bytes!("../assets/fonts/wqy-microhei.ttc");

/// GPU-based text renderer using glyphon
pub struct GpuTextRenderer {
    font_system: FontSystem,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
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
    has_prepared_text: bool,
    render_stats: TextRenderStats,
}

impl GpuTextRenderer {
    /// Create a new GPU text renderer
    pub fn new(device: &Device, queue: &Queue, texture_format: TextureFormat) -> Self {
        // Initialize font system
        let mut font_system = FontSystem::new();

        // Check initial font count
        let initial_font_count = font_system.db().faces().count();

        // CRITICAL: Compile-time check to verify which code path is being used
        #[cfg(target_arch = "wasm32")]
        log::info!("[GPU-TEXT] ✓ Compiled for WASM32 target");
        #[cfg(not(target_arch = "wasm32"))]
        log::info!("[GPU-TEXT] ✓ Compiled for DESKTOP target");

        log::info!(
            "[GPU-TEXT] FontSystem initialized with {} fonts",
            initial_font_count
        );

        // CRITICAL FIX: Always load embedded fonts first for WASM
        #[cfg(target_arch = "wasm32")]
        {
            // Load Roboto for Latin text
            log::info!(
                "[GPU-TEXT] Loading Roboto font (size: {} bytes)",
                ROBOTO_FONT.len()
            );
            font_system.db_mut().load_font_data(ROBOTO_FONT.to_vec());

            // Load WenQuanYi Micro Hei for Chinese text
            log::info!(
                "[GPU-TEXT] Loading Chinese font (size: {} bytes)",
                CHINESE_FONT.len()
            );
            font_system.db_mut().load_font_data(CHINESE_FONT.to_vec());

            let font_count = font_system.db().faces().count();
            log::info!(
                "[GPU-TEXT] After loading embedded fonts: {} faces",
                font_count
            );

            if font_count == 0 {
                log::error!("[GPU-TEXT] CRITICAL: Failed to load embedded fonts!");
                log::error!("[GPU-TEXT] Text rendering will fail.");
            } else {
                log::info!("[GPU-TEXT] ✓ Successfully loaded {} font face(s) (Roboto + WenQuanYi Micro Hei)", font_count);
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            log::info!("[GPU-TEXT] Loading system fonts...");

            if initial_font_count == 0 {
                font_system.db_mut().load_system_fonts();

                let font_count_after = font_system.db().faces().count();
                log::info!(
                    "[GPU-TEXT] After loading system fonts: {} faces",
                    font_count_after
                );

                if font_count_after == 0 {
                    log::error!(
                        "[GPU-TEXT] CRITICAL: No fonts available after loading system fonts!"
                    );
                    log::error!(
                        "[GPU-TEXT] Text rendering will fail. Need to embed fonts in WASM build."
                    );
                } else {
                    log::info!("[GPU-TEXT] ✓ Loaded {} system fonts", font_count_after);
                }
            } else {
                log::info!(
                    "[GPU-TEXT] ✓ FontSystem already has {} fonts",
                    initial_font_count
                );
            }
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
            has_prepared_text: false,
            render_stats: TextRenderStats::default(),
        }
    }

    pub fn text_cache_stats(&self) -> crate::TextCacheStats {
        self.text_cache.stats()
    }

    pub fn text_render_stats(&self) -> TextRenderStats {
        self.render_stats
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

    fn sync_render_runtime_flags(&mut self) {
        self.render_stats.atlas_fail_streak = self.atlas_fail_streak;
        self.render_stats.critical_text_mode = self.critical_text_mode;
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
    ) -> Result<(), String> {
        self.frame_index += 1;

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
        // Pre-calculate rotation if needed
        let rotation = view_transform.rotation;
        let (sin_r, cos_r) = rotation.sin_cos();
        let viewport_center_x = viewport_width as f32 * 0.5;
        let viewport_center_y = viewport_height as f32 * 0.5;

        for (i, entity) in text_entities.iter().enumerate() {
            // Check if this entity was prepared (not culled)
            if let Some(render_params) = text_scales[i] {
                if let Entity::Text {
                    id,
                    position,
                    content: _,
                    height: _,
                    style,
                    ..
                } = entity
                {
                    // ═══════════════════════════════════════════════════════════════════════════
                    // CANONICAL TRANSFORM ORDER (must match line.wgsl, renderer.rs)
                    // ═══════════════════════════════════════════════════════════════════════════
                    // P_clip = Projection * Rotation * (P_world + Translation)
                    //
                    // Step 1: P_translated = P_world + Translation  (pan)
                    // Step 2: P_rotated = Rotation * P_translated   (view rotation)
                    // Step 3: P_screen = Projection(P_rotated)      (orthographic + flip Y)
                    // ═══════════════════════════════════════════════════════════════════════════

                    // Step 1: Apply translation (pan) FIRST - same as shader
                    let pos_x = position.x as f32;
                    let pos_y = position.y as f32;
                    let translated_x = pos_x + view_transform.translation.x;
                    let translated_y = pos_y + view_transform.translation.y;

                    // Step 2: Apply rotation AFTER translation - same as shader
                    let rotated_x = translated_x * cos_r - translated_y * sin_r;
                    let rotated_y = translated_x * sin_r + translated_y * cos_r;

                    // Step 3: Apply orthographic projection (scale and center)
                    // The orthographic projection maps world coordinates to NDC:
                    // NDC_x = world_x / half_width_world = world_x * scale / (viewport_width * 0.5)
                    // Then NDC to screen: screen_x = (NDC_x + 1) * viewport_width * 0.5
                    // Simplifying: screen_x = world_x * scale + viewport_width * 0.5
                    let screen_x = rotated_x * view_transform.scale + viewport_width as f32 * 0.5;
                    let screen_y = viewport_height as f32 * 0.5 - rotated_y * view_transform.scale; // Flip Y for screen space

                    // Adjust for text alignment (DXF TEXT uses baseline-left alignment)
                    // Glyphon renders from top-left, so we need to convert:
                    // - DXF position is at the BASELINE (bottom of text, excluding descenders)
                    // - Glyphon top position should be at baseline - ascent
                    // - For most fonts, ascent ≈ 0.8 * height, so top ≈ baseline - 0.8 * height
                    let final_x = screen_x;
                    let ascent_ratio = 0.8; // Typical ascent ratio for most fonts
                    let ascent_screen = render_params.screen_font_size * ascent_ratio;
                    let final_y = screen_y - ascent_screen; // Move up by ascent to get top position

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
                        let cell_x = (final_x / DENSE_TEXT_CELL_PX).floor() as i32;
                        let cell_y = (final_y / DENSE_TEXT_CELL_PX).floor() as i32;
                        if !dense_text_cells.insert((cell_x, cell_y)) {
                            continue;
                        }
                    }

                    let dx = final_x - viewport_center_x;
                    let dy = final_y - viewport_center_y;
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
                        left: final_x,
                        top: final_y,
                        scale: render_params.scale,
                        color,
                        screen_font_size: render_params.screen_font_size,
                        distance_to_center,
                        is_selected,
                        is_dimension,
                        priority_class,
                    });
                }
            }
        }

        if text_candidates.is_empty() {
            self.sync_render_runtime_flags();
            return Ok(());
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
        let mut budget = self
            .text_area_budget
            .max(min_budget)
            .min(TEXT_ATLAS_MAX_BUDGET)
            .min(total_candidates);
        if self.critical_text_mode {
            budget = budget.min(CRITICAL_TEXT_MODE_MAX_BUDGET);
        }
        let mut prepared = false;
        let mut last_prepare_error = String::new();
        let mut saw_atlas_pressure = false;
        let mut prepared_count = 0usize;
        let mut prepared_key_count = 0usize;

        for _ in 0..TEXT_ATLAS_MAX_PREPARE_ATTEMPTS {
            let key_take = key_candidates.len().min(budget);
            let regular_take = if self.critical_text_mode {
                0
            } else {
                regular_candidates
                    .len()
                    .min(budget.saturating_sub(key_take))
            };

            let mut text_areas = Vec::with_capacity(key_take + regular_take);
            let mut key_area_count = 0usize;
            for candidate in key_candidates.iter().take(key_take) {
                let Some(buffer) = self.text_cache.get_buffer(&candidate.id) else {
                    continue;
                };
                text_areas.push(TextArea {
                    buffer,
                    left: candidate.left,
                    top: candidate.top,
                    scale: candidate.scale,
                    bounds: TextBounds {
                        left: 0,
                        top: 0,
                        right: viewport_width as i32,
                        bottom: viewport_height as i32,
                    },
                    default_color: candidate.color,
                    custom_glyphs: &[],
                });
                key_area_count += 1;
            }

            for candidate in regular_candidates.iter().take(regular_take) {
                let Some(buffer) = self.text_cache.get_buffer(&candidate.id) else {
                    continue;
                };
                text_areas.push(TextArea {
                    buffer,
                    left: candidate.left,
                    top: candidate.top,
                    scale: candidate.scale,
                    bounds: TextBounds {
                        left: 0,
                        top: 0,
                        right: viewport_width as i32,
                        bottom: viewport_height as i32,
                    },
                    default_color: candidate.color,
                    custom_glyphs: &[],
                });
            }

            let candidate_count_this_attempt = text_areas.len();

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
                    let atlas_full = error_string.contains("AtlasFull");
                    last_prepare_error = error_string;

                    if !atlas_full {
                        break;
                    }

                    saw_atlas_pressure = true;
                    self.render_stats.atlas_full_events =
                        self.render_stats.atlas_full_events.saturating_add(1);
                    self.atlas.trim();

                    if budget <= min_budget {
                        break;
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

            self.has_prepared_text = true;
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

                if !self.has_prepared_text {
                    self.sync_render_runtime_flags();
                    return Ok(());
                }

                log::warn!("[TEXT] Reusing last prepared text frame as fallback");
            } else {
                self.sync_render_runtime_flags();
                return Err(format!("Failed to prepare text: {}", last_prepare_error));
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
            });

            self.text_renderer
                .render(&self.atlas, &self.viewport, &mut render_pass)
                .map_err(|e| format!("Failed to render text: {:?}", e))?;
        }

        Ok(())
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
    }

    #[test]
    fn budget_ladder_recovers_step_by_step() {
        assert_eq!(GpuTextRenderer::higher_budget(16), 32);
        assert_eq!(GpuTextRenderer::higher_budget(128), 256);
        assert_eq!(GpuTextRenderer::higher_budget(4096), 4096);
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
}
