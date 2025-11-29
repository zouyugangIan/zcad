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
        let center = aabb.center();
        let extents = aabb.extents();

        for plane in &self.planes {
            let normal = [plane[0], plane[1]];
            let d = plane[2];

            // Distance from center to plane
            let dist = normal[0] * center[0] + normal[1] * center[1] + d;
            
            // Projected radius
            let radius = extents[0] * normal[0].abs() + extents[1] * normal[1].abs();

            // If center is outside plane by more than radius, AABB is outside
            if dist < -radius {
                return false;
            }
        }
        true
    }
}

/// GPU-driven culling system using compute shaders
pub struct GpuCullingSystem {
    /// Compute pipeline for frustum culling
    cull_pipeline: wgpu::ComputePipeline,
    /// AABB buffer (read-only, all instance bounds)
    aabb_buffer: wgpu::Buffer,
    /// Visibility output buffer (write, 1 u32 per instance: 0 or 1)
    visibility_buffer: wgpu::Buffer,
    /// Indirect draw command buffer (write)
    indirect_buffer: wgpu::Buffer,
    /// View frustum uniform buffer
    frustum_uniform: wgpu::Buffer,
    /// Instance count uniform buffer
    count_uniform: wgpu::Buffer,
    /// Bind group for compute shader
    bind_group: wgpu::BindGroup,
    /// Bind group layout
    bind_group_layout: wgpu::BindGroupLayout,
    /// Maximum number of instances
    max_instances: u32,
    /// Current number of instances
    instance_count: u32,
}


impl GpuCullingSystem {
    /// Create a new GPU culling system
    pub fn new(device: &wgpu::Device, max_instances: u32) -> Self {
        // Create shader module
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Frustum Cull Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/cull.wgsl").into()),
        });

        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Cull Bind Group Layout"),
            entries: &[
                // AABB buffer (read-only storage)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Visibility buffer (read-write storage)
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Indirect draw buffer (read-write storage)
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Frustum uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Count uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Cull Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        // Create compute pipeline
        let cull_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Frustum Cull Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        // Create buffers
        let aabb_buffer_size = (max_instances as usize * std::mem::size_of::<AABB>()) as u64;
        let aabb_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("AABB Buffer"),
            size: aabb_buffer_size.max(16), // Minimum 16 bytes
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let visibility_buffer_size = (max_instances as usize * std::mem::size_of::<u32>()) as u64;
        let visibility_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Visibility Buffer"),
            size: visibility_buffer_size.max(16),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        // Indirect draw buffer: DrawIndexedIndirectArgs (5 u32s = 20 bytes)
        let indirect_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Indirect Draw Buffer"),
            size: 20,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let frustum_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Frustum Uniform"),
            size: std::mem::size_of::<ViewFrustum>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let count_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Count Uniform"),
            size: 16, // Aligned to 16 bytes
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create bind group
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Cull Bind Group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: aabb_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: visibility_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: indirect_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: frustum_uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: count_uniform.as_entire_binding(),
                },
            ],
        });

        Self {
            cull_pipeline,
            aabb_buffer,
            visibility_buffer,
            indirect_buffer,
            frustum_uniform,
            count_uniform,
            bind_group,
            bind_group_layout,
            max_instances,
            instance_count: 0,
        }
    }

    /// Update AABB data for all instances
    pub fn update_aabbs(&mut self, queue: &wgpu::Queue, aabbs: &[AABB]) {
        self.instance_count = aabbs.len() as u32;
        if !aabbs.is_empty() {
            queue.write_buffer(&self.aabb_buffer, 0, bytemuck::cast_slice(aabbs));
        }
        // Update count uniform
        let count_data = [self.instance_count, 0u32, 0u32, 0u32]; // Padded to 16 bytes
        queue.write_buffer(&self.count_uniform, 0, bytemuck::cast_slice(&count_data));
    }

    /// Update view frustum planes
    pub fn update_frustum(&mut self, queue: &wgpu::Queue, frustum: &ViewFrustum) {
        queue.write_buffer(&self.frustum_uniform, 0, bytemuck::bytes_of(frustum));
    }

    /// Reset indirect draw buffer before culling
    pub fn reset_indirect(&self, queue: &wgpu::Queue, index_count: u32) {
        // DrawIndexedIndirectArgs: index_count, instance_count, first_index, base_vertex, first_instance
        let args = [index_count, 0u32, 0u32, 0i32 as u32, 0u32];
        queue.write_buffer(&self.indirect_buffer, 0, bytemuck::cast_slice(&args));
    }

    /// Execute culling compute pass
    pub fn cull(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Frustum Cull Pass"),
            timestamp_writes: None,
        });

        compute_pass.set_pipeline(&self.cull_pipeline);
        compute_pass.set_bind_group(0, &self.bind_group, &[]);

        // Dispatch workgroups (64 threads per workgroup)
        let workgroup_count = (self.instance_count + 63) / 64;
        compute_pass.dispatch_workgroups(workgroup_count, 1, 1);
    }

    /// Get indirect draw buffer for rendering
    pub fn indirect_buffer(&self) -> &wgpu::Buffer {
        &self.indirect_buffer
    }

    /// Get visibility buffer for reading results
    pub fn visibility_buffer(&self) -> &wgpu::Buffer {
        &self.visibility_buffer
    }

    /// Get current instance count
    pub fn instance_count(&self) -> u32 {
        self.instance_count
    }

    /// Get maximum instances capacity
    pub fn max_instances(&self) -> u32 {
        self.max_instances
    }

    /// Get bind group layout for creating compatible bind groups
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
