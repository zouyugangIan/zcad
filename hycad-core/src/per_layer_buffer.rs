//! Per-Layer GPU Buffer Manager
//!
//! This module provides a `PerLayerBufferManager` that maintains separate GPU buffers
//! for each layer, enabling O(1) visibility updates without buffer rebuilding.
//!
//! **Feature: performance-optimization**
//! **Requirements: 6.1, 4.2**

use crate::vertex::{CircleInstance, LineInstance};
use std::collections::HashMap;

/// Per-layer buffer data
#[derive(Debug)]
pub struct LayerBuffer {
    /// Layer name
    pub name: String,
    /// Line instances for this layer
    pub line_instances: Vec<LineInstance>,
    /// Circle instances for this layer
    pub circle_instances: Vec<CircleInstance>,
    /// GPU buffer for line instances (lazily created)
    line_buffer: Option<wgpu::Buffer>,
    /// GPU buffer for circle instances (lazily created)
    circle_buffer: Option<wgpu::Buffer>,
    /// Line buffer capacity
    line_capacity: usize,
    /// Circle buffer capacity
    circle_capacity: usize,
    /// Whether this layer is visible
    pub visible: bool,
    /// Whether GPU buffers need update
    dirty: bool,
}

impl LayerBuffer {
    /// Create a new layer buffer
    pub fn new(name: String) -> Self {
        Self {
            name,
            line_instances: Vec::new(),
            circle_instances: Vec::new(),
            line_buffer: None,
            circle_buffer: None,
            line_capacity: 0,
            circle_capacity: 0,
            visible: true,
            dirty: true,
        }
    }

    /// Add line instances to this layer
    pub fn add_lines(&mut self, instances: impl IntoIterator<Item = LineInstance>) {
        self.line_instances.extend(instances);
        self.dirty = true;
    }

    /// Add circle instances to this layer
    pub fn add_circles(&mut self, instances: impl IntoIterator<Item = CircleInstance>) {
        self.circle_instances.extend(instances);
        self.dirty = true;
    }

    /// Clear all instances
    pub fn clear(&mut self) {
        self.line_instances.clear();
        self.circle_instances.clear();
        self.dirty = true;
    }

    /// Update GPU buffers if needed
    pub fn update_gpu_buffers(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if !self.dirty {
            return;
        }

        // Update line buffer
        if !self.line_instances.is_empty() {
            let required_capacity = self.line_instances.len();

            if self.line_buffer.is_none() || self.line_capacity < required_capacity {
                // Allocate with 50% extra capacity
                let new_capacity = (required_capacity as f32 * 1.5) as usize;
                let buffer_size = (new_capacity * std::mem::size_of::<LineInstance>()) as u64;

                self.line_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("Layer {} Line Buffer", self.name)),
                    size: buffer_size,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
                self.line_capacity = new_capacity;
            }

            if let Some(buffer) = &self.line_buffer {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&self.line_instances));
            }
        }

        // Update circle buffer
        if !self.circle_instances.is_empty() {
            let required_capacity = self.circle_instances.len();

            if self.circle_buffer.is_none() || self.circle_capacity < required_capacity {
                let new_capacity = (required_capacity as f32 * 1.5) as usize;
                let buffer_size = (new_capacity * std::mem::size_of::<CircleInstance>()) as u64;

                self.circle_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("Layer {} Circle Buffer", self.name)),
                    size: buffer_size,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
                self.circle_capacity = new_capacity;
            }

            if let Some(buffer) = &self.circle_buffer {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&self.circle_instances));
            }
        }

        self.dirty = false;
    }

    /// Get line buffer reference
    pub fn line_buffer(&self) -> Option<&wgpu::Buffer> {
        self.line_buffer.as_ref()
    }

    /// Get circle buffer reference
    pub fn circle_buffer(&self) -> Option<&wgpu::Buffer> {
        self.circle_buffer.as_ref()
    }

    /// Get line instance count
    pub fn line_count(&self) -> usize {
        self.line_instances.len()
    }

    /// Get circle instance count
    pub fn circle_count(&self) -> usize {
        self.circle_instances.len()
    }

    /// Check if layer has any geometry
    pub fn is_empty(&self) -> bool {
        self.line_instances.is_empty() && self.circle_instances.is_empty()
    }
}

/// Indirect draw command for GPU-based visibility control
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct IndirectDrawCommand {
    /// Number of vertices per instance
    pub vertex_count: u32,
    /// Number of instances to draw (0 = hidden)
    pub instance_count: u32,
    /// First vertex index
    pub first_vertex: u32,
    /// First instance index
    pub first_instance: u32,
}

impl IndirectDrawCommand {
    /// Create a new indirect draw command
    pub fn new(vertex_count: u32, instance_count: u32) -> Self {
        Self {
            vertex_count,
            instance_count,
            first_vertex: 0,
            first_instance: 0,
        }
    }

    /// Update visibility by setting instance_count
    #[inline]
    pub fn set_visible(&mut self, visible: bool, actual_count: u32) {
        self.instance_count = if visible { actual_count } else { 0 };
    }
}

/// Per-layer buffer manager for efficient visibility updates
pub struct PerLayerBufferManager {
    /// Per-layer buffers indexed by layer name
    layer_buffers: HashMap<String, LayerBuffer>,
    /// Sorted layer names for consistent rendering order
    sorted_layer_names: Vec<String>,
    /// Indirect draw commands for lines (one per layer)
    line_indirect_commands: Vec<IndirectDrawCommand>,
    /// Indirect draw commands for circles (one per layer)
    circle_indirect_commands: Vec<IndirectDrawCommand>,
    /// GPU buffer for line indirect commands
    line_indirect_buffer: Option<wgpu::Buffer>,
    /// GPU buffer for circle indirect commands
    circle_indirect_buffer: Option<wgpu::Buffer>,
    /// Whether indirect buffers need update
    indirect_dirty: bool,
}

impl PerLayerBufferManager {
    /// Create a new per-layer buffer manager
    pub fn new() -> Self {
        Self {
            layer_buffers: HashMap::new(),
            sorted_layer_names: Vec::new(),
            line_indirect_commands: Vec::new(),
            circle_indirect_commands: Vec::new(),
            line_indirect_buffer: None,
            circle_indirect_buffer: None,
            indirect_dirty: true,
        }
    }

    /// Get or create a layer buffer
    pub fn get_or_create_layer(&mut self, name: &str) -> &mut LayerBuffer {
        if !self.layer_buffers.contains_key(name) {
            self.layer_buffers
                .insert(name.to_string(), LayerBuffer::new(name.to_string()));
            self.sorted_layer_names.push(name.to_string());
            self.sorted_layer_names.sort();
            self.indirect_dirty = true;
        }
        self.layer_buffers.get_mut(name).unwrap()
    }

    /// Build all layer buffers from geometry data
    pub fn build_from_geometry(
        &mut self,
        geometry: &crate::GeometryData,
        _batch_manager: &crate::BatchManager,
    ) {
        // Clear existing buffers
        self.layer_buffers.clear();
        self.sorted_layer_names.clear();

        // Create layer buffers from geometry layers
        for (layer_name, layer) in &geometry.layers {
            let layer_buffer = self.get_or_create_layer(layer_name);
            layer_buffer.visible = layer.visible;
        }

        // Note: The actual line/circle instances are managed by BatchManager
        // This structure provides the per-layer GPU buffer infrastructure
        self.indirect_dirty = true;
    }

    /// Set layer visibility - O(1) operation
    /// Only updates the indirect draw command, no buffer rebuild
    #[inline]
    pub fn set_layer_visibility(&mut self, layer_name: &str, visible: bool) {
        if let Some(layer_buffer) = self.layer_buffers.get_mut(layer_name) {
            if layer_buffer.visible != visible {
                layer_buffer.visible = visible;
                self.indirect_dirty = true;
            }
        }
    }

    /// Toggle layer visibility - O(1) operation
    #[inline]
    pub fn toggle_layer_visibility(&mut self, layer_name: &str) -> Option<bool> {
        if let Some(layer_buffer) = self.layer_buffers.get_mut(layer_name) {
            layer_buffer.visible = !layer_buffer.visible;
            self.indirect_dirty = true;
            Some(layer_buffer.visible)
        } else {
            None
        }
    }

    /// Check if layer is visible
    #[inline]
    pub fn is_layer_visible(&self, layer_name: &str) -> bool {
        self.layer_buffers
            .get(layer_name)
            .map(|lb| lb.visible)
            .unwrap_or(true)
    }

    /// Update all GPU buffers
    pub fn update_gpu_buffers(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        // Update per-layer buffers
        for layer_buffer in self.layer_buffers.values_mut() {
            layer_buffer.update_gpu_buffers(device, queue);
        }

        // Update indirect command buffers if needed
        if self.indirect_dirty {
            self.update_indirect_buffers(device, queue);
        }
    }

    /// Update indirect draw command buffers
    fn update_indirect_buffers(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        // Rebuild indirect commands
        self.line_indirect_commands.clear();
        self.circle_indirect_commands.clear();

        for layer_name in &self.sorted_layer_names {
            if let Some(layer_buffer) = self.layer_buffers.get(layer_name) {
                // Line indirect command
                let line_count = layer_buffer.line_count() as u32;
                let mut line_cmd = IndirectDrawCommand::new(6, line_count); // 6 vertices per quad
                line_cmd.set_visible(layer_buffer.visible, line_count);
                self.line_indirect_commands.push(line_cmd);

                // Circle indirect command
                let circle_count = layer_buffer.circle_count() as u32;
                let mut circle_cmd = IndirectDrawCommand::new(6, circle_count);
                circle_cmd.set_visible(layer_buffer.visible, circle_count);
                self.circle_indirect_commands.push(circle_cmd);
            }
        }

        // Update GPU buffers for indirect commands
        if !self.line_indirect_commands.is_empty() {
            let buffer_size = (self.line_indirect_commands.len()
                * std::mem::size_of::<IndirectDrawCommand>()) as u64;

            if self.line_indirect_buffer.is_none() {
                self.line_indirect_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Line Indirect Buffer"),
                    size: buffer_size,
                    usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            }

            if let Some(buffer) = &self.line_indirect_buffer {
                queue.write_buffer(
                    buffer,
                    0,
                    bytemuck::cast_slice(&self.line_indirect_commands),
                );
            }
        }

        if !self.circle_indirect_commands.is_empty() {
            let buffer_size = (self.circle_indirect_commands.len()
                * std::mem::size_of::<IndirectDrawCommand>()) as u64;

            if self.circle_indirect_buffer.is_none() {
                self.circle_indirect_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Circle Indirect Buffer"),
                    size: buffer_size,
                    usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            }

            if let Some(buffer) = &self.circle_indirect_buffer {
                queue.write_buffer(
                    buffer,
                    0,
                    bytemuck::cast_slice(&self.circle_indirect_commands),
                );
            }
        }

        self.indirect_dirty = false;
    }

    /// Update visibility only (fast path) - O(n) where n is number of layers
    /// This only updates the indirect command buffer, not the geometry buffers
    pub fn update_visibility(&mut self, queue: &wgpu::Queue) {
        if !self.indirect_dirty {
            return;
        }

        // Update indirect commands based on current visibility
        for (i, layer_name) in self.sorted_layer_names.iter().enumerate() {
            if let Some(layer_buffer) = self.layer_buffers.get(layer_name) {
                if let Some(cmd) = self.line_indirect_commands.get_mut(i) {
                    let line_count = layer_buffer.line_count() as u32;
                    cmd.set_visible(layer_buffer.visible, line_count);
                }
                if let Some(cmd) = self.circle_indirect_commands.get_mut(i) {
                    let circle_count = layer_buffer.circle_count() as u32;
                    cmd.set_visible(layer_buffer.visible, circle_count);
                }
            }
        }

        // Write updated commands to GPU
        if let Some(buffer) = &self.line_indirect_buffer {
            if !self.line_indirect_commands.is_empty() {
                queue.write_buffer(
                    buffer,
                    0,
                    bytemuck::cast_slice(&self.line_indirect_commands),
                );
            }
        }
        if let Some(buffer) = &self.circle_indirect_buffer {
            if !self.circle_indirect_commands.is_empty() {
                queue.write_buffer(
                    buffer,
                    0,
                    bytemuck::cast_slice(&self.circle_indirect_commands),
                );
            }
        }

        self.indirect_dirty = false;
    }

    /// Get line indirect buffer
    pub fn line_indirect_buffer(&self) -> Option<&wgpu::Buffer> {
        self.line_indirect_buffer.as_ref()
    }

    /// Get circle indirect buffer
    pub fn circle_indirect_buffer(&self) -> Option<&wgpu::Buffer> {
        self.circle_indirect_buffer.as_ref()
    }

    /// Get layer buffer by name
    pub fn get_layer(&self, name: &str) -> Option<&LayerBuffer> {
        self.layer_buffers.get(name)
    }

    /// Get number of layers
    pub fn layer_count(&self) -> usize {
        self.layer_buffers.len()
    }

    /// Get sorted layer names
    pub fn layer_names(&self) -> &[String] {
        &self.sorted_layer_names
    }

    /// Clear all buffers
    pub fn clear(&mut self) {
        self.layer_buffers.clear();
        self.sorted_layer_names.clear();
        self.line_indirect_commands.clear();
        self.circle_indirect_commands.clear();
        self.line_indirect_buffer = None;
        self.circle_indirect_buffer = None;
        self.indirect_dirty = true;
    }

    /// Get statistics
    pub fn get_stats(&self) -> PerLayerBufferStats {
        let total_lines: usize = self.layer_buffers.values().map(|lb| lb.line_count()).sum();
        let total_circles: usize = self
            .layer_buffers
            .values()
            .map(|lb| lb.circle_count())
            .sum();
        let visible_layers = self.layer_buffers.values().filter(|lb| lb.visible).count();

        PerLayerBufferStats {
            layer_count: self.layer_buffers.len(),
            visible_layers,
            total_lines,
            total_circles,
        }
    }
}

impl Default for PerLayerBufferManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics for per-layer buffer manager
#[derive(Debug, Clone)]
pub struct PerLayerBufferStats {
    pub layer_count: usize,
    pub visible_layers: usize,
    pub total_lines: usize,
    pub total_circles: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layer_buffer_creation() {
        let buffer = LayerBuffer::new("Test".to_string());
        assert_eq!(buffer.name, "Test");
        assert!(buffer.visible);
        assert!(buffer.is_empty());
    }

    #[test]
    fn test_indirect_draw_command() {
        let mut cmd = IndirectDrawCommand::new(6, 100);
        assert_eq!(cmd.instance_count, 100);

        cmd.set_visible(false, 100);
        assert_eq!(cmd.instance_count, 0);

        cmd.set_visible(true, 100);
        assert_eq!(cmd.instance_count, 100);
    }

    #[test]
    fn test_per_layer_buffer_manager() {
        let mut manager = PerLayerBufferManager::new();

        // Create layers
        manager.get_or_create_layer("Layer1");
        manager.get_or_create_layer("Layer2");

        assert_eq!(manager.layer_count(), 2);
        assert!(manager.is_layer_visible("Layer1"));
        assert!(manager.is_layer_visible("Layer2"));

        // Toggle visibility
        let result = manager.toggle_layer_visibility("Layer1");
        assert_eq!(result, Some(false));
        assert!(!manager.is_layer_visible("Layer1"));

        // Set visibility
        manager.set_layer_visibility("Layer1", true);
        assert!(manager.is_layer_visible("Layer1"));
    }
}
