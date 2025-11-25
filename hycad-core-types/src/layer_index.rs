//! High-performance layer index for O(1) layer operations
//!
//! This module provides a `LayerIndex` structure that enables:
//! - O(1) layer lookup by name using HashMap
//! - O(1) visibility toggle using bitmask operations
//! - Pre-computed entity counts per layer
//! - Zero-copy visibility changes (no data cloning)

use std::collections::HashMap;
use std::ops::Range;
use crate::{Color, Lineweight, Layer};

/// High-performance layer index with O(1) operations
///
/// Supports up to 64 layers with bitmask-based visibility toggling.
/// For drawings with more than 64 layers, falls back to HashMap-based visibility.
#[derive(Debug, Clone)]
pub struct LayerIndex {
    /// Layer name to index mapping for O(1) lookup
    name_to_index: HashMap<String, u16>,
    /// Layer data indexed by layer index
    layers: Vec<LayerData>,
    /// Visibility bitmask for fast toggle (supports up to 64 layers)
    visibility_mask: u64,
    /// Lock bitmask for fast lock check
    lock_mask: u64,
    /// Extended visibility for layers beyond 64 (if needed)
    extended_visibility: Option<Vec<bool>>,
}

/// Layer data with pre-computed information
#[derive(Debug, Clone)]
pub struct LayerData {
    /// Layer name
    pub name: String,
    /// Layer color
    pub color: Color,
    /// Layer lineweight
    pub lineweight: Lineweight,
    /// Pre-computed entity count for this layer
    pub entity_count: u32,
    /// Entity range in the sorted entity array (start..end)
    pub entity_range: Range<u32>,
    /// GPU buffer offset for this layer's instances
    pub gpu_buffer_offset: u32,
    /// GPU buffer instance count
    pub gpu_buffer_count: u32,
    /// Original Layer reference for full properties
    pub visible: bool,
    pub locked: bool,
}

impl LayerIndex {
    /// Create a new empty LayerIndex
    pub fn new() -> Self {
        Self {
            name_to_index: HashMap::new(),
            layers: Vec::new(),
            visibility_mask: u64::MAX, // All visible by default
            lock_mask: 0,              // None locked by default
            extended_visibility: None,
        }
    }

    /// Build LayerIndex from a HashMap of layers
    pub fn from_layers(layers: &HashMap<String, Layer>) -> Self {
        let mut index = Self::new();
        
        for (name, layer) in layers {
            index.add_layer(name.clone(), layer);
        }
        
        index
    }

    /// Add a layer to the index
    pub fn add_layer(&mut self, name: String, layer: &Layer) {
        let idx = self.layers.len() as u16;
        
        // Store name to index mapping
        self.name_to_index.insert(name.clone(), idx);
        
        // Create LayerData
        let layer_data = LayerData {
            name: name.clone(),
            color: layer.color,
            lineweight: layer.lineweight,
            entity_count: 0,
            entity_range: 0..0,
            gpu_buffer_offset: 0,
            gpu_buffer_count: 0,
            visible: layer.visible,
            locked: layer.locked,
        };
        
        self.layers.push(layer_data);
        
        // Update bitmasks
        if idx < 64 {
            if layer.visible {
                self.visibility_mask |= 1u64 << idx;
            } else {
                self.visibility_mask &= !(1u64 << idx);
            }
            
            if layer.locked {
                self.lock_mask |= 1u64 << idx;
            }
        } else {
            // Extended visibility for layers beyond 64
            if self.extended_visibility.is_none() {
                self.extended_visibility = Some(Vec::new());
            }
            if let Some(ref mut ext) = self.extended_visibility {
                while ext.len() <= (idx as usize - 64) {
                    ext.push(true);
                }
                ext[idx as usize - 64] = layer.visible;
            }
        }
    }

    /// Get layer index by name - O(1)
    #[inline]
    pub fn get_index(&self, name: &str) -> Option<u16> {
        self.name_to_index.get(name).copied()
    }

    /// Get layer data by index - O(1)
    #[inline]
    pub fn get_layer(&self, index: u16) -> Option<&LayerData> {
        self.layers.get(index as usize)
    }

    /// Get mutable layer data by index - O(1)
    #[inline]
    pub fn get_layer_mut(&mut self, index: u16) -> Option<&mut LayerData> {
        self.layers.get_mut(index as usize)
    }

    /// Get layer data by name - O(1)
    #[inline]
    pub fn get_layer_by_name(&self, name: &str) -> Option<&LayerData> {
        self.get_index(name).and_then(|idx| self.get_layer(idx))
    }

    /// Check if layer is visible - O(1)
    #[inline]
    pub fn is_visible(&self, index: u16) -> bool {
        if index < 64 {
            (self.visibility_mask & (1u64 << index)) != 0
        } else if let Some(ref ext) = self.extended_visibility {
            ext.get(index as usize - 64).copied().unwrap_or(true)
        } else {
            true
        }
    }

    /// Check if layer is visible by name - O(1)
    #[inline]
    pub fn is_visible_by_name(&self, name: &str) -> bool {
        self.get_index(name)
            .map(|idx| self.is_visible(idx))
            .unwrap_or(true)
    }

    /// Toggle layer visibility - O(1)
    /// Returns the new visibility state
    #[inline]
    pub fn toggle_visibility(&mut self, index: u16) -> bool {
        if index < 64 {
            self.visibility_mask ^= 1u64 << index;
            let new_visible = (self.visibility_mask & (1u64 << index)) != 0;
            if let Some(layer) = self.layers.get_mut(index as usize) {
                layer.visible = new_visible;
            }
            new_visible
        } else if let Some(ref mut ext) = self.extended_visibility {
            if let Some(visible) = ext.get_mut(index as usize - 64) {
                *visible = !*visible;
                if let Some(layer) = self.layers.get_mut(index as usize) {
                    layer.visible = *visible;
                }
                *visible
            } else {
                true
            }
        } else {
            true
        }
    }

    /// Toggle layer visibility by name - O(1)
    /// Returns the new visibility state, or None if layer not found
    #[inline]
    pub fn toggle_visibility_by_name(&mut self, name: &str) -> Option<bool> {
        self.get_index(name).map(|idx| self.toggle_visibility(idx))
    }

    /// Set layer visibility - O(1)
    #[inline]
    pub fn set_visibility(&mut self, index: u16, visible: bool) {
        if index < 64 {
            if visible {
                self.visibility_mask |= 1u64 << index;
            } else {
                self.visibility_mask &= !(1u64 << index);
            }
            if let Some(layer) = self.layers.get_mut(index as usize) {
                layer.visible = visible;
            }
        } else if let Some(ref mut ext) = self.extended_visibility {
            if let Some(v) = ext.get_mut(index as usize - 64) {
                *v = visible;
            }
            if let Some(layer) = self.layers.get_mut(index as usize) {
                layer.visible = visible;
            }
        }
    }

    /// Set all layers visible - O(1)
    #[inline]
    pub fn show_all(&mut self) {
        self.visibility_mask = u64::MAX;
        if let Some(ref mut ext) = self.extended_visibility {
            for v in ext.iter_mut() {
                *v = true;
            }
        }
        for layer in &mut self.layers {
            layer.visible = true;
        }
    }

    /// Set all layers hidden - O(1)
    #[inline]
    pub fn hide_all(&mut self) {
        self.visibility_mask = 0;
        if let Some(ref mut ext) = self.extended_visibility {
            for v in ext.iter_mut() {
                *v = false;
            }
        }
        for layer in &mut self.layers {
            layer.visible = false;
        }
    }

    /// Toggle all layers visibility - O(1)
    #[inline]
    pub fn toggle_all(&mut self) {
        self.visibility_mask = !self.visibility_mask;
        if let Some(ref mut ext) = self.extended_visibility {
            for v in ext.iter_mut() {
                *v = !*v;
            }
        }
        for layer in &mut self.layers {
            layer.visible = !layer.visible;
        }
    }

    /// Get visibility mask for GPU uniform - O(1)
    #[inline]
    pub fn visibility_mask(&self) -> u64 {
        self.visibility_mask
    }

    /// Get lock mask - O(1)
    #[inline]
    pub fn lock_mask(&self) -> u64 {
        self.lock_mask
    }

    /// Check if layer is locked - O(1)
    #[inline]
    pub fn is_locked(&self, index: u16) -> bool {
        if index < 64 {
            (self.lock_mask & (1u64 << index)) != 0
        } else {
            self.layers.get(index as usize)
                .map(|l| l.locked)
                .unwrap_or(false)
        }
    }

    /// Toggle layer lock - O(1)
    #[inline]
    pub fn toggle_lock(&mut self, index: u16) -> bool {
        if index < 64 {
            self.lock_mask ^= 1u64 << index;
            let new_locked = (self.lock_mask & (1u64 << index)) != 0;
            if let Some(layer) = self.layers.get_mut(index as usize) {
                layer.locked = new_locked;
            }
            new_locked
        } else if let Some(layer) = self.layers.get_mut(index as usize) {
            layer.locked = !layer.locked;
            layer.locked
        } else {
            false
        }
    }

    /// Get number of layers
    #[inline]
    pub fn len(&self) -> usize {
        self.layers.len()
    }

    /// Check if empty
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    /// Iterate over all layers
    pub fn iter(&self) -> impl Iterator<Item = &LayerData> {
        self.layers.iter()
    }

    /// Iterate over visible layers only
    pub fn visible_layers(&self) -> impl Iterator<Item = &LayerData> {
        self.layers.iter().enumerate().filter_map(|(idx, layer)| {
            if self.is_visible(idx as u16) {
                Some(layer)
            } else {
                None
            }
        })
    }

    /// Update entity count for a layer
    pub fn set_entity_count(&mut self, index: u16, count: u32) {
        if let Some(layer) = self.layers.get_mut(index as usize) {
            layer.entity_count = count;
        }
    }

    /// Update entity range for a layer
    pub fn set_entity_range(&mut self, index: u16, range: Range<u32>) {
        if let Some(layer) = self.layers.get_mut(index as usize) {
            layer.entity_range = range;
        }
    }

    /// Update GPU buffer info for a layer
    pub fn set_gpu_buffer_info(&mut self, index: u16, offset: u32, count: u32) {
        if let Some(layer) = self.layers.get_mut(index as usize) {
            layer.gpu_buffer_offset = offset;
            layer.gpu_buffer_count = count;
        }
    }

    /// Sync visibility state from Layer HashMap
    pub fn sync_from_layers(&mut self, layers: &HashMap<String, Layer>) {
        for (name, layer) in layers {
            if let Some(idx) = self.get_index(name) {
                self.set_visibility(idx, layer.visible);
                if let Some(layer_data) = self.layers.get_mut(idx as usize) {
                    layer_data.locked = layer.locked;
                    layer_data.color = layer.color;
                    layer_data.lineweight = layer.lineweight;
                }
                
                // Update lock mask
                if idx < 64 {
                    if layer.locked {
                        self.lock_mask |= 1u64 << idx;
                    } else {
                        self.lock_mask &= !(1u64 << idx);
                    }
                }
            }
        }
    }

    /// Sync visibility state back to Layer HashMap
    pub fn sync_to_layers(&self, layers: &mut HashMap<String, Layer>) {
        for (idx, layer_data) in self.layers.iter().enumerate() {
            if let Some(layer) = layers.get_mut(&layer_data.name) {
                layer.visible = self.is_visible(idx as u16);
                layer.locked = layer_data.locked;
            }
        }
    }
}

impl Default for LayerIndex {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layer_index_creation() {
        let index = LayerIndex::new();
        assert!(index.is_empty());
        assert_eq!(index.visibility_mask(), u64::MAX);
    }

    #[test]
    fn test_add_layer() {
        let mut index = LayerIndex::new();
        let layer = Layer::new("Layer1".to_string());
        index.add_layer("Layer1".to_string(), &layer);
        
        assert_eq!(index.len(), 1);
        assert_eq!(index.get_index("Layer1"), Some(0));
        assert!(index.is_visible(0));
    }

    #[test]
    fn test_toggle_visibility() {
        let mut index = LayerIndex::new();
        let layer = Layer::new("Layer1".to_string());
        index.add_layer("Layer1".to_string(), &layer);
        
        assert!(index.is_visible(0));
        
        let new_state = index.toggle_visibility(0);
        assert!(!new_state);
        assert!(!index.is_visible(0));
        
        let new_state = index.toggle_visibility(0);
        assert!(new_state);
        assert!(index.is_visible(0));
    }

    #[test]
    fn test_toggle_visibility_by_name() {
        let mut index = LayerIndex::new();
        let layer = Layer::new("TestLayer".to_string());
        index.add_layer("TestLayer".to_string(), &layer);
        
        assert!(index.is_visible_by_name("TestLayer"));
        
        let result = index.toggle_visibility_by_name("TestLayer");
        assert_eq!(result, Some(false));
        assert!(!index.is_visible_by_name("TestLayer"));
        
        // Non-existent layer
        let result = index.toggle_visibility_by_name("NonExistent");
        assert_eq!(result, None);
    }

    #[test]
    fn test_show_hide_all() {
        let mut index = LayerIndex::new();
        for i in 0..10 {
            let layer = Layer::new(format!("Layer{}", i));
            index.add_layer(format!("Layer{}", i), &layer);
        }
        
        index.hide_all();
        for i in 0..10 {
            assert!(!index.is_visible(i));
        }
        
        index.show_all();
        for i in 0..10 {
            assert!(index.is_visible(i));
        }
    }

    #[test]
    fn test_visibility_mask() {
        let mut index = LayerIndex::new();
        for i in 0..4 {
            let layer = Layer::new(format!("Layer{}", i));
            index.add_layer(format!("Layer{}", i), &layer);
        }
        
        // All visible: mask should have bits 0-3 set
        assert_eq!(index.visibility_mask() & 0xF, 0xF);
        
        // Hide layer 1
        index.set_visibility(1, false);
        assert_eq!(index.visibility_mask() & 0xF, 0b1101);
        
        // Hide layer 3
        index.set_visibility(3, false);
        assert_eq!(index.visibility_mask() & 0xF, 0b0101);
    }

    #[test]
    fn test_many_layers() {
        let mut index = LayerIndex::new();
        
        // Add 100 layers (beyond 64 limit for bitmask)
        for i in 0..100 {
            let layer = Layer::new(format!("Layer{}", i));
            index.add_layer(format!("Layer{}", i), &layer);
        }
        
        assert_eq!(index.len(), 100);
        
        // All should be visible
        for i in 0..100 {
            assert!(index.is_visible(i));
        }
        
        // Toggle layer 70 (beyond bitmask)
        index.toggle_visibility(70);
        assert!(!index.is_visible(70));
        
        // Toggle back
        index.toggle_visibility(70);
        assert!(index.is_visible(70));
    }
}
