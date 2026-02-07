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
const TEXT_ATLAS_MIN_BUDGET: usize = 128;
const TEXT_ATLAS_INITIAL_BUDGET: usize = 2048;
const TEXT_ATLAS_MAX_BUDGET: usize = 4096;
const TEXT_ATLAS_RECOVERY_STEP: usize = 128;
const TEXT_ATLAS_RECOVERY_INTERVAL_FRAMES: u64 = 180;
const TEXT_ATLAS_MAX_PREPARE_ATTEMPTS: usize = 5;

#[derive(Clone, Copy)]
struct TextAreaCandidate {
    id: EntityId,
    left: f32,
    top: f32,
    scale: f32,
    color: Color,
    screen_font_size: f32,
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
    last_budget_recovery_frame: u64,
    last_atlas_warn_frame: u64,
    atlas_warn_interval_frames: u64,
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
            last_budget_recovery_frame: 0,
            last_atlas_warn_frame: 0,
            atlas_warn_interval_frames: 120,
        }
    }

    pub fn text_cache_stats(&self) -> crate::TextCacheStats {
        self.text_cache.stats()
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
    ) -> Result<(), String> {
        self.frame_index += 1;

        // Prepare text buffers from the provided entities
        let text_scales = self.prepare_text(
            text_entities,
            view_transform.scale,
            allow_out_of_range_reuse,
        );

        // Prepare text area candidates for rendering.
        // We materialize actual glyphon TextArea values later so we can retry with
        // smaller subsets if the glyph atlas runs out of space.
        let mut text_candidates = Vec::new();
        let mut dense_text_cells = HashSet::<(i32, i32)>::new();
        dense_text_cells.reserve(text_entities.len().saturating_div(4));
        // Pre-calculate rotation if needed
        let rotation = view_transform.rotation;
        let (sin_r, cos_r) = rotation.sin_cos();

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
                    // - In screen coordinates (Y-down), this means: top_y = baseline_y - ascent
                    // - But screen_y is already flipped, so we need to ADD the offset
                    let final_x = screen_x;
                    // Ascent is typically ~80% of the font height
                    // We subtract nothing here because screen_y already represents the baseline position
                    // and Glyphon will render from top, which is above the baseline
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

                    text_candidates.push(TextAreaCandidate {
                        id: *id,
                        left: final_x,
                        top: final_y,
                        scale: render_params.scale,
                        color,
                        screen_font_size: render_params.screen_font_size,
                    });
                }
            }
        }

        // Prioritize larger labels first when we need to trim text load.
        text_candidates.sort_by(|a, b| {
            b.screen_font_size
                .partial_cmp(&a.screen_font_size)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        if text_candidates.is_empty() {
            return Ok(());
        }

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
            .min(text_candidates.len());
        let mut prepared = false;
        let mut last_prepare_error = String::new();
        let mut saw_atlas_pressure = false;

        for _ in 0..TEXT_ATLAS_MAX_PREPARE_ATTEMPTS {
            let mut text_areas = Vec::with_capacity(budget);
            for candidate in text_candidates.iter().take(budget) {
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
                    self.atlas.trim();

                    if budget <= min_budget {
                        break;
                    }

                    let reduced_budget = ((budget * 3) / 4).max(min_budget);
                    budget = reduced_budget.min(budget.saturating_sub(1));
                }
            }
        }

        if prepared {
            if budget < self.text_area_budget {
                self.text_area_budget = budget;
                self.last_budget_recovery_frame = self.frame_index;
            } else if !saw_atlas_pressure
                && self.text_area_budget < TEXT_ATLAS_MAX_BUDGET
                && self
                    .frame_index
                    .saturating_sub(self.last_budget_recovery_frame)
                    >= TEXT_ATLAS_RECOVERY_INTERVAL_FRAMES
            {
                self.text_area_budget =
                    (self.text_area_budget + TEXT_ATLAS_RECOVERY_STEP).min(TEXT_ATLAS_MAX_BUDGET);
                self.last_budget_recovery_frame = self.frame_index;
            }

            if budget < text_candidates.len()
                && self.frame_index.saturating_sub(self.last_atlas_warn_frame)
                    >= self.atlas_warn_interval_frames
            {
                log::warn!(
                    "[TEXT] Atlas pressure: rendering {} / {} labels this frame",
                    budget,
                    text_candidates.len()
                );
                self.last_atlas_warn_frame = self.frame_index;
            }
        } else {
            if saw_atlas_pressure {
                self.text_area_budget = budget.max(min_budget);
                self.last_budget_recovery_frame = self.frame_index;

                if self.frame_index.saturating_sub(self.last_atlas_warn_frame)
                    >= self.atlas_warn_interval_frames
                {
                    log::warn!(
                        "[TEXT] Atlas is full at budget {}; skipping text this frame",
                        self.text_area_budget
                    );
                    self.last_atlas_warn_frame = self.frame_index;
                }

                return Ok(());
            }

            return Err(format!("Failed to prepare text: {}", last_prepare_error));
        }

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
