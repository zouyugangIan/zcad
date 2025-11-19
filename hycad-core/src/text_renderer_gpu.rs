/// WebGPU text rendering using glyphon
use glyphon::{
    Attrs, Buffer, Cache, Color, Family, FontSystem, Metrics, Resolution, Shaping, SwashCache,
    TextArea, TextAtlas, TextBounds, TextRenderer, Viewport,
};
use hycad_core_types::{Entity, GeometryData};
use wgpu::{Device, MultisampleState, Queue, TextureFormat};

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
    buffers: Vec<Buffer>,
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
            buffers: Vec::new(),
        }
    }

    /// Prepare text buffers from a slice of text entities
    /// Returns a vector of scale factors for each text entity (Some(scale) if rendered, None if culled)
    pub fn prepare_text(&mut self, text_entities: &[Entity], scale: f32) -> Vec<Option<f32>> {
        self.buffers.clear();
        let mut scales = Vec::with_capacity(text_entities.len());

        // Maximum font size to rasterize (prevents AtlasFull error)
        // Reduced to 64.0 to handle more characters (Chinese text)
        const MAX_FONT_SIZE: f32 = 64.0;
        // Minimum font size to render (culls tiny text)
        const MIN_FONT_SIZE: f32 = 5.0;

        for entity in text_entities {
            if let Entity::Text {
                position: _,
                content,
                height,
                ..
            } = entity
            {
                let real_font_size = *height as f32 * scale;
                
                // Size Culling: Skip text that is too small to read
                if real_font_size < MIN_FONT_SIZE {
                    scales.push(None);
                    continue;
                }

                // Clamp font size to prevent atlas overflow
                // If real size is > MAX, we render at MAX and scale up via TextArea
                let (font_size, render_scale) = if real_font_size > MAX_FONT_SIZE {
                    (MAX_FONT_SIZE, real_font_size / MAX_FONT_SIZE)
                } else {
                    (real_font_size, 1.0)
                };
                
                scales.push(Some(render_scale));

                // Create a text buffer for each text entity
                let mut buffer = Buffer::new(
                    &mut self.font_system,
                    Metrics::new(font_size, font_size * 1.2),
                );

                // Set text content
                buffer.set_size(
                    &mut self.font_system,
                    Some(content.len() as f32 * font_size * 0.6),
                    Some(font_size),
                );

                buffer.set_text(
                    &mut self.font_system,
                    content,
                    &Attrs::new().family(Family::SansSerif),
                    Shaping::Advanced,
                );
                buffer.shape_until_scroll(&mut self.font_system, false);

                // Store buffer with position
                self.buffers.push(buffer);
            }
        }
        scales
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
    ) -> Result<(), String> {
        // Prepare text buffers from the provided entities
        let text_scales = self.prepare_text(text_entities, view_transform.scale);

        // Prepare text areas for rendering
        let mut text_areas = Vec::new();
        let mut buffer_index = 0;
        
        // Pre-calculate rotation if needed
        let rotation = view_transform.rotation;
        let (sin_r, cos_r) = rotation.sin_cos();

        for (i, entity) in text_entities.iter().enumerate() {
            // Check if this entity was prepared (not culled)
            if let Some(render_scale) = text_scales[i] {
                if let Entity::Text {
                    position,
                    content: _,
                    height,
                    style,
                    ..
                } = entity
                {
                    if buffer_index >= self.buffers.len() {
                        break;
                    }

                    // CRITICAL: Match the coordinate transformation in renderer.rs
                    // The renderer uses: view_proj = projection * translation * rotation
                    // But user changed it to: Proj * Rot * (Pos + Trans)
                    
                    // Step 1: Apply view transformation (translation)
                    let translated_x = position.x as f32 + view_transform.translation.x;
                    let translated_y = position.y as f32 + view_transform.translation.y;

                    // Step 2: Apply Rotation
                    // Rot * (Pos + Trans)
                    let rotated_x = translated_x * cos_r - translated_y * sin_r;
                    let rotated_y = translated_x * sin_r + translated_y * cos_r;

                    // Step 3: Apply scale (zoom) - converts world units to view space
                    let view_x = rotated_x * view_transform.scale;
                    let view_y = rotated_y * view_transform.scale;

                    // Step 4: Convert to screen coordinates (NDC to screen)
                    // Orthographic projection centers the view, so add viewport center
                    let screen_x = view_x + viewport_width as f32 * 0.5;
                    let screen_y = viewport_height as f32 * 0.5 - view_y; // Flip Y for screen space

                    // Adjust for text alignment (DXF text is often bottom-left or center aligned)
                    // Glyphon renders from top-left.
                    // We apply a small offset to approximate the baseline-left alignment common in CAD
                    let final_x = screen_x;
                    // Note: We must use the REAL font size for offset, which is height * scale
                    let final_y = screen_y - (*height as f32 * view_transform.scale); // Shift up by height to match baseline

                    // Convert color
                    let color = match &style.color {
                        hycad_core_types::Color::Rgba(r, g, b, a) => Color::rgba(*r, *g, *b, *a),
                        _ => Color::rgb(255, 255, 255),
                    };

                    text_areas.push(TextArea {
                        buffer: &self.buffers[buffer_index],
                        left: final_x,
                        top: final_y,
                        scale: render_scale,
                        bounds: TextBounds {
                            left: 0,
                            top: 0,
                            right: viewport_width as i32,
                            bottom: viewport_height as i32,
                        },
                        default_color: color,
                        custom_glyphs: &[],
                    });

                    buffer_index += 1;
                }
            }
        }

        // Update viewport
        self.viewport.update(
            queue,
            Resolution {
                width: viewport_width,
                height: viewport_height,
            },
        );

        // Trim the atlas to remove unused glyphs from previous frames/zoom levels
        self.atlas.trim();

        // Prepare glyphs for rendering
        self.text_renderer
            .prepare(
                device,
                queue,
                &mut self.font_system,
                &mut self.atlas,
                &self.viewport,
                text_areas,
                &mut self.swash_cache,
            )
            .map_err(|e| format!("Failed to prepare text: {:?}", e))?;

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
