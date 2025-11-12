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

    /// Update line instance buffer with optimized allocation strategy
    pub fn update_line_instances(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, instances: &[LineInstance]) {
        self.line_instance_count = instances.len();
        
        if instances.is_empty() {
            return;
        }
        
        // Use growth factor of 1.5x to reduce reallocations
        let required_capacity = instances.len();
        let needs_realloc = self.line_instance_capacity < required_capacity;
        
        if needs_realloc {
            // Allocate with 50% extra capacity for future growth
            let new_capacity = (required_capacity as f32 * 1.5) as usize;
            let buffer_size = (new_capacity * std::mem::size_of::<LineInstance>()) as u64;
            
            self.line_instance_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Line Instance Buffer"),
                size: buffer_size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.line_instance_capacity = new_capacity;
        }
        
        // Write data to buffer (this is efficient even for large buffers)
        if let Some(buffer) = &self.line_instance_buffer {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(instances));
        }
    }

    /// Update circle instance buffer with optimized allocation strategy
    pub fn update_circle_instances(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, instances: &[CircleInstance]) {
        self.circle_instance_count = instances.len();
        
        if instances.is_empty() {
            return;
        }
        
        // Use growth factor of 1.5x to reduce reallocations
        let required_capacity = instances.len();
        let needs_realloc = self.circle_instance_capacity < required_capacity;
        
        if needs_realloc {
            // Allocate with 50% extra capacity for future growth
            let new_capacity = (required_capacity as f32 * 1.5) as usize;
            let buffer_size = (new_capacity * std::mem::size_of::<CircleInstance>()) as u64;
            
            self.circle_instance_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Circle Instance Buffer"),
                size: buffer_size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.circle_instance_capacity = new_capacity;
        }
        
        // Write data to buffer
        if let Some(buffer) = &self.circle_instance_buffer {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(instances));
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

