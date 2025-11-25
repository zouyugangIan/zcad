//! Resource management for GPU buffers and memory
//!
//! **Feature: performance-optimization**
//! **Requirements: 7.3, 7.4, 7.5**

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Resource cleanup and memory management
/// 
/// Handles:
/// - File close resource release (7.3)
/// - Idle memory reclamation (7.4)
/// - Memory pressure response (7.5)
pub struct ResourceManager {
    /// Tracked GPU buffer allocations (name -> size in bytes)
    buffer_allocations: HashMap<String, usize>,
    
    /// Total allocated GPU memory
    total_gpu_memory: usize,
    
    /// Peak GPU memory usage
    peak_gpu_memory: usize,
    
    /// Last activity timestamp
    last_activity: Instant,
    
    /// Idle timeout for memory reclamation
    idle_timeout: Duration,
    
    /// Memory pressure threshold (bytes)
    memory_pressure_threshold: usize,
    
    /// Current memory pressure level (0-3)
    memory_pressure_level: u8,
    
    /// Texture cache entries
    texture_cache: HashMap<String, TextureCacheEntry>,
    
    /// Buffer pool for reuse
    buffer_pool: Vec<BufferPoolEntry>,
    
    /// Maximum buffer pool size
    max_pool_size: usize,
    
    /// Statistics
    stats: ResourceStats,
}

/// Texture cache entry
#[derive(Debug, Clone)]
pub struct TextureCacheEntry {
    pub size: usize,
    pub last_used: Instant,
    pub usage_count: u32,
}

/// Buffer pool entry for reuse
#[derive(Debug)]
pub struct BufferPoolEntry {
    pub size: usize,
    pub buffer_type: BufferType,
    pub last_used: Instant,
}

/// Types of GPU buffers
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferType {
    Vertex,
    Index,
    Instance,
    Uniform,
    Storage,
}

/// Resource management statistics
#[derive(Debug, Clone, Default)]
pub struct ResourceStats {
    pub total_allocations: u64,
    pub total_deallocations: u64,
    pub total_bytes_allocated: u64,
    pub total_bytes_deallocated: u64,
    pub pool_hits: u64,
    pub pool_misses: u64,
    pub pressure_events: u64,
}

impl ResourceManager {
    /// Create a new resource manager
    pub fn new() -> Self {
        Self {
            buffer_allocations: HashMap::new(),
            total_gpu_memory: 0,
            peak_gpu_memory: 0,
            last_activity: Instant::now(),
            idle_timeout: Duration::from_secs(30),
            memory_pressure_threshold: 512 * 1024 * 1024, // 512MB default
            memory_pressure_level: 0,
            texture_cache: HashMap::new(),
            buffer_pool: Vec::new(),
            max_pool_size: 32,
            stats: ResourceStats::default(),
        }
    }

    /// Record a buffer allocation
    pub fn record_allocation(&mut self, name: &str, size: usize) {
        self.buffer_allocations.insert(name.to_string(), size);
        self.total_gpu_memory += size;
        self.peak_gpu_memory = self.peak_gpu_memory.max(self.total_gpu_memory);
        self.last_activity = Instant::now();
        self.stats.total_allocations += 1;
        self.stats.total_bytes_allocated += size as u64;
        
        // Check memory pressure
        self.update_memory_pressure();
    }

    /// Record a buffer deallocation
    pub fn record_deallocation(&mut self, name: &str) -> Option<usize> {
        if let Some(size) = self.buffer_allocations.remove(name) {
            self.total_gpu_memory = self.total_gpu_memory.saturating_sub(size);
            self.stats.total_deallocations += 1;
            self.stats.total_bytes_deallocated += size as u64;
            Some(size)
        } else {
            None
        }
    }

    /// Release all resources for a file close operation
    /// **Requirements: 7.3**
    pub fn release_file_resources(&mut self, file_id: &str) -> ReleasedResources {
        let mut released = ReleasedResources::default();
        
        // Find and remove all buffers associated with this file
        let keys_to_remove: Vec<String> = self.buffer_allocations
            .keys()
            .filter(|k| k.starts_with(file_id) || k.contains(file_id))
            .cloned()
            .collect();
        
        for key in keys_to_remove {
            if let Some(size) = self.record_deallocation(&key) {
                released.buffer_count += 1;
                released.buffer_bytes += size;
            }
        }
        
        // Remove textures associated with this file
        let texture_keys: Vec<String> = self.texture_cache
            .keys()
            .filter(|k| k.starts_with(file_id) || k.contains(file_id))
            .cloned()
            .collect();
        
        for key in texture_keys {
            if let Some(entry) = self.texture_cache.remove(&key) {
                released.texture_count += 1;
                released.texture_bytes += entry.size;
            }
        }
        
        released
    }

    /// Release all resources (complete cleanup)
    /// **Requirements: 7.3**
    pub fn release_all_resources(&mut self) -> ReleasedResources {
        let mut released = ReleasedResources::default();
        
        // Release all buffers
        released.buffer_count = self.buffer_allocations.len();
        released.buffer_bytes = self.total_gpu_memory;
        self.buffer_allocations.clear();
        self.total_gpu_memory = 0;
        
        // Release all textures
        released.texture_count = self.texture_cache.len();
        released.texture_bytes = self.texture_cache.values().map(|e| e.size).sum();
        self.texture_cache.clear();
        
        // Clear buffer pool
        released.pool_entries = self.buffer_pool.len();
        self.buffer_pool.clear();
        
        released
    }

    /// Reclaim idle memory
    /// **Requirements: 7.4**
    pub fn reclaim_idle_memory(&mut self) -> usize {
        let now = Instant::now();
        let mut reclaimed = 0;
        
        // Only reclaim if idle for timeout duration
        if now.duration_since(self.last_activity) < self.idle_timeout {
            return 0;
        }
        
        // Remove old texture cache entries
        let old_textures: Vec<String> = self.texture_cache
            .iter()
            .filter(|(_, entry)| now.duration_since(entry.last_used) > self.idle_timeout)
            .map(|(k, _)| k.clone())
            .collect();
        
        for key in old_textures {
            if let Some(entry) = self.texture_cache.remove(&key) {
                reclaimed += entry.size;
            }
        }
        
        // Trim buffer pool
        let pool_before = self.buffer_pool.len();
        self.buffer_pool.retain(|entry| {
            now.duration_since(entry.last_used) < self.idle_timeout
        });
        let pool_removed = pool_before - self.buffer_pool.len();
        
        // Estimate reclaimed pool memory
        reclaimed += pool_removed * 1024; // Rough estimate
        
        reclaimed
    }

    /// Check and respond to memory pressure
    /// **Requirements: 7.5**
    fn update_memory_pressure(&mut self) {
        let old_level = self.memory_pressure_level;
        
        self.memory_pressure_level = if self.total_gpu_memory > self.memory_pressure_threshold * 2 {
            3 // Critical
        } else if self.total_gpu_memory > self.memory_pressure_threshold * 3 / 2 {
            2 // High
        } else if self.total_gpu_memory > self.memory_pressure_threshold {
            1 // Moderate
        } else {
            0 // Normal
        };
        
        if self.memory_pressure_level > old_level {
            self.stats.pressure_events += 1;
        }
    }

    /// Get current memory pressure level
    /// **Requirements: 7.5**
    pub fn memory_pressure_level(&self) -> u8 {
        self.memory_pressure_level
    }

    /// Get recommended LOD bias based on memory pressure
    /// **Requirements: 7.5**
    pub fn get_lod_bias_for_pressure(&self) -> f32 {
        match self.memory_pressure_level {
            0 => 0.0,   // Normal - no bias
            1 => 0.5,   // Moderate - slight quality reduction
            2 => 1.0,   // High - medium quality reduction
            _ => 2.0,   // Critical - significant quality reduction
        }
    }

    /// Set memory pressure threshold
    pub fn set_memory_pressure_threshold(&mut self, threshold: usize) {
        self.memory_pressure_threshold = threshold;
        self.update_memory_pressure();
    }

    /// Set idle timeout
    pub fn set_idle_timeout(&mut self, timeout: Duration) {
        self.idle_timeout = timeout;
    }

    /// Record activity (resets idle timer)
    pub fn record_activity(&mut self) {
        self.last_activity = Instant::now();
    }

    /// Get total GPU memory usage
    pub fn total_gpu_memory(&self) -> usize {
        self.total_gpu_memory
    }

    /// Get peak GPU memory usage
    pub fn peak_gpu_memory(&self) -> usize {
        self.peak_gpu_memory
    }

    /// Get number of active allocations
    pub fn allocation_count(&self) -> usize {
        self.buffer_allocations.len()
    }

    /// Get statistics
    pub fn stats(&self) -> &ResourceStats {
        &self.stats
    }

    /// Reset statistics
    pub fn reset_stats(&mut self) {
        self.stats = ResourceStats::default();
    }

    /// Add a texture to the cache
    pub fn cache_texture(&mut self, name: &str, size: usize) {
        self.texture_cache.insert(name.to_string(), TextureCacheEntry {
            size,
            last_used: Instant::now(),
            usage_count: 1,
        });
    }

    /// Mark a texture as used
    pub fn touch_texture(&mut self, name: &str) {
        if let Some(entry) = self.texture_cache.get_mut(name) {
            entry.last_used = Instant::now();
            entry.usage_count += 1;
        }
    }

    /// Try to get a buffer from the pool
    pub fn try_get_pooled_buffer(&mut self, size: usize, buffer_type: BufferType) -> Option<usize> {
        // Find a suitable buffer in the pool
        let idx = self.buffer_pool.iter().position(|entry| {
            entry.buffer_type == buffer_type && entry.size >= size && entry.size <= size * 2
        });
        
        if let Some(idx) = idx {
            let entry = self.buffer_pool.remove(idx);
            self.stats.pool_hits += 1;
            Some(entry.size)
        } else {
            self.stats.pool_misses += 1;
            None
        }
    }

    /// Return a buffer to the pool
    pub fn return_to_pool(&mut self, size: usize, buffer_type: BufferType) {
        if self.buffer_pool.len() < self.max_pool_size {
            self.buffer_pool.push(BufferPoolEntry {
                size,
                buffer_type,
                last_used: Instant::now(),
            });
        }
    }

    /// Check if system is idle
    pub fn is_idle(&self) -> bool {
        Instant::now().duration_since(self.last_activity) > self.idle_timeout
    }

    /// Get time since last activity
    pub fn idle_duration(&self) -> Duration {
        Instant::now().duration_since(self.last_activity)
    }
}

impl Default for ResourceManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Information about released resources
#[derive(Debug, Clone, Default)]
pub struct ReleasedResources {
    pub buffer_count: usize,
    pub buffer_bytes: usize,
    pub texture_count: usize,
    pub texture_bytes: usize,
    pub pool_entries: usize,
}

impl ReleasedResources {
    /// Get total bytes released
    pub fn total_bytes(&self) -> usize {
        self.buffer_bytes + self.texture_bytes
    }
    
    /// Check if any resources were released
    pub fn any_released(&self) -> bool {
        self.buffer_count > 0 || self.texture_count > 0 || self.pool_entries > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allocation_tracking() {
        let mut rm = ResourceManager::new();
        
        rm.record_allocation("buffer1", 1024);
        assert_eq!(rm.total_gpu_memory(), 1024);
        assert_eq!(rm.allocation_count(), 1);
        
        rm.record_allocation("buffer2", 2048);
        assert_eq!(rm.total_gpu_memory(), 3072);
        assert_eq!(rm.allocation_count(), 2);
        
        rm.record_deallocation("buffer1");
        assert_eq!(rm.total_gpu_memory(), 2048);
        assert_eq!(rm.allocation_count(), 1);
    }

    #[test]
    fn test_peak_memory() {
        let mut rm = ResourceManager::new();
        
        rm.record_allocation("buffer1", 1024);
        rm.record_allocation("buffer2", 2048);
        assert_eq!(rm.peak_gpu_memory(), 3072);
        
        rm.record_deallocation("buffer1");
        rm.record_deallocation("buffer2");
        
        // Peak should remain at highest value
        assert_eq!(rm.peak_gpu_memory(), 3072);
        assert_eq!(rm.total_gpu_memory(), 0);
    }

    #[test]
    fn test_release_all() {
        let mut rm = ResourceManager::new();
        
        rm.record_allocation("buffer1", 1024);
        rm.record_allocation("buffer2", 2048);
        rm.cache_texture("texture1", 4096);
        
        let released = rm.release_all_resources();
        
        assert_eq!(released.buffer_count, 2);
        assert_eq!(released.buffer_bytes, 3072);
        assert_eq!(released.texture_count, 1);
        assert_eq!(released.texture_bytes, 4096);
        assert_eq!(rm.total_gpu_memory(), 0);
    }

    #[test]
    fn test_memory_pressure() {
        let mut rm = ResourceManager::new();
        rm.set_memory_pressure_threshold(1000);
        
        // Below threshold
        rm.record_allocation("small", 500);
        assert_eq!(rm.memory_pressure_level(), 0);
        
        // Above threshold
        rm.record_allocation("medium", 600);
        assert_eq!(rm.memory_pressure_level(), 1);
        
        // High pressure
        rm.record_allocation("large", 1000);
        assert!(rm.memory_pressure_level() >= 2);
    }
}
