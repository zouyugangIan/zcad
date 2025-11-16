use std::collections::HashMap;
use wgpu::util::DeviceExt;

/// A single glyph in the texture atlas
#[derive(Debug, Clone)]
pub struct GlyphInfo {
    /// Position in texture atlas (normalized 0-1)
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    /// Size in pixels
    pub width: u32,
    pub height: u32,
    /// Offset from baseline
    pub bearing_x: i32,
    pub bearing_y: i32,
    /// Advance to next character
    pub advance: f32,
}

/// Texture atlas for text rendering
pub struct TextAtlas {
    texture: wgpu::Texture,
    texture_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    glyphs: HashMap<char, GlyphInfo>,
    atlas_width: u32,
    atlas_height: u32,
}

impl TextAtlas {
    /// Create a new text atlas with basic ASCII characters
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        // For now, create a simple 512x512 atlas with basic ASCII
        let atlas_width = 512;
        let atlas_height = 512;
        
        // Create texture
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Text Atlas Texture"),
            size: wgpu::Extent3d {
                width: atlas_width,
                height: atlas_height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        
        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Text Atlas Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        
        // TODO: Generate glyph data using a font rasterizer
        // For now, create empty atlas
        let glyphs = HashMap::new();
        
        Self {
            texture,
            texture_view,
            sampler,
            glyphs,
            atlas_width,
            atlas_height,
        }
    }
    
    pub fn texture_view(&self) -> &wgpu::TextureView {
        &self.texture_view
    }
    
    pub fn sampler(&self) -> &wgpu::Sampler {
        &self.sampler
    }
    
    pub fn get_glyph(&self, c: char) -> Option<&GlyphInfo> {
        self.glyphs.get(&c)
    }
}

/// Instance data for a single text glyph
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TextInstance {
    /// Position in world space
    pub position: [f32; 2],
    /// Size in world space
    pub size: [f32; 2],
    /// UV coordinates in atlas
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    /// Color (RGBA)
    pub color: [f32; 4],
}

impl TextInstance {
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<TextInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // size
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // uv_min
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 4]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // uv_max
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 6]>() as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // color
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 8]>() as wgpu::BufferAddress,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}
