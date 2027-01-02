//! GPU tessellation system
//!
//! This module implements GPU-side tessellation of arcs and curves
//! using compute shaders for parallel geometry generation.

use bytemuck::{Pod, Zeroable};

/// Arc parameters for GPU tessellation
/// 16-byte aligned for optimal GPU access
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ArcParams {
    pub center: [f32; 2],
    pub radius: f32,
    pub start_angle: f32,
    pub end_angle: f32,
    pub color: u32, // Packed RGBA8
    pub width: f32,
    pub _padding: f32,
}

impl ArcParams {
    pub fn new(
        center: [f32; 2],
        radius: f32,
        start_angle: f32,
        end_angle: f32,
        color: [f32; 4],
        width: f32,
    ) -> Self {
        Self {
            center,
            radius,
            start_angle,
            end_angle,
            color: pack_rgba8(color),
            width,
            _padding: 0.0,
        }
    }
}

/// Tessellation configuration
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct TessellationConfig {
    /// Base number of segments per full circle
    pub base_segments: u32,
    /// Minimum segments per arc
    pub min_segments: u32,
    /// Maximum segments per arc
    pub max_segments: u32,
    /// Current zoom level for adaptive tessellation
    pub zoom_level: f32,
}

impl Default for TessellationConfig {
    fn default() -> Self {
        Self {
            base_segments: 32,
            min_segments: 4,
            max_segments: 64,
            zoom_level: 1.0,
        }
    }
}

/// GPU tessellation system for arcs and curves
pub struct GpuTessellationSystem {
    /// Compute pipeline for arc tessellation
    arc_tessellate_pipeline: wgpu::ComputePipeline,
    /// Arc parameters buffer
    arc_params_buffer: wgpu::Buffer,
    /// Output line instances buffer
    line_output_buffer: wgpu::Buffer,
    /// Tessellation config uniform
    config_uniform: wgpu::Buffer,
    /// Count uniform (number of arcs)
    count_uniform: wgpu::Buffer,
    /// Bind group
    bind_group: wgpu::BindGroup,
    /// Bind group layout
    bind_group_layout: wgpu::BindGroupLayout,
    /// Maximum number of arcs
    max_arcs: u32,
    /// Maximum segments per arc
    max_segments_per_arc: u32,
    /// Current arc count
    arc_count: u32,
}

impl GpuTessellationSystem {
    /// Create a new GPU tessellation system
    pub fn new(device: &wgpu::Device, max_arcs: u32, max_segments_per_arc: u32) -> Self {
        let limits = device.limits();
        let bytes = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        let lines = (bytes / size_of::<crate::LineInstance>() as u64).min(u32::MAX as u64) as u32;
        assert!(lines >= 4, "GPU arc tessellation requires compute storage");
        let max_segments_per_arc = max_segments_per_arc.clamp(4, lines);
        let max_arcs = max_arcs.min(lines / max_segments_per_arc).min(
            limits
                .max_compute_workgroups_per_dimension
                .saturating_mul(64),
        );
        // Create shader module
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Arc Tessellation Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/tessellate_arc.wgsl").into()),
        });

        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Tessellation Bind Group Layout"),
            entries: &[
                // Arc params buffer (read-only storage)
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
                // Line output buffer (read-write storage)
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
                // Config uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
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
                    binding: 3,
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
            label: Some("Tessellation Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        // Create compute pipeline
        let arc_tessellate_pipeline =
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Arc Tessellation Pipeline"),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });

        // Create buffers
        let arc_params_size = (max_arcs as usize * std::mem::size_of::<ArcParams>()) as u64;
        let arc_params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Arc Params Buffer"),
            size: arc_params_size.max(32),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Output: each arc produces up to max_segments_per_arc line segments
        let line_output_size = (max_arcs as usize
            * max_segments_per_arc as usize
            * std::mem::size_of::<crate::vertex::LineInstance>())
            as u64;
        let line_output_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Tessellation Line Output Buffer"),
            size: line_output_size.max(std::mem::size_of::<crate::vertex::LineInstance>() as u64),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        let config_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Tessellation Config Uniform"),
            size: std::mem::size_of::<TessellationConfig>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let count_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Arc Count Uniform"),
            size: 16, // Aligned to 16 bytes
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create bind group
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Tessellation Bind Group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: arc_params_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: line_output_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: config_uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: count_uniform.as_entire_binding(),
                },
            ],
        });

        Self {
            arc_tessellate_pipeline,
            arc_params_buffer,
            line_output_buffer,
            config_uniform,
            count_uniform,
            bind_group,
            bind_group_layout,
            max_arcs,
            max_segments_per_arc,
            arc_count: 0,
        }
    }

    /// Upload arc parameters
    pub fn update_arcs(&mut self, queue: &wgpu::Queue, arcs: &[ArcParams]) -> bool {
        if arcs.len() > self.max_arcs as usize {
            self.arc_count = 0;
            return false;
        }
        self.arc_count = arcs.len() as u32;
        if !arcs.is_empty() {
            queue.write_buffer(&self.arc_params_buffer, 0, bytemuck::cast_slice(arcs));
        }
        // Update count uniform
        let count_data = [self.arc_count, self.max_segments_per_arc, 0u32, 0u32];
        queue.write_buffer(&self.count_uniform, 0, bytemuck::cast_slice(&count_data));
        true
    }

    /// Update tessellation config based on zoom level
    pub fn update_config(&mut self, queue: &wgpu::Queue, zoom_level: f32) {
        let config = TessellationConfig {
            base_segments: 32,
            min_segments: 4,
            max_segments: self.max_segments_per_arc,
            zoom_level,
        };
        queue.write_buffer(&self.config_uniform, 0, bytemuck::bytes_of(&config));
    }

    /// Execute tessellation compute pass
    pub fn tessellate(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.arc_count == 0 {
            return;
        }
        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Arc Tessellation Pass"),
            timestamp_writes: None,
        });

        compute_pass.set_pipeline(&self.arc_tessellate_pipeline);
        compute_pass.set_bind_group(0, &self.bind_group, &[]);

        // One workgroup per arc
        let workgroup_count = self.arc_count.div_ceil(64);
        compute_pass.dispatch_workgroups(workgroup_count, 1, 1);
    }

    /// Get output line buffer for rendering
    pub fn line_buffer(&self) -> &wgpu::Buffer {
        &self.line_output_buffer
    }

    /// Get current arc count
    pub fn arc_count(&self) -> u32 {
        self.arc_count
    }

    /// Get maximum output line count
    pub fn max_output_lines(&self) -> u32 {
        self.max_arcs * self.max_segments_per_arc
    }

    /// Get bind group layout for creating compatible bind groups
    pub fn bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        &self.bind_group_layout
    }
}

/// Pack RGBA color to u32
pub fn pack_rgba8(color: [f32; 4]) -> u32 {
    let r = (color[0].clamp(0.0, 1.0) * 255.0) as u32;
    let g = (color[1].clamp(0.0, 1.0) * 255.0) as u32;
    let b = (color[2].clamp(0.0, 1.0) * 255.0) as u32;
    let a = (color[3].clamp(0.0, 1.0) * 255.0) as u32;
    (a << 24) | (b << 16) | (g << 8) | r
}

/// Unpack u32 to RGBA color
pub fn unpack_rgba8(packed: u32) -> (u8, u8, u8, u8) {
    let r = (packed & 0xFF) as u8;
    let g = ((packed >> 8) & 0xFF) as u8;
    let b = ((packed >> 16) & 0xFF) as u8;
    let a = ((packed >> 24) & 0xFF) as u8;
    (r, g, b, a)
}

/// Calculate adaptive segment count based on arc parameters and zoom
pub fn calculate_segments(
    radius: f32,
    sweep_angle: f32,
    zoom_level: f32,
    config: &TessellationConfig,
) -> u32 {
    // Base segments proportional to sweep angle
    let angle_factor = sweep_angle.abs() / (2.0 * std::f32::consts::PI);
    let base = (config.base_segments as f32 * angle_factor) as u32;

    // Adjust for zoom level - more segments when zoomed in
    let zoom_factor = (zoom_level * radius).sqrt().clamp(0.5, 2.0);
    let adjusted = (base as f32 * zoom_factor) as u32;

    adjusted.clamp(config.min_segments, config.max_segments)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_packing() {
        let color = [1.0, 0.5, 0.25, 1.0];
        let packed = pack_rgba8(color);
        let (r, g, b, a) = unpack_rgba8(packed);
        assert_eq!(r, 255);
        assert_eq!(g, 127); // 0.5 * 255 ≈ 127
        assert_eq!(b, 63); // 0.25 * 255 ≈ 63
        assert_eq!(a, 255);
    }

    #[test]
    fn test_segment_calculation() {
        let config = TessellationConfig::default();

        // Full circle at zoom 1.0
        let segs = calculate_segments(10.0, 2.0 * std::f32::consts::PI, 1.0, &config);
        assert!(segs >= config.min_segments);
        assert!(segs <= config.max_segments);

        // Quarter arc
        let segs_quarter = calculate_segments(10.0, std::f32::consts::PI / 2.0, 1.0, &config);
        assert!(segs_quarter < segs);
    }
}
