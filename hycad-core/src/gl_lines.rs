//! Stream large line batches through a WebGL2 data texture. The normal
//! instance buffer remains available for the off-screen and fallback paths.
use crate::LineInstance;
use wgpu::{BindGroup, BindGroupLayout, Device, Queue, Texture};

pub(crate) struct GlLines {
    layout: BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    data: Option<(Texture, BindGroup)>,
    vertices: u32,
}

const TEXELS: u32 = 4;
const _: () = assert!(std::mem::size_of::<LineInstance>() == TEXELS as usize * 16);

fn extent(count: usize, limit: u32) -> Option<wgpu::Extent3d> {
    let count = u32::try_from(count).ok()?;
    if count < 4096 || limit < TEXELS || count > u32::MAX / 6 {
        return None;
    }
    let per_row = if limit >= 4096 { 1024 } else { 512 };
    if limit < per_row * TEXELS {
        return None;
    }
    let height = count.div_ceil(per_row);
    (height <= limit).then_some(wgpu::Extent3d {
        width: per_row * TEXELS,
        height,
        depth_or_array_layers: 1,
    })
}

impl GlLines {
    pub(crate) fn new(
        device: &Device,
        view: &BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("GL line data"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("GL line stream"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("shaders/view.wgsl"),
                    include_str!("shaders/line.wgsl"),
                    include_str!("shaders/line_stream.wgsl")
                )
                .into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("GL line stream"),
            bind_group_layouts: &[Some(view), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("GL line stream"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_stream"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            layout,
            pipeline,
            data: None,
            vertices: 0,
        }
    }

    pub(crate) fn upload(&mut self, device: &Device, queue: &Queue, lines: &[LineInstance]) {
        self.prepare(device, lines.len());
        self.write_rows(queue, 0, lines);
    }

    pub(crate) fn empty(&self) -> Self {
        Self {
            layout: self.layout.clone(),
            pipeline: self.pipeline.clone(),
            data: None,
            vertices: 0,
        }
    }

    pub(crate) fn prepare(&mut self, device: &Device, count: usize) {
        let Some(size) = extent(count, device.limits().max_texture_dimension_2d) else {
            self.data = None;
            self.vertices = 0;
            return;
        };
        if self.data.as_ref().is_none_or(|(tex, _)| tex.size() != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("GL line stream"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("GL line stream"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                }],
            });
            self.data = Some((texture, group));
        }
        self.vertices = count as u32 * 6;
    }

    // Batches start on row boundaries. Only the final batch can have a tail.
    pub(crate) fn write_rows(&self, queue: &Queue, start: usize, lines: &[LineInstance]) {
        let Some((tex, _)) = self.data.as_ref() else {
            return;
        };
        let size = tex.size();
        debug_assert_eq!(start as u32 * TEXELS % size.width, 0);
        let first = start as u32 * TEXELS / size.width;
        let full_rows = lines.len() as u32 * TEXELS / size.width;
        let (rows, tail) = lines.split_at((full_rows * size.width / TEXELS) as usize);
        for (y, width, height, data) in [
            (0, size.width, full_rows, rows),
            (full_rows, tail.len() as u32 * TEXELS, 1, tail),
        ] {
            if data.is_empty() {
                continue;
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: first + y,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(data),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 16),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, view: &BindGroup) -> bool {
        let Some((_, data)) = &self.data else {
            return false;
        };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, view, &[]);
        pass.set_bind_group(1, data, &[]);
        pass.draw(0..self.vertices, 0..1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_stream_falls_back_at_limits_and_keeps_the_last_row() {
        assert_eq!(extent(4095, 4096), None);
        assert_eq!(extent(4096, 4096).unwrap().height, 4);
        assert_eq!(extent(4097, 4096).unwrap().height, 5);
        assert_eq!(extent(4097, 2048).unwrap().width, 2048);
        assert!(extent(usize::MAX, 8192).is_none());
        assert!(extent(2048 * 512 + 1, 2048).is_none());
    }
}
