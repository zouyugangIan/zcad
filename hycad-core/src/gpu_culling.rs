//! GPU-driven frustum culling system
//!
//! This module implements GPU-side frustum culling using compute shaders.
//! It performs AABB-frustum intersection tests on the GPU for efficient
//! culling of large numbers of instances.

use bytemuck::{Pod, Zeroable};

/// Axis-Aligned Bounding Box for culling
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct AABB {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl AABB {
    pub fn new(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Self {
        Self {
            min: [min_x, min_y],
            max: [max_x, max_y],
        }
    }

    pub fn from_points(points: &[[f32; 2]]) -> Self {
        if points.is_empty() {
            return Self::new(0.0, 0.0, 0.0, 0.0);
        }
        let mut min = points[0];
        let mut max = points[0];
        for p in points.iter().skip(1) {
            min[0] = min[0].min(p[0]);
            min[1] = min[1].min(p[1]);
            max[0] = max[0].max(p[0]);
            max[1] = max[1].max(p[1]);
        }
        Self { min, max }
    }

    pub fn center(&self) -> [f32; 2] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
        ]
    }

    pub fn extents(&self) -> [f32; 2] {
        [
            (self.max[0] - self.min[0]) * 0.5,
            (self.max[1] - self.min[1]) * 0.5,
        ]
    }
}

/// View frustum for 2D orthographic projection
/// Represented as 4 planes: left, right, bottom, top
/// Each plane is (a, b, c, d) where ax + by + c = 0, d is unused for 2D
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ViewFrustum {
    pub planes: [[f32; 4]; 4],
}

impl ViewFrustum {
    /// Create frustum from orthographic bounds
    pub fn from_bounds(left: f32, right: f32, bottom: f32, top: f32) -> Self {
        // Plane normals point inward
        Self {
            planes: [
                [1.0, 0.0, -left, 0.0],   // Left plane: x >= left
                [-1.0, 0.0, right, 0.0],  // Right plane: x <= right
                [0.0, 1.0, -bottom, 0.0], // Bottom plane: y >= bottom
                [0.0, -1.0, top, 0.0],    // Top plane: y <= top
            ],
        }
    }

    /// Create frustum from view transform
    pub fn from_view_transform(
        translation: [f32; 2],
        scale: f32,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Self {
        let half_width = (viewport_width / scale) * 0.5;
        let half_height = (viewport_height / scale) * 0.5;

        let left = -translation[0] - half_width;
        let right = -translation[0] + half_width;
        let bottom = -translation[1] - half_height;
        let top = -translation[1] + half_height;

        Self::from_bounds(left, right, bottom, top)
    }

    /// Test if AABB intersects frustum (CPU reference implementation)
    pub fn intersects(&self, aabb: &AABB) -> bool {
        self.planes.iter().all(|plane| {
            let x = if plane[0] >= 0. {
                aabb.max[0]
            } else {
                aabb.min[0]
            };
            let y = if plane[1] >= 0. {
                aabb.max[1]
            } else {
                aabb.min[1]
            };
            x * plane[0] + y * plane[1] + plane[2] >= 0.
        })
    }
}

/// Ordered GPU compaction. The resident source buffers are shared with the
/// direct draw fallback. The renderer never waits on a GPU result.
pub struct GpuCullingSystem {
    pipelines: [wgpu::ComputePipeline; 3],
    aabb_buffer: wgpu::Buffer,
    visibility_buffer: wgpu::Buffer,
    draws: crate::IndirectDrawSystem,
    frustum_uniform: wgpu::Buffer,
    count_uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    bind_group_layout: wgpu::BindGroupLayout,
    max_instances: u32,
    instance_count: u32,
    line_count: u32,
}

impl GpuCullingSystem {
    pub fn capacity_limit(limits: &wgpu::Limits) -> u32 {
        if limits.max_compute_invocations_per_workgroup < 128
            || limits.max_compute_workgroup_size_x < 128
            || limits.max_compute_workgroup_storage_size < 512
            || limits.max_storage_buffers_per_shader_stage < 4
        {
            return 0;
        }
        (limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size)
            / 16)
            .min(
                limits
                    .max_compute_workgroups_per_dimension
                    .saturating_mul(128) as u64,
            ) as u32
    }

    pub fn new(device: &wgpu::Device, max_instances: u32) -> Self {
        let limit = Self::capacity_limit(&device.limits());
        assert!(
            limit > 0,
            "GPU compaction requires compute and four storage bindings"
        );
        let max_instances = max_instances.clamp(1, limit);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Ordered visibility"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/cull.wgsl").into()),
        });
        let entries = [0, 1, 2, 3, 4, 5].map(|binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: if matches!(binding, 3 | 4) {
                    wgpu::BufferBindingType::Uniform
                } else {
                    wgpu::BufferBindingType::Storage {
                        read_only: binding == 0,
                    }
                },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Visibility compute"),
            entries: &entries,
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Visibility compute"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipelines = ["classify", "offsets", "scatter"].map(|stage| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(stage),
                layout: Some(&layout),
                module: &shader,
                entry_point: Some(stage),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        use wgpu::BufferUsages as U;
        let n = max_instances as u64;
        let aabb_buffer = buffer("Primitive bounds", n * 16, U::STORAGE | U::COPY_DST);
        let visibility_buffer = buffer(
            "Visible source indices",
            (n + 1) * 4,
            U::STORAGE | U::COPY_SRC,
        );
        let scratch = buffer("Visibility ranks", (n + n.div_ceil(128)) * 4, U::STORAGE);
        let frustum_uniform = buffer("Frustum", 64, U::UNIFORM | U::COPY_DST);
        let count_uniform = buffer("Visibility counts", 16, U::UNIFORM | U::COPY_DST);
        let draws = crate::IndirectDrawSystem::new(device, 2);
        let buffers = [
            &aabb_buffer,
            &visibility_buffer,
            draws.indirect_buffer(),
            &frustum_uniform,
            &count_uniform,
            &scratch,
        ];
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Visibility compute"),
            layout: &bind_group_layout,
            entries: &std::array::from_fn::<_, 6, _>(|i| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: buffers[i].as_entire_binding(),
            }),
        });
        Self {
            pipelines,
            aabb_buffer,
            visibility_buffer,
            draws,
            frustum_uniform,
            count_uniform,
            bind_group,
            bind_group_layout,
            max_instances,
            instance_count: 0,
            line_count: 0,
        }
    }

    pub fn update_aabbs(&mut self, queue: &wgpu::Queue, aabbs: &[AABB]) -> bool {
        self.update_batches(queue, aabbs, aabbs.len())
    }

    pub(crate) fn update_batches(
        &mut self,
        queue: &wgpu::Queue,
        aabbs: &[AABB],
        lines: usize,
    ) -> bool {
        if aabbs.len() > self.max_instances as usize || lines > aabbs.len() {
            self.instance_count = 0;
            self.reset_indirect(queue, 6);
            return false;
        }
        self.instance_count = aabbs.len() as u32;
        self.line_count = lines as u32;
        if !aabbs.is_empty() {
            queue.write_buffer(&self.aabb_buffer, 0, bytemuck::cast_slice(aabbs));
        }
        queue.write_buffer(
            &self.count_uniform,
            0,
            bytemuck::cast_slice(&[
                self.instance_count,
                self.line_count,
                self.instance_count.div_ceil(128),
                0,
            ]),
        );
        self.reset_indirect(queue, 6);
        true
    }

    pub(crate) fn patch_bound(&self, queue: &wgpu::Queue, index: usize, bound: AABB) {
        if index < self.instance_count as usize {
            queue.write_buffer(
                &self.aabb_buffer,
                (index * 16) as u64,
                bytemuck::bytes_of(&bound),
            );
        }
    }

    pub fn update_frustum(&mut self, queue: &wgpu::Queue, frustum: &ViewFrustum) {
        queue.write_buffer(&self.frustum_uniform, 0, bytemuck::bytes_of(frustum));
    }

    pub fn reset_indirect(&self, queue: &wgpu::Queue, index_count: u32) {
        let args = [crate::DrawIndexedIndirectArgs::new(index_count, 0); 2];
        queue.write_buffer(self.draws.indirect_buffer(), 0, bytemuck::cast_slice(&args));
    }

    pub fn cull(&self, encoder: &mut wgpu::CommandEncoder) {
        let groups = self.instance_count.div_ceil(128);
        if groups == 0 {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Ordered culling"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &self.bind_group, &[]);
        for (pipeline, count) in self.pipelines.iter().zip([groups, 1, groups]) {
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(count, 1, 1);
        }
    }

    pub(crate) fn draws(&self) -> &crate::IndirectDrawSystem {
        &self.draws
    }
    pub fn indirect_buffer(&self) -> &wgpu::Buffer {
        self.draws.indirect_buffer()
    }
    /// First word is the visible line count. Remaining words are compacted
    /// local line indices followed by compacted local circle indices.
    pub fn visibility_buffer(&self) -> &wgpu::Buffer {
        &self.visibility_buffer
    }
    pub fn instance_count(&self) -> u32 {
        self.instance_count
    }
    pub fn max_instances(&self) -> u32 {
        self.max_instances
    }
    pub fn bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        &self.bind_group_layout
    }
}

/// CPU-based frustum culling for reference/fallback
pub fn cpu_cull(frustum: &ViewFrustum, aabbs: &[AABB]) -> Vec<bool> {
    aabbs.iter().map(|aabb| frustum.intersects(aabb)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aabb_creation() {
        let aabb = AABB::new(0.0, 0.0, 10.0, 10.0);
        assert_eq!(aabb.center(), [5.0, 5.0]);
        assert_eq!(aabb.extents(), [5.0, 5.0]);
    }

    #[test]
    fn test_frustum_intersection() {
        let frustum = ViewFrustum::from_bounds(-10.0, 10.0, -10.0, 10.0);

        // AABB inside frustum
        let inside = AABB::new(0.0, 0.0, 5.0, 5.0);
        assert!(frustum.intersects(&inside));

        // AABB outside frustum
        let outside = AABB::new(20.0, 20.0, 30.0, 30.0);
        assert!(!frustum.intersects(&outside));

        // AABB partially inside
        let partial = AABB::new(5.0, 5.0, 15.0, 15.0);
        assert!(frustum.intersects(&partial));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod readback {
    use super::*;

    #[tokio::test]
    #[ignore = "requires WebGPU-compatible native backend"]
    async fn stable_compaction_across_types_and_capacity() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        eprintln!("testing {:?}", adapter.get_info().name);
        let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
        let n = 100_003;
        let mut culling = GpuCullingSystem::new(&device, n);
        let mut aabbs = vec![AABB::new(20., 20., 24., 24.); n as usize];
        let lines = 64_009;
        let hits = [
            2,
            127,
            128,
            2099,
            61_234,
            lines - 1,
            lines + 3,
            99_999,
            n as usize - 1,
        ];
        for &i in &hits {
            aabbs[i] = AABB::new(10., -1., 11., 1.);
        }
        assert!(culling.update_batches(&queue, &aabbs, lines));
        let read = |system: &mut GpuCullingSystem, frustum: ViewFrustum, count: usize| {
            let bytes = (40 + (count + 1) * 4) as u64;
            let output = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Readback"),
                size: bytes,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            system.update_frustum(&queue, &frustum);
            let mut encoder = device.create_command_encoder(&Default::default());
            system.cull(&mut encoder);
            encoder.copy_buffer_to_buffer(system.indirect_buffer(), 0, &output, 0, 40);
            encoder.copy_buffer_to_buffer(system.visibility_buffer(), 0, &output, 40, bytes - 40);
            queue.submit([encoder.finish()]);
            output
                .slice(..)
                .map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            bytemuck::cast_slice::<_, u32>(&output.slice(..).get_mapped_range()).to_vec()
        };
        let view = ViewFrustum::from_bounds(-10., 10., -10., 10.);
        let result = read(&mut culling, view, hits.len());
        assert_eq!(result[..11], [6, 6, 0, 0, 0, 6, 3, 0, 0, 0, 6]);
        assert_eq!(
            result[11..],
            [2, 127, 128, 2099, 61234, 64008, 3, 35990, 35993]
        );
        let all = read(
            &mut culling,
            ViewFrustum::from_bounds(-50., 50., -50., 50.),
            n as usize,
        );
        assert_eq!((all[1], all[6]), (lines as u32, n - lines as u32));
        assert!(
            all[11..]
                .iter()
                .copied()
                .eq((0..lines as u32).chain(0..n - lines as u32))
        );
        let none = read(
            &mut culling,
            ViewFrustum::from_bounds(-10., -5., -10., -5.),
            0,
        );
        assert_eq!((none[1], none[6], none[10]), (0, 0, 0));
        assert!(culling.update_batches(&queue, &aabbs[..129], 0));
        let circles = read(&mut culling, view, 3);
        assert_eq!((circles[1], circles[6], circles[10]), (0, 3, 0));
        assert_eq!(circles[11..], [2, 127, 128]);
        aabbs.push(aabbs[0]);
        assert!(!culling.update_aabbs(&queue, &aabbs));
        let overflow = read(&mut culling, view, 0);
        assert_eq!((overflow[1], overflow[6]), (0, 0));
        let _ = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Bounded curve tessellation"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("shaders/tessellation_compute.wgsl").into(),
            ),
        });
    }
}
