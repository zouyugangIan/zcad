use crate::vertex::{CircleInstance, LineInstance, QuadVertex, TriangleInstance};
use wgpu::util::DeviceExt;

/// Manages vertex and index buffers for efficient rendering
pub struct BufferManager {
    // Shared quad vertex buffer for instanced rendering
    quad_vertex_buffer: Option<wgpu::Buffer>,
    quad_index_buffer: Option<wgpu::Buffer>,

    // Instance buffers for different geometry types
    line_instance_buffer: Option<wgpu::Buffer>,
    circle_instance_buffer: Option<wgpu::Buffer>,
    triangle_instance_buffer: Option<wgpu::Buffer>,

    // Buffer capacities
    line_instance_capacity: usize,
    circle_instance_capacity: usize,
    triangle_instance_capacity: usize,

    // Instance counts for rendering
    line_instance_count: usize,
    circle_instance_count: usize,
    triangle_instance_count: usize,

    // Data hashes to detect changes and avoid redundant GPU writes
    line_data_hash: Option<u64>,
    circle_data_hash: Option<u64>,
    triangle_data_hash: Option<u64>,

    // Generation counters for cache-correctness checks
    line_generation: u64,
    circle_generation: u64,
    triangle_generation: u64,
}

fn instance_usage(device: &wgpu::Device) -> wgpu::BufferUsages {
    let mut usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
    if crate::GpuCullingSystem::capacity_limit(&device.limits()) > 0 {
        usage |= wgpu::BufferUsages::STORAGE;
    }
    usage
}

impl BufferManager {
    /// Create a new buffer manager
    pub fn new() -> Self {
        Self {
            quad_vertex_buffer: None,
            quad_index_buffer: None,
            line_instance_buffer: None,
            circle_instance_buffer: None,
            triangle_instance_buffer: None,
            line_instance_capacity: 0,
            circle_instance_capacity: 0,
            triangle_instance_capacity: 0,
            line_instance_count: 0,
            circle_instance_count: 0,
            triangle_instance_count: 0,
            line_data_hash: None,
            circle_data_hash: None,
            triangle_data_hash: None,
            line_generation: 0,
            circle_generation: 0,
            triangle_generation: 0,
        }
    }

    pub(crate) fn staging(
        &self,
        device: &wgpu::Device,
        lines: usize,
        circles: usize,
        triangles: usize,
    ) -> Result<Self, &'static str> {
        let allocate = |count: usize, stride: usize| {
            let size = count
                .max(1)
                .checked_mul(stride)
                .ok_or("Drawing buffer overflow")? as u64;
            if size > device.limits().max_buffer_size {
                return Err("Drawing exceeds this device's buffer limit");
            }
            Ok(Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Opening drawing"),
                size,
                usage: instance_usage(device),
                mapped_at_creation: false,
            })))
        };
        Ok(Self {
            quad_vertex_buffer: self.quad_vertex_buffer.clone(),
            quad_index_buffer: self.quad_index_buffer.clone(),
            line_instance_buffer: allocate(lines, size_of::<LineInstance>())?,
            circle_instance_buffer: allocate(circles, size_of::<CircleInstance>())?,
            triangle_instance_buffer: allocate(triangles, size_of::<TriangleInstance>())?,
            line_instance_capacity: lines,
            line_instance_count: lines,
            circle_instance_capacity: circles,
            circle_instance_count: circles,
            triangle_instance_capacity: triangles,
            triangle_instance_count: triangles,
            ..Self::new()
        })
    }

    pub(crate) fn advance_from(&mut self, previous: &Self) {
        self.line_generation = previous.line_generation.wrapping_add(1);
        self.circle_generation = previous.circle_generation.wrapping_add(1);
        self.triangle_generation = previous.triangle_generation.wrapping_add(1);
    }

    /// Compute a content hash for instance data to detect changes.
    ///
    /// Selection highlighting in compatibility mode mutates only a subset of
    /// per-instance color fields. A sampled hash can miss those interior byte
    /// changes and incorrectly skip the GPU upload, so correctness wins over a
    /// marginal CPU optimization here.
    #[inline]
    fn compute_hash(data: &[u8]) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        data.len().hash(&mut hasher);
        hasher.write(data);
        hasher.finish()
    }

    /// Initialize shared quad buffers
    pub fn init_quad_buffers(&mut self, device: &wgpu::Device) {
        let quad_vertices = QuadVertex::quad_vertices();
        let quad_indices = QuadVertex::quad_indices();

        self.quad_vertex_buffer = Some(device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("Quad Vertex Buffer"),
                contents: bytemuck::cast_slice(&quad_vertices),
                usage: wgpu::BufferUsages::VERTEX,
            },
        ));

        self.quad_index_buffer = Some(device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("Quad Index Buffer"),
                contents: bytemuck::cast_slice(&quad_indices),
                usage: wgpu::BufferUsages::INDEX,
            },
        ));
    }

    /// Update line instance buffer with optimized allocation strategy
    /// Returns true if buffer was actually updated, false if skipped (no change)
    pub fn update_line_instances(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        instances: &[LineInstance],
    ) -> bool {
        self.line_instance_count = instances.len();

        // Compute hash to detect changes
        let data_bytes = bytemuck::cast_slice::<LineInstance, u8>(instances);
        let new_hash = Some(Self::compute_hash(data_bytes));

        // Skip GPU write if data hasn't changed
        if new_hash == self.line_data_hash && self.line_instance_buffer.is_some() {
            return false;
        }

        // Ensure buffer exists
        if self.line_instance_buffer.is_none() {
            let min_capacity = 1.max(instances.len());
            let buffer_size = (min_capacity * std::mem::size_of::<LineInstance>()) as u64;
            self.line_instance_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Line Instance Buffer"),
                size: buffer_size,
                usage: instance_usage(device),
                mapped_at_creation: false,
            }));
            self.line_instance_capacity = min_capacity;
        }

        if instances.is_empty() {
            self.line_data_hash = new_hash;
            self.line_generation = self.line_generation.wrapping_add(1);
            return true;
        }

        // Reallocate if needed
        let required_capacity = instances.len();
        if self.line_instance_capacity < required_capacity {
            let new_capacity = (required_capacity as f32 * 1.5) as usize;
            let buffer_size = (new_capacity * std::mem::size_of::<LineInstance>()) as u64;
            self.line_instance_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Line Instance Buffer"),
                size: buffer_size,
                usage: instance_usage(device),
                mapped_at_creation: false,
            }));
            self.line_instance_capacity = new_capacity;
        }

        // Write data to buffer
        if let Some(buffer) = &self.line_instance_buffer {
            queue.write_buffer(buffer, 0, data_bytes);
        }

        self.line_data_hash = new_hash;
        self.line_generation = self.line_generation.wrapping_add(1);
        true
    }

    /// Update circle instance buffer with optimized allocation strategy
    /// Returns true if buffer was actually updated, false if skipped (no change)
    pub fn update_circle_instances(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        instances: &[CircleInstance],
    ) -> bool {
        self.circle_instance_count = instances.len();

        // Compute hash to detect changes
        let data_bytes = bytemuck::cast_slice::<CircleInstance, u8>(instances);
        let new_hash = Some(Self::compute_hash(data_bytes));

        // Skip GPU write if data hasn't changed
        if new_hash == self.circle_data_hash && self.circle_instance_buffer.is_some() {
            return false;
        }

        if self.circle_instance_buffer.is_none() {
            let min_capacity = 1.max(instances.len());
            let buffer_size = (min_capacity * std::mem::size_of::<CircleInstance>()) as u64;
            self.circle_instance_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Circle Instance Buffer"),
                size: buffer_size,
                usage: instance_usage(device),
                mapped_at_creation: false,
            }));
            self.circle_instance_capacity = min_capacity;
        }

        if instances.is_empty() {
            self.circle_data_hash = new_hash;
            self.circle_generation = self.circle_generation.wrapping_add(1);
            return true;
        }

        let required_capacity = instances.len();
        if self.circle_instance_capacity < required_capacity {
            let new_capacity = (required_capacity as f32 * 1.5) as usize;
            let buffer_size = (new_capacity * std::mem::size_of::<CircleInstance>()) as u64;
            self.circle_instance_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Circle Instance Buffer"),
                size: buffer_size,
                usage: instance_usage(device),
                mapped_at_creation: false,
            }));
            self.circle_instance_capacity = new_capacity;
        }

        if let Some(buffer) = &self.circle_instance_buffer {
            queue.write_buffer(buffer, 0, data_bytes);
        }

        self.circle_data_hash = new_hash;
        self.circle_generation = self.circle_generation.wrapping_add(1);
        true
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

    /// Update triangle instance buffer for filled geometry (hatches, arrows)
    /// Returns true if buffer was actually updated
    pub fn update_triangle_instances(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        instances: &[TriangleInstance],
    ) -> bool {
        self.triangle_instance_count = instances.len();

        // Compute hash to detect changes
        let data_bytes = bytemuck::cast_slice::<TriangleInstance, u8>(instances);
        let new_hash = Some(Self::compute_hash(data_bytes));

        // Skip GPU write if data hasn't changed
        if new_hash == self.triangle_data_hash && self.triangle_instance_buffer.is_some() {
            return false;
        }

        if self.triangle_instance_buffer.is_none() {
            let min_capacity = 1.max(instances.len());
            let buffer_size = (min_capacity * std::mem::size_of::<TriangleInstance>()) as u64;
            self.triangle_instance_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Triangle Instance Buffer"),
                size: buffer_size,
                usage: instance_usage(device),
                mapped_at_creation: false,
            }));
            self.triangle_instance_capacity = min_capacity;
        }

        if instances.is_empty() {
            self.triangle_data_hash = new_hash;
            self.triangle_generation = self.triangle_generation.wrapping_add(1);
            return true;
        }

        let required_capacity = instances.len();
        if self.triangle_instance_capacity < required_capacity {
            let new_capacity = (required_capacity as f32 * 1.5) as usize;
            let buffer_size = (new_capacity * std::mem::size_of::<TriangleInstance>()) as u64;
            self.triangle_instance_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Triangle Instance Buffer"),
                size: buffer_size,
                usage: instance_usage(device),
                mapped_at_creation: false,
            }));
            self.triangle_instance_capacity = new_capacity;
        }

        if let Some(buffer) = &self.triangle_instance_buffer {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(instances));
        }

        self.triangle_data_hash = new_hash;
        self.triangle_generation = self.triangle_generation.wrapping_add(1);
        true
    }

    /// Get triangle instance buffer reference
    pub fn triangle_instance_buffer(&self) -> Option<&wgpu::Buffer> {
        self.triangle_instance_buffer.as_ref()
    }

    /// Get triangle instance count
    pub fn triangle_instance_count(&self) -> usize {
        self.triangle_instance_count
    }

    pub fn line_generation(&self) -> u64 {
        self.line_generation
    }

    pub fn circle_generation(&self) -> u64 {
        self.circle_generation
    }

    pub fn triangle_generation(&self) -> u64 {
        self.triangle_generation
    }

    pub fn combined_generation(&self) -> u64 {
        self.line_generation
            .wrapping_add(self.circle_generation)
            .wrapping_add(self.triangle_generation)
    }

    pub(crate) fn invalidate_instance_data(&mut self) {
        self.line_data_hash = None;
        self.circle_data_hash = None;
        self.triangle_data_hash = None;
    }

    /// In-place writes keep buffer identity. The old whole-buffer digest
    /// must never suppress a later undo that recreates the original bytes.
    pub(crate) fn patched(&mut self, lines: bool, circles: bool, triangles: bool) {
        if lines {
            self.line_data_hash = None;
            self.line_generation = self.line_generation.wrapping_add(1);
        }
        if circles {
            self.circle_data_hash = None;
            self.circle_generation = self.circle_generation.wrapping_add(1);
        }
        if triangles {
            self.triangle_data_hash = None;
            self.triangle_generation = self.triangle_generation.wrapping_add(1);
        }
    }

    /// Clear all buffers
    pub fn clear(&mut self) {
        self.line_instance_buffer = None;
        self.circle_instance_buffer = None;
        self.triangle_instance_buffer = None;
        self.line_instance_count = 0;
        self.circle_instance_count = 0;
        self.triangle_instance_count = 0;
        self.line_generation = self.line_generation.wrapping_add(1);
        self.circle_generation = self.circle_generation.wrapping_add(1);
        self.triangle_generation = self.triangle_generation.wrapping_add(1);
    }
}

/// Buffer statistics for debugging and monitoring
#[derive(Debug, Clone, Default)]
pub struct BufferStats {
    pub line_instance_count: usize,
    pub line_instance_capacity: usize,
    pub circle_instance_count: usize,
    pub circle_instance_capacity: usize,
    pub line_buffer_size_bytes: usize,
    pub circle_buffer_size_bytes: usize,
}

impl BufferStats {
    /// Calculate memory utilization percentage
    pub fn line_utilization(&self) -> f32 {
        if self.line_instance_capacity == 0 {
            0.0
        } else {
            self.line_instance_count as f32 / self.line_instance_capacity as f32 * 100.0
        }
    }

    pub fn circle_utilization(&self) -> f32 {
        if self.circle_instance_capacity == 0 {
            0.0
        } else {
            self.circle_instance_count as f32 / self.circle_instance_capacity as f32 * 100.0
        }
    }

    /// Total GPU memory used by instance buffers
    pub fn total_memory_bytes(&self) -> usize {
        self.line_buffer_size_bytes + self.circle_buffer_size_bytes
    }
}

// ============================================================================
// Instance Buffer Pool for Efficient Memory Management
// **Requirements: 6.1**
// ============================================================================

/// Size class for buffer pooling
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BufferSizeClass {
    /// Small buffers (up to 1K instances)
    Small,
    /// Medium buffers (up to 10K instances)
    Medium,
    /// Large buffers (up to 100K instances)
    Large,
    /// Extra large buffers (100K+ instances)
    ExtraLarge,
}

impl BufferSizeClass {
    /// Get the capacity for this size class
    pub fn capacity(&self) -> usize {
        match self {
            BufferSizeClass::Small => 1024,
            BufferSizeClass::Medium => 10240,
            BufferSizeClass::Large => 102400,
            BufferSizeClass::ExtraLarge => 1024000,
        }
    }

    /// Determine size class for a given instance count
    pub fn for_count(count: usize) -> Self {
        if count <= 1024 {
            BufferSizeClass::Small
        } else if count <= 10240 {
            BufferSizeClass::Medium
        } else if count <= 102400 {
            BufferSizeClass::Large
        } else {
            BufferSizeClass::ExtraLarge
        }
    }
}

/// Pool statistics
#[derive(Debug, Clone, Default)]
pub struct PoolStats {
    pub total_line_buffers: usize,
    pub total_circle_buffers: usize,
    pub line_buffers_in_use: usize,
    pub circle_buffers_in_use: usize,
    pub total_allocations: usize,
    pub total_reuses: usize,
    pub reuse_rate: f32,
}

#[cfg(test)]
mod tests {
    use super::BufferManager;

    #[test]
    fn compute_hash_is_stable_for_identical_input() {
        let bytes = vec![7u8; 4096];

        assert_eq!(
            BufferManager::compute_hash(&bytes),
            BufferManager::compute_hash(&bytes),
        );
    }

    #[test]
    fn compute_hash_detects_interior_byte_changes() {
        let original = vec![0u8; 4096];
        let mut changed = original.clone();
        changed[1777] = 1;

        assert_ne!(
            BufferManager::compute_hash(&original),
            BufferManager::compute_hash(&changed),
        );
    }
}
