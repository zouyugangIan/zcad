//! Indirect draw command system
//!
//! This module manages GPU-generated draw commands for efficient rendering
//! with minimal CPU-GPU synchronization.

use bytemuck::{Pod, Zeroable};

/// Arguments for draw_indexed_indirect
/// Matches wgpu::DrawIndexedIndirectArgs layout
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, Default)]
pub struct DrawIndexedIndirectArgs {
    /// Number of indices to draw
    pub index_count: u32,
    /// Number of instances to draw
    pub instance_count: u32,
    /// First index in the index buffer
    pub first_index: u32,
    /// Base vertex offset
    pub base_vertex: i32,
    /// First instance ID
    pub first_instance: u32,
}

impl DrawIndexedIndirectArgs {
    pub fn new(index_count: u32, instance_count: u32) -> Self {
        Self {
            index_count,
            instance_count,
            first_index: 0,
            base_vertex: 0,
            first_instance: 0,
        }
    }
}

/// Indirect draw system for GPU-driven rendering
pub struct IndirectDrawSystem {
    /// Indirect draw command buffer
    indirect_buffer: wgpu::Buffer,
    /// Staging buffer for CPU writes
    staging_buffer: wgpu::Buffer,
    /// Maximum number of draw commands
    max_draws: u32,
    /// Current number of active draw commands
    active_draws: u32,
}

impl IndirectDrawSystem {
    /// Create a new indirect draw system
    pub fn new(device: &wgpu::Device, max_draws: u32) -> Self {
        let buffer_size =
            (max_draws as usize * std::mem::size_of::<DrawIndexedIndirectArgs>()) as u64;
        let buffer_size = buffer_size.max(std::mem::size_of::<DrawIndexedIndirectArgs>() as u64);

        let indirect_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Indirect Draw Buffer"),
            size: buffer_size,
            usage: wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Indirect Draw Staging Buffer"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::MAP_WRITE,
            mapped_at_creation: false,
        });

        Self {
            indirect_buffer,
            staging_buffer,
            max_draws,
            active_draws: 0,
        }
    }

    /// Reset draw commands for new frame
    pub fn reset(&mut self, queue: &wgpu::Queue) {
        // Reset all draw commands to zero instance count
        let empty_args = DrawIndexedIndirectArgs::default();
        let data = vec![empty_args; self.max_draws as usize];
        queue.write_buffer(&self.indirect_buffer, 0, bytemuck::cast_slice(&data));
        self.active_draws = 0;
    }

    /// Set draw command at index
    pub fn set_draw_command(
        &mut self,
        queue: &wgpu::Queue,
        index: u32,
        args: DrawIndexedIndirectArgs,
    ) {
        if index >= self.max_draws {
            log::warn!(
                "Draw command index {} exceeds max {}",
                index,
                self.max_draws
            );
            return;
        }
        let offset = (index as usize * std::mem::size_of::<DrawIndexedIndirectArgs>()) as u64;
        queue.write_buffer(&self.indirect_buffer, offset, bytemuck::bytes_of(&args));
        self.active_draws = self.active_draws.max(index + 1);
    }

    /// Update instance count for a draw command
    pub fn update_instance_count(&self, queue: &wgpu::Queue, index: u32, instance_count: u32) {
        if index >= self.max_draws {
            return;
        }
        // instance_count is at offset 4 in DrawIndexedIndirectArgs
        let offset = (index as usize * std::mem::size_of::<DrawIndexedIndirectArgs>() + 4) as u64;
        queue.write_buffer(
            &self.indirect_buffer,
            offset,
            bytemuck::bytes_of(&instance_count),
        );
    }

    /// Get indirect buffer for draw_indexed_indirect
    pub fn indirect_buffer(&self) -> &wgpu::Buffer {
        &self.indirect_buffer
    }

    /// Get buffer offset for draw command at index
    pub fn buffer_offset(&self, index: u32) -> u64 {
        Self::buffer_offset_for(index)
    }

    /// Get buffer offset for draw command index
    pub fn buffer_offset_for(index: u32) -> u64 {
        (index as usize * std::mem::size_of::<DrawIndexedIndirectArgs>()) as u64
    }

    /// Get maximum draws capacity
    pub fn max_draws(&self) -> u32 {
        self.max_draws
    }

    /// Get active draw count
    pub fn active_draws(&self) -> u32 {
        self.active_draws
    }

    /// Get staging buffer for batch updates
    /// Use this for efficient batch writes when updating multiple draw commands
    pub fn staging_buffer(&self) -> &wgpu::Buffer {
        &self.staging_buffer
    }

    /// Copy from staging buffer to indirect buffer
    /// Call this after writing to staging buffer via mapping
    pub fn copy_from_staging(&self, encoder: &mut wgpu::CommandEncoder, count: u32) {
        let size = (count as usize * std::mem::size_of::<DrawIndexedIndirectArgs>()) as u64;
        encoder.copy_buffer_to_buffer(&self.staging_buffer, 0, &self.indirect_buffer, 0, size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_draw_args_size() {
        // Ensure struct is correctly sized for GPU
        assert_eq!(std::mem::size_of::<DrawIndexedIndirectArgs>(), 20);
    }

    #[test]
    fn test_draw_args_creation() {
        let args = DrawIndexedIndirectArgs::new(6, 100);
        assert_eq!(args.index_count, 6);
        assert_eq!(args.instance_count, 100);
        assert_eq!(args.first_index, 0);
        assert_eq!(args.base_vertex, 0);
        assert_eq!(args.first_instance, 0);
    }

    #[test]
    fn test_indirect_buffer_offset_stride() {
        let stride = std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;
        assert_eq!(IndirectDrawSystem::buffer_offset_for(0), 0);
        assert_eq!(IndirectDrawSystem::buffer_offset_for(1), stride);
    }
}
