use wgpu::util::DeviceExt;
use crate::vertex::{QuadVertex, LineInstance, CircleInstance};

/// Manages vertex and index buffers for efficient rendering
pub struct BufferManager {
    // Shared quad vertex buffer for instanced rendering
    quad_vertex_buffer: Option<wgpu::Buffer>,
    quad_index_buffer: Option<wgpu::Buffer>,
    
    // Instance buffers for different geometry types
    line_instance_buffer: Option<wgpu::Buffer>,
    circle_instance_buffer: Option<wgpu::Buffer>,
    
    // Buffer capacities
    line_instance_capacity: usize,
    circle_instance_capacity: usize,
    
    // Instance counts for rendering
    line_instance_count: usize,
    circle_instance_count: usize,
}

impl BufferManager {
    /// Create a new buffer manager
    pub fn new() -> Self {
        Self {
            quad_vertex_buffer: None,
            quad_index_buffer: None,
            line_instance_buffer: None,
            circle_instance_buffer: None,
            line_instance_capacity: 0,
            circle_instance_capacity: 0,
            line_instance_count: 0,
            circle_instance_count: 0,
        }
    }

    /// Initialize shared quad buffers
    pub fn init_quad_buffers(&mut self, device: &wgpu::Device) {
        let quad_vertices = QuadVertex::quad_vertices();
        let quad_indices = QuadVertex::quad_indices();

        self.quad_vertex_buffer = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Quad Vertex Buffer"),
            contents: bytemuck::cast_slice(&quad_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        }));

        self.quad_index_buffer = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Quad Index Buffer"),
            contents: bytemuck::cast_slice(&quad_indices),
            usage: wgpu::BufferUsages::INDEX,
        }));
    }

    /// Update line instance buffer
    pub fn update_line_instances(&mut self, device: &wgpu::Device, instances: &[LineInstance]) {
        self.line_instance_count = instances.len();
        
        if !instances.is_empty() {
            self.line_instance_buffer = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Line Instance Buffer"),
                contents: bytemuck::cast_slice(instances),
                usage: wgpu::BufferUsages::VERTEX,
            }));
            self.line_instance_capacity = instances.len();
        }
    }

    /// Update circle instance buffer
    pub fn update_circle_instances(&mut self, device: &wgpu::Device, instances: &[CircleInstance]) {
        self.circle_instance_count = instances.len();
        
        if !instances.is_empty() {
            self.circle_instance_buffer = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Circle Instance Buffer"),
                contents: bytemuck::cast_slice(instances),
                usage: wgpu::BufferUsages::VERTEX,
            }));
            self.circle_instance_capacity = instances.len();
        }
    }

    /// Get quad vertex buffer reference
    pub fn quad_vertex_buffer(&self) -> Option<&wgpu::Buffer> {
        self.quad_vertex_buffer.as_ref()
    }

    /// Get quad index buffer reference
    pub fn quad_index_buffer(&self) -> Option<&wgpu::Buffer> {
        self.quad_index_buffer.as_ref()
    }

    /// Get line instance buffer reference
    pub fn line_instance_buffer(&self) -> Option<&wgpu::Buffer> {
        self.line_instance_buffer.as_ref()
    }

    /// Get circle instance buffer reference
    pub fn circle_instance_buffer(&self) -> Option<&wgpu::Buffer> {
        self.circle_instance_buffer.as_ref()
    }

    /// Get line instance count
    pub fn line_instance_count(&self) -> usize {
        self.line_instance_count
    }

    /// Get circle instance count
    pub fn circle_instance_count(&self) -> usize {
        self.circle_instance_count
    }

    /// Clear all buffers
    pub fn clear(&mut self) {
        self.line_instance_buffer = None;
        self.circle_instance_buffer = None;
        self.line_instance_count = 0;
        self.circle_instance_count = 0;
    }
}

