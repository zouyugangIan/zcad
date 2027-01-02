//! Stream large line batches through a WebGL2 data texture. The normal
//! instance buffer remains available for the off-screen and fallback paths.
use crate::LineInstance;
use wgpu::{BindGroup, BindGroupLayout, Device, Queue, Texture};

pub(crate) struct GlLines {
    layout: BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    pages: Vec<Option<(Texture, BindGroup)>>,
    resident: usize,
    evictions: usize,
    count: usize,
}

const TEXELS: u32 = 4;
pub(crate) const PAGE: usize = 8192;
// Keep at most 64 MiB of acceleration textures. The base VBO is always
// complete, including when the view spans more pages than this budget.
const LIMIT: usize = 128;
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
            pages: vec![],
            resident: 0,
            evictions: 0,
            count: 0,
        }
    }

    pub(crate) fn upload(
        &mut self,
        device: &Device,
        queue: &Queue,
        lines: &[LineInstance],
    ) -> usize {
        self.pages.truncate(LIMIT);
        self.prepare(device, lines.len());
        let mut uploaded = 0;
        for (i, page) in lines.chunks(PAGE).take(LIMIT).enumerate() {
            uploaded += self.load(device, queue, i, page);
        }
        uploaded
    }

    pub(crate) fn empty(&self) -> Self {
        Self {
            layout: self.layout.clone(),
            pipeline: self.pipeline.clone(),
            pages: vec![],
            resident: 0,
            evictions: 0,
            count: 0,
        }
    }

    pub(crate) fn prepare(&mut self, device: &Device, count: usize) {
        self.count = count;
        if extent(count.min(PAGE), device.limits().max_texture_dimension_2d).is_none() {
            self.pages.clear();
        } else {
            self.pages.resize_with(count.div_ceil(PAGE), || None);
        }
        self.resident = self.pages.iter().flatten().count();
    }

    pub(crate) fn load(
        &mut self,
        device: &Device,
        queue: &Queue,
        page: usize,
        lines: &[LineInstance],
    ) -> usize {
        let Some(slot) = self.pages.get_mut(page) else {
            return 0;
        };
        if slot.is_none() && self.resident >= LIMIT {
            return 0;
        }
        if slot.is_none() {
            let size = extent(PAGE, device.limits().max_texture_dimension_2d).unwrap();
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
            *slot = Some((texture, group));
            self.resident += 1;
        }
        Self::write(&slot.as_ref().unwrap().0, queue, 0, lines);
        size_of_val(lines)
    }

    pub(crate) fn stats(&self) -> (usize, usize, usize) {
        (self.resident, self.pages.len(), self.evictions)
    }

    // Plan at most one new page per frame. Only pages outside this frame's
    // draw list can be recycled. A very wide view falls back without thrashing.
    pub(crate) fn pending(
        &mut self,
        spans: &[std::ops::Range<u32>],
    ) -> (usize, Option<std::ops::Range<usize>>) {
        if self.pages.is_empty() {
            return (0, None);
        }
        let mut needed = vec![false; self.pages.len()];
        for r in spans {
            needed[r.start as usize / PAGE..(r.end as usize).div_ceil(PAGE)].fill(true);
        }
        if needed.iter().filter(|p| **p).count() > LIMIT {
            return (0, None);
        }
        let mut missing = needed
            .iter()
            .enumerate()
            .filter_map(|(i, yes)| (*yes && self.pages[i].is_none()).then_some(i));
        let Some(next) = missing.next() else {
            return (0, None);
        };
        let remaining = missing.count();
        if self.resident >= LIMIT {
            let Some(victim) = self
                .pages
                .iter()
                .enumerate()
                .position(|(i, page)| page.is_some() && !needed[i])
            else {
                return (0, None);
            };
            self.pages[victim] = None;
            self.resident -= 1;
            self.evictions += 1;
        }
        (
            remaining,
            Some(next * PAGE..self.count.min((next + 1) * PAGE)),
        )
    }

    pub(crate) fn write_rows(
        &self,
        queue: &Queue,
        mut start: usize,
        mut lines: &[LineInstance],
    ) -> usize {
        let mut bytes = 0;
        while !lines.is_empty() {
            let offset = start % PAGE;
            let n = lines.len().min(PAGE - offset);
            if let Some(Some((texture, _))) = self.pages.get(start / PAGE) {
                Self::write(texture, queue, offset, &lines[..n]);
                bytes += size_of_val(&lines[..n]);
            }
            start += n;
            lines = &lines[n..];
        }
        bytes
    }

    // At most three writes per edited span: head, full rows, tail.
    fn write(tex: &Texture, queue: &Queue, start: usize, mut lines: &[LineInstance]) {
        let per_row = (tex.width() / TEXELS) as usize;
        let mut pos = start;
        while !lines.is_empty() {
            let x = pos % per_row;
            let rows = if x == 0 {
                (lines.len() / per_row).max(1)
            } else {
                1
            };
            let n = lines.len().min(rows * per_row - x);
            let width = (n / rows) as u32 * TEXELS;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: x as u32 * TEXELS,
                        y: (pos / per_row) as u32,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&lines[..n]),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 16),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height: rows as u32,
                    depth_or_array_layers: 1,
                },
            );
            pos += n;
            lines = &lines[n..];
        }
    }

    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: &BindGroup,
        ranges: &[std::ops::Range<u32>],
    ) -> Option<u64> {
        if self.pages.is_empty() {
            return None;
        }
        // Check the complete draw before recording anything. Pending pages
        // always use the resident vertex buffer for this frame.
        for r in ranges {
            if self.pages[r.start as usize / PAGE..(r.end as usize).div_ceil(PAGE)]
                .iter()
                .any(Option::is_none)
            {
                return None;
            }
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, view, &[]);
        let mut draws = 0;
        for r in ranges {
            let mut start = r.start as usize;
            while start < r.end as usize {
                let offset = start % PAGE;
                let n = (r.end as usize - start).min(PAGE - offset);
                let data = &self.pages[start / PAGE].as_ref().unwrap().1;
                pass.set_bind_group(1, data, &[]);
                pass.draw(offset as u32 * 6..(offset + n) as u32 * 6, 0..1);
                draws += 1;
                start += n;
            }
        }
        Some(draws)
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
