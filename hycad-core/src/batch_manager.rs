use crate::dimension_renderer::DimensionRenderer;
use crate::enhanced_arrow_generator::EnhancedArrowGenerator;
use crate::enhanced_hatch_renderer::EnhancedHatchRenderer;
use crate::vertex::{CircleInstance, LineInstance, TriangleInstance};
use crate::{BoundingBox, ColorLineweightLut, Entity, GeometryData, Lineweight};
use cadcraft_geom as geom;
use glam::DVec2;
use hycad_core_types::geometry_store::{GeometryStore, GeometryStoreView};
use hycad_core_types::{ArchivedGeometryData, EntityId, Point2D, RkyvGeometryError, rkyv_codec};
use std::collections::{HashMap, HashSet};

/// Per-layer buffer offsets for fast visibility updates
#[derive(Debug, Clone, Default)]
pub struct LayerBufferInfo {
    /// Offset into combined_lines where this layer's data starts
    line_offset: usize,
    /// Number of line instances for this layer
    line_count: usize,
    /// Offset into combined_circles where this layer's data starts
    circle_offset: usize,
    /// Number of circle instances for this layer
    circle_count: usize,
    /// Offset into combined_texts where this layer's data starts
    text_offset: usize,
    /// Number of text entities for this layer
    text_count: usize,
    /// Offset into combined_triangles where this layer's data starts
    triangle_offset: usize,
    /// Number of triangle instances for this layer
    triangle_count: usize,
}

#[derive(Debug, Clone)]
pub struct LayerDrawRange {
    pub layer_name: String,
    pub visible: bool,
    pub line_offset: usize,
    pub line_count: usize,
    pub circle_offset: usize,
    pub circle_count: usize,
}

#[derive(Debug)]
enum PrecomputedEntity {
    None,
    Line(LineInstance),
    Segments(Vec<LineInstance>),
    Circle(CircleInstance),
}

#[cfg(feature = "rayon")]
const PARALLEL_ENTITY_THRESHOLD: usize = 1000;
const CURVE_ERROR_PX: f64 = 0.15;

fn geom_point(point: &Point2D) -> geom::Vec2 {
    geom::Vec2::new(point.x, point.y)
}

/// SOLID/TRACE store the last two corners in strip order (perimeter 1,2,4,3).
pub(crate) fn append_solid(batch: &mut Vec<TriangleInstance>, [a, b, c, d]: [DVec2; 4], color: [f32; 4]) {
    for (p, q) in [(b, d), (d, c)] {
        let area = (p - a).perp_dot(q - a);
        if area > 0.0 {
            batch.push(TriangleInstance::new_world(a, p, q, color));
        } else if area < 0.0 {
            batch.push(TriangleInstance::new_world(a, q, p, color));
        }
    }
}

pub(crate) fn world_point(point: &Point2D) -> DVec2 {
    DVec2::new(point.x, point.y)
}

/// Manages geometry batching for efficient rendering
pub struct BatchManager {
    // Batched geometry by layer
    line_batches: HashMap<String, Vec<LineInstance>>,
    circle_batches: HashMap<String, Vec<CircleInstance>>,
    text_batches: HashMap<String, Vec<Entity>>,
    /// Triangle batches for filled geometry (hatches, arrows)
    triangle_batches: HashMap<String, Vec<TriangleInstance>>,

    // Visibility state for layers
    layer_visibility: HashMap<String, bool>,

    // Cached combined batches (all layers, sorted by layer)
    combined_lines: Vec<LineInstance>,
    combined_circles: Vec<CircleInstance>,
    combined_texts: Vec<Entity>,
    /// Maps generated block/display-picture text IDs back to the atomic owner.
    text_owner_ids: HashMap<EntityId, EntityId>,
    dimension_ids: HashSet<EntityId>,
    /// Combined triangle instances for all visible layers
    combined_triangles: Vec<TriangleInstance>,

    // Per-entity indices inside layer batches (for incremental updates)
    line_entity_ranges: HashMap<hycad_core_types::EntityId, (String, usize, usize)>,
    circle_entity_indices: HashMap<hycad_core_types::EntityId, (String, usize)>,
    triangle_entity_ranges: HashMap<hycad_core_types::EntityId, (String, usize, usize)>,

    // Per-layer buffer info for fast visibility updates
    layer_buffer_info: HashMap<String, LayerBufferInfo>,

    // Sorted layer names for consistent ordering
    sorted_layer_names: Vec<String>,

    // Dirty flag to track when rebatching is needed
    dirty: bool,

    // Visibility-only dirty flag (no geometry change, just visibility)
    visibility_dirty: bool,

    // Pre-computed color and lineweight lookup table
    color_lut: ColorLineweightLut,

    // Dimension renderer for generating dimension geometry
    dimension_renderer: DimensionRenderer,

    // Enhanced hatch renderer for professional-quality fills
    enhanced_hatch_renderer: EnhancedHatchRenderer,

    // Enhanced arrow generator for professional-quality arrowheads
    arrow_generator: EnhancedArrowGenerator,

    curve_scale: f64,
    has_sampled_curves: bool,
}

impl BatchManager {
    pub fn new() -> Self {
        Self {
            line_batches: HashMap::new(),
            circle_batches: HashMap::new(),
            text_batches: HashMap::new(),
            triangle_batches: HashMap::new(),
            layer_visibility: HashMap::new(),
            combined_lines: Vec::new(),
            combined_circles: Vec::new(),
            combined_texts: Vec::new(),
            text_owner_ids: HashMap::new(),
            dimension_ids: HashSet::new(),
            combined_triangles: Vec::new(),
            line_entity_ranges: HashMap::new(),
            circle_entity_indices: HashMap::new(),
            triangle_entity_ranges: HashMap::new(),
            layer_buffer_info: HashMap::new(),
            sorted_layer_names: Vec::new(),
            dirty: true,
            visibility_dirty: false,
            color_lut: ColorLineweightLut::new(),
            dimension_renderer: DimensionRenderer::new(),
            enhanced_hatch_renderer: EnhancedHatchRenderer::new(),
            arrow_generator: EnhancedArrowGenerator::new(),
            curve_scale: 1.0,
            has_sampled_curves: false,
        }
    }

    pub fn set_background_is_dark(&mut self, background_is_dark: bool) {
        self.color_lut.set_background_is_dark(background_is_dark);
        self.dirty = true;
    }

    pub(crate) fn is_dimension(&self, id: EntityId) -> bool {
        self.dimension_ids.contains(&id)
    }

    pub(crate) fn set_curve_scale(&mut self, scale: f64) {
        self.curve_scale = scale;
    }

    pub(crate) fn needs_curve_refinement(&self, scale: f64) -> bool {
        self.has_sampled_curves && !(0.5..=1.5).contains(&(scale / self.curve_scale))
    }

    fn curve_tolerance(&self) -> f64 {
        CURVE_ERROR_PX / self.curve_scale
    }

    fn build_line_instance(
        &self,
        geometry: &GeometryData,
        layer_name: &str,
        start: &Point2D,
        end: &Point2D,
        style: &crate::LineStyle,
    ) -> LineInstance {
        let color = self.resolve_color(&style.color, layer_name, geometry);
        let width = self.resolve_lineweight(&style.lineweight, layer_name, geometry);
        LineInstance::new_world(world_point(start), world_point(end), color, width)
    }

    fn build_circle_instance(
        &self,
        geometry: &GeometryData,
        layer_name: &str,
        center: &Point2D,
        radius: f64,
        style: &crate::LineStyle,
    ) -> CircleInstance {
        let color = self.resolve_color(&style.color, layer_name, geometry);
        let line_width = self.resolve_lineweight(&style.lineweight, layer_name, geometry);
        CircleInstance::new_world(world_point(center), radius, color, line_width)
    }

    fn build_point_instances(
        &self,
        geometry: &GeometryData,
        layer_name: &str,
        position: &Point2D,
        style: &crate::LineStyle,
    ) -> Vec<LineInstance> {
        let span = geometry
            .bounds
            .width()
            .abs()
            .max(geometry.bounds.height().abs());
        let marker_size = if span.is_finite() && span > 0.0 {
            (span * 0.002).clamp(0.5, 25.0)
        } else {
            5.0
        };

        let horizontal_start = Point2D::new(position.x - marker_size, position.y);
        let horizontal_end = Point2D::new(position.x + marker_size, position.y);
        let vertical_start = Point2D::new(position.x, position.y - marker_size);
        let vertical_end = Point2D::new(position.x, position.y + marker_size);

        vec![
            self.build_line_instance(
                geometry,
                layer_name,
                &horizontal_start,
                &horizontal_end,
                style,
            ),
            self.build_line_instance(geometry, layer_name, &vertical_start, &vertical_end, style),
        ]
    }

    fn build_arc_instances(
        &self,
        geometry: &GeometryData,
        layer_name: &str,
        center: &Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        style: &crate::LineStyle,
    ) -> Vec<LineInstance> {
        let color = self.resolve_color(&style.color, layer_name, geometry);
        let line_width = self.resolve_lineweight(&style.lineweight, layer_name, geometry);

        Self::tessellate_arc(
            world_point(center),
            radius,
            start_angle,
            end_angle,
            true,
            self.curve_tolerance(),
            color,
            line_width,
        )
    }

    fn build_polyline_instances(
        &self,
        geometry: &GeometryData,
        layer_name: &str,
        points: &[Point2D],
        bulges: &[f64],
        closed: bool,
        style: &crate::LineStyle,
    ) -> Vec<LineInstance> {
        let color = self.resolve_color(&style.color, layer_name, geometry);
        let width = self.resolve_lineweight(&style.lineweight, layer_name, geometry);
        Self::polyline_instances(points, bulges, closed, self.curve_tolerance(), color, width)
    }

    fn polyline_instances(
        points: &[Point2D],
        bulges: &[f64],
        closed: bool,
        tolerance: f64,
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        if points.len() < 2 {
            return Vec::new();
        }
        let count = points.len() - usize::from(!closed);
        let mut instances = Vec::with_capacity(count);
        for i in 0..count {
            let start = world_point(&points[i]);
            let end = world_point(&points[(i + 1) % points.len()]);
            let bulge = bulges.get(i).copied().unwrap_or_default();
            if bulge == 0.0 {
                instances.push(LineInstance::new_world(start, end, color, width));
            } else {
                instances.extend(Self::tessellate_bulge_arc(
                    start, end, bulge, tolerance, color, width,
                ));
            }
        }
        instances
    }

    fn build_ellipse_instances(
        &self,
        geometry: &GeometryData,
        layer_name: &str,
        center: &Point2D,
        major_axis: &Point2D,
        minor_axis_ratio: f64,
        start_angle: f64,
        end_angle: f64,
        style: &crate::LineStyle,
        tolerance: f64,
    ) -> Vec<LineInstance> {
        let color = self.resolve_color(&style.color, layer_name, geometry);
        let width = self.resolve_lineweight(&style.lineweight, layer_name, geometry);
        Self::tessellate_elliptic_arc(
            world_point(center),
            world_point(major_axis),
            minor_axis_ratio,
            start_angle,
            end_angle,
            tolerance,
            color,
            width,
        )
    }

    fn build_spline_instances(
        &self,
        geometry: &GeometryData,
        layer_name: &str,
        control_points: &[Point2D],
        degree: i32,
        knots: &[f64],
        weights: &[f64],
        closed: bool,
        style: &crate::LineStyle,
        tolerance: f64,
    ) -> Vec<LineInstance> {
        let color = self.resolve_color(&style.color, layer_name, geometry);
        let width = self.resolve_lineweight(&style.lineweight, layer_name, geometry);
        let points = Self::spline_points(control_points, degree, knots, weights, tolerance);
        let mut instances = Self::line_instances_from_points(&points, color, width);
        if closed
            && let (Some(first), Some(last)) = (points.first(), points.last())
            && first != last
        {
            instances.push(LineInstance::new_world(
                DVec2::new(last.x, last.y),
                DVec2::new(first.x, first.y),
                color,
                width,
            ));
        }
        instances
    }

    fn update_line_entity(&mut self, geometry: &GeometryData, entity: &Entity) -> bool {
        let Entity::Line {
            start, end, style, ..
        } = entity
        else {
            return false;
        };
        let layer_name = entity.layer().to_string();
        let Some((stored_layer, start_index, count)) = self.line_entity_ranges.get(&entity.id())
        else {
            return false;
        };

        if stored_layer != &layer_name {
            return false;
        }

        let new_instance = self.build_line_instance(geometry, &layer_name, start, end, style);
        if *count != 1 {
            return false;
        }

        let Some(batch) = self.line_batches.get_mut(&layer_name) else {
            return false;
        };
        let end_index = start_index.saturating_add(*count);
        if end_index > batch.len() {
            return false;
        }

        batch[*start_index] = new_instance;

        if !self.dirty && !self.visibility_dirty && self.is_layer_visible(&layer_name) {
            if let Some(info) = self.layer_buffer_info.get(&layer_name) {
                let combined_start = info.line_offset + *start_index;
                let combined_end = combined_start + *count;
                if combined_end <= self.combined_lines.len() {
                    self.combined_lines[combined_start] = new_instance;
                }
            }
        }

        true
    }

    fn update_circle_entity(&mut self, geometry: &GeometryData, entity: &Entity) -> bool {
        let Entity::Circle {
            center,
            radius,
            style,
            ..
        } = entity
        else {
            return false;
        };
        let layer_name = entity.layer().to_string();
        let Some((stored_layer, index)) = self.circle_entity_indices.get(&entity.id()) else {
            return false;
        };

        if stored_layer != &layer_name {
            return false;
        }

        let instance = self.build_circle_instance(geometry, &layer_name, center, *radius, style);

        let Some(batch) = self.circle_batches.get_mut(&layer_name) else {
            return false;
        };
        if *index >= batch.len() {
            return false;
        }
        batch[*index] = instance;

        if !self.dirty && !self.visibility_dirty && self.is_layer_visible(&layer_name) {
            if let Some(info) = self.layer_buffer_info.get(&layer_name) {
                let combined_index = info.circle_offset + *index;
                if combined_index < self.combined_circles.len() {
                    self.combined_circles[combined_index] = instance;
                }
            }
        }

        true
    }

    /// Get combined triangle instances for rendering
    pub fn get_combined_triangles(&self) -> &[TriangleInstance] {
        &self.combined_triangles
    }

    fn tessellate_bulge_arc(
        start: DVec2,
        end: DVec2,
        bulge: f64,
        tolerance: f64,
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        let a = geom::Vec2::new(start.x, start.y);
        let b = geom::Vec2::new(end.x, end.y);
        let Some((arc, ccw)) = geom::bulge_to_arc(a, b, bulge) else {
            return vec![LineInstance::new_world(start, end, color, width)];
        };
        let mut points = Vec::new();
        geom::Segment::Arc { arc, ccw }.tessellate(tolerance, &mut points);
        if let Some(first) = points.first_mut() {
            *first = a;
        }
        if let Some(last) = points.last_mut() {
            *last = b;
        }
        Self::line_instances_from_points(&points, color, width)
    }

    fn tessellate_arc(
        center: DVec2,
        radius: f64,
        start: f64,
        end: f64,
        ccw: bool,
        tolerance: f64,
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        let (start, end) = if ccw { (start, end) } else { (end, start) };
        let arc = geom::Arc::new(geom::Vec2::new(center.x, center.y), radius, start, end);
        let mut points = Vec::new();
        geom::Segment::Arc { arc, ccw }.tessellate(tolerance, &mut points);
        Self::line_instances_from_points(&points, color, width)
    }

    fn tessellate_elliptic_arc(
        center: DVec2,
        major: DVec2,
        ratio: f64,
        start: f64,
        end: f64,
        tolerance: f64,
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        let ellipse = geom::Ellipse {
            center: geom::Vec2::new(center.x, center.y),
            major: geom::Vec2::new(major.x, major.y),
            ratio,
            start,
            end,
        };
        let mut points = Vec::new();
        ellipse.tessellate(tolerance, &mut points);
        Self::line_instances_from_points(&points, color, width)
    }

    fn line_instances_from_points(
        points: &[geom::Vec2],
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        points
            .windows(2)
            .map(|pair| {
                LineInstance::new_world(
                    DVec2::new(pair[0].x, pair[0].y),
                    DVec2::new(pair[1].x, pair[1].y),
                    color,
                    width,
                )
            })
            .collect()
    }

    fn spline_points(
        control_points: &[Point2D],
        degree: i32,
        knots: &[f64],
        weights: &[f64],
        tolerance: f64,
    ) -> Vec<geom::Vec2> {
        let control: Vec<_> = control_points.iter().map(geom_point).collect();
        if control.len() < 2 {
            return control;
        }
        let degree = (degree.max(1) as usize).min(control.len() - 1);
        let mut spline = if knots.len() < control.len() + degree + 1 {
            geom::Spline::from_control(control, degree)
        } else {
            geom::Spline {
                degree,
                knots: knots.to_vec(),
                control,
                ..Default::default()
            }
        };
        if weights.len() == spline.control.len() {
            spline.weights.extend_from_slice(weights);
        }
        // Work relative to a control point to preserve accuracy when rational
        // basis weights are accumulated in georeferenced drawings.
        let origin = spline.control[0];
        for p in &mut spline.control {
            *p -= origin;
        }
        spline
            .tessellate_spans(tolerance)
            .into_iter()
            .map(|p| p + origin)
            .collect()
    }

    /// Update batches from GeometryStore.
    ///
    /// Archived inputs prefer a streaming entity decode path to avoid full-geometry
    /// materialization. Complex entity graphs (e.g. INSERT/HATCH/DIMENSION) fall
    /// back to full decode to preserve behavior.
    pub fn update_from_geometry_store(
        &mut self,
        store: &GeometryStore,
    ) -> Result<(), RkyvGeometryError> {
        match store.as_view() {
            GeometryStoreView::Owned(geometry) => {
                self.update_from_geometry(geometry);
                Ok(())
            }
            GeometryStoreView::Archived(archived) => {
                if self.update_from_archived_geometry_fast_path(archived)? {
                    return Ok(());
                }

                // Fallback for complex entities that still rely on full geometry context.
                let geometry: GeometryData =
                    rkyv_codec::decode_archived(archived).map_err(RkyvGeometryError::from)?;
                self.update_from_geometry(&geometry);
                Ok(())
            }
        }
    }

    fn decode_archived_metadata(
        archived: &ArchivedGeometryData,
    ) -> Result<GeometryData, RkyvGeometryError> {
        let layers =
            rkyv_codec::decode_archived(&archived.layers).map_err(RkyvGeometryError::from)?;
        let blocks =
            rkyv_codec::decode_archived(&archived.blocks).map_err(RkyvGeometryError::from)?;
        let linetypes =
            rkyv_codec::decode_archived(&archived.linetypes).map_err(RkyvGeometryError::from)?;
        let bounds = BoundingBox::new(
            Point2D::new(archived.bounds.min.x.into(), archived.bounds.min.y.into()),
            Point2D::new(archived.bounds.max.x.into(), archived.bounds.max.y.into()),
        );

        Ok(GeometryData {
            entities: Vec::new(),
            layers,
            blocks,
            bounds,
            linetypes,
        })
    }

    fn update_from_archived_geometry_fast_path(
        &mut self,
        archived: &ArchivedGeometryData,
    ) -> Result<bool, RkyvGeometryError> {
        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();

        let metadata = Self::decode_archived_metadata(archived)?;
        self.prepare_update_state(&metadata);

        #[cfg(target_arch = "wasm32")]
        let t_batch_start = js_sys::Date::now();

        for archived_entity in archived.entities.iter() {
            let entity: Entity =
                rkyv_codec::decode_archived(archived_entity).map_err(RkyvGeometryError::from)?;

            let precomputed = self.precompute_entity(&metadata, &entity);
            if !self.process_basic_entity(&metadata, &entity, precomputed) {
                return Ok(false);
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_batch_end = js_sys::Date::now();
            let t_total = t_batch_end - t_start;
            let t_batch = t_batch_end - t_batch_start;
            if t_total > 1.0 {
                log::info!(
                    "Geometry Batching (stream archived): batching={:.2}ms, total={:.2}ms",
                    t_batch,
                    t_total
                );
            }
        }

        self.dirty = true;
        Ok(true)
    }

    fn process_basic_entity(
        &mut self,
        geometry: &GeometryData,
        entity: &Entity,
        precomputed: PrecomputedEntity,
    ) -> bool {
        let layer = entity.layer();
        self.has_sampled_curves |= match entity {
            Entity::Arc { .. } | Entity::Ellipse { .. } | Entity::Spline { .. } => true,
            Entity::Polyline { bulges, .. } => bulges.iter().any(|value| *value != 0.0),
            _ => false,
        };
        match precomputed {
            PrecomputedEntity::Line(instance) => {
                let batch = self.line_batches.entry(layer.to_owned()).or_default();
                let start = batch.len();
                batch.push(instance);
                self.record_line_range(entity.id(), layer, start, start + 1);
            }
            PrecomputedEntity::Segments(instances) => {
                self.append_lines(entity.id(), layer, instances)
            }
            PrecomputedEntity::Circle(instance) => {
                let batch = self.circle_batches.entry(layer.to_owned()).or_default();
                let index = batch.len();
                batch.push(instance);
                self.circle_entity_indices
                    .insert(entity.id(), (layer.to_owned(), index));
            }
            PrecomputedEntity::None => match entity {
                Entity::Text { .. } => {
                    let text = self.resolve_text_entity(entity, layer, geometry, None);
                    self.text_batches
                        .entry(layer.to_owned())
                        .or_default()
                        .push(text);
                }
                Entity::Point {
                    position, style, ..
                } => {
                    let instances = self.build_point_instances(geometry, layer, position, style);
                    self.append_lines(entity.id(), layer, instances);
                }
                Entity::Solid {
                    point1,
                    point2,
                    point3,
                    point4,
                    style,
                    ..
                } => {
                    let color = self.resolve_color(&style.color, layer, geometry);
                    let (p1, p2, p3, p4) = (
                        world_point(point1),
                        world_point(point2),
                        world_point(point3),
                        world_point(point4),
                    );
                    let batch = self.triangle_batches.entry(layer.to_owned()).or_default();
                    let start = batch.len();
                    append_solid(batch, [p1, p2, p3, p4], color);
                    let end = batch.len();
                    self.record_triangle_range(entity.id(), layer, start, end);
                }
                Entity::ConstructionLine { .. } | Entity::Ray { .. } | Entity::Leader { .. } => {}
                _ => return false,
            },
        }
        true
    }

    fn append_lines(&mut self, id: EntityId, layer: &str, lines: Vec<LineInstance>) {
        if lines.is_empty() {
            return;
        }
        let batch = self.line_batches.entry(layer.to_owned()).or_default();
        let start = batch.len();
        batch.extend(lines);
        let end = batch.len();
        self.record_line_range(id, layer, start, end);
    }

    fn precompute_entity(&self, geometry: &GeometryData, entity: &Entity) -> PrecomputedEntity {
        let layer_name = entity.layer();
        match entity {
            Entity::Line {
                start, end, style, ..
            } => PrecomputedEntity::Line(
                self.build_line_instance(geometry, layer_name, start, end, style),
            ),
            Entity::Circle {
                center,
                radius,
                style,
                ..
            } => PrecomputedEntity::Circle(
                self.build_circle_instance(geometry, layer_name, center, *radius, style),
            ),
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                style,
                ..
            } => PrecomputedEntity::Segments(self.build_arc_instances(
                geometry,
                layer_name,
                center,
                *radius,
                *start_angle,
                *end_angle,
                style,
            )),
            Entity::Polyline {
                points,
                bulges,
                closed,
                style,
                ..
            } => PrecomputedEntity::Segments(
                self.build_polyline_instances(geometry, layer_name, points, bulges, *closed, style),
            ),
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                style,
                ..
            } => PrecomputedEntity::Segments(self.build_ellipse_instances(
                geometry,
                layer_name,
                center,
                major_axis,
                *minor_axis_ratio,
                *start_angle,
                *end_angle,
                style,
                self.curve_tolerance(),
            )),
            Entity::Spline {
                control_points,
                degree,
                knots,
                weights,
                closed,
                style,
                ..
            } => PrecomputedEntity::Segments(self.build_spline_instances(
                geometry,
                layer_name,
                control_points,
                *degree,
                knots,
                weights,
                *closed,
                style,
                self.curve_tolerance(),
            )),
            _ => PrecomputedEntity::None,
        }
    }

    #[cfg(feature = "rayon")]
    fn precompute_entities_parallel(
        &self,
        geometry: &GeometryData,
    ) -> Option<Vec<PrecomputedEntity>> {
        if geometry.entities.len() < PARALLEL_ENTITY_THRESHOLD {
            return None;
        }

        use rayon::prelude::*;
        Some(
            geometry
                .entities
                .par_iter()
                .map(|entity| self.precompute_entity(geometry, entity))
                .collect(),
        )
    }

    pub(crate) fn prepare_update_state(&mut self, geometry: &GeometryData) {
        self.line_batches.clear();
        self.circle_batches.clear();
        self.text_batches.clear();
        self.text_owner_ids.clear();
        self.dimension_ids.clear();
        self.triangle_batches.clear();
        self.line_entity_ranges.clear();
        self.circle_entity_indices.clear();
        self.triangle_entity_ranges.clear();
        self.has_sampled_curves = false;
        self.layer_visibility.clear();

        // Build color/lineweight LUT from layers
        self.color_lut.build_from_layers(&geometry.layers);

        // Update layer visibility from geometry
        for (layer_name, layer) in &geometry.layers {
            self.layer_visibility
                .insert(layer_name.clone(), layer.visible);
        }
    }

    /// Batch editable projections and decoded snapshots through the same geometry path.
    pub fn update_from_geometry(&mut self, geometry: &GeometryData) {
        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();
        self.prepare_update_state(geometry);
        self.append_geometry(geometry, 0..geometry.entities.len());
        #[cfg(target_arch = "wasm32")]
        {
            let elapsed = js_sys::Date::now() - t_start;
            if elapsed > 1.0 {
                log::debug!("Geometry batching: {elapsed:.2}ms");
            }
        }
    }

    pub(crate) fn append_geometry(
        &mut self,
        geometry: &GeometryData,
        range: std::ops::Range<usize>,
    ) {
        #[cfg(feature = "rayon")]
        let mut parallel = (range.len() == geometry.entities.len())
            .then(|| self.precompute_entities_parallel(geometry))
            .flatten()
            .map(Vec::into_iter);
        for source_entity in &geometry.entities[range] {
            #[cfg(feature = "rayon")]
            let precomputed = parallel
                .as_mut()
                .and_then(Iterator::next)
                .unwrap_or_else(|| self.precompute_entity(geometry, source_entity));
            #[cfg(not(feature = "rayon"))]
            let precomputed = self.precompute_entity(geometry, source_entity);
            if self.process_basic_entity(geometry, source_entity, precomputed) {
                continue;
            }

            if matches!(source_entity, Entity::Dimension { .. }) {
                self.dimension_ids.insert(source_entity.id());
            }

            // A DXF DIMENSION owns an anonymous block (`*D…`) containing the
            // authoritative display picture. Keep the semantic Dimension in the
            // model, but render that block as an identity INSERT when available.
            let display_proxy = match source_entity {
                Entity::Dimension {
                    id,
                    geometry_block: Some(block_name),
                    style,
                    layer,
                    ..
                } if geometry.blocks.contains_key(block_name) => Some(Entity::Insert {
                    id: *id,
                    block_name: block_name.clone(),
                    position: Point2D::origin(),
                    scale: Point2D::new(1.0, 1.0),
                    rotation: 0.0,
                    style: style.clone(),
                    layer: layer.clone(),
                    attributes: Vec::new(),
                }),
                _ => None,
            };
            let entity = display_proxy.as_ref().unwrap_or(source_entity);
            let layer_name = entity.layer().to_string();

            match entity {
                Entity::Dimension {
                    dimension_type,
                    definition_point,
                    text_midpoint,
                    definition_point_1,
                    definition_point_2,
                    definition_point_3,
                    text,
                    text_rotation,
                    dimension_style,
                    measurement,
                    style,
                    ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);
                    let line_width =
                        self.resolve_lineweight(&style.lineweight, &layer_name, geometry);

                    // Generate dimension geometry
                    let dim_geometry = self.dimension_renderer.render_dimension(
                        *dimension_type,
                        *definition_point,
                        *text_midpoint,
                        *definition_point_1,
                        *definition_point_2,
                        *definition_point_3,
                        text,
                        *text_rotation,
                        *measurement,
                        dimension_style,
                    );

                    let batch = self
                        .line_batches
                        .entry(layer_name.clone())
                        .or_insert_with(Vec::new);
                    let line_start = batch.len();

                    // Add extension lines
                    for (start, end) in &dim_geometry.extension_lines {
                        batch.push(LineInstance::new_world(
                            world_point(&start),
                            world_point(&end),
                            color,
                            line_width,
                        ));
                    }

                    // Add the renderable line/arc picture. It may be split around
                    // the text while `dimension_line` remains the logical whole.
                    let dimension_segments = if dim_geometry.dimension_line_segments.is_empty() {
                        dim_geometry.dimension_line.iter().collect::<Vec<_>>()
                    } else {
                        dim_geometry
                            .dimension_line_segments
                            .iter()
                            .collect::<Vec<_>>()
                    };
                    for (start, end) in dimension_segments {
                        batch.push(LineInstance::new_world(
                            world_point(&start),
                            world_point(&end),
                            color,
                            line_width,
                        ));
                    }
                    for (start, end) in &dim_geometry.leader_lines {
                        batch.push(LineInstance::new_world(
                            world_point(&start),
                            world_point(&end),
                            color,
                            line_width,
                        ));
                    }

                    // Add arrows using enhanced arrow generator for professional quality
                    let tri_batch = self
                        .triangle_batches
                        .entry(layer_name.clone())
                        .or_insert_with(Vec::new);
                    let tri_start = tri_batch.len();

                    for (i, arrow) in dim_geometry.arrows.iter().enumerate() {
                        // Generate enhanced arrow geometry
                        let arrow_output = self.arrow_generator.generate(
                            Point2D::new(arrow.tip.x, arrow.tip.y),
                            arrow.direction,
                            arrow.size,
                            arrow.arrow_type,
                        );

                        // Debug: log first few arrows
                        static ARROW_LOG_COUNT: std::sync::atomic::AtomicUsize =
                            std::sync::atomic::AtomicUsize::new(0);
                        let count =
                            ARROW_LOG_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if count < 4 {
                            log::debug!(
                                "[ARROW {}] tip=({:.2},{:.2}) dir=({:.2},{:.2}) size={:.2} tris={}",
                                i,
                                arrow.tip.x,
                                arrow.tip.y,
                                arrow.direction.x,
                                arrow.direction.y,
                                arrow.size,
                                arrow_output.fill_triangles.len()
                            );
                            for (j, tri) in arrow_output.fill_triangles.iter().enumerate() {
                                log::debug!(
                                    "  tri[{}]: ({:.2},{:.2}) ({:.2},{:.2}) ({:.2},{:.2})",
                                    j,
                                    tri[0].x,
                                    tri[0].y,
                                    tri[1].x,
                                    tri[1].y,
                                    tri[2].x,
                                    tri[2].y
                                );
                            }
                        }

                        // Add filled triangles for solid arrows
                        for tri in &arrow_output.fill_triangles {
                            tri_batch.push(TriangleInstance::new_world(
                                world_point(&tri[0]),
                                world_point(&tri[1]),
                                world_point(&tri[2]),
                                color,
                            ));
                        }

                        // Add stroke lines for open arrows
                        for (start, end) in &arrow_output.stroke_lines {
                            batch.push(LineInstance::new_world(
                                world_point(&start),
                                world_point(&end),
                                color,
                                line_width,
                            ));
                        }
                    }

                    let tri_end = tri_batch.len();
                    let line_end = batch.len();
                    self.record_triangle_range(entity.id(), &layer_name, tri_start, tri_end);
                    self.record_line_range(entity.id(), &layer_name, line_start, line_end);

                    // Add dimension text as a Text entity
                    // Note: The text rendering is handled separately by the text renderer
                    // We store the text entity for later rendering
                    let dimension_text_style = hycad_core_types::TextStyle::default()
                        .with_style_name(Some("DIMENSION".to_string()))
                        .with_alignment(hycad_core_types::TextAlignment::Center)
                        .with_vertical_alignment(hycad_core_types::VerticalAlignment::Middle);

                    let text_entity = Entity::Text {
                        id: entity.id(),
                        position: dim_geometry.text_position,
                        content: dim_geometry.text_content.clone(),
                        height: dim_geometry.text_height,
                        rotation: dim_geometry.text_rotation,
                        style: style.clone(),
                        layer: layer_name.clone(),
                        text_style: Some(dimension_text_style),
                    };

                    self.text_batches
                        .entry(layer_name)
                        .or_insert_with(Vec::new)
                        .push(text_entity);
                }
                Entity::Hatch {
                    boundary_paths,
                    boundary_semantics,
                    fill_rule,
                    pattern_name,
                    solid_fill,
                    pattern_angle,
                    pattern_scale,
                    style,
                    ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);
                    let line_width =
                        self.resolve_lineweight(&style.lineweight, &layer_name, geometry);

                    self.has_sampled_curves = true;
                    let tolerance = self.curve_tolerance();
                    let batch = self
                        .line_batches
                        .entry(layer_name.clone())
                        .or_insert_with(Vec::new);

                    let line_start = batch.len();

                    use hycad_core_types::{HatchBoundaryPath, HatchEdge};
                    for path in boundary_paths {
                        match path {
                            HatchBoundaryPath::Polyline {
                                vertices,
                                bulges,
                                closed,
                            } => {
                                batch.extend(Self::polyline_instances(
                                    vertices, bulges, *closed, tolerance, color, line_width,
                                ));
                            }
                            HatchBoundaryPath::Edges(edges) => {
                                for edge in edges {
                                    match edge {
                                        HatchEdge::Line { start, end } => {
                                            batch.push(LineInstance::new_world(
                                                world_point(start),
                                                world_point(end),
                                                color,
                                                line_width,
                                            ))
                                        }
                                        HatchEdge::Arc {
                                            center,
                                            radius,
                                            start_angle,
                                            end_angle,
                                            ccw,
                                        } => {
                                            batch.extend(Self::tessellate_arc(
                                                world_point(center),
                                                *radius,
                                                *start_angle,
                                                *end_angle,
                                                *ccw,
                                                tolerance,
                                                color,
                                                line_width,
                                            ));
                                        }
                                        HatchEdge::EllipticArc {
                                            center,
                                            major_axis,
                                            minor_ratio,
                                            start_param,
                                            end_param,
                                        } => {
                                            batch.extend(Self::tessellate_elliptic_arc(
                                                world_point(center),
                                                world_point(major_axis),
                                                *minor_ratio,
                                                *start_param,
                                                *end_param,
                                                tolerance,
                                                color,
                                                line_width,
                                            ));
                                        }
                                        HatchEdge::Spline {
                                            degree,
                                            control_points,
                                            knots,
                                            weights,
                                        } => {
                                            let points = Self::spline_points(
                                                control_points,
                                                *degree,
                                                knots,
                                                weights,
                                                tolerance,
                                            );
                                            batch.extend(Self::line_instances_from_points(
                                                &points, color, line_width,
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Render solid fill or pattern hatch
                    let mut tri_range: Option<(usize, usize)> = None;

                    if *solid_fill {
                        // Solid fill rendering using triangulation (professional quality)
                        let fill_output = self.enhanced_hatch_renderer.render_solid_fill(
                            boundary_paths,
                            boundary_semantics,
                            *fill_rule,
                            color,
                        );

                        // Add triangles to triangle batch
                        let tri_batch = self
                            .triangle_batches
                            .entry(layer_name.clone())
                            .or_insert_with(Vec::new);
                        let tri_start = tri_batch.len();

                        for tri in &fill_output.triangles {
                            tri_batch.push(TriangleInstance::new_world(
                                DVec2::new(
                                    f64::from(tri.vertices[0][0]),
                                    f64::from(tri.vertices[0][1]),
                                ),
                                DVec2::new(
                                    f64::from(tri.vertices[1][0]),
                                    f64::from(tri.vertices[1][1]),
                                ),
                                DVec2::new(
                                    f64::from(tri.vertices[2][0]),
                                    f64::from(tri.vertices[2][1]),
                                ),
                                tri.color,
                            ));
                        }
                        tri_range = Some((tri_start, tri_batch.len()));
                    } else {
                        // Pattern hatch rendering - generate pattern lines within boundary
                        let pattern_output = self.enhanced_hatch_renderer.render_pattern_hatch(
                            boundary_paths,
                            boundary_semantics,
                            *fill_rule,
                            pattern_name,
                            *pattern_angle,
                            *pattern_scale,
                            color,
                            line_width,
                        );
                        for line in &pattern_output.lines {
                            batch.push(LineInstance::new_world(
                                world_point(&line.start),
                                world_point(&line.end),
                                line.color,
                                line.width,
                            ));
                        }
                    }
                    let line_end = batch.len();
                    if let Some((tri_start, tri_end)) = tri_range {
                        self.record_triangle_range(entity.id(), &layer_name, tri_start, tri_end);
                    }
                    self.record_line_range(entity.id(), &layer_name, line_start, line_end);
                }
                Entity::Insert {
                    id: insert_id,
                    block_name,
                    position,
                    scale,
                    rotation,
                    style,
                    ..
                } => {
                    // Expand block reference - transform block entities to world coordinates
                    // DXF transformation order: translate to origin -> scale -> rotate -> translate to position
                    if let Some(block_def) = geometry.blocks.get(block_name) {
                        let (sin_r, cos_r) = rotation.sin_cos();
                        let scale_xy = world_point(scale);
                        let base = world_point(&block_def.base_point);
                        let translation = world_point(position);
                        let transform_vector = |p: DVec2| -> DVec2 {
                            let p = p * scale_xy;
                            DVec2::new(p.x * cos_r - p.y * sin_r, p.x * sin_r + p.y * cos_r)
                        };
                        let transform_point = |p: DVec2| translation + transform_vector(p - base);
                        let transform_line = |segment: LineInstance| {
                            LineInstance::new_world(
                                transform_point(segment.world_start()),
                                transform_point(segment.world_end()),
                                segment.color,
                                segment.width,
                            )
                        };
                        let abs_scale = scale_xy.abs();
                        let circle_stays_round =
                            (abs_scale.x - abs_scale.y).abs() <= abs_scale.max_element() * 1e-12;
                        let tolerance = self.curve_tolerance() / abs_scale.max_element().max(1e-12);

                        // Resolve INSERT entity color (for ByBlock resolution)
                        let insert_color = self.resolve_color(&style.color, &layer_name, geometry);
                        let insert_lineweight =
                            self.resolve_lineweight(&style.lineweight, &layer_name, geometry);
                        let line_start = self
                            .line_batches
                            .get(&layer_name)
                            .map(|batch| batch.len())
                            .unwrap_or(0);
                        let triangle_start = self
                            .triangle_batches
                            .get(&layer_name)
                            .map(|batch| batch.len())
                            .unwrap_or(0);

                        for (block_entity_index, block_entity) in
                            block_def.entities.iter().enumerate()
                        {
                            match block_entity {
                                Entity::Line {
                                    start,
                                    end,
                                    style: e_style,
                                    layer: e_layer,
                                    ..
                                } => {
                                    let color = if matches!(e_style.color, crate::Color::ByBlock) {
                                        insert_color
                                    } else {
                                        self.resolve_color(&e_style.color, e_layer, geometry)
                                    };
                                    let width = if matches!(e_style.lineweight, Lineweight::ByBlock)
                                    {
                                        insert_lineweight
                                    } else {
                                        self.resolve_lineweight(
                                            &e_style.lineweight,
                                            e_layer,
                                            geometry,
                                        )
                                    };
                                    let batch =
                                        self.line_batches.entry(layer_name.clone()).or_default();
                                    batch.push(LineInstance::new_world(
                                        transform_point(world_point(start)),
                                        transform_point(world_point(end)),
                                        color,
                                        width,
                                    ));
                                }
                                Entity::Circle {
                                    center,
                                    radius,
                                    style: e_style,
                                    layer: e_layer,
                                    ..
                                } => {
                                    let color = if matches!(e_style.color, crate::Color::ByBlock) {
                                        insert_color
                                    } else {
                                        self.resolve_color(&e_style.color, e_layer, geometry)
                                    };
                                    let width = if matches!(e_style.lineweight, Lineweight::ByBlock)
                                    {
                                        insert_lineweight
                                    } else {
                                        self.resolve_lineweight(
                                            &e_style.lineweight,
                                            e_layer,
                                            geometry,
                                        )
                                    };
                                    if circle_stays_round {
                                        self.circle_batches
                                            .entry(layer_name.clone())
                                            .or_default()
                                            .push(CircleInstance::new_world(
                                                transform_point(world_point(center)),
                                                radius * abs_scale.x,
                                                color,
                                                width,
                                            ));
                                    } else {
                                        self.has_sampled_curves = true;
                                        let segments = Self::tessellate_arc(
                                            world_point(center),
                                            *radius,
                                            0.0,
                                            std::f64::consts::TAU,
                                            true,
                                            tolerance,
                                            color,
                                            width,
                                        );
                                        self.line_batches
                                            .entry(layer_name.clone())
                                            .or_default()
                                            .extend(segments.into_iter().map(transform_line));
                                    }
                                }
                                Entity::Arc {
                                    center,
                                    radius,
                                    start_angle,
                                    end_angle,
                                    style: e_style,
                                    layer: e_layer,
                                    ..
                                } => {
                                    let color = if matches!(e_style.color, crate::Color::ByBlock) {
                                        insert_color
                                    } else {
                                        self.resolve_color(&e_style.color, e_layer, geometry)
                                    };
                                    let width = if matches!(e_style.lineweight, Lineweight::ByBlock)
                                    {
                                        insert_lineweight
                                    } else {
                                        self.resolve_lineweight(
                                            &e_style.lineweight,
                                            e_layer,
                                            geometry,
                                        )
                                    };
                                    self.has_sampled_curves = true;
                                    let segments = Self::tessellate_arc(
                                        world_point(center),
                                        *radius,
                                        *start_angle,
                                        *end_angle,
                                        true,
                                        tolerance,
                                        color,
                                        width,
                                    );
                                    self.line_batches
                                        .entry(layer_name.clone())
                                        .or_default()
                                        .extend(segments.into_iter().map(transform_line));
                                }
                                Entity::Polyline {
                                    points,
                                    bulges,
                                    closed,
                                    style: e_style,
                                    layer: e_layer,
                                    ..
                                } => {
                                    let color = if matches!(e_style.color, crate::Color::ByBlock) {
                                        insert_color
                                    } else {
                                        self.resolve_color(&e_style.color, e_layer, geometry)
                                    };
                                    let width = if matches!(e_style.lineweight, Lineweight::ByBlock)
                                    {
                                        insert_lineweight
                                    } else {
                                        self.resolve_lineweight(
                                            &e_style.lineweight,
                                            e_layer,
                                            geometry,
                                        )
                                    };
                                    self.has_sampled_curves |=
                                        bulges.iter().any(|bulge| *bulge != 0.0);
                                    let segments = Self::polyline_instances(
                                        points, bulges, *closed, tolerance, color, width,
                                    );
                                    self.line_batches
                                        .entry(layer_name.clone())
                                        .or_default()
                                        .extend(segments.into_iter().map(transform_line));
                                }
                                Entity::Text {
                                    position: t_pos,
                                    height,
                                    rotation: source_rotation,
                                    ..
                                } => {
                                    // Transform text position and add to text batch
                                    let mut text_entity = block_entity.clone();
                                    let mut generated_text_id = None;
                                    if let Entity::Text {
                                        id: text_id,
                                        position,
                                        rotation: t_rot,
                                        height: text_height,
                                        text_style,
                                        ..
                                    } = &mut text_entity
                                    {
                                        *text_id = Self::text_instance_id(
                                            insert_id,
                                            text_id,
                                            block_entity_index,
                                        );
                                        generated_text_id = Some(*text_id);
                                        let tp = transform_point(world_point(t_pos));
                                        *position = Point2D::new(tp.x as f64, tp.y as f64);

                                        // Transform the text baseline and vertical axes instead
                                        // of merely adding INSERT rotation. This also handles
                                        // mirrored and non-uniform block scales.
                                        let (source_sin, source_cos) = source_rotation.sin_cos();
                                        let baseline =
                                            transform_vector(DVec2::new(source_cos, source_sin));
                                        *t_rot = baseline.y.atan2(baseline.x);
                                        let vertical =
                                            transform_vector(DVec2::new(-source_sin, source_cos));
                                        let vertical_scale = vertical.length().max(1.0e-6);
                                        let horizontal_scale = baseline.length().max(1.0e-6);
                                        *text_height = *height * vertical_scale;
                                        if text_style.is_some()
                                            || (horizontal_scale - vertical_scale).abs() > 1.0e-9
                                        {
                                            let style =
                                                text_style.get_or_insert_with(Default::default);
                                            if let Some(width) = &mut style.reference_width {
                                                *width *= horizontal_scale as f32;
                                            }
                                            if let Some(height) = &mut style.reference_height {
                                                *height *= vertical_scale as f32;
                                            }
                                            let width_scale =
                                                (horizontal_scale / vertical_scale) as f32;
                                            style.width_factor = (style.width_factor * width_scale)
                                                .clamp(0.01, 100.0);
                                            for run in &mut style.inline_runs {
                                                if let Some(width_factor) = &mut run.width_factor {
                                                    *width_factor = (*width_factor * width_scale)
                                                        .clamp(0.01, 100.0);
                                                }
                                            }
                                        }
                                    }
                                    text_entity = self.resolve_text_entity(
                                        &text_entity,
                                        &layer_name,
                                        geometry,
                                        Some(insert_color),
                                    );
                                    let text_batch =
                                        self.text_batches.entry(layer_name.clone()).or_default();
                                    text_batch.push(text_entity);
                                    if let Some(text_id) = generated_text_id {
                                        self.text_owner_ids.insert(text_id, *insert_id);
                                    }
                                }
                                Entity::Ellipse {
                                    center,
                                    major_axis,
                                    minor_axis_ratio,
                                    start_angle,
                                    end_angle,
                                    style: e_style,
                                    layer: e_layer,
                                    ..
                                } => {
                                    self.has_sampled_curves = true;
                                    let instances = self.build_ellipse_instances(
                                        geometry,
                                        e_layer,
                                        center,
                                        major_axis,
                                        *minor_axis_ratio,
                                        *start_angle,
                                        *end_angle,
                                        e_style,
                                        tolerance,
                                    );
                                    let batch =
                                        self.line_batches.entry(layer_name.clone()).or_default();
                                    batch.extend(instances.into_iter().map(transform_line));
                                }
                                Entity::Spline {
                                    control_points,
                                    degree,
                                    knots,
                                    weights,
                                    closed,
                                    style: e_style,
                                    layer: e_layer,
                                    ..
                                } => {
                                    self.has_sampled_curves = true;
                                    let instances = self.build_spline_instances(
                                        geometry,
                                        e_layer,
                                        control_points,
                                        *degree,
                                        knots,
                                        weights,
                                        *closed,
                                        e_style,
                                        tolerance,
                                    );
                                    let batch =
                                        self.line_batches.entry(layer_name.clone()).or_default();
                                    batch.extend(instances.into_iter().map(transform_line));
                                }
                                Entity::Solid {
                                    point1,
                                    point2,
                                    point3,
                                    point4,
                                    style: e_style,
                                    layer: e_layer,
                                    ..
                                } => {
                                    let color = if matches!(e_style.color, crate::Color::ByBlock) {
                                        insert_color
                                    } else {
                                        self.resolve_color(&e_style.color, e_layer, geometry)
                                    };
                                    let p1 = transform_point(world_point(point1));
                                    let p2 = transform_point(world_point(point2));
                                    let p3 = transform_point(world_point(point3));
                                    let p4 = transform_point(world_point(point4));
                                    let batch = self
                                        .triangle_batches
                                        .entry(layer_name.clone())
                                        .or_default();
                                    append_solid(batch, [p1, p2, p3, p4], color);
                                }
                                _ => {
                                    // Other entity types in blocks - skip for now
                                }
                            }
                        }
                        let line_end = self
                            .line_batches
                            .get(&layer_name)
                            .map(|batch| batch.len())
                            .unwrap_or(0);
                        let triangle_end = self
                            .triangle_batches
                            .get(&layer_name)
                            .map(|batch| batch.len())
                            .unwrap_or(0);
                        self.record_line_range(entity.id(), &layer_name, line_start, line_end);
                        self.record_triangle_range(
                            entity.id(),
                            &layer_name,
                            triangle_start,
                            triangle_end,
                        );
                    }
                }
                _ => {}
            }
        }

        self.dirty = true;
    }

    /// Resolve entity color to a concrete RGBA value using LUT - O(1)
    ///
    /// This method uses pre-computed lookup tables for fast color resolution.
    #[inline]
    fn resolve_color(
        &self,
        color: &crate::Color,
        layer_name: &str,
        _geometry: &GeometryData,
    ) -> [f32; 4] {
        // Use LUT for O(1) color resolution
        self.color_lut.resolve_color(color, layer_name)
    }

    /// Materialize CAD ByLayer/ByBlock colors before the text leaves the scene
    /// batching boundary. The GPU text pass intentionally has no independent
    /// layer model, so unresolved colors there would silently become white.
    fn resolve_text_entity(
        &self,
        entity: &Entity,
        layer_name: &str,
        geometry: &GeometryData,
        by_block_color: Option<[f32; 4]>,
    ) -> Entity {
        let mut resolved = entity.clone();
        if let Entity::Text { style, .. } = &mut resolved {
            let rgba = if matches!(style.color, crate::Color::ByBlock) {
                by_block_color
                    .unwrap_or_else(|| self.resolve_color(&style.color, layer_name, geometry))
            } else {
                self.resolve_color(&style.color, layer_name, geometry)
            };
            let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
            style.color = crate::Color::Rgba(
                channel(rgba[0]),
                channel(rgba[1]),
                channel(rgba[2]),
                channel(rgba[3]),
            );
        }
        resolved
    }

    /// Block definitions reuse child entity IDs across every INSERT. A render
    /// instance needs its own cache identity or later instances overwrite the
    /// glyph layout of earlier ones in `TextLayoutCache`.
    fn text_instance_id(owner: &EntityId, child: &EntityId, ordinal: usize) -> EntityId {
        let owner_bytes = owner.as_bytes();
        let child_bytes = child.as_bytes();
        let ordinal_bytes = (ordinal as u64).to_le_bytes();
        let mut bytes = [0u8; 16];
        for index in 0..16 {
            bytes[index] = child_bytes[index]
                ^ owner_bytes[(index + ordinal) % 16]
                ^ ordinal_bytes[index % ordinal_bytes.len()].rotate_left((index % 8) as u32);
        }
        EntityId::from_bytes(bytes)
    }

    /// Resolve entity lineweight to a concrete pixel width using LUT - O(1)
    ///
    /// This method uses pre-computed lookup tables for fast lineweight resolution.
    #[inline]
    fn resolve_lineweight(
        &self,
        lineweight: &Lineweight,
        layer_name: &str,
        _geometry: &GeometryData,
    ) -> f32 {
        // Use LUT for O(1) lineweight resolution
        self.color_lut.resolve_lineweight(lineweight, layer_name)
    }

    fn record_line_range(
        &mut self,
        entity_id: hycad_core_types::EntityId,
        layer_name: &str,
        start_index: usize,
        end_index: usize,
    ) {
        let count = end_index.saturating_sub(start_index);
        if count > 0 {
            self.line_entity_ranges
                .insert(entity_id, (layer_name.to_string(), start_index, count));
        }
    }

    fn record_triangle_range(
        &mut self,
        entity_id: hycad_core_types::EntityId,
        layer_name: &str,
        start_index: usize,
        end_index: usize,
    ) {
        let count = end_index.saturating_sub(start_index);
        if count > 0 {
            self.triangle_entity_ranges
                .insert(entity_id, (layer_name.to_string(), start_index, count));
        }
    }

    /// Set layer visibility (fast path - only updates visibility_dirty flag)
    ///
    /// This method is optimized for performance:
    /// - O(1) HashMap lookup and update
    /// - Only sets visibility_dirty flag, does NOT rebuild batches
    /// - Uses pre-built per-layer data for fast filtering
    pub fn set_layer_visibility(&mut self, layer_name: &str, visible: bool) {
        if self.layer_visibility.get(layer_name) != Some(&visible) {
            self.layer_visibility
                .insert(layer_name.to_string(), visible);
            self.visibility_dirty = true;
        }
    }

    /// Fast visibility toggle - O(1) operation
    /// Returns the new visibility state, or None if layer not found
    ///
    /// This is the fastest path for visibility changes:
    /// - Only modifies visibility state
    /// - Sets visibility_dirty flag (not full dirty)
    /// - Combined batches are rebuilt using pre-computed layer offsets
    #[inline]
    pub fn toggle_layer_visibility(&mut self, layer_name: &str) -> Option<bool> {
        if let Some(visible) = self.layer_visibility.get_mut(layer_name) {
            *visible = !*visible;
            self.visibility_dirty = true;
            Some(*visible)
        } else {
            None
        }
    }

    /// Ultra-fast visibility toggle using layer index
    /// This method is designed for maximum performance with LayerIndex integration
    #[inline]
    pub fn set_layer_visibility_fast(&mut self, layer_name: &str, visible: bool) {
        // Direct update without allocation
        if let Some(v) = self.layer_visibility.get_mut(layer_name) {
            if *v != visible {
                *v = visible;
                self.visibility_dirty = true;
            }
        } else {
            self.layer_visibility
                .insert(layer_name.to_string(), visible);
            self.visibility_dirty = true;
        }
    }

    /// Batch update multiple layer visibilities - more efficient than individual calls
    pub fn set_layer_visibilities(&mut self, updates: &[(&str, bool)]) {
        let mut changed = false;
        for (layer_name, visible) in updates {
            if self.layer_visibility.get(*layer_name) != Some(visible) {
                self.layer_visibility
                    .insert(layer_name.to_string(), *visible);
                changed = true;
            }
        }
        if changed {
            self.visibility_dirty = true;
        }
    }

    /// Show all layers - O(n) where n is number of layers
    pub fn show_all_layers(&mut self) {
        for visible in self.layer_visibility.values_mut() {
            *visible = true;
        }
        self.visibility_dirty = true;
    }

    /// Hide all layers - O(n) where n is number of layers
    pub fn hide_all_layers(&mut self) {
        for visible in self.layer_visibility.values_mut() {
            *visible = false;
        }
        self.visibility_dirty = true;
    }

    /// Get layer visibility
    #[inline]
    pub fn is_layer_visible(&self, layer_name: &str) -> bool {
        self.layer_visibility
            .get(layer_name)
            .copied()
            .unwrap_or(true)
    }

    /// Check if batches need rebuilding
    #[inline]
    pub fn is_dirty(&self) -> bool {
        self.dirty || self.visibility_dirty
    }

    /// Check if only visibility changed (no geometry change)
    #[inline]
    pub fn is_visibility_dirty(&self) -> bool {
        self.visibility_dirty && !self.dirty
    }

    /// Force mark as dirty (for external updates)
    #[inline]
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Get combined line instances for rendering
    pub fn get_line_instances(&mut self) -> Vec<LineInstance> {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        self.combined_lines.clone()
    }

    /// Get combined line instances as a slice for zero-copy access
    pub fn get_line_instances_ref(&mut self) -> &[LineInstance] {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        &self.combined_lines
    }

    /// Get combined circle instances for rendering
    pub fn get_circle_instances(&mut self) -> Vec<CircleInstance> {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        self.combined_circles.clone()
    }

    /// Get combined circle instances as a slice for zero-copy access
    pub fn get_circle_instances_ref(&mut self) -> &[CircleInstance] {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        &self.combined_circles
    }

    /// Update line/circle entities incrementally without full rebatch
    /// Returns false if a full rebuild is required.
    pub fn update_entities_incremental(
        &mut self,
        geometry: &GeometryData,
        modified: &[(hycad_core_types::EntityId, Entity)],
    ) -> bool {
        if modified.is_empty() {
            return true;
        }

        for (_id, entity) in modified {
            match entity {
                Entity::Line { .. } => {
                    if !self.update_line_entity(geometry, entity) {
                        self.dirty = true;
                        return false;
                    }
                }
                Entity::Circle { .. } => {
                    if !self.update_circle_entity(geometry, entity) {
                        self.dirty = true;
                        return false;
                    }
                }
                _ => {
                    self.dirty = true;
                    return false;
                }
            }
        }

        true
    }

    /// Get per-layer draw ranges aligned to combined buffers
    pub fn layer_draw_ranges(&mut self) -> Vec<LayerDrawRange> {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }

        let mut ranges = Vec::with_capacity(self.sorted_layer_names.len());
        for layer_name in &self.sorted_layer_names {
            if let Some(info) = self.layer_buffer_info.get(layer_name) {
                ranges.push(LayerDrawRange {
                    layer_name: layer_name.clone(),
                    visible: self.is_layer_visible(layer_name),
                    line_offset: info.line_offset,
                    line_count: info.line_count,
                    circle_offset: info.circle_offset,
                    circle_count: info.circle_count,
                });
            }
        }

        ranges
    }

    /// Fill renderer entity offsets using current layer buffers
    pub fn fill_entity_offsets(
        &mut self,
        line_instance_size: u64,
        circle_instance_size: u64,
        line_offsets: &mut HashMap<hycad_core_types::EntityId, (u64, u64)>,
        circle_offsets: &mut HashMap<hycad_core_types::EntityId, (u64, u64)>,
    ) {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }

        line_offsets.clear();
        circle_offsets.clear();

        for (entity_id, (layer_name, start, count)) in &self.line_entity_ranges {
            if let Some(info) = self.layer_buffer_info.get(layer_name) {
                let offset = (info.line_offset + *start) as u64 * line_instance_size;
                let size = (*count as u64) * line_instance_size;
                line_offsets.insert(*entity_id, (offset, size));
            }
        }

        for (entity_id, (layer_name, index)) in &self.circle_entity_indices {
            if let Some(info) = self.layer_buffer_info.get(layer_name) {
                let offset = (info.circle_offset + *index) as u64 * circle_instance_size;
                circle_offsets.insert(*entity_id, (offset, circle_instance_size));
            }
        }
    }

    pub fn combined_line_range_for_entity(
        &mut self,
        entity_id: &hycad_core_types::EntityId,
    ) -> Option<(usize, usize)> {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }

        let (layer_name, start, count) = self.line_entity_ranges.get(entity_id)?;
        if !self.is_layer_visible(layer_name) {
            return None;
        }
        let info = self.layer_buffer_info.get(layer_name)?;
        Some((info.line_offset + *start, *count))
    }

    pub fn combined_circle_index_for_entity(
        &mut self,
        entity_id: &hycad_core_types::EntityId,
    ) -> Option<usize> {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }

        let (layer_name, index) = self.circle_entity_indices.get(entity_id)?;
        if !self.is_layer_visible(layer_name) {
            return None;
        }
        let info = self.layer_buffer_info.get(layer_name)?;
        Some(info.circle_offset + *index)
    }

    pub fn combined_triangle_range_for_entity(
        &mut self,
        entity_id: &hycad_core_types::EntityId,
    ) -> Option<(usize, usize)> {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }

        let (layer_name, start, count) = self.triangle_entity_ranges.get(entity_id)?;
        if !self.is_layer_visible(layer_name) {
            return None;
        }
        let info = self.layer_buffer_info.get(layer_name)?;
        Some((info.triangle_offset + *start, *count))
    }

    /// Get combined line and circle instances together for shared borrow
    pub fn get_line_and_circle_instances_ref(&mut self) -> (&[LineInstance], &[CircleInstance]) {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        (&self.combined_lines, &self.combined_circles)
    }

    /// Get combined line/circle/triangle instances in one borrow.
    pub fn get_all_combined_instances_ref(
        &mut self,
    ) -> (&[LineInstance], &[CircleInstance], &[TriangleInstance]) {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        (
            &self.combined_lines,
            &self.combined_circles,
            &self.combined_triangles,
        )
    }

    /// Perform frustum culling on the batches - optimized version
    /// Uses parallel processing for large datasets
    pub fn cull_to_bounds(
        &mut self,
        view_bounds: &BoundingBox,
    ) -> (Vec<LineInstance>, Vec<CircleInstance>, Vec<Entity>) {
        // Pre-compute bounds as f32 for faster comparison
        let vb_min_x = view_bounds.min.x as f32;
        let vb_max_x = view_bounds.max.x as f32;
        let vb_min_y = view_bounds.min.y as f32;
        let vb_max_y = view_bounds.max.y as f32;

        // Use optimized sequential processing
        // Parallel processing has too much overhead for this workload
        let total_circles: usize = self.circle_batches.values().map(|v| v.len()).sum();

        let culled_lines = self.cull_lines_sequential(vb_min_x, vb_max_x, vb_min_y, vb_max_y);

        let mut culled_circles = Vec::with_capacity(total_circles / 4);

        // Cull circles - usually fewer than lines
        for (layer_name, instances) in &self.circle_batches {
            if !self.is_layer_visible(layer_name) {
                continue;
            }

            for instance in instances.iter() {
                let cx = instance.center[0];
                let cy = instance.center[1];
                let r = instance.radius + instance.width;

                if cx + r >= vb_min_x
                    && cx - r <= vb_max_x
                    && cy + r >= vb_min_y
                    && cy - r <= vb_max_y
                {
                    culled_circles.push(*instance);
                }
            }
        }

        let culled_texts = self.cull_texts_to_bounds(view_bounds);

        (culled_lines, culled_circles, culled_texts)
    }

    /// Culls only text entities within the view bounds.
    /// This avoids scanning line/circle batches during per-frame text rendering.
    pub fn cull_texts_to_bounds(&mut self, view_bounds: &BoundingBox) -> Vec<Entity> {
        let mut culled_texts = Vec::new();
        self.cull_texts_to_bounds_into(view_bounds, &mut culled_texts);
        culled_texts
    }

    pub(crate) fn visible_texts(&self) -> impl Iterator<Item = &Entity> {
        self.text_batches
            .iter()
            .filter(|(layer, _)| self.is_layer_visible(layer))
            .flat_map(|(_, texts)| texts)
    }

    /// Culls text entities into a caller-provided buffer to reuse allocations.
    pub fn cull_texts_to_bounds_into(
        &mut self,
        view_bounds: &BoundingBox,
        output: &mut Vec<Entity>,
    ) {
        output.clear();
        if self.text_batches.is_empty() {
            return;
        }

        let vb_min_x = view_bounds.min.x;
        let vb_max_x = view_bounds.max.x;
        let vb_min_y = view_bounds.min.y;
        let vb_max_y = view_bounds.max.y;

        let total_texts: usize = self.text_batches.values().map(|v| v.len()).sum();
        output.reserve(total_texts / 4);

        for (layer_name, instances) in &self.text_batches {
            if !self.is_layer_visible(layer_name) {
                continue;
            }

            for entity in instances {
                if let Entity::Text {
                    position,
                    content,
                    height,
                    text_style,
                    ..
                } = entity
                {
                    let (estimated_width, estimated_height) = hycad_core_types::estimated_text_size(
                        content,
                        *height,
                        text_style.as_ref(),
                    );
                    let padding = height.abs() * 0.2;
                    // Use a symmetric rotation-safe radius. The previous
                    // left/baseline-only box falsely removed right/center aligned
                    // and rotated text whose anchor sat just outside the viewport.
                    let extent = estimated_width.hypot(estimated_height) + padding;

                    if position.x + extent >= vb_min_x
                        && position.x - extent <= vb_max_x
                        && position.y + extent >= vb_min_y
                        && position.y - extent <= vb_max_y
                    {
                        output.push(entity.clone());
                    }
                }
            }
        }
    }

    /// Sequential line culling for smaller datasets
    #[inline]
    fn cull_lines_sequential(
        &self,
        vb_min_x: f32,
        vb_max_x: f32,
        vb_min_y: f32,
        vb_max_y: f32,
    ) -> Vec<LineInstance> {
        let total_lines: usize = self.line_batches.values().map(|v| v.len()).sum();
        let mut culled_lines = Vec::with_capacity(total_lines / 4);

        for (layer_name, instances) in &self.line_batches {
            if !self.is_layer_visible(layer_name) {
                continue;
            }

            for instance in instances.iter() {
                let start = instance.start;
                let end = instance.end;

                let (line_min_x, line_max_x) = if start[0] < end[0] {
                    (start[0], end[0])
                } else {
                    (end[0], start[0])
                };
                let (line_min_y, line_max_y) = if start[1] < end[1] {
                    (start[1], end[1])
                } else {
                    (end[1], start[1])
                };

                if line_max_x >= vb_min_x
                    && line_min_x <= vb_max_x
                    && line_max_y >= vb_min_y
                    && line_min_y <= vb_max_y
                {
                    culled_lines.push(*instance);
                }
            }
        }

        culled_lines
    }

    /// Get statistics about the batches
    pub fn get_stats(&self) -> BatchStats {
        let total_lines: usize = self.line_batches.values().map(|v| v.len()).sum();
        let total_circles: usize = self.circle_batches.values().map(|v| v.len()).sum();
        let total_texts: usize = self.text_batches.values().map(|v| v.len()).sum();
        let total_triangles: usize = self.triangle_batches.values().map(|v| v.len()).sum();
        let visible_layers = self.layer_visibility.values().filter(|&&v| v).count();
        let total_layers = self.layer_visibility.len();

        BatchStats {
            total_lines,
            total_circles,
            total_texts,
            total_triangles,
            total_layers,
            visible_layers,
            line_batches: self.line_batches.len(),
            circle_batches: self.circle_batches.len(),
            text_batches: self.text_batches.len(),
            triangle_batches: self.triangle_batches.len(),
        }
    }

    /// Get combined triangle instances for rendering
    pub fn get_triangle_instances(&mut self) -> Vec<TriangleInstance> {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        self.combined_triangles.clone()
    }

    /// Get combined triangle instances as a slice for zero-copy access
    pub fn get_triangle_instances_ref(&mut self) -> &[TriangleInstance] {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        &self.combined_triangles
    }

    /// Rebuild combined batches from visible layers (full rebuild)
    /// This also builds the layer_buffer_info for fast subsequent updates
    fn rebuild_combined_batches(&mut self) {
        self.combined_lines.clear();
        self.combined_circles.clear();
        self.combined_texts.clear();
        self.combined_triangles.clear();
        self.layer_buffer_info.clear();
        self.sorted_layer_names.clear();

        // Collect and sort layer names for consistent ordering
        let mut layer_names: Vec<String> = self
            .line_batches
            .keys()
            .chain(self.circle_batches.keys())
            .chain(self.text_batches.keys())
            .chain(self.triangle_batches.keys())
            .cloned()
            .collect();
        layer_names.sort();
        layer_names.dedup();
        self.sorted_layer_names = layer_names;

        // Build combined batches with layer offset tracking
        for layer_name in &self.sorted_layer_names {
            let mut info = LayerBufferInfo::default();

            // Track line offset and count
            info.line_offset = self.combined_lines.len();
            if let Some(instances) = self.line_batches.get(layer_name) {
                if self.is_layer_visible(layer_name) {
                    self.combined_lines.extend_from_slice(instances);
                }
                info.line_count = instances.len();
            }

            // Track circle offset and count
            info.circle_offset = self.combined_circles.len();
            if let Some(instances) = self.circle_batches.get(layer_name) {
                if self.is_layer_visible(layer_name) {
                    self.combined_circles.extend_from_slice(instances);
                }
                info.circle_count = instances.len();
            }

            // Track text offset and count
            info.text_offset = self.combined_texts.len();
            if let Some(instances) = self.text_batches.get(layer_name) {
                if self.is_layer_visible(layer_name) {
                    self.combined_texts.extend_from_slice(instances);
                }
                info.text_count = instances.len();
            }

            // Track triangle offset and count
            info.triangle_offset = self.combined_triangles.len();
            if let Some(instances) = self.triangle_batches.get(layer_name) {
                if self.is_layer_visible(layer_name) {
                    self.combined_triangles.extend_from_slice(instances);
                }
                info.triangle_count = instances.len();
            }

            self.layer_buffer_info.insert(layer_name.clone(), info);
        }

        self.dirty = false;
        self.visibility_dirty = false;
    }

    /// Fast rebuild of combined batches using pre-computed layer data
    /// This is called when only visibility changed (no geometry change)
    fn rebuild_combined_batches_fast(&mut self) {
        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();

        self.combined_lines.clear();
        self.combined_circles.clear();
        self.combined_texts.clear();
        self.combined_triangles.clear();

        // Use sorted layer names for consistent ordering
        for layer_name in &self.sorted_layer_names {
            if !self.is_layer_visible(layer_name) {
                continue;
            }

            // Directly extend from pre-built per-layer batches
            if let Some(instances) = self.line_batches.get(layer_name) {
                self.combined_lines.extend_from_slice(instances);
            }
            if let Some(instances) = self.circle_batches.get(layer_name) {
                self.combined_circles.extend_from_slice(instances);
            }
            if let Some(instances) = self.text_batches.get(layer_name) {
                self.combined_texts.extend_from_slice(instances);
            }
            if let Some(instances) = self.triangle_batches.get(layer_name) {
                self.combined_triangles.extend_from_slice(instances);
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_end = js_sys::Date::now();
            let elapsed = t_end - t_start;
            if elapsed > 1.0 {
                log::debug!("Fast visibility rebuild: {:.2}ms", elapsed);
            }
        }

        self.visibility_dirty = false;
    }

    /// Clear all batches
    pub fn clear(&mut self) {
        self.line_batches.clear();
        self.circle_batches.clear();
        self.text_batches.clear();
        self.triangle_batches.clear();
        self.layer_visibility.clear();
        self.combined_lines.clear();
        self.combined_circles.clear();
        self.combined_texts.clear();
        self.text_owner_ids.clear();
        self.dimension_ids.clear();
        self.combined_triangles.clear();
        self.layer_buffer_info.clear();
        self.sorted_layer_names.clear();
        self.dirty = true;
        self.visibility_dirty = false;
    }

    /// Return the semantic owner of a rendered text instance. Text originating
    /// in an INSERT or anonymous dimension block keeps a synthetic render ID,
    /// but selection/highlight/culling priority belongs to the parent object.
    pub fn text_owner_id(&self, text_id: EntityId) -> EntityId {
        self.text_owner_ids
            .get(&text_id)
            .copied()
            .unwrap_or(text_id)
    }

    /// Get per-layer buffer info for a specific layer
    pub fn get_layer_buffer_info(&self, layer_name: &str) -> Option<&LayerBufferInfo> {
        self.layer_buffer_info.get(layer_name)
    }

    /// Get all layer names in sorted order
    pub fn get_sorted_layer_names(&self) -> &[String] {
        &self.sorted_layer_names
    }

    // ========== GPU Tessellation Support ==========
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refined_arc_chords_stay_below_a_quarter_backing_pixel() {
        let center = DVec2::new(1e9, -1e9);
        let radius = 25.0;
        let scale = 96.0;
        let chords = BatchManager::tessellate_arc(
            center,
            radius,
            6.0,
            2.0,
            true,
            CURVE_ERROR_PX / scale,
            [1.0; 4],
            1.0,
        );
        assert!(chords.len() > 64);
        for chord in chords {
            let middle = (chord.world_start() - center + chord.world_end() - center) * 0.5;
            assert!((radius - middle.length()).abs() * scale < 0.25);
        }
    }
    use crate::{BlockDefinition, Entity, GeometryData, Layer, LineStyle, Point2D};
    use hycad_core_types::geometry_store::GeometryStore;
    use uuid::Uuid;

    fn make_line(id: hycad_core_types::EntityId, x0: f64, x1: f64, layer: &str) -> Entity {
        Entity::Line {
            id,
            start: Point2D::new(x0, 0.0),
            end: Point2D::new(x1, 0.0),
            style: LineStyle::default(),
            layer: layer.to_string(),
        }
    }

    #[test]
    fn incremental_line_update_refreshes_combined() {
        let mut geometry = GeometryData::new();
        geometry
            .layers
            .insert("A".to_string(), Layer::new("A".to_string()));

        let id = Uuid::new_v4();
        geometry.add_entity(make_line(id, 0.0, 1.0, "A"));

        let mut batch_manager = BatchManager::new();
        batch_manager.update_from_geometry(&geometry);
        let _ = batch_manager.get_line_instances_ref();

        if let Some(entity) = geometry.find_entity_mut(id) {
            *entity = make_line(id, 0.0, 2.0, "A");
        }

        let updated_entity = geometry.find_entity(id).unwrap().clone();
        let updated = batch_manager.update_entities_incremental(&geometry, &[(id, updated_entity)]);
        assert!(updated);

        let lines = batch_manager.get_line_instances_ref();
        assert_eq!(lines.len(), 1);
        assert!((lines[0].end[0] - 2.0).abs() < 1.0e-6);
    }

    #[test]
    fn layer_draw_ranges_follow_sorted_layers() {
        let mut geometry = GeometryData::new();
        geometry
            .layers
            .insert("A".to_string(), Layer::new("A".to_string()));
        geometry
            .layers
            .insert("B".to_string(), Layer::new("B".to_string()));

        let id_a = Uuid::new_v4();
        let id_b = Uuid::new_v4();
        geometry.add_entity(make_line(id_a, 0.0, 1.0, "A"));
        geometry.add_entity(make_line(id_b, 0.0, 1.0, "B"));

        let mut batch_manager = BatchManager::new();
        batch_manager.update_from_geometry(&geometry);

        let ranges = batch_manager.layer_draw_ranges();
        assert_eq!(ranges.len(), 2);
        assert_eq!(ranges[0].layer_name, "A");
        assert_eq!(ranges[0].line_offset, 0);
        assert_eq!(ranges[0].line_count, 1);
        assert_eq!(ranges[1].layer_name, "B");
        assert_eq!(ranges[1].line_offset, 1);
        assert_eq!(ranges[1].line_count, 1);
    }

    #[test]
    fn shx_source_text_uses_the_gpu_text_pipeline() {
        let mut geometry = GeometryData::new();
        geometry.layers.insert(
            "0".to_string(),
            Layer::with_color("0".to_string(), crate::Color::Index(3)),
        );
        geometry.add_entity(Entity::Text {
            id: Uuid::new_v4(),
            position: Point2D::origin(),
            content: "桥梁 Ø ± Φ °".to_string(),
            height: 10.0,
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
            text_style: Some(hycad_core_types::TextStyle::default().with_shx(true)),
        });

        let mut batch_manager = BatchManager::new();
        batch_manager.update_from_geometry(&geometry);

        let stats = batch_manager.get_stats();
        assert_eq!(stats.total_texts, 1);
        assert_eq!(stats.total_lines, 0);

        let texts = batch_manager.cull_texts_to_bounds(&BoundingBox::new(
            Point2D::new(-100.0, -100.0),
            Point2D::new(100.0, 100.0),
        ));
        let Entity::Text { style, .. } = &texts[0] else {
            panic!("expected text batch entity");
        };
        assert_eq!(style.color, crate::Color::Rgba(0, 255, 0, 255));
    }

    #[test]
    fn block_text_instances_receive_distinct_layout_cache_ids() {
        let owner_a = Uuid::new_v4();
        let owner_b = Uuid::new_v4();
        let child = Uuid::new_v4();

        let first = BatchManager::text_instance_id(&owner_a, &child, 0);
        let repeated = BatchManager::text_instance_id(&owner_a, &child, 0);
        let other_insert = BatchManager::text_instance_id(&owner_b, &child, 0);
        let other_child = BatchManager::text_instance_id(&owner_a, &child, 1);

        assert_eq!(first, repeated);
        assert_ne!(first, other_insert);
        assert_ne!(first, other_child);
    }

    #[test]
    fn imported_dimension_prefers_its_authoritative_geometry_block() {
        let mut geometry = GeometryData::new();
        let mut block = BlockDefinition::new("*D1".to_string(), Point2D::origin());
        block
            .entities
            .push(make_line(Uuid::new_v4(), 0.0, 10.0, "0"));
        block.entities.push(Entity::Solid {
            id: Uuid::new_v4(),
            point1: Point2D::new(0.0, -1.0),
            point2: Point2D::new(0.0, 1.0),
            point3: Point2D::new(2.0, 0.0),
            point4: Point2D::new(2.0, 0.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        });
        let block_text_id = Uuid::new_v4();
        block.entities.push(Entity::Text {
            id: block_text_id,
            position: Point2D::new(5.0, 2.0),
            content: "300".to_string(),
            height: 2.5,
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
            text_style: Some(hycad_core_types::TextStyle::default()),
        });
        geometry.blocks.insert(block.name.clone(), block);
        let dimension_id = Uuid::new_v4();
        geometry.add_entity(Entity::Dimension {
            id: dimension_id,
            dimension_type: hycad_core_types::DimensionType::Linear,
            geometry_block: Some("*D1".to_string()),
            definition_point: Point2D::new(999.0, 999.0),
            text_midpoint: Point2D::new(999.0, 999.0),
            definition_point_1: None,
            definition_point_2: None,
            definition_point_3: None,
            text: "999".to_string(),
            text_rotation: 0.0,
            dimension_style: "STANDARD".to_string(),
            measurement: 999.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
        });

        let mut batch_manager = BatchManager::new();
        batch_manager.update_from_geometry(&geometry);

        let stats = batch_manager.get_stats();
        assert_eq!(stats.total_lines, 1);
        assert_eq!(stats.total_triangles, 1);
        assert_eq!(stats.total_texts, 1);

        let rendered_text_id = BatchManager::text_instance_id(&dimension_id, &block_text_id, 2);
        assert_eq!(batch_manager.text_owner_id(rendered_text_id), dimension_id);
    }

    #[test]
    fn update_from_geometry_store_handles_archived_input() {
        let mut geometry = GeometryData::new();
        geometry
            .layers
            .insert("A".to_string(), Layer::new("A".to_string()));
        geometry.add_entity(make_line(Uuid::new_v4(), 0.0, 3.0, "A"));

        let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
        let store = GeometryStore::from_snapshot_bytes(&bytes).expect("load store");

        let mut batch_manager = BatchManager::new();
        batch_manager
            .update_from_geometry_store(&store)
            .expect("update from store");

        let lines = batch_manager.get_line_instances_ref();
        assert_eq!(lines.len(), 1);
        assert!((lines[0].end[0] - 3.0).abs() < 1.0e-6);
    }

    #[test]
    fn update_from_geometry_store_stream_path_matches_owned_for_common_entities() {
        let mut geometry = GeometryData::new();
        geometry
            .layers
            .insert("A".to_string(), Layer::new("A".to_string()));
        geometry.add_entity(make_line(Uuid::new_v4(), 0.0, 3.0, "A"));
        geometry.add_entity(Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(1.0, 1.0),
            radius: 2.0,
            style: LineStyle::default(),
            layer: "A".to_string(),
        });
        geometry.add_entity(Entity::Point {
            id: Uuid::new_v4(),
            position: Point2D::new(2.0, 2.0),
            style: LineStyle::default(),
            layer: "A".to_string(),
        });
        geometry.add_entity(Entity::Text {
            id: Uuid::new_v4(),
            position: Point2D::new(3.0, 1.0),
            content: "abc".to_string(),
            height: 2.5,
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "A".to_string(),
            text_style: None,
        });

        let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
        let store = GeometryStore::from_snapshot_bytes(&bytes).expect("load store");

        let mut owned_manager = BatchManager::new();
        owned_manager.update_from_geometry(&geometry);
        let owned_stats = owned_manager.get_stats();

        let mut archived_manager = BatchManager::new();
        archived_manager
            .update_from_geometry_store(&store)
            .expect("update archived store");
        let archived_stats = archived_manager.get_stats();

        assert_eq!(archived_stats.total_lines, owned_stats.total_lines);
        assert_eq!(archived_stats.total_circles, owned_stats.total_circles);
        assert_eq!(archived_stats.total_texts, owned_stats.total_texts);
        assert_eq!(archived_stats.total_triangles, owned_stats.total_triangles);
    }

    #[test]
    fn update_from_geometry_store_falls_back_for_insert_entities() {
        let mut geometry = GeometryData::new();
        geometry
            .layers
            .insert("A".to_string(), Layer::new("A".to_string()));

        let mut block = BlockDefinition::new("B".to_string(), Point2D::origin());
        block.entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(5.0, 0.0),
            style: LineStyle::default(),
            layer: "A".to_string(),
        });
        geometry.blocks.insert("B".to_string(), block);

        geometry.add_entity(Entity::Insert {
            id: Uuid::new_v4(),
            block_name: "B".to_string(),
            position: Point2D::new(10.0, 10.0),
            scale: Point2D::new(1.0, 1.0),
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "A".to_string(),
            attributes: Vec::new(),
        });

        let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
        let store = GeometryStore::from_snapshot_bytes(&bytes).expect("load store");

        let mut batch_manager = BatchManager::new();
        batch_manager
            .update_from_geometry_store(&store)
            .expect("update from store");

        let lines = batch_manager.get_line_instances_ref();
        assert_eq!(lines.len(), 1);
        assert!((lines[0].start[0] - 10.0).abs() < 1.0e-4);
        assert!((lines[0].end[0] - 15.0).abs() < 1.0e-4);
    }

    #[test]
    fn hatch_edge_elliptic_arc_and_spline_are_tessellated() {
        let mut geometry = GeometryData::new();
        geometry
            .layers
            .insert("H".to_string(), Layer::new("H".to_string()));

        geometry.add_entity(Entity::Hatch {
            id: Uuid::new_v4(),
            boundary_paths: vec![hycad_core_types::HatchBoundaryPath::Edges(vec![
                hycad_core_types::HatchEdge::EllipticArc {
                    center: Point2D::new(0.0, 0.0),
                    major_axis: Point2D::new(20.0, 0.0),
                    minor_ratio: 0.5,
                    start_param: 0.0,
                    end_param: std::f64::consts::PI,
                },
                hycad_core_types::HatchEdge::Spline {
                    degree: 2,
                    control_points: vec![
                        Point2D::new(0.0, 0.0),
                        Point2D::new(10.0, 15.0),
                        Point2D::new(20.0, 0.0),
                    ],
                    knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                    weights: Vec::new(),
                },
            ])],
            boundary_semantics: vec![hycad_core_types::HatchPathSemantic {
                path_flags: 16,
                is_outer: true,
                is_island: false,
            }],
            fill_rule: hycad_core_types::HatchFillRule::EvenOdd,
            pattern_name: "SOLID".to_string(),
            solid_fill: false,
            associative: false,
            pattern_type: hycad_core_types::HatchPatternType::Predefined,
            pattern_angle: 0.0,
            pattern_scale: 1.0,
            pattern_double: false,
            style: LineStyle::default(),
            layer: "H".to_string(),
        });

        let mut batch_manager = BatchManager::new();
        batch_manager.update_from_geometry(&geometry);
        let lines = batch_manager.get_line_instances_ref();
        assert!(!lines.is_empty());
    }
}

/// Statistics about the current batches
#[derive(Debug, Clone)]
pub struct BatchStats {
    pub total_lines: usize,
    pub total_circles: usize,
    pub total_texts: usize,
    pub total_triangles: usize,
    pub total_layers: usize,
    pub visible_layers: usize,
    pub line_batches: usize,
    pub circle_batches: usize,
    pub text_batches: usize,
    pub triangle_batches: usize,
}

impl Default for BatchManager {
    fn default() -> Self {
        Self::new()
    }
}

#[test]
fn solid_strip_is_a_partition_even_when_mirrored() {
    for x in [1., -1.] {
        let mut tris = vec![];
        let a = DVec2::ZERO;
        let b = DVec2::new(40. * x, 0.);
        let c = DVec2::new(0., 20.);
        append_solid(&mut tris, [a, b, c, b + c], [1., 1., 1., 0.5]);
        assert_eq!(tris.len(), 2);
        let hits = |p: DVec2| {
            tris.iter()
                .filter(|t| {
                    let [a, b, c] =
                        [t.v0, t.v1, t.v2].map(|v| DVec2::new(v[0] as f64, v[1] as f64));
                    [(a, b), (b, c), (c, a)]
                        .iter()
                        .all(|(a, b)| (*b - *a).perp_dot(p - *a) >= 0.)
                })
                .count()
        };
        for (u, v) in [(4., 10.), (36., 10.), (1., 19.), (39., 1.)] {
            assert_eq!(hits(DVec2::new(x * u, v)), 1);
        }
        assert_eq!(hits(DVec2::new(-x, 2.)), 0);
        tris.clear();
        append_solid(&mut tris, [a, b, c, c], [1.; 4]);
        assert_eq!(tris.len(), 1);
    }
}
