//! Optional GPU submission. Bind groups are invalidated together with the
//! combined arrays. Camera-only frames update the frustum, not the scene.
use super::{
    AABB, CadRenderer, CircleInstance, DVec2, GpuCullingSystem, IndirectDrawSystem, LineInstance,
    ViewFrustum,
};

const _: () = assert!(size_of::<LineInstance>() == 64 && size_of::<CircleInstance>() == 40);

fn bounds(min: DVec2, max: DVec2) -> AABB {
    let lo = min.as_vec2();
    let hi = max.as_vec2();
    AABB::new(
        lo.x.next_down(),
        lo.y.next_down(),
        hi.x.next_up(),
        hi.y.next_up(),
    )
}

pub(super) fn line_bound(line: &LineInstance) -> AABB {
    let (a, b) = (line.world_start(), line.world_end());
    bounds(a.min(b), a.max(b))
}

pub(super) fn circle_bound(circle: &CircleInstance) -> AABB {
    let radius = DVec2::splat(circle.radius.abs() as f64);
    bounds(
        circle.world_center() - radius,
        circle.world_center() + radius,
    )
}

impl CadRenderer {
    pub fn init_gpu_driven_rendering(&mut self, max_instances: u32) {
        self.visibility_bind_group = None;
        self.gpu_culling_system = None;
        self.set_gpu_driven_rendering(true);
        if self.use_gpu_driven_rendering
            && max_instances > 0
            && max_instances <= GpuCullingSystem::capacity_limit(&self.device.limits())
        {
            self.gpu_culling_system = Some(GpuCullingSystem::new(&self.device, max_instances));
        }
    }

    pub fn set_gpu_driven_rendering(&mut self, enabled: bool) {
        self.use_gpu_driven_rendering = enabled
            && Self::adapter_supports_vertex_storage(&self.adapter)
            && GpuCullingSystem::capacity_limit(&self.device.limits()) > 0;
        if !self.use_gpu_driven_rendering {
            self.visibility_bind_group = None;
            self.gpu_culling_system = None;
        }
        self.render_state.invalidate_view();
    }

    pub fn is_gpu_driven_rendering(&self) -> bool {
        self.use_gpu_driven_rendering
    }

    pub fn update_gpu_culling(&mut self) {
        let view = self.calculate_culling_bounds();
        let pad = 38.0 / self.camera.scale;
        let frustum = ViewFrustum::from_bounds(
            ((view.min.x - pad) as f32).next_down(),
            ((view.max.x + pad) as f32).next_up(),
            ((view.min.y - pad) as f32).next_down(),
            ((view.max.y + pad) as f32).next_up(),
        );
        if let Some(culling) = self.gpu_culling_system.as_mut() {
            culling.update_frustum(&self.queue, &frustum);
        }
    }

    pub fn build_aabbs_for_culling(&mut self) -> Vec<AABB> {
        let (lines, circles) = self.batch_manager.get_line_and_circle_instances_ref();
        let mut out = Vec::with_capacity(lines.len() + circles.len());
        out.extend(lines.iter().map(line_bound));
        out.extend(circles.iter().map(circle_bound));
        out
    }

    // The compute dispatch fills both counts (including zero). Resetting is
    // only needed on an explicit resource reset or replacement.
    pub fn setup_indirect_draw_commands(&mut self) {
        if let Some(culling) = &self.gpu_culling_system {
            culling.reset_indirect(&self.queue, 6);
        }
    }

    pub fn indirect_draw_system(&self) -> Option<&IndirectDrawSystem> {
        self.gpu_culling_system
            .as_ref()
            .map(GpuCullingSystem::draws)
    }

    pub fn gpu_culling_system(&self) -> Option<&GpuCullingSystem> {
        self.gpu_culling_system.as_ref()
    }

    fn prepare_indirect(&mut self) -> bool {
        if !self.use_gpu_driven_rendering
            || self.visibility.disabled
            || self.render_state.degraded_mode_active
        {
            return false;
        }
        let b = &self.buffer_manager;
        let lines = b.line_instance_count();
        let total = lines + b.circle_instance_count();
        let limits = self.device.limits();
        let limit = GpuCullingSystem::capacity_limit(&limits);
        if total == 0 || total > limit as usize {
            return false;
        }
        if self.visibility_bind_group.is_some() {
            return true;
        }
        let Some(buffers) = b
            .line_instance_buffer()
            .cloned()
            .zip(b.circle_instance_buffer().cloned())
        else {
            return false;
        };
        let buffers = [buffers.0, buffers.1];
        if buffers.iter().any(|b| {
            b.size() > limits.max_storage_buffer_binding_size
                || !b.usage().contains(wgpu::BufferUsages::STORAGE)
        }) {
            return false;
        }
        if self
            .gpu_culling_system
            .as_ref()
            .is_none_or(|c| c.max_instances() < total as u32)
        {
            let capacity = (total as u32).next_power_of_two().min(limit);
            self.gpu_culling_system = Some(GpuCullingSystem::new(&self.device, capacity));
        }
        let aabbs = self.build_aabbs_for_culling();
        let culling = self.gpu_culling_system.as_mut().unwrap();
        if aabbs.len() != total || !culling.update_batches(&self.queue, &aabbs, lines) {
            return false;
        }
        self.visibility.uploaded += size_of_val(&aabbs[..]) as u64;
        self.visibility_bind_group = Some(buffers.map(|source| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Compacted source indices"),
                layout: &self.visibility_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: culling.visibility_buffer().as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: source.as_entire_binding(),
                    },
                ],
            })
        }));
        true
    }

    pub(super) fn dispatch_visibility(&mut self, encoder: &mut wgpu::CommandEncoder) -> bool {
        if !self.prepare_indirect() {
            return false;
        }
        self.update_gpu_culling();
        self.gpu_culling_system.as_ref().unwrap().cull(encoder);
        true
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{Entity, EntityId, GeometryData, GeometryDelta, LineStyle, Point2D};

    fn pixels(r: &mut CadRenderer) -> Vec<u8> {
        let size = wgpu::Extent3d {
            width: 256,
            height: 256,
            depth_or_array_layers: 1,
        };
        let texture = r.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        r.render_to_view(&texture.create_view(&Default::default()))
            .unwrap();
        let out = r.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256 * 256 * 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = r.create_command_encoder("Compare submission");
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &out,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(1024),
                    rows_per_image: None,
                },
            },
            size,
        );
        r.queue.submit([encoder.finish()]);
        out.slice(..)
            .map_async(wgpu::MapMode::Read, |ok| ok.unwrap());
        r.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        out.slice(..).get_mapped_range().to_vec()
    }

    #[tokio::test]
    #[ignore = "requires WebGPU-compatible native backend"]
    async fn direct_chunked_and_gpu_compaction_match_after_edit_and_camera_change() {
        let mut r = CadRenderer::new().await.unwrap();
        r.set_persistent_buffer_mode(false);
        r.viewport_width = 256;
        r.viewport_height = 256;
        r.surface_config = Some(wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: wgpu::TextureFormat::Rgba8Unorm,
            width: 256,
            height: 256,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        });
        r.buffer_manager.init_quad_buffers(&r.device);
        r.create_render_pipelines().unwrap();
        r.create_view_bind_group();
        let origin = 1e9;
        let pt = |x, y| Point2D::new(x + origin, y + origin);
        let line = |i, y| Entity::Line {
            id: EntityId::from_u128(i),
            start: pt(-40., y),
            end: pt(40., y),
            style: LineStyle::default(),
            layer: "0".into(),
        };
        let mut geom = GeometryData::new();
        geom.entities
            .extend((1..=5001).map(|i| line(i, if i == 2731 { 0. } else { 1000. + i as f64 })));
        geom.entities.extend((1..=4098).map(|i| Entity::Circle {
            id: EntityId::from_u128(i + 6000),
            center: pt(if i == 4098 { 20. } else { 2000. }, 10.),
            radius: 8.,
            style: LineStyle::default(),
            layer: "0".into(),
        }));
        geom.update_bounds();
        r.set_world_view(DVec2::splat(origin), 2., 0.41);
        r.set_geometry(geom);
        r.set_gpu_driven_rendering(false);
        r.set_spatial_culling_enabled(false);
        let direct = pixels(&mut r);
        assert!(direct.chunks_exact(4).filter(|rgba| rgba[1] > 80).count() > 100);
        r.set_spatial_culling_enabled(true);
        assert!(pixels(&mut r) == direct);
        assert_eq!(r.visibility.stats.submitted, Some(130));
        r.init_gpu_driven_rendering(2);
        assert!(pixels(&mut r) == direct);
        assert!(r.visibility.stats.indirect);
        let mut delta = GeometryDelta::new();
        delta.modify_entity(EntityId::from_u128(2731), line(2731, 300.));
        r.update_geometry(delta);
        let changed = pixels(&mut r);
        assert!(changed != direct);
        assert_eq!(r.visibility.stats.uploaded_bytes, 80);
        r.set_world_view(DVec2::splat(origin) + DVec2::new(0., 300.), 2., 0.);
        let moved = pixels(&mut r);
        assert_eq!(r.visibility.stats.uploaded_bytes, 0);
        assert!(moved != changed && moved.chunks_exact(4).any(|rgba| rgba[1] > 80));
        r.set_gpu_driven_rendering(false);
        assert!(pixels(&mut r) == moved);
        r.set_world_view(DVec2::splat(origin), 2., 0.41);
        assert!(pixels(&mut r) == changed);
        assert_eq!(r.get_render_stats().recovery.uncaptured_error_events, 0);
    }
}
