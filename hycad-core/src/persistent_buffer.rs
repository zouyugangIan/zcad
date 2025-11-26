//! Persistent buffer manager with dirty region tracking
//! 
//! This module implements efficient buffer updates by tracking dirty regions
//! and only copying changed data to the GPU.

use std::collections::BTreeSet;

/// A dirty region in the buffer
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DirtyRegion {
    pub offset: u64,
    pub size: u64,
}

impl DirtyRegion {
    pub fn new(offset: u64, size: u64) -> Self {
        Self { offset, size }
    }

    pub fn end(&self) -> u64 {
        self.offset + self.size
    }

    /// Check if this region overlaps or is adjacent to another
    pub fn overlaps_or_adjacent(&self, other: &DirtyRegion) -> bool {
        self.offset <= other.end() && other.offset <= self.end()
    }

    /// Merge with another region (assumes they overlap or are adjacent)
    pub fn merge(&self, other: &DirtyRegion) -> DirtyRegion {
        let start = self.offset.min(other.offset);
        let end = self.end().max(other.end());
        DirtyRegion::new(start, end - start)
    }
}

/// Persistent buffer manager with dirty region tracking
pub struct PersistentBufferManager {
    /// Staging buffer (CPU-visible)
    staging_buffer: wgpu::Buffer,
    /// GPU buffer (device-local, fast access)
    gpu_buffer: wgpu::Buffer,
    /// Dirty regions to update
    dirty_regions: Vec<DirtyRegion>,
    /// Buffer capacity in bytes
    capacity: u64,
    /// Current used size
    used_size: u64,
    /// Staging buffer data (CPU copy for writes)
    staging_data: Vec<u8>,
}

impl PersistentBufferManager {
    /// Create a new persistent buffer manager
    pub fn new(device: &wgpu::Device, capacity: u64, label: &str) -> Self {
        let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{} Staging", label)),
            size: capacity,
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::MAP_WRITE,
            mapped_at_creation: false,
        });

        let gpu_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{} GPU", label)),
            size: capacity,
            usage: wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            staging_buffer,
            gpu_buffer,
            dirty_regions: Vec::new(),
            capacity,
            used_size: 0,
            staging_data: vec![0u8; capacity as usize],
        }
    }

    /// Mark a region as dirty
    pub fn mark_dirty(&mut self, offset: u64, size: u64) {
        if size == 0 || offset >= self.capacity {
            return;
        }
        let size = size.min(self.capacity - offset);
        self.dirty_regions.push(DirtyRegion::new(offset, size));
    }

    /// Write data to staging buffer and mark dirty
    pub fn write(&mut self, offset: u64, data: &[u8]) {
        if data.is_empty() || offset >= self.capacity {
            return;
        }
        let size = (data.len() as u64).min(self.capacity - offset);
        let end = offset + size;
        
        // Copy to staging data
        self.staging_data[offset as usize..end as usize]
            .copy_from_slice(&data[..size as usize]);
        
        // Mark dirty
        self.mark_dirty(offset, size);
        
        // Update used size
        self.used_size = self.used_size.max(end);
    }

    /// Merge adjacent/overlapping dirty regions
    pub fn merge_dirty_regions(&mut self) {
        if self.dirty_regions.len() <= 1 {
            return;
        }

        // Sort by offset
        self.dirty_regions.sort_by_key(|r| r.offset);

        let mut merged = Vec::with_capacity(self.dirty_regions.len());
        let mut current = self.dirty_regions[0];

        for region in self.dirty_regions.iter().skip(1) {
            if current.overlaps_or_adjacent(region) {
                current = current.merge(region);
            } else {
                merged.push(current);
                current = *region;
            }
        }
        merged.push(current);

        self.dirty_regions = merged;
    }

    /// Get dirty regions (for testing)
    pub fn get_dirty_regions(&self) -> &[DirtyRegion] {
        &self.dirty_regions
    }

    /// Flush dirty regions to GPU buffer
    pub fn flush(&mut self, queue: &wgpu::Queue) {
        if self.dirty_regions.is_empty() {
            return;
        }

        // Merge adjacent regions first
        self.merge_dirty_regions();

        // Copy each dirty region
        for region in &self.dirty_regions {
            let start = region.offset as usize;
            let end = region.end() as usize;
            queue.write_buffer(
                &self.gpu_buffer,
                region.offset,
                &self.staging_data[start..end],
            );
        }

        // Clear dirty regions
        self.dirty_regions.clear();
    }

    /// Get GPU buffer for rendering
    pub fn gpu_buffer(&self) -> &wgpu::Buffer {
        &self.gpu_buffer
    }

    /// Get staging buffer
    pub fn staging_buffer(&self) -> &wgpu::Buffer {
        &self.staging_buffer
    }

    /// Get buffer capacity
    pub fn capacity(&self) -> u64 {
        self.capacity
    }

    /// Get current used size
    pub fn used_size(&self) -> u64 {
        self.used_size
    }

    /// Check if there are dirty regions
    pub fn is_dirty(&self) -> bool {
        !self.dirty_regions.is_empty()
    }

    /// Clear all data and dirty regions
    pub fn clear(&mut self) {
        self.dirty_regions.clear();
        self.used_size = 0;
        self.staging_data.fill(0);
    }
}

/// Check if a range is covered by dirty regions
pub fn is_covered_by(regions: &[DirtyRegion], offset: u64, size: u64) -> bool {
    let end = offset + size;
    let mut covered_start = offset;

    // Sort regions by offset for coverage check
    let mut sorted: Vec<_> = regions.iter().collect();
    sorted.sort_by_key(|r| r.offset);

    for region in sorted {
        if region.offset <= covered_start && region.end() > covered_start {
            covered_start = region.end();
            if covered_start >= end {
                return true;
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dirty_region_merge() {
        let r1 = DirtyRegion::new(0, 10);
        let r2 = DirtyRegion::new(10, 10);
        
        assert!(r1.overlaps_or_adjacent(&r2));
        let merged = r1.merge(&r2);
        assert_eq!(merged.offset, 0);
        assert_eq!(merged.size, 20);
    }

    #[test]
    fn test_dirty_region_no_overlap() {
        let r1 = DirtyRegion::new(0, 10);
        let r2 = DirtyRegion::new(20, 10);
        
        assert!(!r1.overlaps_or_adjacent(&r2));
    }

    #[test]
    fn test_coverage_check() {
        let regions = vec![
            DirtyRegion::new(0, 10),
            DirtyRegion::new(10, 10),
        ];
        
        assert!(is_covered_by(&regions, 0, 20));
        assert!(is_covered_by(&regions, 5, 10));
        assert!(!is_covered_by(&regions, 0, 25));
    }
}
