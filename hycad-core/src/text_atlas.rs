/// GPU-based text rendering using texture atlas
/// Converts text to textured quads for high-performance rendering

use std::collections::HashMap;
use wgpu::util::DeviceExt;

/// Character glyph information in texture atlas
#[derive(Debug, Clone)]
pub struct GlyphInfo {
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub advance: f32,
    pub bearing: [f32; 2],
}

/// Simple ASCII text atlas for CAD text rendering
pub struct TextAtlas {
    texture: wgpu::Texture,
    texture_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    glyphs: HashMap<char, GlyphInfo>,
    atlas_size: u32,
}

impl TextAtlas {
    /// Create a simple ASCII text atlas using Canvas 2D
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self, Box<dyn std::error::Error>> {
        let atlas_size = 512;
        let char_size = 32;
        let chars_per_row = atlas_size / char_size;
        
        // Create texture
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Text Atlas"),
            size: wgpu::Extent3d {
                width: atlas_size,
                height: atlas_size,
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

        // Generate simple bitmap font data
        let mut atlas_data = vec![0u8; (atlas_size * atlas_size * 4) as usize];
        let mut glyphs = HashMap::new();
        
        // Create simple ASCII characters (32-126)
        for i in 32u8..127u8 {
            let c = i as char;
            let char_index = (i - 32) as u32;
            let row = char_index / chars_per_row;
            let col = char_index % chars_per_row;
            
            let x = col * char_size;
            let y = row * char_size;
            
            // Draw simple character representation
            Self::draw_char(&mut atlas_data, atlas_size, x, y, char_size, c);
            
            // Store glyph info
            let uv_min = [
                x as f32 / atlas_size as f32,
                y as f32 / atlas_size as f32,
            ];
            let uv_max = [
                (x + char_size) as f32 / atlas_size as f32,
                (y + char_size) as f32 / atlas_size as f32,
            ];
            
            glyphs.insert(c, GlyphInfo {
                uv_min,
                uv_max,
                advance: char_size as f32,
                bearing: [0.0, 0.0],
            });
        }
        
        // Upload texture data
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &atlas_data,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(atlas_size * 4),
                rows_per_image: Some(atlas_size),
            },
            wgpu::Extent3d {
                width: atlas_size,
                height: atlas_size,
                depth_or_array_layers: 1,
            },
        );

        Ok(Self {
            texture,
            texture_view,
            sampler,
            glyphs,
            atlas_size,
        })
    }
    
    /// Draw a simple character bitmap
    fn draw_char(data: &mut [u8], atlas_size: u32, x: u32, y: u32, size: u32, c: char) {
        // Simple character drawing - just fill with white for now
        for dy in 2..size-2 {
            for dx in 2..size-2 {
                let px = x + dx;
                let py = y + dy;
                if px < atlas_size && py < atlas_size {
                    let idx = ((py * atlas_size + px) * 4) as usize;
                    if idx + 3 < data.len() {
                        // Draw character outline
                        let is_edge = dx < 4 || dx >= size-4 || dy < 4 || dy >= size-4;
                        if is_edge {
                            data[idx] = 255;     // R
                            data[idx + 1] = 255; // G  
                            data[idx + 2] = 255; // B
                            data[idx + 3] = 255; // A
                        }
                    }
                }
            }
        }
    }
    
    pub fn get_glyph(&self, c: char) -> Option<&GlyphInfo> {
        self.glyphs.get(&c)
    }
    
    pub fn texture_view(&self) -> &wgpu::TextureView {
        &self.texture_view
    }
    
    pub fn sampler(&self) -> &wgpu::Sampler {
        &self.sampler
    }
}