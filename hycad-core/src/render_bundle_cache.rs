//! Render bundle caching system
//!
//! This module implements caching of render bundles per layer
//! for efficient command reuse when layer content hasn't changed.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AAModeProfile {
    Msaa,
    PostAa,
    Off,
}

impl AAModeProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Msaa => "msaa",
            Self::PostAa => "post_aa",
            Self::Off => "off",
        }
    }
}

/// Cached render bundle with version tracking
struct CachedBundle {
    bundle: wgpu::RenderBundle,
    version: u64,
    instance_start: u32,
    instance_count: u32,
    buffer_generation: u64,
    aa_profile: AAModeProfile,
}

/// Render bundle cache for efficient command reuse
pub struct RenderBundleCache {
    /// Cached render bundles per layer
    bundles: HashMap<String, CachedBundle>,
    /// Texture format for bundle creation
    format: wgpu::TextureFormat,
    /// Sample count for MSAA
    sample_count: u32,
}

impl RenderBundleCache {
    /// Create a new render bundle cache
    pub fn new(format: wgpu::TextureFormat, sample_count: u32) -> Self {
        Self {
            bundles: HashMap::new(),
            format,
            sample_count,
        }
    }

    /// Get or create bundle for layer
    pub fn get_or_create<F>(
        &mut self,
        device: &wgpu::Device,
        layer_name: &str,
        version: u64,
        instance_start: u32,
        instance_count: u32,
        buffer_generation: u64,
        aa_profile: AAModeProfile,
        create_fn: F,
    ) -> &wgpu::RenderBundle
    where
        F: FnOnce(&mut wgpu::RenderBundleEncoder),
    {
        // Check if we need to create a new bundle
        let needs_create = match self.bundles.get(layer_name) {
            Some(cached) => {
                cached.version != version
                    || cached.instance_start != instance_start
                    || cached.instance_count != instance_count
                    || cached.buffer_generation != buffer_generation
                    || cached.aa_profile != aa_profile
            }
            None => true,
        };

        if needs_create {
            // Create new bundle
            let mut encoder =
                device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                    label: Some(&format!("Layer {} Bundle", layer_name)),
                    color_formats: &[Some(self.format)],
                    depth_stencil: None,
                    sample_count: self.sample_count,
                    multiview: None,
                });

            create_fn(&mut encoder);

            let bundle = encoder.finish(&wgpu::RenderBundleDescriptor {
                label: Some(&format!("Layer {} Bundle", layer_name)),
            });

            self.bundles.insert(
                layer_name.to_string(),
                CachedBundle {
                    bundle,
                    version,
                    instance_start,
                    instance_count,
                    buffer_generation,
                    aa_profile,
                },
            );
        }

        &self.bundles.get(layer_name).unwrap().bundle
    }

    /// Check if bundle exists and is valid for given version
    pub fn is_valid(&self, layer_name: &str, version: u64) -> bool {
        self.bundles
            .get(layer_name)
            .map(|c| c.version == version)
            .unwrap_or(false)
    }

    /// Check if bundle exists and is valid for given version and range
    pub fn is_valid_with_range(
        &self,
        layer_name: &str,
        version: u64,
        instance_start: u32,
        instance_count: u32,
        buffer_generation: u64,
        aa_profile: AAModeProfile,
    ) -> bool {
        self.bundles
            .get(layer_name)
            .map(|c| {
                c.version == version
                    && c.instance_start == instance_start
                    && c.instance_count == instance_count
                    && c.buffer_generation == buffer_generation
                    && c.aa_profile == aa_profile
            })
            .unwrap_or(false)
    }

    /// Check whether an entry exists with matching version and range regardless of generation/AA profile.
    /// Useful for stale-cache mismatch diagnostics.
    pub fn has_entry_with_range(
        &self,
        layer_name: &str,
        version: u64,
        instance_start: u32,
        instance_count: u32,
    ) -> bool {
        self.bundles
            .get(layer_name)
            .map(|c| {
                c.version == version
                    && c.instance_start == instance_start
                    && c.instance_count == instance_count
            })
            .unwrap_or(false)
    }

    /// Get cached bundle if valid
    pub fn get(&self, layer_name: &str, version: u64) -> Option<&wgpu::RenderBundle> {
        self.bundles
            .get(layer_name)
            .filter(|c| c.version == version)
            .map(|c| &c.bundle)
    }

    /// Get cached bundle if version and range are valid
    pub fn get_with_range(
        &self,
        layer_name: &str,
        version: u64,
        instance_start: u32,
        instance_count: u32,
        buffer_generation: u64,
        aa_profile: AAModeProfile,
    ) -> Option<&wgpu::RenderBundle> {
        self.bundles
            .get(layer_name)
            .filter(|c| {
                c.version == version
                    && c.instance_start == instance_start
                    && c.instance_count == instance_count
                    && c.buffer_generation == buffer_generation
                    && c.aa_profile == aa_profile
            })
            .map(|c| &c.bundle)
    }

    /// Insert or update cached bundle
    pub fn insert_bundle(
        &mut self,
        layer_name: String,
        version: u64,
        instance_start: u32,
        instance_count: u32,
        buffer_generation: u64,
        aa_profile: AAModeProfile,
        bundle: wgpu::RenderBundle,
    ) {
        self.bundles.insert(
            layer_name,
            CachedBundle {
                bundle,
                version,
                instance_start,
                instance_count,
                buffer_generation,
                aa_profile,
            },
        );
    }

    /// Invalidate bundle for layer
    pub fn invalidate(&mut self, layer_name: &str) {
        self.bundles.remove(layer_name);
    }

    /// Clear all cached bundles
    pub fn clear(&mut self) {
        self.bundles.clear();
    }

    /// Get number of cached bundles
    pub fn len(&self) -> usize {
        self.bundles.len()
    }

    /// Check if cache is empty
    pub fn is_empty(&self) -> bool {
        self.bundles.is_empty()
    }

    /// Update sample count (invalidates all bundles)
    pub fn set_sample_count(&mut self, sample_count: u32) {
        if self.sample_count != sample_count {
            self.sample_count = sample_count;
            self.clear();
        }
    }

    /// Get layer names with cached bundles
    pub fn cached_layers(&self) -> Vec<&str> {
        self.bundles.keys().map(|s| s.as_str()).collect()
    }
}

/// Layer version tracker for cache invalidation
#[derive(Default)]
pub struct LayerVersionTracker {
    versions: HashMap<String, u64>,
}

impl LayerVersionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Get current version for layer
    pub fn get(&self, layer_name: &str) -> u64 {
        self.versions.get(layer_name).copied().unwrap_or(0)
    }

    /// Increment version for layer (marks as modified)
    pub fn increment(&mut self, layer_name: &str) -> u64 {
        let version = self.versions.entry(layer_name.to_string()).or_insert(0);
        *version += 1;
        *version
    }

    /// Set version for layer
    pub fn set(&mut self, layer_name: &str, version: u64) {
        self.versions.insert(layer_name.to_string(), version);
    }

    /// Clear all versions
    pub fn clear(&mut self) {
        self.versions.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_tracker() {
        let mut tracker = LayerVersionTracker::new();

        assert_eq!(tracker.get("layer1"), 0);

        let v1 = tracker.increment("layer1");
        assert_eq!(v1, 1);
        assert_eq!(tracker.get("layer1"), 1);

        let v2 = tracker.increment("layer1");
        assert_eq!(v2, 2);
    }
}
