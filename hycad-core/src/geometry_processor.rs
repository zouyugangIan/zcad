/// 2D Geometry Processing Pipeline
///
/// This module implements the processing pipeline that converts CAD entities into
/// render-ready geometry data. Features include:
/// - ProcessedGeometry structure for GPU-ready data
/// - Entity-specific processing methods for all 2D entity types
/// - View-scale aware adaptive tessellation
/// - Parallel processing with Rayon for large datasets
/// - Geometry caching system for performance
use crate::{Entity, GeometryKernel, Point2D, Precision};
use hycad_core_types::{HatchBoundaryPath, HatchEdge};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Primitive type for rendering
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveType {
    /// Line list (pairs of vertices)
    LineList,
    /// Line strip (connected vertices)
    LineStrip,
    /// Line loop (closed line strip)
    LineLoop,
    /// Triangle list for filled shapes
    TriangleList,
    /// Points
    Points,
}

/// Processed geometry ready for GPU rendering
#[derive(Debug, Clone)]
pub struct ProcessedGeometry {
    /// Vertex positions in 2D
    pub vertices: Vec<Point2D>,
    /// Index buffer for indexed rendering (optional)
    pub indices: Option<Vec<u32>>,
    /// Primitive type for rendering
    pub primitive_type: PrimitiveType,
    /// Color data (RGBA) per vertex or per primitive
    pub colors: Vec<[f32; 4]>,
    /// Line width for line primitives
    pub line_width: f32,
}

impl ProcessedGeometry {
    /// Create a new processed geometry
    pub fn new(primitive_type: PrimitiveType) -> Self {
        Self {
            vertices: Vec::new(),
            indices: None,
            primitive_type,
            colors: Vec::new(),
            line_width: 1.0,
        }
    }

    /// Create with pre-allocated capacity
    pub fn with_capacity(primitive_type: PrimitiveType, vertex_capacity: usize) -> Self {
        Self {
            vertices: Vec::with_capacity(vertex_capacity),
            indices: None,
            primitive_type,
            colors: Vec::with_capacity(vertex_capacity),
            line_width: 1.0,
        }
    }

    /// Add a vertex with color
    pub fn add_vertex(&mut self, position: Point2D, color: [f32; 4]) {
        self.vertices.push(position);
        self.colors.push(color);
    }

    /// Set indices for indexed rendering
    pub fn set_indices(&mut self, indices: Vec<u32>) {
        self.indices = Some(indices);
    }

    /// Set line width
    pub fn set_line_width(&mut self, width: f32) {
        self.line_width = width;
    }

    /// Get vertex count
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// Get index count
    pub fn index_count(&self) -> usize {
        self.indices.as_ref().map(|i| i.len()).unwrap_or(0)
    }

    /// Check if geometry is empty
    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }
}

/// Cache entry for processed geometry
#[derive(Debug, Clone)]
struct CacheEntry {
    /// Processed geometry data
    geometry: ProcessedGeometry,
    /// View scale at which this was processed
    view_scale: f64,
    /// Timestamp for cache eviction
    last_used: std::time::Instant,
}

/// Geometry processor with caching
pub struct GeometryProcessor {
    /// Geometry kernel for high-precision calculations
    kernel: GeometryKernel,
    /// Cache of processed geometry by entity ID
    cache: Arc<Mutex<HashMap<uuid::Uuid, CacheEntry>>>,
    /// Enable parallel processing
    enable_parallel: bool,
    /// Cache size limit (number of entries)
    cache_size_limit: usize,
}

impl GeometryProcessor {
    /// Create a new geometry processor
    pub fn new() -> Self {
        Self {
            kernel: GeometryKernel::new(),
            cache: Arc::new(Mutex::new(HashMap::new())),
            enable_parallel: true,
            cache_size_limit: 10000,
        }
    }

    /// Create with custom geometry kernel
    pub fn with_kernel(kernel: GeometryKernel) -> Self {
        Self {
            kernel,
            cache: Arc::new(Mutex::new(HashMap::new())),
            enable_parallel: true,
            cache_size_limit: 10000,
        }
    }

    /// Set precision level
    pub fn set_precision(&mut self, precision: Precision) {
        self.kernel.set_precision(precision);
        // Clear cache when precision changes
        self.clear_cache();
    }

    /// Enable or disable parallel processing
    pub fn set_parallel_processing(&mut self, enabled: bool) {
        self.enable_parallel = enabled;
    }

    /// Set cache size limit
    pub fn set_cache_size_limit(&mut self, limit: usize) {
        self.cache_size_limit = limit;
    }

    /// Clear the geometry cache
    pub fn clear_cache(&self) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.clear();
        }
    }

    /// Process a single entity into render-ready geometry
    pub fn process_entity(
        &self,
        entity: &Entity,
        view_scale: f64,
        color: [f32; 4],
    ) -> ProcessedGeometry {
        // Check cache first
        if let Some(cached) = self.get_from_cache(entity.id(), view_scale) {
            return cached;
        }

        // Process based on entity type
        let geometry = match entity {
            Entity::Line { .. } => self.process_line(entity, color),
            Entity::Circle { .. } => self.process_circle(entity, view_scale, color),
            Entity::Arc { .. } => self.process_arc(entity, view_scale, color),
            Entity::Ellipse { .. } => self.process_ellipse(entity, view_scale, color),
            Entity::Polyline { .. } => self.process_polyline(entity, view_scale, color),
            Entity::Point { .. } => self.process_point(entity, color),
            Entity::Text { .. } => self.process_text(entity, color),
            Entity::Spline { .. } => self.process_spline(entity, view_scale, color),
            Entity::Hatch { .. } => self.process_hatch(entity, color),
            Entity::Dimension { .. } => self.process_dimension(entity, color),
            Entity::Insert { .. } => self.process_insert(entity, color),
            Entity::ConstructionLine { .. } => self.process_construction_line(entity, color),
            Entity::Ray { .. } => self.process_ray(entity, color),
            Entity::Solid { .. } => self.process_solid(entity, color),
            Entity::Leader { .. } => self.process_leader(entity, color),
        };

        // Cache the result
        self.add_to_cache(entity.id(), geometry.clone(), view_scale);

        geometry
    }

    /// Process multiple entities in parallel
    pub fn process_entities(
        &self,
        entities: &[Entity],
        view_scale: f64,
        colors: &[[f32; 4]],
    ) -> Vec<ProcessedGeometry> {
        if self.enable_parallel && entities.len() > 100 {
            // Use Rayon for parallel processing
            #[cfg(feature = "rayon")]
            {
                use rayon::prelude::*;
                entities
                    .par_iter()
                    .zip(colors.par_iter())
                    .map(|(entity, color)| self.process_entity(entity, view_scale, *color))
                    .collect()
            }

            #[cfg(not(feature = "rayon"))]
            {
                // Fallback to sequential processing
                entities
                    .iter()
                    .zip(colors.iter())
                    .map(|(entity, color)| self.process_entity(entity, view_scale, *color))
                    .collect()
            }
        } else {
            // Sequential processing for small datasets
            entities
                .iter()
                .zip(colors.iter())
                .map(|(entity, color)| self.process_entity(entity, view_scale, *color))
                .collect()
        }
    }

    /// Process a line entity
    fn process_line(&self, entity: &Entity, color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::Line {
            start, end, style, ..
        } = entity
        {
            let mut geometry = ProcessedGeometry::new(PrimitiveType::LineList);
            geometry.add_vertex(*start, color);
            geometry.add_vertex(*end, color);
            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineList)
        }
    }

    /// Process a circle entity
    fn process_circle(
        &self,
        entity: &Entity,
        view_scale: f64,
        color: [f32; 4],
    ) -> ProcessedGeometry {
        if let Entity::Circle { style, .. } = entity {
            let points = self.kernel.adaptive_subdivide_curve(entity, view_scale);
            let mut geometry =
                ProcessedGeometry::with_capacity(PrimitiveType::LineLoop, points.len());

            for point in points {
                geometry.add_vertex(point, color);
            }

            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineLoop)
        }
    }

    /// Process an arc entity
    fn process_arc(&self, entity: &Entity, view_scale: f64, color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::Arc { style, .. } = entity {
            let points = self.kernel.adaptive_subdivide_curve(entity, view_scale);
            let mut geometry =
                ProcessedGeometry::with_capacity(PrimitiveType::LineStrip, points.len());

            for point in points {
                geometry.add_vertex(point, color);
            }

            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineStrip)
        }
    }

    /// Process an ellipse entity
    fn process_ellipse(
        &self,
        entity: &Entity,
        view_scale: f64,
        color: [f32; 4],
    ) -> ProcessedGeometry {
        if let Entity::Ellipse {
            style,
            start_angle,
            end_angle,
            ..
        } = entity
        {
            let points = self.kernel.adaptive_subdivide_curve(entity, view_scale);

            // Determine if it's a full ellipse or an arc
            let is_full_ellipse =
                (end_angle - start_angle).abs() >= 2.0 * std::f64::consts::PI - 0.001;
            let primitive_type = if is_full_ellipse {
                PrimitiveType::LineLoop
            } else {
                PrimitiveType::LineStrip
            };

            let mut geometry = ProcessedGeometry::with_capacity(primitive_type, points.len());

            for point in points {
                geometry.add_vertex(point, color);
            }

            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineStrip)
        }
    }

    /// Process a polyline entity
    fn process_polyline(
        &self,
        entity: &Entity,
        view_scale: f64,
        color: [f32; 4],
    ) -> ProcessedGeometry {
        if let Entity::Polyline {
            points,
            closed,
            style,
            ..
        } = entity
        {
            // Apply Douglas-Peucker simplification based on view scale
            let tolerance = self.kernel.precision().adaptive_tolerance(view_scale);
            let simplified_points = if points.len() > 100 {
                self.kernel.simplify_polyline(points, tolerance)
            } else {
                points.clone()
            };

            let primitive_type = if *closed {
                PrimitiveType::LineLoop
            } else {
                PrimitiveType::LineStrip
            };

            let mut geometry =
                ProcessedGeometry::with_capacity(primitive_type, simplified_points.len());

            for point in simplified_points {
                geometry.add_vertex(point, color);
            }

            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineStrip)
        }
    }

    /// Process a point entity
    fn process_point(&self, entity: &Entity, color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::Point {
            position, style, ..
        } = entity
        {
            let mut geometry = ProcessedGeometry::new(PrimitiveType::Points);
            geometry.add_vertex(*position, color);
            geometry.set_line_width(style.width * 2.0); // Points are typically larger
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::Points)
        }
    }

    /// Process a text entity (placeholder - text is rendered separately)
    fn process_text(&self, entity: &Entity, _color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::Text { position: _, .. } = entity {
            // Text rendering is handled by the text renderer
            // Return empty geometry for the main render pass
            ProcessedGeometry::new(PrimitiveType::Points)
        } else {
            ProcessedGeometry::new(PrimitiveType::Points)
        }
    }

    fn process_spline(
        &self,
        entity: &Entity,
        view_scale: f64,
        color: [f32; 4],
    ) -> ProcessedGeometry {
        if let Entity::Spline { style, closed, .. } = entity {
            let points = self.kernel.adaptive_subdivide_curve(entity, view_scale);
            let primitive_type = if *closed {
                PrimitiveType::LineLoop
            } else {
                PrimitiveType::LineStrip
            };
            let mut geometry = ProcessedGeometry::with_capacity(primitive_type, points.len());
            for point in points {
                geometry.add_vertex(point, color);
            }
            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineStrip)
        }
    }

    fn process_hatch(&self, entity: &Entity, color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::Hatch {
            boundary_paths,
            style,
            ..
        } = entity
        {
            let mut geometry = ProcessedGeometry::new(PrimitiveType::LineList);
            for path in boundary_paths {
                match path {
                    HatchBoundaryPath::Polyline {
                        vertices,
                        bulges: _,
                        closed,
                    } => {
                        for pair in vertices.windows(2) {
                            Self::add_line_segment(&mut geometry, pair[0], pair[1], color);
                        }
                        if *closed && vertices.len() > 2 {
                            Self::add_line_segment(
                                &mut geometry,
                                vertices[vertices.len() - 1],
                                vertices[0],
                                color,
                            );
                        }
                    }
                    HatchBoundaryPath::Edges(edges) => {
                        for edge in edges {
                            match edge {
                                HatchEdge::Line { start, end } => {
                                    Self::add_line_segment(&mut geometry, *start, *end, color);
                                }
                                HatchEdge::Arc {
                                    center,
                                    radius,
                                    start_angle,
                                    end_angle,
                                    ccw,
                                } => {
                                    let points = Self::sample_arc_points(
                                        *center,
                                        *radius,
                                        *start_angle,
                                        *end_angle,
                                        *ccw,
                                        24,
                                    );
                                    for pair in points.windows(2) {
                                        Self::add_line_segment(
                                            &mut geometry,
                                            pair[0],
                                            pair[1],
                                            color,
                                        );
                                    }
                                }
                                HatchEdge::EllipticArc {
                                    center,
                                    major_axis,
                                    minor_ratio,
                                    start_param,
                                    end_param,
                                } => {
                                    let points = Self::sample_elliptic_arc_points(
                                        *center,
                                        *major_axis,
                                        *minor_ratio,
                                        *start_param,
                                        *end_param,
                                        32,
                                    );
                                    for pair in points.windows(2) {
                                        Self::add_line_segment(
                                            &mut geometry,
                                            pair[0],
                                            pair[1],
                                            color,
                                        );
                                    }
                                }
                                HatchEdge::Spline { control_points, .. } => {
                                    for pair in control_points.windows(2) {
                                        Self::add_line_segment(
                                            &mut geometry,
                                            pair[0],
                                            pair[1],
                                            color,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineList)
        }
    }

    fn process_dimension(&self, entity: &Entity, color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::Dimension {
            definition_point,
            text_midpoint,
            definition_point_1,
            definition_point_2,
            definition_point_3,
            style,
            ..
        } = entity
        {
            let mut geometry = ProcessedGeometry::new(PrimitiveType::LineList);
            Self::add_line_segment(&mut geometry, *definition_point, *text_midpoint, color);

            if let Some(p1) = definition_point_1 {
                Self::add_line_segment(&mut geometry, *definition_point, *p1, color);
            }
            if let Some(p2) = definition_point_2 {
                Self::add_line_segment(&mut geometry, *definition_point, *p2, color);
            }
            if let Some(p3) = definition_point_3 {
                Self::add_line_segment(&mut geometry, *definition_point, *p3, color);
            }
            if let (Some(p1), Some(p2)) = (definition_point_1, definition_point_2) {
                Self::add_line_segment(&mut geometry, *p1, *p2, color);
            }

            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineList)
        }
    }

    fn process_insert(&self, entity: &Entity, color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::Insert {
            position,
            scale,
            style,
            ..
        } = entity
        {
            let extent = (scale.x.abs() + scale.y.abs()).max(2.0) * 0.5;
            let mut geometry = ProcessedGeometry::new(PrimitiveType::LineList);
            Self::add_line_segment(
                &mut geometry,
                Point2D::new(position.x - extent, position.y),
                Point2D::new(position.x + extent, position.y),
                color,
            );
            Self::add_line_segment(
                &mut geometry,
                Point2D::new(position.x, position.y - extent),
                Point2D::new(position.x, position.y + extent),
                color,
            );
            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineList)
        }
    }

    fn process_construction_line(&self, entity: &Entity, color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::ConstructionLine {
            position,
            direction,
            style,
            ..
        } = entity
        {
            let length = 10_000.0;
            let dir_len = (direction.x * direction.x + direction.y * direction.y).sqrt();
            let (dx, dy) = if dir_len > f64::EPSILON {
                (direction.x / dir_len, direction.y / dir_len)
            } else {
                (1.0, 0.0)
            };
            let mut geometry = ProcessedGeometry::new(PrimitiveType::LineList);
            Self::add_line_segment(
                &mut geometry,
                Point2D::new(position.x - dx * length, position.y - dy * length),
                Point2D::new(position.x + dx * length, position.y + dy * length),
                color,
            );
            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineList)
        }
    }

    fn process_ray(&self, entity: &Entity, color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::Ray {
            start,
            direction,
            style,
            ..
        } = entity
        {
            let length = 10_000.0;
            let dir_len = (direction.x * direction.x + direction.y * direction.y).sqrt();
            let (dx, dy) = if dir_len > f64::EPSILON {
                (direction.x / dir_len, direction.y / dir_len)
            } else {
                (1.0, 0.0)
            };
            let end = Point2D::new(start.x + dx * length, start.y + dy * length);
            let mut geometry = ProcessedGeometry::new(PrimitiveType::LineList);
            Self::add_line_segment(&mut geometry, *start, end, color);
            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineList)
        }
    }

    fn process_solid(&self, entity: &Entity, color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::Solid {
            point1,
            point2,
            point3,
            point4,
            ..
        } = entity
        {
            let mut geometry = ProcessedGeometry::new(PrimitiveType::TriangleList);
            geometry.add_vertex(*point1, color);
            geometry.add_vertex(*point2, color);
            geometry.add_vertex(*point3, color);
            geometry.add_vertex(*point4, color);
            geometry.set_indices(vec![0, 1, 2, 0, 2, 3]);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::TriangleList)
        }
    }

    fn process_leader(&self, entity: &Entity, color: [f32; 4]) -> ProcessedGeometry {
        if let Entity::Leader {
            vertices, style, ..
        } = entity
        {
            let mut geometry =
                ProcessedGeometry::with_capacity(PrimitiveType::LineStrip, vertices.len());
            for vertex in vertices {
                geometry.add_vertex(*vertex, color);
            }
            geometry.set_line_width(style.width);
            geometry
        } else {
            ProcessedGeometry::new(PrimitiveType::LineStrip)
        }
    }

    fn add_line_segment(
        geometry: &mut ProcessedGeometry,
        start: Point2D,
        end: Point2D,
        color: [f32; 4],
    ) {
        geometry.add_vertex(start, color);
        geometry.add_vertex(end, color);
    }

    fn sample_arc_points(
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        ccw: bool,
        segments: usize,
    ) -> Vec<Point2D> {
        let mut sweep = end_angle - start_angle;
        if ccw {
            while sweep < 0.0 {
                sweep += std::f64::consts::TAU;
            }
        } else {
            while sweep > 0.0 {
                sweep -= std::f64::consts::TAU;
            }
        }
        let step = sweep / segments.max(1) as f64;
        (0..=segments.max(1))
            .map(|i| {
                let angle = start_angle + step * i as f64;
                Point2D::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                )
            })
            .collect()
    }

    fn sample_elliptic_arc_points(
        center: Point2D,
        major_axis: Point2D,
        minor_ratio: f64,
        start_param: f64,
        end_param: f64,
        segments: usize,
    ) -> Vec<Point2D> {
        let major_len = (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt();
        let minor_len = major_len * minor_ratio.abs();
        let rotation = major_axis.y.atan2(major_axis.x);
        let step = (end_param - start_param) / segments.max(1) as f64;
        (0..=segments.max(1))
            .map(|i| {
                let t = start_param + step * i as f64;
                let lx = major_len * t.cos();
                let ly = minor_len * t.sin();
                let cos_r = rotation.cos();
                let sin_r = rotation.sin();
                Point2D::new(
                    center.x + lx * cos_r - ly * sin_r,
                    center.y + lx * sin_r + ly * cos_r,
                )
            })
            .collect()
    }

    /// Get geometry from cache if available and valid
    fn get_from_cache(&self, entity_id: uuid::Uuid, view_scale: f64) -> Option<ProcessedGeometry> {
        if let Ok(mut cache) = self.cache.lock() {
            if let Some(entry) = cache.get_mut(&entity_id) {
                // Check if cached geometry is still valid for this view scale
                // Allow 10% tolerance in scale change before reprocessing
                let scale_ratio =
                    (entry.view_scale / view_scale).max(view_scale / entry.view_scale);
                if scale_ratio < 1.1 {
                    entry.last_used = std::time::Instant::now();
                    return Some(entry.geometry.clone());
                }
            }
        }
        None
    }

    /// Add processed geometry to cache
    fn add_to_cache(&self, entity_id: uuid::Uuid, geometry: ProcessedGeometry, view_scale: f64) {
        if let Ok(mut cache) = self.cache.lock() {
            // Evict old entries if cache is full
            if cache.len() >= self.cache_size_limit {
                self.evict_oldest_entries(&mut cache);
            }

            cache.insert(
                entity_id,
                CacheEntry {
                    geometry,
                    view_scale,
                    last_used: std::time::Instant::now(),
                },
            );
        }
    }

    /// Evict oldest cache entries (LRU eviction)
    fn evict_oldest_entries(&self, cache: &mut HashMap<uuid::Uuid, CacheEntry>) {
        let evict_count = cache.len() / 4; // Evict 25% of entries

        // Find oldest entries
        let mut entries: Vec<_> = cache
            .iter()
            .map(|(id, entry)| (*id, entry.last_used))
            .collect();
        entries.sort_by_key(|(_, time)| *time);

        // Remove oldest entries
        for (id, _) in entries.iter().take(evict_count) {
            cache.remove(id);
        }
    }

    /// Get cache statistics
    pub fn cache_stats(&self) -> CacheStats {
        match self.cache.lock() { Ok(cache) => {
            CacheStats {
                entry_count: cache.len(),
                capacity: self.cache_size_limit,
            }
        } _ => {
            CacheStats {
                entry_count: 0,
                capacity: self.cache_size_limit,
            }
        }}
    }

    /// Get current precision level
    pub fn precision(&self) -> Precision {
        self.kernel.precision()
    }
}

impl Default for GeometryProcessor {
    fn default() -> Self {
        Self::new()
    }
}

/// Cache statistics
#[derive(Debug, Clone, Copy)]
pub struct CacheStats {
    pub entry_count: usize,
    pub capacity: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LineStyle;
    use uuid::Uuid;

    #[test]
    fn test_processed_geometry_creation() {
        let mut geometry = ProcessedGeometry::new(PrimitiveType::LineList);
        assert!(geometry.is_empty());

        geometry.add_vertex(Point2D::new(0.0, 0.0), [1.0, 0.0, 0.0, 1.0]);
        geometry.add_vertex(Point2D::new(1.0, 1.0), [1.0, 0.0, 0.0, 1.0]);

        assert_eq!(geometry.vertex_count(), 2);
        assert!(!geometry.is_empty());
    }

    #[test]
    fn test_geometry_processor_creation() {
        let processor = GeometryProcessor::new();
        assert_eq!(processor.cache_stats().entry_count, 0);
    }

    #[test]
    fn test_process_line() {
        let processor = GeometryProcessor::new();
        let line = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let color = [1.0, 0.0, 0.0, 1.0];
        let geometry = processor.process_entity(&line, 1.0, color);

        assert_eq!(geometry.primitive_type, PrimitiveType::LineList);
        assert_eq!(geometry.vertex_count(), 2);
        assert_eq!(geometry.vertices[0], Point2D::new(0.0, 0.0));
        assert_eq!(geometry.vertices[1], Point2D::new(10.0, 10.0));
    }

    #[test]
    fn test_process_circle() {
        let processor = GeometryProcessor::new();
        let circle = Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(0.0, 0.0),
            radius: 10.0,
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let color = [0.0, 1.0, 0.0, 1.0];
        let geometry = processor.process_entity(&circle, 1.0, color);

        assert_eq!(geometry.primitive_type, PrimitiveType::LineLoop);
        assert!(geometry.vertex_count() >= 8); // At least 8 segments
    }

    #[test]
    fn test_process_polyline() {
        let processor = GeometryProcessor::new();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(1.0, 1.0),
            Point2D::new(2.0, 0.0),
            Point2D::new(3.0, 1.0),
        ];

        let polyline = Entity::Polyline {
            id: Uuid::new_v4(),
            points: points.clone(),
            bulges: vec![0.0; points.len()],
            closed: false,
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let color = [0.0, 0.0, 1.0, 1.0];
        let geometry = processor.process_entity(&polyline, 1.0, color);

        assert_eq!(geometry.primitive_type, PrimitiveType::LineStrip);
        assert!(geometry.vertex_count() >= 2);
    }

    #[test]
    fn test_geometry_caching() {
        let processor = GeometryProcessor::new();
        let line = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let color = [1.0, 0.0, 0.0, 1.0];

        // First processing - should cache
        let _geometry1 = processor.process_entity(&line, 1.0, color);
        assert_eq!(processor.cache_stats().entry_count, 1);

        // Second processing with same scale - should use cache
        let _geometry2 = processor.process_entity(&line, 1.0, color);
        assert_eq!(processor.cache_stats().entry_count, 1);

        // Clear cache
        processor.clear_cache();
        assert_eq!(processor.cache_stats().entry_count, 0);
    }

    #[test]
    fn test_process_multiple_entities() {
        let processor = GeometryProcessor::new();
        let entities = vec![
            Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(0.0, 0.0),
                end: Point2D::new(1.0, 1.0),
                style: LineStyle::default(),
                layer: "test".to_string(),
            },
            Entity::Circle {
                id: Uuid::new_v4(),
                center: Point2D::new(5.0, 5.0),
                radius: 2.0,
                style: LineStyle::default(),
                layer: "test".to_string(),
            },
        ];

        let colors = vec![[1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0]];
        let geometries = processor.process_entities(&entities, 1.0, &colors);

        assert_eq!(geometries.len(), 2);
        assert_eq!(geometries[0].primitive_type, PrimitiveType::LineList);
        assert_eq!(geometries[1].primitive_type, PrimitiveType::LineLoop);
    }

    #[test]
    fn test_process_spline() {
        let processor = GeometryProcessor::new();
        let spline = Entity::Spline {
            id: Uuid::new_v4(),
            control_points: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(5.0, 10.0),
                Point2D::new(10.0, 0.0),
            ],
            degree: 2,
            closed: false,
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            weights: Vec::new(),
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let geometry = processor.process_entity(&spline, 1.0, [1.0, 1.0, 0.0, 1.0]);
        assert_eq!(geometry.primitive_type, PrimitiveType::LineStrip);
        assert!(geometry.vertex_count() >= 3);
    }

    #[test]
    fn test_process_solid_builds_triangle_indices() {
        let processor = GeometryProcessor::new();
        let solid = Entity::Solid {
            id: Uuid::new_v4(),
            point1: Point2D::new(0.0, 0.0),
            point2: Point2D::new(1.0, 0.0),
            point3: Point2D::new(1.0, 1.0),
            point4: Point2D::new(0.0, 1.0),
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let geometry = processor.process_entity(&solid, 1.0, [0.2, 0.4, 0.6, 1.0]);
        assert_eq!(geometry.primitive_type, PrimitiveType::TriangleList);
        assert_eq!(geometry.vertex_count(), 4);
        assert_eq!(geometry.index_count(), 6);
    }
}
