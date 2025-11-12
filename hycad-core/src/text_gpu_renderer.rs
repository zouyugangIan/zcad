/// GPU-based text rendering using texture atlas
/// Converts text to textured quads for WebGPU rendering

use crate::vertex::QuadVertex;
use glam::Vec2;

/// Text instance for GPU rendering
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TextInstance {
    pub position: [f32; 2],
    pub size: [f32; 2],
    pub color: [f32; 4],
    pub uv_offset: [f32; 2],
    pub uv_size: [f32; 2],
}

impl TextInstance {
    pub fn new(
        position: Vec2,
        size: Vec2,
        color: [f32; 4],
        uv_offset: Vec2,
        uv_size: Vec2,
    ) -> Self {
        Self {
            position: position.into(),
            size: size.into(),
            color,
            uv_offset: uv_offset.into(),
            uv_size: uv_size.into(),
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<TextInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // size
                wgpu::VertexAttribute {
                    offset: 8,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // color
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // uv_offset
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // uv_size
                wgpu::VertexAttribute {
                    offset: 40,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        }
    }
}

/// Simple text renderer that converts text to colored rectangles
/// For MVP, we render text as colored boxes with the first character
pub struct TextGpuRenderer {
    text_instances: Vec<TextInstance>,
}

impl TextGpuRenderer {
    pub fn new() -> Self {
        Self {
            text_instances: Vec::new(),
        }
    }

    /// Add a text entity to be rendered
    pub fn add_text(
        &mut self,
        position: Vec2,
        content: &str,
        height: f32,
        color: [f32; 4],
    ) {
        // For MVP: render text as a colored rectangle
        // Width estimation: ~0.6 * height per character
        let width = content.len() as f32 * height * 0.6;
        
        let instance = TextInstance::new(
            position,
            Vec2::new(width, height),
            color,
            Vec2::ZERO,
            Vec2::ONE,
        );
        
        self.text_instances.push(instance);
    }

    pub fn get_instances(&self) -> &[TextInstance] {
        &self.text_instances
    }

    pub fn clear(&mut self) {
        self.text_instances.clear();
    }
}
