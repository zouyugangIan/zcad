//! Tessellation cache for static geometry
//!
//! This module provides caching of tessellated meshes to avoid redundant computation
//! when rendering static geometry.

use crate::lyon_tessellator::{LyonTessellator, TessellatedMesh};
use hycad_core_types::{Entity, EntityId, Point2D};
use std::collections::{HashMap, HashSet};

/// Cached mesh with metadata
#[derive(Debug, Clone)]
pub struct CachedMesh {
    /// The tessellated mesh
    pub mesh: TessellatedMesh,
    /// Lineweight used for tessellation
    pub lineweight: f64,
    /// Whether the entity was closed
    pub closed: bool,
}

/// Tessellation cache for static geometry
///
/// Caches tessellated meshes by entity ID to avoid redundant computation.
/// Supports dirty tracking for invalidation when entities are modified.
#[derive(Debug, Default)]
pub struct TessellationCache {
    /// Cached meshes by entity ID
    cache: HashMap<EntityId, CachedMesh>,
    /// Set of dirty (invalidated) entity IDs
    dirty_entities: HashSet<EntityId>,
    /// Cache hit count for statistics
    hits: usize,
    /// Cache miss count for statistics
    misses: usize,
}

impl TessellationCache {
    /// Create a new empty tessellation cache
    pub fn new() -> Self {
        Self::default()
    }

    /// Get or create tessellated mesh for an entity
    ///
    /// Returns cached mesh if available and not dirty, otherwise tessellates
    /// the entity and caches the result.
    pub fn get_or_tessellate(
        &mut self,
        entity: &Entity,
        tessellator: &LyonTessellator,
        lineweight: f64,
    ) -> &TessellatedMesh {
        let entity_id = entity.id();

        // Check if we need to re-tessellate
        let needs_tessellation = self.dirty_entities.contains(&entity_id)
            || !self.cache.contains_key(&entity_id)
            || self
                .cache
                .get(&entity_id)
                .map(|c| c.lineweight != lineweight)
                .unwrap_or(false);

        if needs_tessellation {
            self.misses += 1;
            self.dirty_entities.remove(&entity_id);

            let (mesh, closed) = self.tessellate_entity(entity, tessellator, lineweight);

            self.cache.insert(
                entity_id,
                CachedMesh {
                    mesh,
                    lineweight,
                    closed,
                },
            );
        } else {
            self.hits += 1;
        }

        &self.cache.get(&entity_id).unwrap().mesh
    }

    /// Tessellate an entity based on its type
    fn tessellate_entity(
        &self,
        entity: &Entity,
        tessellator: &LyonTessellator,
        lineweight: f64,
    ) -> (TessellatedMesh, bool) {
        match entity {
            Entity::Line { start, end, .. } => {
                let points = vec![*start, *end];
                (
                    tessellator.tessellate_path(&points, false, lineweight),
                    false,
                )
            }
            Entity::Circle { center, radius, .. } => (
                tessellator.tessellate_circle(*center, *radius, lineweight),
                true,
            ),
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                ..
            } => (
                tessellator.tessellate_arc(*center, *radius, *start_angle, *end_angle, lineweight),
                false,
            ),
            Entity::Polyline {
                points,
                bulges,
                closed,
                ..
            } => {
                let expanded = self.polyline_to_points(points, bulges, *closed);
                (
                    tessellator.tessellate_path(&expanded, *closed, lineweight),
                    *closed,
                )
            }
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                ..
            } => {
                // Tessellate ellipse as a polyline approximation
                let points = self.ellipse_to_points(
                    *center,
                    *major_axis,
                    *minor_axis_ratio,
                    *start_angle,
                    *end_angle,
                );
                let closed = (*end_angle - *start_angle).abs() >= std::f64::consts::TAU - 0.001;
                (
                    tessellator.tessellate_path(&points, closed, lineweight),
                    closed,
                )
            }
            Entity::Spline { control_points, .. } => {
                // For splines, use control points as approximation
                // In production, this should use NURBS evaluation
                (
                    tessellator.tessellate_path(control_points, false, lineweight),
                    false,
                )
            }
            _ => {
                // Return empty mesh for unsupported entity types
                (TessellatedMesh::default(), false)
            }
        }
    }

    /// Convert ellipse to polyline points
    fn ellipse_to_points(
        &self,
        center: Point2D,
        major_axis: Point2D,
        minor_axis_ratio: f64,
        start_angle: f64,
        end_angle: f64,
    ) -> Vec<Point2D> {
        let major_length = (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt();
        let minor_length = major_length * minor_axis_ratio;
        let rotation = major_axis.y.atan2(major_axis.x);

        let angle_span = end_angle - start_angle;
        let num_segments = ((angle_span.abs() * major_length / 0.5).ceil() as usize)
            .max(16)
            .min(360);

        (0..=num_segments)
            .map(|i| {
                let t = i as f64 / num_segments as f64;
                let angle = start_angle + t * angle_span;

                let x_local = major_length * angle.cos();
                let y_local = minor_length * angle.sin();

                let cos_rot = rotation.cos();
                let sin_rot = rotation.sin();

                Point2D::new(
                    center.x + x_local * cos_rot - y_local * sin_rot,
                    center.y + x_local * sin_rot + y_local * cos_rot,
                )
            })
            .collect()
    }

    fn polyline_to_points(&self, points: &[Point2D], bulges: &[f64], closed: bool) -> Vec<Point2D> {
        if points.len() < 2 {
            return Vec::new();
        }

        let mut out = Vec::new();

        for i in 0..points.len() {
            let next = if i + 1 < points.len() {
                i + 1
            } else if closed {
                0
            } else {
                continue;
            };
            let start = points[i];
            let end = points[next];
            let bulge = bulges.get(i).copied().unwrap_or(0.0);

            let segment_points = if bulge.abs() < 1e-12 {
                vec![start, end]
            } else {
                self.bulge_arc_to_points(start, end, bulge)
            };

            for (idx, point) in segment_points.iter().enumerate() {
                if idx == 0 && out.last() == Some(point) {
                    continue;
                }
                out.push(*point);
            }
        }

        if closed && out.len() > 1 {
            if let Some(last) = out.last() {
                if *last == out[0] {
                    out.pop();
                }
            }
        }

        out
    }

    fn bulge_arc_to_points(&self, start: Point2D, end: Point2D, bulge: f64) -> Vec<Point2D> {
        if bulge.abs() < 1e-12 {
            return vec![start, end];
        }

        let chord_x = end.x - start.x;
        let chord_y = end.y - start.y;
        let chord_length = (chord_x * chord_x + chord_y * chord_y).sqrt();
        if chord_length < 1e-12 {
            return Vec::new();
        }

        let theta = 4.0 * bulge.atan();
        let half_theta = theta / 2.0;
        let sin_half = half_theta.sin();
        if sin_half.abs() < 1e-12 {
            return vec![start, end];
        }

        let radius = chord_length / (2.0 * sin_half.abs());
        let sagitta = radius * (1.0 - half_theta.cos());
        let mid = Point2D::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);

        let chord_dir_x = chord_x / chord_length;
        let chord_dir_y = chord_y / chord_length;
        let (perp_x, perp_y) = if bulge > 0.0 {
            (-chord_dir_y, chord_dir_x)
        } else {
            (chord_dir_y, -chord_dir_x)
        };

        let center = Point2D::new(
            mid.x + perp_x * (radius - sagitta),
            mid.y + perp_y * (radius - sagitta),
        );

        let start_angle = (start.y - center.y).atan2(start.x - center.x);
        let end_angle = (end.y - center.y).atan2(end.x - center.x);
        let ccw = bulge > 0.0;

        self.tessellate_arc_points(center, radius, start_angle, end_angle, ccw)
    }

    fn tessellate_arc_points(
        &self,
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        ccw: bool,
    ) -> Vec<Point2D> {
        let two_pi = 2.0 * std::f64::consts::PI;

        let normalize_angle = |a: f64| -> f64 {
            let mut normalized = a % two_pi;
            if normalized < 0.0 {
                normalized += two_pi;
            }
            normalized
        };

        let sa = normalize_angle(start_angle);
        let ea = normalize_angle(end_angle);

        let sweep = if ccw {
            if ea >= sa {
                ea - sa
            } else {
                (two_pi - sa) + ea
            }
        } else {
            if sa >= ea {
                sa - ea
            } else {
                (two_pi - ea) + sa
            }
        };

        if sweep < 1e-12 {
            return Vec::new();
        }

        let radius_factor = if radius < 10.0 { 2.0 } else { 1.0 };
        let base_segs = ((sweep / std::f64::consts::PI) * 8.0 * radius_factor) as usize;
        let min_segs = if radius < 10.0 { 8 } else { 4 };
        let segs = base_segs.clamp(min_segs, 64);

        let step = sweep / segs as f64;
        let mut points = Vec::with_capacity(segs + 1);
        points.push(Point2D::new(
            center.x + radius * start_angle.cos(),
            center.y + radius * start_angle.sin(),
        ));

        for i in 1..=segs {
            let angle = if ccw {
                start_angle + step * i as f64
            } else {
                start_angle - step * i as f64
            };
            points.push(Point2D::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            ));
        }

        points
    }

    /// Invalidate cache for a modified entity
    pub fn invalidate(&mut self, entity_id: EntityId) {
        self.dirty_entities.insert(entity_id);
    }

    /// Invalidate multiple entities
    pub fn invalidate_many(&mut self, entity_ids: impl IntoIterator<Item = EntityId>) {
        self.dirty_entities.extend(entity_ids);
    }

    /// Clear entire cache
    pub fn clear(&mut self) {
        self.cache.clear();
        self.dirty_entities.clear();
        self.hits = 0;
        self.misses = 0;
    }

    /// Remove a specific entity from cache
    pub fn remove(&mut self, entity_id: &EntityId) {
        self.cache.remove(entity_id);
        self.dirty_entities.remove(entity_id);
    }

    /// Get cache statistics
    pub fn stats(&self) -> TessellationCacheStats {
        TessellationCacheStats {
            cached_count: self.cache.len(),
            dirty_count: self.dirty_entities.len(),
            hits: self.hits,
            misses: self.misses,
            hit_rate: if self.hits + self.misses > 0 {
                self.hits as f64 / (self.hits + self.misses) as f64
            } else {
                0.0
            },
        }
    }

    /// Check if an entity is cached
    pub fn contains(&self, entity_id: &EntityId) -> bool {
        self.cache.contains_key(entity_id) && !self.dirty_entities.contains(entity_id)
    }

    /// Get the number of cached meshes
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// Check if cache is empty
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }
}

/// Tessellation cache statistics
#[derive(Debug, Clone, Copy)]
pub struct TessellationCacheStats {
    /// Number of cached meshes
    pub cached_count: usize,
    /// Number of dirty (invalidated) entries
    pub dirty_count: usize,
    /// Number of cache hits
    pub hits: usize,
    /// Number of cache misses
    pub misses: usize,
    /// Hit rate (0.0 to 1.0)
    pub hit_rate: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::LineStyle;
    use uuid::Uuid;

    #[test]
    fn test_cache_creation() {
        let cache = TessellationCache::new();
        assert!(cache.is_empty());
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn test_cache_line() {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();

        let entity = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(100.0, 100.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };

        // First call should miss
        let mesh1 = cache.get_or_tessellate(&entity, &tessellator, 2.0);
        assert!(!mesh1.vertices.is_empty());

        let stats = cache.stats();
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.hits, 0);

        // Second call should hit
        let _mesh2 = cache.get_or_tessellate(&entity, &tessellator, 2.0);

        let stats = cache.stats();
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.hits, 1);
    }

    #[test]
    fn test_cache_invalidation() {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();

        let entity_id = Uuid::new_v4();
        let entity = Entity::Line {
            id: entity_id,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(100.0, 100.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };

        // Cache the entity
        cache.get_or_tessellate(&entity, &tessellator, 2.0);
        assert!(cache.contains(&entity_id));

        // Invalidate
        cache.invalidate(entity_id);
        assert!(!cache.contains(&entity_id));

        // Next call should miss
        cache.get_or_tessellate(&entity, &tessellator, 2.0);

        let stats = cache.stats();
        assert_eq!(stats.misses, 2);
    }

    #[test]
    fn test_lineweight_change_invalidates() {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();

        let entity = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(100.0, 100.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };

        // Cache with lineweight 2.0
        cache.get_or_tessellate(&entity, &tessellator, 2.0);

        // Request with different lineweight should miss
        cache.get_or_tessellate(&entity, &tessellator, 5.0);

        let stats = cache.stats();
        assert_eq!(stats.misses, 2);
    }
}
