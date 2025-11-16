/// WebGPU text rendering using glyphon
use glam::Vec2;
use glyphon::{
    Attrs, Buffer, Cache, Color, Family, FontSystem, Metrics, Resolution, Shaping, SwashCache,
    TextArea, TextAtlas, TextBounds, TextRenderer, Viewport,
};
use hycad_core_types::{Entity, GeometryData};
use wgpu::{Device, MultisampleState, Queue, TextureFormat};

/// GPU-based text renderer using glyphon
pub struct GpuTextRenderer {
    font_system: FontSystem,
    swash_cache: SwashCache,
    cache: Cache,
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

        // Create swash cache for rasterizing glyphs
        let swash_cache = SwashCache::new();

        // Create cache for GPU resources
        let cache = Cache::new(device);

        // Create viewport
        let viewport = Viewport::new(device, &cache);

        // Create texture atlas for storing glyphs
        let mut atlas = TextAtlas::new(device, queue, &cache, texture_format);

        // Create text renderer
        let text_renderer = TextRenderer::new(
            &mut atlas,
            device,
            MultisampleState::default(),
            None,
        );

        Self {
            font_system,
            swash_cache,
            cache,
            viewport,
            atlas,
            text_renderer,
            buffers: Vec::new(),
        }
    }

    /// Prepare text buffers from geometry data
    pub fn prepare_text(&mut self, geometry: &GeometryData, scale: f32) {
        self.buffers.clear();

        for entity in &geometry.entities {
            if let Entity::Text {
                position,
                content,
                height,
                ..
            } = entity
            {
                // Create a text buffer for each text entity
                let mut buffer = Buffer::new(
                    &mut self.font_system,
                    Metrics::new(*height as f32 * scale, *height as f32 * scale * 1.2),
                );

                // Set text content
                buffer.set_size(
                    &mut self.font_system,
                    Some(content.len() as f32 * *height as f32 * 0.6 * scale),
                    Some(*height as f32 * scale),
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
        geometry: &GeometryData,
        view_transform: &crate::ViewTransform,
    ) -> Result<(), String> {
        // Prepare text areas for rendering
        let mut text_areas = Vec::new();
        let mut buffer_index = 0;

        for entity in &geometry.entities {
            if let Entity::Text {
                position,
                content,
                height,
                style,
                ..
            } = entity
            {
                if buffer_index >= self.buffers.len() {
                    break;
                }

                // Calculate screen position using view transform
                let world_x = position.x as f32 + view_transform.translation.x;
                let world_y = position.y as f32 + view_transform.translation.y;
                let screen_x = world_x * view_transform.scale + viewport_width as f32 * 0.5;
                let screen_y = viewport_height as f32 * 0.5 - world_y * view_transform.scale;

                // Convert color
                let color = match &style.color {
                    hycad_core_types::Color::Rgba(r, g, b, a) => {
                        Color::rgba(*r, *g, *b, *a)
                    }
                    _ => Color::rgb(255, 255, 255),
                };

                text_areas.push(TextArea {
                    buffer: &self.buffers[buffer_index],
                    left: screen_x,
                    top: screen_y,
                    scale: 1.0,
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

        // Update viewport
        self.viewport.update(
            queue,
            Resolution {
                width: viewport_width,
                height: viewport_height,
            },
        );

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
