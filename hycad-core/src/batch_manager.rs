use crate::dimension_renderer::DimensionRenderer;
use crate::enhanced_arrow_generator::EnhancedArrowGenerator;
use crate::enhanced_hatch_renderer::EnhancedHatchRenderer;
use crate::gpu_tessellation::ArcParams;
use crate::linetype_resolver::LinetypeResolver;
use crate::vertex::{CircleInstance, LineInstance, TriangleInstance};
use crate::{BoundingBox, ColorLineweightLut, Entity, GeometryData, Lineweight};
use glam::Vec2;
use hycad_core_types::geometry_store::{GeometryStore, GeometryStoreView};
use hycad_core_types::{
    ArchivedGeometryData, EntityId, LineType, LinetypeRef, Point2D, RkyvGeometryError, rkyv_codec,
};
use std::collections::HashMap;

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
    Line(Vec<LineInstance>),
    Circle(CircleInstance),
}

const PARALLEL_ENTITY_THRESHOLD: usize = 1000;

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

    // Linetype resolver for dash pattern generation
    linetype_resolver: LinetypeResolver,

    // Dimension renderer for generating dimension geometry
    dimension_renderer: DimensionRenderer,

    // Enhanced hatch renderer for professional-quality fills
    enhanced_hatch_renderer: EnhancedHatchRenderer,

    // Enhanced arrow generator for professional-quality arrowheads
    arrow_generator: EnhancedArrowGenerator,

    // Arc parameters for GPU tessellation (optional)
    arc_params: Vec<ArcParams>,

    // Flag to use GPU tessellation for arcs
    use_gpu_tessellation: bool,

    // LTSCALE - Global linetype scale factor (AutoCAD system variable)
    // Default is 1.0, affects all linetype patterns
    // Smaller values = shorter dashes/gaps, larger values = longer dashes/gaps
    ltscale: f64,

    // Current view scale for dynamic linetype adjustment
    // This is updated when zoom changes to keep linetype patterns visible
    view_scale: f64,

    // Whether linetype processing is active (REGEN)
    process_linetypes: bool,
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
            combined_triangles: Vec::new(),
            line_entity_ranges: HashMap::new(),
            circle_entity_indices: HashMap::new(),
            triangle_entity_ranges: HashMap::new(),
            layer_buffer_info: HashMap::new(),
            sorted_layer_names: Vec::new(),
            dirty: true,
            visibility_dirty: false,
            color_lut: ColorLineweightLut::new(),
            linetype_resolver: LinetypeResolver::new(),
            dimension_renderer: DimensionRenderer::new(),
            enhanced_hatch_renderer: EnhancedHatchRenderer::new(),
            arrow_generator: EnhancedArrowGenerator::new(),
            arc_params: Vec::new(),
            use_gpu_tessellation: false,
            ltscale: 1.0,    // AutoCAD default LTSCALE
            view_scale: 1.0, // Default view scale
            process_linetypes: false,
        }
    }

    pub fn set_background_is_dark(&mut self, background_is_dark: bool) {
        self.color_lut.set_background_is_dark(background_is_dark);
        self.dirty = true;
    }

    pub fn rebuild_for_background(&mut self, background_is_dark: bool, geometry: &GeometryData) {
        let process_linetypes = self.process_linetypes;
        self.set_background_is_dark(background_is_dark);
        self.update_from_geometry_internal(geometry, process_linetypes);
    }

    // ========== LTSCALE and View Scale Methods ==========

    /// Set the global linetype scale (LTSCALE)
    /// This affects all linetype patterns in the drawing
    /// AutoCAD default is 1.0
    pub fn set_ltscale(&mut self, scale: f64) {
        let new_scale = scale.max(0.001); // Prevent zero or negative
        if (self.ltscale - new_scale).abs() > 0.0001 {
            self.ltscale = new_scale;
            self.linetype_resolver.set_global_scale(new_scale);
            self.dirty = true; // Need to regenerate dash patterns
        }
    }

    /// Get the current LTSCALE value
    pub fn ltscale(&self) -> f64 {
        self.ltscale
    }

    /// Set the current view scale (for dynamic linetype adjustment)
    /// This should be called when zoom level changes
    ///
    /// When view scale changes significantly (>50%), dash patterns need to be regenerated
    /// to remain visible at the new zoom level.
    pub fn set_view_scale(&mut self, scale: f64) {
        let new_scale = scale.max(0.0001);
        let old_scale = self.view_scale;

        if (old_scale - new_scale).abs() > 0.0001 {
            // Check if scale changed significantly (>50%)
            // This threshold balances visual quality with performance
            let scale_ratio = (new_scale / old_scale).max(old_scale / new_scale);

            self.view_scale = new_scale;

            // Only regenerate dash patterns when zoom changes significantly
            // This prevents excessive rebuilds during smooth zooming
            if scale_ratio > 1.5 {
                self.dirty = true; // Need to regenerate dash patterns
                log::debug!(
                    "[LTSCALE] View scale changed significantly: {:.4} -> {:.4}, regenerating dash patterns",
                    old_scale,
                    new_scale
                );
            }
        }
    }

    /// Get the current view scale
    pub fn view_scale(&self) -> f64 {
        self.view_scale
    }

    /// Calculate effective linetype scale combining LTSCALE and view scale
    /// This ensures dash patterns remain visible at different zoom levels
    ///
    /// AutoCAD behavior: LTSCALE is applied in model space units.
    /// The dash pattern lengths are in mm, so we need to scale them
    /// to be visible on screen regardless of zoom level.
    fn effective_linetype_scale(&self) -> f64 {
        // LTSCALE controls the base pattern size in model units
        // AutoCAD default LTSCALE=1.0
        //
        // The pattern lengths in LinetypeDefinition are in mm (e.g., 12.7mm dash, 6.35mm gap)
        // We need to scale these to model units that will be visible on screen
        //
        // For typical CAD drawings:
        // - Drawing units are often in mm or meters
        // - A 12.7mm dash should appear as ~12.7 drawing units
        // - At zoom=1.0, this should be visible
        //
        // We use LTSCALE directly - the pattern lengths are already in reasonable units
        // The view_scale adjustment keeps patterns visible at different zoom levels
        //
        // When zoomed out (view_scale < 1), patterns need to be larger in screen space
        // When zoomed in (view_scale > 1), patterns can be smaller in screen space
        //
        // Clamp the effective scale to prevent patterns from becoming invisible or too large
        let base_scale = self.ltscale;

        // Apply inverse view scale with limits to keep patterns visible
        // At very high zoom, don't make patterns too small
        // At very low zoom, don't make patterns too large
        let view_factor = (1.0 / self.view_scale.max(0.01)).clamp(0.1, 10.0);

        base_scale * view_factor
    }

    fn build_line_instances_for_entity(
        &self,
        geometry: &GeometryData,
        layer_name: &str,
        start: &Point2D,
        end: &Point2D,
        style: &crate::LineStyle,
    ) -> Vec<LineInstance> {
        let color = self.resolve_color(&style.color, layer_name, geometry);
        let line_width = self.resolve_lineweight(&style.lineweight, layer_name, geometry);
        let start_vec = Vec2::new(start.x as f32, start.y as f32);
        let end_vec = Vec2::new(end.x as f32, end.y as f32);

        if self.process_linetypes {
            let linetype_ref = if let Some(ref name) = style.linetype_name {
                LinetypeRef::Named(name.clone())
            } else if !matches!(style.line_type, LineType::Solid) {
                Self::line_type_to_ref(&style.line_type)
            } else {
                LinetypeRef::ByLayer
            };
            let layer = geometry.layers.get(layer_name);
            let effective_scale = self.effective_linetype_scale();
            let dash_pattern = self.linetype_resolver.resolve_and_generate(
                &linetype_ref,
                layer,
                None,
                effective_scale,
                1.0,
            );

            if dash_pattern.is_empty() {
                vec![LineInstance::new(start_vec, end_vec, color, line_width)]
            } else {
                Self::generate_dashed_line_segments(
                    start_vec,
                    end_vec,
                    &dash_pattern,
                    color,
                    line_width,
                )
            }
        } else {
            vec![LineInstance::new(start_vec, end_vec, color, line_width)]
        }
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
        CircleInstance::new(
            Vec2::new(center.x as f32, center.y as f32),
            radius as f32,
            color,
            line_width,
        )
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

        let mut instances = Vec::new();
        instances.extend(self.build_line_instances_for_entity(
            geometry,
            layer_name,
            &horizontal_start,
            &horizontal_end,
            style,
        ));
        instances.extend(self.build_line_instances_for_entity(
            geometry,
            layer_name,
            &vertical_start,
            &vertical_end,
            style,
        ));

        instances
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

        let sa = start_angle as f32;
        let ea = end_angle as f32;
        let two_pi = 2.0 * std::f32::consts::PI;
        let sweep = if ea >= sa {
            ea - sa
        } else {
            (two_pi - sa) + ea
        };

        let r = radius as f32;
        let radius_factor = if r < 10.0 { 2.0 } else { 1.0 };
        let base_segs = ((sweep / std::f32::consts::PI) * 8.0 * radius_factor) as usize;
        let min_segs = if r < 10.0 { 8 } else { 4 };
        let segs = base_segs.clamp(min_segs, 64);
        if segs == 0 {
            return Vec::new();
        }

        let step = sweep / segs as f32;
        let cx = center.x as f32;
        let cy = center.y as f32;
        let mut prev = Vec2::new(cx + r * sa.cos(), cy + r * sa.sin());

        let mut instances = Vec::with_capacity(segs);
        for i in 1..=segs {
            let a = sa + step * i as f32;
            let p = Vec2::new(cx + r * a.cos(), cy + r * a.sin());
            instances.push(LineInstance::new(prev, p, color, line_width));
            prev = p;
        }

        instances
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
        if points.len() < 2 {
            return Vec::new();
        }

        let color = self.resolve_color(&style.color, layer_name, geometry);
        let line_width = self.resolve_lineweight(&style.lineweight, layer_name, geometry);
        let dash_pattern = if self.process_linetypes {
            let linetype_ref = if let Some(ref name) = style.linetype_name {
                LinetypeRef::Named(name.clone())
            } else if !matches!(style.line_type, LineType::Solid) {
                Self::line_type_to_ref(&style.line_type)
            } else {
                LinetypeRef::ByLayer
            };
            let layer = geometry.layers.get(layer_name);
            let effective_scale = self.effective_linetype_scale();
            self.linetype_resolver.resolve_and_generate(
                &linetype_ref,
                layer,
                None,
                effective_scale,
                1.0,
            )
        } else {
            Vec::new()
        };

        let mut all_segments = Vec::new();
        for i in 0..points.len() - 1 {
            let p0 = Vec2::new(points[i].x as f32, points[i].y as f32);
            let p1 = Vec2::new(points[i + 1].x as f32, points[i + 1].y as f32);
            let bulge = bulges.get(i).copied().unwrap_or(0.0) as f32;

            if bulge.abs() > 0.0001 {
                all_segments.extend(Self::tessellate_bulge_arc(p0, p1, bulge, color, line_width));
            } else if dash_pattern.is_empty() {
                all_segments.push(LineInstance::new(p0, p1, color, line_width));
            } else {
                all_segments.extend(Self::generate_dashed_line_segments(
                    p0,
                    p1,
                    &dash_pattern,
                    color,
                    line_width,
                ));
            }
        }

        if closed && !points.is_empty() {
            let p0 = Vec2::new(
                points[points.len() - 1].x as f32,
                points[points.len() - 1].y as f32,
            );
            let p1 = Vec2::new(points[0].x as f32, points[0].y as f32);
            let bulge = bulges.get(points.len() - 1).copied().unwrap_or(0.0) as f32;

            if bulge.abs() > 0.0001 {
                all_segments.extend(Self::tessellate_bulge_arc(p0, p1, bulge, color, line_width));
            } else if dash_pattern.is_empty() {
                all_segments.push(LineInstance::new(p0, p1, color, line_width));
            } else {
                all_segments.extend(Self::generate_dashed_line_segments(
                    p0,
                    p1,
                    &dash_pattern,
                    color,
                    line_width,
                ));
            }
        }

        all_segments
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
    ) -> Vec<LineInstance> {
        let color = self.resolve_color(&style.color, layer_name, geometry);
        let line_width = self.resolve_lineweight(&style.lineweight, layer_name, geometry);

        let cx = center.x as f32;
        let cy = center.y as f32;
        let a = (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt() as f32;
        let b = a * (minor_axis_ratio as f32);
        let rot = major_axis.y.atan2(major_axis.x) as f32;

        let segments = 64;
        let sweep = (end_angle - start_angle) as f32;
        let step = sweep / segments as f32;

        let mut instances = Vec::with_capacity(segments);
        let mut prev: Option<Vec2> = None;
        for i in 0..=segments {
            let t = start_angle as f32 + step * i as f32;
            let ex = a * t.cos();
            let ey = b * t.sin();
            let px = cx + ex * rot.cos() - ey * rot.sin();
            let py = cy + ex * rot.sin() + ey * rot.cos();
            let p = Vec2::new(px, py);
            if let Some(prev_p) = prev {
                instances.push(LineInstance::new(prev_p, p, color, line_width));
            }
            prev = Some(p);
        }

        instances
    }

    fn build_spline_instances(
        &self,
        geometry: &GeometryData,
        layer_name: &str,
        control_points: &[Point2D],
        degree: i32,
        knots: &[f64],
        weights: &[f64],
        style: &crate::LineStyle,
    ) -> Vec<LineInstance> {
        if control_points.len() < 2 {
            return Vec::new();
        }

        let color = self.resolve_color(&style.color, layer_name, geometry);
        let line_width = self.resolve_lineweight(&style.lineweight, layer_name, geometry);

        let segments = (control_points.len() * 8).min(256);
        let points = Self::evaluate_bspline(control_points, degree, knots, weights, segments);
        if points.len() < 2 {
            return Vec::new();
        }

        let mut instances = Vec::with_capacity(points.len().saturating_sub(1));
        for i in 0..points.len() - 1 {
            instances.push(LineInstance::new(
                points[i],
                points[i + 1],
                color,
                line_width,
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

        let new_instances =
            self.build_line_instances_for_entity(geometry, &layer_name, start, end, style);
        if new_instances.len() != *count {
            return false;
        }

        let Some(batch) = self.line_batches.get_mut(&layer_name) else {
            return false;
        };
        let end_index = start_index.saturating_add(*count);
        if end_index > batch.len() {
            return false;
        }

        for (i, instance) in new_instances.iter().enumerate() {
            batch[start_index + i] = *instance;
        }

        if !self.dirty && !self.visibility_dirty && self.is_layer_visible(&layer_name) {
            if let Some(info) = self.layer_buffer_info.get(&layer_name) {
                let combined_start = info.line_offset + *start_index;
                let combined_end = combined_start + *count;
                if combined_end <= self.combined_lines.len() {
                    for (i, instance) in new_instances.iter().enumerate() {
                        self.combined_lines[combined_start + i] = *instance;
                    }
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

        let color = self.resolve_color(&style.color, &layer_name, geometry);
        let line_width = self.resolve_lineweight(&style.lineweight, &layer_name, geometry);
        let instance = CircleInstance::new(
            Vec2::new(center.x as f32, center.y as f32),
            *radius as f32,
            color,
            line_width,
        );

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

    /// Convert LineType enum to LinetypeRef for resolver
    fn line_type_to_ref(line_type: &LineType) -> LinetypeRef {
        match line_type {
            LineType::Solid => LinetypeRef::Named("CONTINUOUS".to_string()),
            LineType::Dashed => LinetypeRef::Named("DASHED".to_string()),
            LineType::Dotted => LinetypeRef::Named("DOTTED".to_string()),
            LineType::DashDot => LinetypeRef::Named("DASHDOT".to_string()),
        }
    }

    /// Generate dashed line segments from a continuous line (static helper)
    ///
    /// This function takes a line segment and a dash pattern, and generates
    /// multiple shorter line segments that represent the dashed line.
    ///
    /// Performance optimization: limits max segments per line to avoid
    /// generating too many small segments for long lines.
    fn generate_dashed_line_segments(
        start: Vec2,
        end: Vec2,
        pattern: &[f32],
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        // Max segments per line to prevent performance issues
        const MAX_SEGMENTS_PER_LINE: usize = 50;

        if pattern.is_empty() || pattern.len() < 2 {
            return vec![LineInstance::new(start, end, color, width)];
        }

        let line_vec = end - start;
        let line_length = line_vec.length();

        if line_length < 0.0001 {
            return vec![];
        }

        let pattern_total: f32 = pattern.iter().sum();
        if pattern_total < 0.0001 {
            return vec![LineInstance::new(start, end, color, width)];
        }

        // Calculate how many pattern repetitions would fit
        let pattern_count = (line_length / pattern_total).ceil() as usize;
        let estimated_segments = pattern_count * (pattern.len() / 2 + 1);

        // If too many segments, render as solid line for performance
        if estimated_segments > MAX_SEGMENTS_PER_LINE {
            return vec![LineInstance::new(start, end, color, width)];
        }

        let dir = line_vec / line_length;
        let mut segments = Vec::with_capacity(estimated_segments.min(MAX_SEGMENTS_PER_LINE));
        let mut current_pos = 0.0;
        let mut pattern_idx = 0;
        let mut is_dash = true;

        while current_pos < line_length && segments.len() < MAX_SEGMENTS_PER_LINE {
            let segment_length = pattern[pattern_idx % pattern.len()];
            let remaining = line_length - current_pos;
            let actual_length = segment_length.min(remaining);

            if is_dash && actual_length > 0.0001 {
                let seg_start = start + dir * current_pos;
                let seg_end = start + dir * (current_pos + actual_length);
                segments.push(LineInstance::new(seg_start, seg_end, color, width));
            }

            current_pos += actual_length;
            pattern_idx += 1;
            is_dash = !is_dash;
        }

        segments
    }

    /// Tessellate a bulge arc segment into line segments
    ///
    /// Bulge is defined as tan(θ/4) where θ is the included angle.
    /// Positive bulge = CCW arc, negative = CW arc.
    fn tessellate_bulge_arc(
        start: Vec2,
        end: Vec2,
        bulge: f32,
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        if bulge.abs() < 0.0001 {
            return vec![LineInstance::new(start, end, color, width)];
        }

        // Calculate arc parameters from bulge
        let chord = end - start;
        let chord_length = chord.length();
        if chord_length < 0.0001 {
            return vec![];
        }

        // Included angle: θ = 4 * atan(bulge)
        let theta = 4.0 * bulge.atan();

        // Radius: r = |chord| / (2 * sin(θ/2))
        let half_theta = theta / 2.0;
        let sin_half = half_theta.sin();
        if sin_half.abs() < 0.0001 {
            return vec![LineInstance::new(start, end, color, width)];
        }
        let radius = chord_length / (2.0 * sin_half.abs());

        // Sagitta (height of arc): s = r * (1 - cos(θ/2))
        let sagitta = radius * (1.0 - half_theta.cos());

        // Center point calculation
        let mid = (start + end) / 2.0;
        let chord_dir = chord / chord_length;
        // Perpendicular direction (rotate 90 degrees)
        let perp = if bulge > 0.0 {
            Vec2::new(-chord_dir.y, chord_dir.x)
        } else {
            Vec2::new(chord_dir.y, -chord_dir.x)
        };
        let center = mid + perp * (radius - sagitta);

        // Calculate start and end angles
        let start_angle = (start.y - center.y).atan2(start.x - center.x);
        let end_angle = (end.y - center.y).atan2(end.x - center.x);

        // Tessellate the arc
        Self::tessellate_arc(
            center,
            radius,
            start_angle,
            end_angle,
            bulge > 0.0,
            color,
            width,
        )
    }

    /// Tessellate an arc into line segments
    ///
    /// This function handles both CCW (counter-clockwise) and CW (clockwise) arcs correctly.
    /// For DXF compatibility:
    /// - CCW (ccw=true): Arc goes from start_angle to end_angle in positive direction
    /// - CW (ccw=false): Arc goes from start_angle to end_angle in negative direction
    ///
    /// The sweep angle is always positive and represents the absolute angular distance.
    fn tessellate_arc(
        center: Vec2,
        radius: f32,
        start_angle: f32,
        end_angle: f32,
        ccw: bool,
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        let two_pi = 2.0 * std::f32::consts::PI;

        // Normalize angles to [0, 2π) range
        let normalize_angle = |a: f32| -> f32 {
            let mut normalized = a % two_pi;
            if normalized < 0.0 {
                normalized += two_pi;
            }
            normalized
        };

        let sa = normalize_angle(start_angle);
        let ea = normalize_angle(end_angle);

        // Calculate sweep angle based on direction
        // For CCW: we go from start to end in positive (counter-clockwise) direction
        // For CW: we go from start to end in negative (clockwise) direction
        let sweep = if ccw {
            // Counter-clockwise: positive direction
            if ea >= sa {
                ea - sa
            } else {
                // Crosses 0 degrees
                (two_pi - sa) + ea
            }
        } else {
            // Clockwise: negative direction (but sweep is always positive magnitude)
            if sa >= ea {
                sa - ea
            } else {
                // Crosses 0 degrees
                (two_pi - ea) + sa
            }
        };

        // Handle near-zero sweep (degenerate arc)
        if sweep < 0.0001 {
            return vec![];
        }

        // Adaptive segment count based on arc size and radius
        // Small arcs need more segments for smoothness
        let radius_factor = if radius < 10.0 { 2.0 } else { 1.0 };
        let base_segs = ((sweep / std::f32::consts::PI) * 8.0 * radius_factor) as usize;
        let min_segs = if radius < 10.0 { 8 } else { 4 };
        let segs = base_segs.clamp(min_segs, 64);

        let step = sweep / segs as f32;
        let mut segments = Vec::with_capacity(segs);

        // Start from the actual start angle (not normalized, to preserve precision)
        let mut prev = Vec2::new(
            center.x + radius * start_angle.cos(),
            center.y + radius * start_angle.sin(),
        );

        for i in 1..=segs {
            // Calculate angle based on direction
            let angle = if ccw {
                start_angle + step * i as f32
            } else {
                start_angle - step * i as f32
            };
            let p = Vec2::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            );
            segments.push(LineInstance::new(prev, p, color, width));
            prev = p;
        }

        segments
    }

    fn tessellate_elliptic_arc(
        center: Vec2,
        major_axis: Vec2,
        minor_ratio: f32,
        start_param: f32,
        end_param: f32,
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        let major_len = major_axis.length();
        if major_len < f32::EPSILON {
            return Vec::new();
        }

        let minor_len = (major_len * minor_ratio.abs()).max(1e-4);
        let rotation = major_axis.y.atan2(major_axis.x);
        let sweep = (end_param - start_param).abs();
        let segs = (((sweep / std::f32::consts::PI) * 24.0) as usize).clamp(8, 96);
        let step = (end_param - start_param) / segs as f32;

        let mut points = Vec::with_capacity(segs + 1);
        for i in 0..=segs {
            let t = start_param + step * i as f32;
            let local_x = major_len * t.cos();
            let local_y = minor_len * t.sin();
            let cos_r = rotation.cos();
            let sin_r = rotation.sin();
            points.push(Vec2::new(
                center.x + local_x * cos_r - local_y * sin_r,
                center.y + local_x * sin_r + local_y * cos_r,
            ));
        }

        Self::line_instances_from_points(&points, false, color, width)
    }

    fn line_instances_from_points(
        points: &[Vec2],
        closed: bool,
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        if points.len() < 2 {
            return Vec::new();
        }

        let mut segments = Vec::with_capacity(points.len());
        for pair in points.windows(2) {
            segments.push(LineInstance::new(pair[0], pair[1], color, width));
        }

        if closed && points.len() >= 3 {
            segments.push(LineInstance::new(
                points[points.len() - 1],
                points[0],
                color,
                width,
            ));
        }

        segments
    }

    /// Evaluate B-spline curve at multiple points
    fn evaluate_bspline(
        control_points: &[Point2D],
        degree: i32,
        knots: &[f64],
        weights: &[f64],
        num_segments: usize,
    ) -> Vec<Vec2> {
        let n = control_points.len();
        if n < 2 {
            return control_points
                .iter()
                .map(|p| Vec2::new(p.x as f32, p.y as f32))
                .collect();
        }

        let d = (degree as usize).min(n - 1);

        // Generate uniform knots if not provided or invalid
        let knot_vec: Vec<f64> = if knots.len() >= n + d + 1 {
            knots.to_vec()
        } else {
            // Clamped uniform knot vector
            let mut k = Vec::with_capacity(n + d + 1);
            for _ in 0..=d {
                k.push(0.0);
            }
            let inner = n - d;
            for i in 1..inner {
                k.push(i as f64 / inner as f64);
            }
            for _ in 0..=d {
                k.push(1.0);
            }
            k
        };

        // Check if rational (NURBS)
        let is_rational = !weights.is_empty() && weights.len() == n;

        let mut points = Vec::with_capacity(num_segments + 1);
        let t_min = knot_vec[d];
        let t_max = knot_vec[n];

        for i in 0..=num_segments {
            let t = t_min + (t_max - t_min) * (i as f64 / num_segments as f64);
            let t = t.min(t_max - 1e-10); // Avoid edge case

            // de Boor algorithm
            let mut px = 0.0;
            let mut py = 0.0;
            let mut w_sum = 0.0;

            for j in 0..n {
                let basis = Self::bspline_basis(j, d, t, &knot_vec);
                let w = if is_rational { weights[j] } else { 1.0 };
                let bw = basis * w;
                px += control_points[j].x * bw;
                py += control_points[j].y * bw;
                w_sum += bw;
            }

            if w_sum.abs() > 1e-10 {
                px /= w_sum;
                py /= w_sum;
            }

            points.push(Vec2::new(px as f32, py as f32));
        }

        points
    }

    /// B-spline basis function (Cox-de Boor recursion)
    fn bspline_basis(i: usize, p: usize, t: f64, knots: &[f64]) -> f64 {
        if p == 0 {
            if knots[i] <= t && t < knots[i + 1] {
                1.0
            } else {
                0.0
            }
        } else {
            let mut result = 0.0;
            let d1 = knots[i + p] - knots[i];
            if d1.abs() > 1e-10 {
                result += (t - knots[i]) / d1 * Self::bspline_basis(i, p - 1, t, knots);
            }
            let d2 = knots[i + p + 1] - knots[i + 1];
            if d2.abs() > 1e-10 {
                result += (knots[i + p + 1] - t) / d2 * Self::bspline_basis(i + 1, p - 1, t, knots);
            }
            result
        }
    }

    /// Update batches from geometry data
    pub fn update_from_geometry(&mut self, geometry: &GeometryData) {
        // Use fast mode (no linetype processing) for initial load
        self.update_from_geometry_internal(geometry, false);
    }

    /// Update batches with full linetype processing (called by REGEN)
    pub fn update_from_geometry_with_linetypes(&mut self, geometry: &GeometryData) {
        self.update_from_geometry_internal(geometry, true);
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
        self.update_from_geometry_store_internal(store, false)
    }

    /// Same as `update_from_geometry_store`, but enables full linetype processing.
    pub fn update_from_geometry_store_with_linetypes(
        &mut self,
        store: &GeometryStore,
    ) -> Result<(), RkyvGeometryError> {
        self.update_from_geometry_store_internal(store, true)
    }

    fn update_from_geometry_store_internal(
        &mut self,
        store: &GeometryStore,
        process_linetypes: bool,
    ) -> Result<(), RkyvGeometryError> {
        match store.as_view() {
            GeometryStoreView::Owned(geometry) => {
                self.update_from_geometry_internal(geometry, process_linetypes);
                Ok(())
            }
            GeometryStoreView::Archived(archived) => {
                if self.update_from_archived_geometry_fast_path(archived, process_linetypes)? {
                    return Ok(());
                }

                // Fallback for complex entities that still rely on full geometry context.
                let geometry: GeometryData =
                    rkyv_codec::decode_archived(archived).map_err(RkyvGeometryError::from)?;
                self.update_from_geometry_internal(&geometry, process_linetypes);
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
        process_linetypes: bool,
    ) -> Result<bool, RkyvGeometryError> {
        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();

        let metadata = Self::decode_archived_metadata(archived)?;
        self.prepare_update_state(&metadata, process_linetypes);

        #[cfg(target_arch = "wasm32")]
        let t_batch_start = js_sys::Date::now();

        for archived_entity in archived.entities.iter() {
            let entity: Entity =
                rkyv_codec::decode_archived(archived_entity).map_err(RkyvGeometryError::from)?;

            if !self.process_streamable_entity(&metadata, &entity) {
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

    fn process_streamable_entity(&mut self, geometry: &GeometryData, entity: &Entity) -> bool {
        let layer_name = entity.layer().to_string();

        match entity {
            Entity::Line {
                start, end, style, ..
            } => {
                let instances =
                    self.build_line_instances_for_entity(geometry, &layer_name, start, end, style);
                let start_index;
                let end_index;
                {
                    let batch = self.line_batches.entry(layer_name.clone()).or_default();
                    start_index = batch.len();
                    batch.extend(instances);
                    end_index = batch.len();
                }
                self.record_line_range(entity.id(), &layer_name, start_index, end_index);
            }
            Entity::Circle {
                center,
                radius,
                style,
                ..
            } => {
                let instance =
                    self.build_circle_instance(geometry, &layer_name, center, *radius, style);
                let batch = self.circle_batches.entry(layer_name.clone()).or_default();
                let index = batch.len();
                batch.push(instance);
                self.circle_entity_indices
                    .insert(entity.id(), (layer_name, index));
            }
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                style,
                ..
            } => {
                let instances = self.build_arc_instances(
                    geometry,
                    &layer_name,
                    center,
                    *radius,
                    *start_angle,
                    *end_angle,
                    style,
                );
                if !instances.is_empty() {
                    let start_index;
                    let end_index;
                    {
                        let batch = self.line_batches.entry(layer_name.clone()).or_default();
                        start_index = batch.len();
                        batch.extend(instances);
                        end_index = batch.len();
                    }
                    self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                }
            }
            Entity::Polyline {
                points,
                bulges,
                closed,
                style,
                ..
            } => {
                let instances = self.build_polyline_instances(
                    geometry,
                    &layer_name,
                    points,
                    bulges,
                    *closed,
                    style,
                );
                if !instances.is_empty() {
                    let start_index;
                    let end_index;
                    {
                        let batch = self.line_batches.entry(layer_name.clone()).or_default();
                        start_index = batch.len();
                        batch.extend(instances);
                        end_index = batch.len();
                    }
                    self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                }
            }
            Entity::Text { .. } => {
                // SHX is source metadata, not a rendering backend. In the absence
                // of a real SHX interpreter all text uses the same glyphon /
                // cosmic-text pipeline and the bundled deterministic font chain.
                let text = self.resolve_text_entity(entity, &layer_name, geometry, None);
                self.text_batches.entry(layer_name).or_default().push(text);
            }
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                style,
                ..
            } => {
                let instances = self.build_ellipse_instances(
                    geometry,
                    &layer_name,
                    center,
                    major_axis,
                    *minor_axis_ratio,
                    *start_angle,
                    *end_angle,
                    style,
                );
                if !instances.is_empty() {
                    let start_index;
                    let end_index;
                    {
                        let batch = self.line_batches.entry(layer_name.clone()).or_default();
                        start_index = batch.len();
                        batch.extend(instances);
                        end_index = batch.len();
                    }
                    self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                }
            }
            Entity::Spline {
                control_points,
                degree,
                knots,
                weights,
                style,
                ..
            } => {
                let instances = self.build_spline_instances(
                    geometry,
                    &layer_name,
                    control_points,
                    *degree,
                    knots,
                    weights,
                    style,
                );
                if !instances.is_empty() {
                    let start_index;
                    let end_index;
                    {
                        let batch = self.line_batches.entry(layer_name.clone()).or_default();
                        start_index = batch.len();
                        batch.extend(instances);
                        end_index = batch.len();
                    }
                    self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                }
            }
            Entity::Solid {
                point1,
                point2,
                point3,
                point4,
                style,
                ..
            } => {
                let color = self.resolve_color(&style.color, &layer_name, geometry);
                let tri_batch = self.triangle_batches.entry(layer_name.clone()).or_default();
                let tri_start = tri_batch.len();

                let p1 = Vec2::new(point1.x as f32, point1.y as f32);
                let p2 = Vec2::new(point2.x as f32, point2.y as f32);
                let p3 = Vec2::new(point3.x as f32, point3.y as f32);
                let p4 = Vec2::new(point4.x as f32, point4.y as f32);

                // DXF SOLID uses a specific vertex order: 1-2-4-3 (not 1-2-3-4)
                tri_batch.push(TriangleInstance::new(p1, p2, p4, color));
                if (p3 - p4).length() > 0.001 {
                    tri_batch.push(TriangleInstance::new(p2, p3, p4, color));
                }
                let tri_end = tri_batch.len();
                self.record_triangle_range(entity.id(), &layer_name, tri_start, tri_end);
            }
            Entity::Point {
                position, style, ..
            } => {
                let instances = self.build_point_instances(geometry, &layer_name, position, style);
                if !instances.is_empty() {
                    let start_index;
                    let end_index;
                    {
                        let batch = self.line_batches.entry(layer_name.clone()).or_default();
                        start_index = batch.len();
                        batch.extend(instances);
                        end_index = batch.len();
                    }
                    self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                }
            }
            Entity::ConstructionLine { .. } | Entity::Ray { .. } | Entity::Leader { .. } => {}
            Entity::Dimension { .. } | Entity::Hatch { .. } | Entity::Insert { .. } => {
                return false;
            }
        }

        true
    }

    fn precompute_entity(&self, geometry: &GeometryData, entity: &Entity) -> PrecomputedEntity {
        let layer_name = entity.layer();
        match entity {
            Entity::Line {
                start, end, style, ..
            } => PrecomputedEntity::Line(
                self.build_line_instances_for_entity(geometry, layer_name, start, end, style),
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
            } => PrecomputedEntity::Line(self.build_arc_instances(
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
            } => PrecomputedEntity::Line(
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
            } => PrecomputedEntity::Line(self.build_ellipse_instances(
                geometry,
                layer_name,
                center,
                major_axis,
                *minor_axis_ratio,
                *start_angle,
                *end_angle,
                style,
            )),
            Entity::Spline {
                control_points,
                degree,
                knots,
                weights,
                style,
                ..
            } => PrecomputedEntity::Line(self.build_spline_instances(
                geometry,
                layer_name,
                control_points,
                *degree,
                knots,
                weights,
                style,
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

    #[cfg(not(feature = "rayon"))]
    fn precompute_entities_parallel(
        &self,
        geometry: &GeometryData,
    ) -> Option<Vec<PrecomputedEntity>> {
        if geometry.entities.len() < PARALLEL_ENTITY_THRESHOLD {
            return None;
        }

        Some(
            geometry
                .entities
                .iter()
                .map(|entity| self.precompute_entity(geometry, entity))
                .collect(),
        )
    }

    fn prepare_update_state(&mut self, geometry: &GeometryData, process_linetypes: bool) {
        // Clear existing batches
        self.line_batches.clear();
        self.circle_batches.clear();
        self.text_batches.clear();
        self.text_owner_ids.clear();
        self.triangle_batches.clear();
        self.line_entity_ranges.clear();
        self.circle_entity_indices.clear();
        self.triangle_entity_ranges.clear();
        self.process_linetypes = process_linetypes;

        // Build color/lineweight LUT from layers
        self.color_lut.build_from_layers(&geometry.layers);

        // Store drawing extents for LTSCALE calculation during REGEN
        let bounds = &geometry.bounds;
        let extent_x = (bounds.max.x - bounds.min.x).abs();
        let extent_y = (bounds.max.y - bounds.min.y).abs();
        let max_extent = extent_x.max(extent_y);

        // Auto-calculate LTSCALE only when processing linetypes (REGEN)
        if process_linetypes && max_extent > 1000.0 {
            let auto_ltscale = (max_extent / 1000.0).clamp(1.0, 10000.0);
            self.set_ltscale(auto_ltscale);
            log::info!(
                "[LTSCALE] REGEN: Auto-calculated LTSCALE={:.2} based on drawing extent {:.2}",
                auto_ltscale,
                max_extent
            );
        }

        // Update linetype resolver with linetypes from geometry
        // This ensures DXF-defined linetypes (CENTER, HIDDEN, etc.) are available
        let linetype_count = geometry.linetypes.linetypes.len();
        if linetype_count > 0 && process_linetypes {
            log::info!("[LINETYPE] Loading {} linetypes from DXF", linetype_count);
        }
        for linetype in geometry.linetypes.linetypes.values() {
            self.linetype_resolver.add_linetype(linetype.clone());
        }

        // Update layer visibility from geometry
        for (layer_name, layer) in &geometry.layers {
            self.layer_visibility
                .insert(layer_name.clone(), layer.visible);
        }
    }

    /// Internal update function with optional linetype processing
    fn update_from_geometry_internal(&mut self, geometry: &GeometryData, process_linetypes: bool) {
        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();

        self.prepare_update_state(geometry, process_linetypes);

        #[cfg(target_arch = "wasm32")]
        let t_batch_start = js_sys::Date::now();

        // Batch entities by layer and type
        let precomputed = self.precompute_entities_parallel(geometry);
        for (entity_index, source_entity) in geometry.entities.iter().enumerate() {
            if let Some(precomputed_entities) = precomputed.as_ref() {
                if entity_index < precomputed_entities.len() {
                    match &precomputed_entities[entity_index] {
                        PrecomputedEntity::Line(instances) => {
                            if !instances.is_empty() {
                                let layer_name = source_entity.layer().to_string();
                                let start_index;
                                let end_index;
                                {
                                    let batch =
                                        self.line_batches.entry(layer_name.clone()).or_default();
                                    start_index = batch.len();
                                    batch.extend(instances.iter().copied());
                                    end_index = batch.len();
                                }
                                self.record_line_range(
                                    source_entity.id(),
                                    &layer_name,
                                    start_index,
                                    end_index,
                                );
                            }
                            continue;
                        }
                        PrecomputedEntity::Circle(instance) => {
                            let layer_name = source_entity.layer().to_string();
                            let batch = self.circle_batches.entry(layer_name.clone()).or_default();
                            let index = batch.len();
                            batch.push(*instance);
                            self.circle_entity_indices
                                .insert(source_entity.id(), (layer_name, index));
                            continue;
                        }
                        PrecomputedEntity::None => {}
                    }
                }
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
                Entity::Line {
                    start, end, style, ..
                } => {
                    let instances = self.build_line_instances_for_entity(
                        geometry,
                        &layer_name,
                        start,
                        end,
                        style,
                    );
                    let start_index;
                    let end_index;
                    {
                        let batch = self.line_batches.entry(layer_name.clone()).or_default();
                        start_index = batch.len();
                        batch.extend(instances);
                        end_index = batch.len();
                    }
                    self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                }
                Entity::Circle {
                    center,
                    radius,
                    style,
                    ..
                } => {
                    let instance =
                        self.build_circle_instance(geometry, &layer_name, center, *radius, style);
                    let batch = self.circle_batches.entry(layer_name.clone()).or_default();
                    let index = batch.len();
                    batch.push(instance);
                    self.circle_entity_indices
                        .insert(entity.id(), (layer_name, index));
                }
                Entity::Arc {
                    center,
                    radius,
                    start_angle,
                    end_angle,
                    style,
                    ..
                } => {
                    let instances = self.build_arc_instances(
                        geometry,
                        &layer_name,
                        center,
                        *radius,
                        *start_angle,
                        *end_angle,
                        style,
                    );
                    if !instances.is_empty() {
                        let start_index;
                        let end_index;
                        {
                            let batch = self.line_batches.entry(layer_name.clone()).or_default();
                            start_index = batch.len();
                            batch.extend(instances);
                            end_index = batch.len();
                        }
                        self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                    }
                }
                Entity::Polyline {
                    points,
                    bulges,
                    closed,
                    style,
                    ..
                } => {
                    let instances = self.build_polyline_instances(
                        geometry,
                        &layer_name,
                        points,
                        bulges,
                        *closed,
                        style,
                    );
                    if !instances.is_empty() {
                        let start_index;
                        let end_index;
                        {
                            let batch = self.line_batches.entry(layer_name.clone()).or_default();
                            start_index = batch.len();
                            batch.extend(instances);
                            end_index = batch.len();
                        }
                        self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                    }
                }
                Entity::Text { .. } => {
                    // Source SHX names are resolved to bundled OpenType fonts by
                    // FontMapper; using one GPU text pipeline avoids box glyphs.
                    let text = self.resolve_text_entity(entity, &layer_name, geometry, None);
                    self.text_batches.entry(layer_name).or_default().push(text);
                }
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
                        batch.push(LineInstance::new(
                            Vec2::new(start.x as f32, start.y as f32),
                            Vec2::new(end.x as f32, end.y as f32),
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
                        batch.push(LineInstance::new(
                            Vec2::new(start.x as f32, start.y as f32),
                            Vec2::new(end.x as f32, end.y as f32),
                            color,
                            line_width,
                        ));
                    }
                    for (start, end) in &dim_geometry.leader_lines {
                        batch.push(LineInstance::new(
                            Vec2::new(start.x as f32, start.y as f32),
                            Vec2::new(end.x as f32, end.y as f32),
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
                            tri_batch.push(TriangleInstance::new(
                                Vec2::new(tri[0].x as f32, tri[0].y as f32),
                                Vec2::new(tri[1].x as f32, tri[1].y as f32),
                                Vec2::new(tri[2].x as f32, tri[2].y as f32),
                                color,
                            ));
                        }

                        // Add stroke lines for open arrows
                        for (start, end) in &arrow_output.stroke_lines {
                            batch.push(LineInstance::new(
                                Vec2::new(start.x as f32, start.y as f32),
                                Vec2::new(end.x as f32, end.y as f32),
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

                    let batch = self
                        .line_batches
                        .entry(layer_name.clone())
                        .or_insert_with(Vec::new);

                    let line_start = batch.len();

                    // Render boundary paths
                    for path in boundary_paths {
                        match path {
                            hycad_core_types::HatchBoundaryPath::Polyline {
                                vertices,
                                bulges,
                                closed,
                            } => {
                                // Draw polyline boundary
                                if vertices.len() >= 2 {
                                    for i in 0..vertices.len() - 1 {
                                        let p0 =
                                            Vec2::new(vertices[i].x as f32, vertices[i].y as f32);
                                        let p1 = Vec2::new(
                                            vertices[i + 1].x as f32,
                                            vertices[i + 1].y as f32,
                                        );

                                        // Check for bulge (arc segment)
                                        let bulge = bulges.get(i).copied().unwrap_or(0.0);
                                        if bulge.abs() > 0.0001 {
                                            // Arc segment - tessellate
                                            let arc_segments = Self::tessellate_bulge_arc(
                                                p0,
                                                p1,
                                                bulge as f32,
                                                color,
                                                line_width,
                                            );
                                            batch.extend(arc_segments);
                                        } else {
                                            // Straight segment
                                            batch
                                                .push(LineInstance::new(p0, p1, color, line_width));
                                        }
                                    }

                                    // Close the polyline if needed
                                    if *closed && vertices.len() >= 3 {
                                        let p0 = Vec2::new(
                                            vertices[vertices.len() - 1].x as f32,
                                            vertices[vertices.len() - 1].y as f32,
                                        );
                                        let p1 =
                                            Vec2::new(vertices[0].x as f32, vertices[0].y as f32);
                                        let bulge =
                                            bulges.get(vertices.len() - 1).copied().unwrap_or(0.0);

                                        if bulge.abs() > 0.0001 {
                                            let arc_segments = Self::tessellate_bulge_arc(
                                                p0,
                                                p1,
                                                bulge as f32,
                                                color,
                                                line_width,
                                            );
                                            batch.extend(arc_segments);
                                        } else {
                                            batch
                                                .push(LineInstance::new(p0, p1, color, line_width));
                                        }
                                    }
                                }
                            }
                            hycad_core_types::HatchBoundaryPath::Edges(edges) => {
                                // Draw edge-based boundary
                                for edge in edges {
                                    match edge {
                                        hycad_core_types::HatchEdge::Line { start, end } => {
                                            batch.push(LineInstance::new(
                                                Vec2::new(start.x as f32, start.y as f32),
                                                Vec2::new(end.x as f32, end.y as f32),
                                                color,
                                                line_width,
                                            ));
                                        }
                                        hycad_core_types::HatchEdge::Arc {
                                            center,
                                            radius,
                                            start_angle,
                                            end_angle,
                                            ccw,
                                        } => {
                                            // Tessellate arc
                                            let arc_segments = Self::tessellate_arc(
                                                Vec2::new(center.x as f32, center.y as f32),
                                                *radius as f32,
                                                *start_angle as f32,
                                                *end_angle as f32,
                                                *ccw,
                                                color,
                                                line_width,
                                            );
                                            batch.extend(arc_segments);
                                        }
                                        hycad_core_types::HatchEdge::EllipticArc {
                                            center,
                                            major_axis,
                                            minor_ratio,
                                            start_param,
                                            end_param,
                                        } => {
                                            let segments = Self::tessellate_elliptic_arc(
                                                Vec2::new(center.x as f32, center.y as f32),
                                                Vec2::new(major_axis.x as f32, major_axis.y as f32),
                                                *minor_ratio as f32,
                                                *start_param as f32,
                                                *end_param as f32,
                                                color,
                                                line_width,
                                            );
                                            batch.extend(segments);
                                        }
                                        hycad_core_types::HatchEdge::Spline {
                                            degree,
                                            control_points,
                                            knots,
                                            weights,
                                        } => {
                                            let spline_points = Self::evaluate_bspline(
                                                control_points,
                                                *degree,
                                                knots,
                                                weights,
                                                48,
                                            );
                                            let segments = Self::line_instances_from_points(
                                                &spline_points,
                                                false,
                                                color,
                                                line_width,
                                            );
                                            batch.extend(segments);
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
                            tri_batch.push(TriangleInstance::new(
                                Vec2::new(tri.vertices[0][0], tri.vertices[0][1]),
                                Vec2::new(tri.vertices[1][0], tri.vertices[1][1]),
                                Vec2::new(tri.vertices[2][0], tri.vertices[2][1]),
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
                            batch.push(LineInstance::new(
                                Vec2::new(line.start.x as f32, line.start.y as f32),
                                Vec2::new(line.end.x as f32, line.end.y as f32),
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
                        let cos_r = rotation.cos() as f32;
                        let sin_r = rotation.sin() as f32;
                        let sx = scale.x as f32;
                        let sy = scale.y as f32;
                        let tx = position.x as f32;
                        let ty = position.y as f32;
                        let base_x = block_def.base_point.x as f32;
                        let base_y = block_def.base_point.y as f32;

                        // Correct DXF transformation order:
                        // 1. Subtract base point (move to origin)
                        // 2. Scale
                        // 3. Rotate
                        // 4. Translate to insert position
                        let transform_vec2 = |p: Vec2| -> Vec2 {
                            // Step 1: Subtract base point
                            let px = p.x - base_x;
                            let py = p.y - base_y;
                            // Step 2: Scale
                            let scaled_x = px * sx;
                            let scaled_y = py * sy;
                            // Step 3: Rotate
                            let rx = scaled_x * cos_r - scaled_y * sin_r;
                            let ry = scaled_x * sin_r + scaled_y * cos_r;
                            // Step 4: Translate
                            Vec2::new(rx + tx, ry + ty)
                        };
                        let transform_point = |p: &Point2D| -> Vec2 {
                            transform_vec2(Vec2::new(p.x as f32, p.y as f32))
                        };

                        // Check for mirroring (negative scale)
                        let is_mirrored = (sx < 0.0) != (sy < 0.0);
                        let uniform_scale = (sx.abs() - sy.abs()).abs() <= 1e-6;
                        let needs_curve_sampling = !uniform_scale || is_mirrored;

                        let transform_line_instance = |segment: LineInstance| -> LineInstance {
                            let start =
                                transform_vec2(Vec2::new(segment.start[0], segment.start[1]));
                            let end = transform_vec2(Vec2::new(segment.end[0], segment.end[1]));
                            LineInstance {
                                start: start.to_array(),
                                end: end.to_array(),
                                color: segment.color,
                                width: segment.width,
                            }
                        };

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
                                    batch.push(LineInstance::new(
                                        transform_point(start),
                                        transform_point(end),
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
                                    if needs_curve_sampling {
                                        let local_center =
                                            Vec2::new(center.x as f32, center.y as f32);
                                        let r = *radius as f32;
                                        let mut segments = Vec::new();
                                        segments.extend(Self::tessellate_arc(
                                            local_center,
                                            r,
                                            0.0,
                                            std::f32::consts::PI,
                                            true,
                                            color,
                                            width,
                                        ));
                                        segments.extend(Self::tessellate_arc(
                                            local_center,
                                            r,
                                            std::f32::consts::PI,
                                            std::f32::consts::TAU,
                                            true,
                                            color,
                                            width,
                                        ));
                                        let batch = self
                                            .line_batches
                                            .entry(layer_name.clone())
                                            .or_default();
                                        for segment in segments {
                                            batch.push(transform_line_instance(segment));
                                        }
                                    } else {
                                        let c = transform_point(center);
                                        let r = (*radius as f32) * sx.abs(); // Use X scale for radius
                                        let batch = self
                                            .circle_batches
                                            .entry(layer_name.clone())
                                            .or_default();
                                        batch.push(CircleInstance::new(c, r, color, width));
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
                                    let batch =
                                        self.line_batches.entry(layer_name.clone()).or_default();
                                    if needs_curve_sampling {
                                        let local_center =
                                            Vec2::new(center.x as f32, center.y as f32);
                                        let r = *radius as f32;
                                        let segments = Self::tessellate_arc(
                                            local_center,
                                            r,
                                            *start_angle as f32,
                                            *end_angle as f32,
                                            true,
                                            color,
                                            width,
                                        );
                                        for segment in segments {
                                            batch.push(transform_line_instance(segment));
                                        }
                                    } else {
                                        let c = transform_point(center);
                                        // Scale radius by average of absolute scale factors
                                        let r = (*radius as f32) * (sx.abs() + sy.abs()) * 0.5;
                                        // Adjust angles for rotation and handle mirroring
                                        let (sa, ea, ccw) = if is_mirrored {
                                            // Mirroring reverses arc direction
                                            let new_sa = -(*end_angle as f32) + *rotation as f32;
                                            let new_ea = -(*start_angle as f32) + *rotation as f32;
                                            (new_sa, new_ea, false)
                                        } else {
                                            let new_sa = *start_angle as f32 + *rotation as f32;
                                            let new_ea = *end_angle as f32 + *rotation as f32;
                                            (new_sa, new_ea, true)
                                        };
                                        let segments =
                                            Self::tessellate_arc(c, r, sa, ea, ccw, color, width);
                                        batch.extend(segments);
                                    }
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
                                    let batch =
                                        self.line_batches.entry(layer_name.clone()).or_default();
                                    let has_bulge = bulges.iter().any(|b| b.abs() > 0.0001);
                                    if needs_curve_sampling && has_bulge {
                                        for i in 0..points.len() {
                                            let next = if i + 1 < points.len() {
                                                i + 1
                                            } else if *closed {
                                                0
                                            } else {
                                                continue;
                                            };
                                            let start =
                                                Vec2::new(points[i].x as f32, points[i].y as f32);
                                            let end = Vec2::new(
                                                points[next].x as f32,
                                                points[next].y as f32,
                                            );
                                            let bulge =
                                                bulges.get(i).copied().unwrap_or(0.0) as f32;
                                            if bulge.abs() < 0.0001 {
                                                batch.push(LineInstance::new(
                                                    transform_vec2(start),
                                                    transform_vec2(end),
                                                    color,
                                                    width,
                                                ));
                                            } else {
                                                let segments = Self::tessellate_bulge_arc(
                                                    start, end, bulge, color, width,
                                                );
                                                for segment in segments {
                                                    batch.push(transform_line_instance(segment));
                                                }
                                            }
                                        }
                                    } else {
                                        let transformed: Vec<Vec2> =
                                            points.iter().map(|p| transform_point(p)).collect();
                                        for i in 0..transformed.len() {
                                            let next = if i + 1 < transformed.len() {
                                                i + 1
                                            } else if *closed {
                                                0
                                            } else {
                                                continue;
                                            };
                                            let mut bulge =
                                                bulges.get(i).copied().unwrap_or(0.0) as f32;
                                            // Mirroring reverses bulge direction
                                            if is_mirrored {
                                                bulge = -bulge;
                                            }
                                            if bulge.abs() < 0.0001 {
                                                batch.push(LineInstance::new(
                                                    transformed[i],
                                                    transformed[next],
                                                    color,
                                                    width,
                                                ));
                                            } else {
                                                batch.extend(Self::tessellate_bulge_arc(
                                                    transformed[i],
                                                    transformed[next],
                                                    bulge,
                                                    color,
                                                    width,
                                                ));
                                            }
                                        }
                                    }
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
                                        let tp = transform_point(t_pos);
                                        *position = Point2D::new(tp.x as f64, tp.y as f64);

                                        // Transform the text baseline and vertical axes instead
                                        // of merely adding INSERT rotation. This also handles
                                        // mirrored and non-uniform block scales.
                                        let source_cos = source_rotation.cos() as f32;
                                        let source_sin = source_rotation.sin() as f32;
                                        let baseline_end = transform_vec2(Vec2::new(
                                            t_pos.x as f32 + source_cos,
                                            t_pos.y as f32 + source_sin,
                                        ));
                                        let baseline = baseline_end - tp;
                                        *t_rot = baseline.y.atan2(baseline.x) as f64;

                                        let vertical_end = transform_vec2(Vec2::new(
                                            t_pos.x as f32 - source_sin,
                                            t_pos.y as f32 + source_cos,
                                        ));
                                        let vertical_scale =
                                            (vertical_end - tp).length().max(1.0e-6);
                                        let horizontal_scale = baseline.length().max(1.0e-6);
                                        *text_height = *height * vertical_scale as f64;
                                        if let Some(style) = text_style {
                                            let width_scale = horizontal_scale / vertical_scale;
                                            style.width_factor =
                                                (style.width_factor * width_scale).clamp(0.1, 10.0);
                                            for run in &mut style.inline_runs {
                                                if let Some(width_factor) = &mut run.width_factor {
                                                    *width_factor = (*width_factor * width_scale)
                                                        .clamp(0.1, 10.0);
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
                                    let instances = self.build_ellipse_instances(
                                        geometry,
                                        e_layer,
                                        center,
                                        major_axis,
                                        *minor_axis_ratio,
                                        *start_angle,
                                        *end_angle,
                                        e_style,
                                    );
                                    let batch =
                                        self.line_batches.entry(layer_name.clone()).or_default();
                                    batch
                                        .extend(instances.into_iter().map(transform_line_instance));
                                }
                                Entity::Spline {
                                    control_points,
                                    degree,
                                    knots,
                                    weights,
                                    style: e_style,
                                    layer: e_layer,
                                    ..
                                } => {
                                    let instances = self.build_spline_instances(
                                        geometry,
                                        e_layer,
                                        control_points,
                                        *degree,
                                        knots,
                                        weights,
                                        e_style,
                                    );
                                    let batch =
                                        self.line_batches.entry(layer_name.clone()).or_default();
                                    batch
                                        .extend(instances.into_iter().map(transform_line_instance));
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
                                    let p1 = transform_point(point1);
                                    let p2 = transform_point(point2);
                                    let p3 = transform_point(point3);
                                    let p4 = transform_point(point4);
                                    let batch = self
                                        .triangle_batches
                                        .entry(layer_name.clone())
                                        .or_default();
                                    batch.push(TriangleInstance::new(p1, p2, p4, color));
                                    if (p3 - p4).length() > 0.001 {
                                        batch.push(TriangleInstance::new(p2, p3, p4, color));
                                    }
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
                Entity::Ellipse {
                    center,
                    major_axis,
                    minor_axis_ratio,
                    start_angle,
                    end_angle,
                    style,
                    ..
                } => {
                    let instances = self.build_ellipse_instances(
                        geometry,
                        &layer_name,
                        center,
                        major_axis,
                        *minor_axis_ratio,
                        *start_angle,
                        *end_angle,
                        style,
                    );
                    if !instances.is_empty() {
                        let start_index;
                        let end_index;
                        {
                            let batch = self.line_batches.entry(layer_name.clone()).or_default();
                            start_index = batch.len();
                            batch.extend(instances);
                            end_index = batch.len();
                        }
                        self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                    }
                }
                Entity::Spline {
                    control_points,
                    degree,
                    knots,
                    weights,
                    style,
                    ..
                } => {
                    let instances = self.build_spline_instances(
                        geometry,
                        &layer_name,
                        control_points,
                        *degree,
                        knots,
                        weights,
                        style,
                    );
                    if !instances.is_empty() {
                        let start_index;
                        let end_index;
                        {
                            let batch = self.line_batches.entry(layer_name.clone()).or_default();
                            start_index = batch.len();
                            batch.extend(instances);
                            end_index = batch.len();
                        }
                        self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                    }
                }
                Entity::Solid {
                    point1,
                    point2,
                    point3,
                    point4,
                    style,
                    ..
                } => {
                    // Render SOLID as filled triangles
                    let color = self.resolve_color(&style.color, &layer_name, geometry);
                    let tri_batch = self.triangle_batches.entry(layer_name.clone()).or_default();
                    let tri_start = tri_batch.len();

                    let p1 = Vec2::new(point1.x as f32, point1.y as f32);
                    let p2 = Vec2::new(point2.x as f32, point2.y as f32);
                    let p3 = Vec2::new(point3.x as f32, point3.y as f32);
                    let p4 = Vec2::new(point4.x as f32, point4.y as f32);

                    // DXF SOLID uses a specific vertex order: 1-2-4-3 (not 1-2-3-4)
                    tri_batch.push(TriangleInstance::new(p1, p2, p4, color));
                    if (p3 - p4).length() > 0.001 {
                        tri_batch.push(TriangleInstance::new(p2, p3, p4, color));
                    }
                    let tri_end = tri_batch.len();
                    self.record_triangle_range(entity.id(), &layer_name, tri_start, tri_end);
                }
                Entity::Point {
                    position, style, ..
                } => {
                    let instances =
                        self.build_point_instances(geometry, &layer_name, position, style);
                    if !instances.is_empty() {
                        let start_index;
                        let end_index;
                        {
                            let batch = self.line_batches.entry(layer_name.clone()).or_default();
                            start_index = batch.len();
                            batch.extend(instances);
                            end_index = batch.len();
                        }
                        self.record_line_range(entity.id(), &layer_name, start_index, end_index);
                    }
                }
                Entity::ConstructionLine { .. } | Entity::Ray { .. } | Entity::Leader { .. } => {
                    // These entity types will be implemented later
                }
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_batch_end = js_sys::Date::now();
            let t_total = t_batch_end - t_start;
            let t_batch = t_batch_end - t_batch_start;
            if t_total > 1.0 {
                log::info!(
                    "Geometry Batching: batching={:.2}ms, total={:.2}ms",
                    t_batch,
                    t_total
                );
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
                    // Use the same formula as Entity::bounding_box() in geometry.rs
                    // to ensure consistent culling behavior.
                    let char_count = content.chars().count() as f64;
                    let avg_char_width = height * 0.6;
                    let weight_factor = if let Some(style) = text_style {
                        if style.font_weight >= 700 { 1.1 } else { 1.0 }
                    } else {
                        1.0
                    };
                    let estimated_width = (char_count * avg_char_width * weight_factor).max(
                        text_style
                            .as_ref()
                            .and_then(|style| style.reference_width)
                            .unwrap_or(0.0)
                            .abs() as f64,
                    );
                    let estimated_height = height.abs().max(
                        text_style
                            .as_ref()
                            .and_then(|style| style.reference_height)
                            .unwrap_or(0.0)
                            .abs() as f64,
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

    /// Enable or disable GPU tessellation for arcs
    /// When enabled, arc parameters are collected instead of CPU tessellation
    pub fn set_gpu_tessellation(&mut self, enabled: bool) {
        if self.use_gpu_tessellation != enabled {
            self.use_gpu_tessellation = enabled;
            self.dirty = true;
        }
    }

    /// Check if GPU tessellation is enabled
    pub fn is_gpu_tessellation_enabled(&self) -> bool {
        self.use_gpu_tessellation
    }

    /// Get arc parameters for GPU tessellation
    /// Returns empty if GPU tessellation is disabled
    pub fn get_arc_params(&self) -> &[ArcParams] {
        &self.arc_params
    }

    /// Clear arc parameters
    pub fn clear_arc_params(&mut self) {
        self.arc_params.clear();
    }

    /// Add arc parameters for GPU tessellation
    pub fn add_arc_params(&mut self, params: ArcParams) {
        self.arc_params.push(params);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
