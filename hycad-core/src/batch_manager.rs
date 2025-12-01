use crate::dimension_renderer::DimensionRenderer;
use crate::enhanced_hatch_renderer::EnhancedHatchRenderer;
use crate::enhanced_arrow_generator::EnhancedArrowGenerator;
use crate::gpu_tessellation::ArcParams;
use crate::hatch_renderer::HatchRenderer;
use crate::linetype_resolver::LinetypeResolver;
use crate::vertex::{CircleInstance, LineInstance, TriangleInstance};
use crate::{BoundingBox, Entity, GeometryData, Lineweight, ColorLineweightLut};
use glam::Vec2;
use hycad_core_types::{LinetypeRef, LineType, Point2D};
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
    /// Combined triangle instances for all visible layers
    combined_triangles: Vec<TriangleInstance>,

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
    
    // Hatch renderer for solid fill and pattern hatches
    hatch_renderer: HatchRenderer,
    
    // Enhanced hatch renderer for professional-quality fills
    enhanced_hatch_renderer: EnhancedHatchRenderer,
    
    // Enhanced arrow generator for professional-quality arrowheads
    arrow_generator: EnhancedArrowGenerator,
    
    // Arc parameters for GPU tessellation (optional)
    arc_params: Vec<ArcParams>,
    
    // Flag to use GPU tessellation for arcs
    use_gpu_tessellation: bool,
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
            combined_triangles: Vec::new(),
            layer_buffer_info: HashMap::new(),
            sorted_layer_names: Vec::new(),
            dirty: true,
            visibility_dirty: false,
            color_lut: ColorLineweightLut::new(),
            linetype_resolver: LinetypeResolver::new(),
            dimension_renderer: DimensionRenderer::new(),
            hatch_renderer: HatchRenderer::new(),
            enhanced_hatch_renderer: EnhancedHatchRenderer::new(),
            arrow_generator: EnhancedArrowGenerator::new(),
            arc_params: Vec::new(),
            use_gpu_tessellation: false,
        }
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
    fn generate_dashed_line_segments(
        start: Vec2,
        end: Vec2,
        pattern: &[f32],
        color: [f32; 4],
        width: f32,
    ) -> Vec<LineInstance> {
        if pattern.is_empty() || pattern.len() < 2 {
            // No pattern or invalid pattern - return solid line
            return vec![LineInstance::new(start, end, color, width)];
        }
        
        let line_vec = end - start;
        let line_length = line_vec.length();
        
        if line_length < 0.0001 {
            // Degenerate line
            return vec![];
        }
        
        let dir = line_vec / line_length;
        let mut segments = Vec::new();
        let mut current_pos = 0.0;
        let mut pattern_idx = 0;
        let mut is_dash = true; // Start with a dash
        
        // Calculate total pattern length for proper scaling
        let pattern_total: f32 = pattern.iter().sum();
        if pattern_total < 0.0001 {
            return vec![LineInstance::new(start, end, color, width)];
        }
        
        while current_pos < line_length {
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
        Self::tessellate_arc(center, radius, start_angle, end_angle, bulge > 0.0, color, width)
    }
    
    /// Tessellate an arc into line segments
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
        
        // Calculate sweep angle
        let sweep = if ccw {
            if end_angle >= start_angle {
                end_angle - start_angle
            } else {
                (two_pi - start_angle) + end_angle
            }
        } else {
            if start_angle >= end_angle {
                start_angle - end_angle
            } else {
                (two_pi - end_angle) + start_angle
            }
        };
        
        // Adaptive segment count
        let radius_factor = if radius < 10.0 { 2.0 } else { 1.0 };
        let base_segs = ((sweep / std::f32::consts::PI) * 8.0 * radius_factor) as usize;
        let min_segs = if radius < 10.0 { 8 } else { 4 };
        let segs = base_segs.clamp(min_segs, 64);
        
        let step = sweep / segs as f32;
        let mut segments = Vec::with_capacity(segs);
        
        let mut prev = Vec2::new(
            center.x + radius * start_angle.cos(),
            center.y + radius * start_angle.sin(),
        );
        
        for i in 1..=segs {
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

    /// Update batches from geometry data
    pub fn update_from_geometry(&mut self, geometry: &GeometryData) {
        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();

        // Clear existing batches
        self.line_batches.clear();
        self.circle_batches.clear();
        self.text_batches.clear();
        self.triangle_batches.clear();

        // Build color/lineweight LUT from layers
        self.color_lut.build_from_layers(&geometry.layers);

        // Update layer visibility from geometry
        for (layer_name, layer) in &geometry.layers {
            self.layer_visibility
                .insert(layer_name.clone(), layer.visible);
        }

        #[cfg(target_arch = "wasm32")]
        let t_batch_start = js_sys::Date::now();

        // Batch entities by layer and type
        for entity in &geometry.entities {
            let layer_name = entity.layer().to_string();

            match entity {
                Entity::Line {
                    start, end, style, ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);

                    // Resolve lineweight with ByLayer support
                    let line_width = self.resolve_lineweight(&style.lineweight, &layer_name, geometry);

                    let start_vec = Vec2::new(start.x as f32, start.y as f32);
                    let end_vec = Vec2::new(end.x as f32, end.y as f32);
                    
                    // Resolve linetype and generate dash pattern
                    let linetype_ref = Self::line_type_to_ref(&style.line_type);
                    let layer = geometry.layers.get(&layer_name);
                    let dash_pattern = self.linetype_resolver.resolve_and_generate(
                        &linetype_ref,
                        layer,
                        None, // No block context for now
                        1.0,  // Entity scale
                        1.0,  // View scale (will be applied during rendering)
                    );
                    
                    if dash_pattern.is_empty() {
                        // Solid line
                        self.line_batches
                            .entry(layer_name)
                            .or_insert_with(Vec::new)
                            .push(LineInstance::new(start_vec, end_vec, color, line_width));
                    } else {
                        // Dashed line - generate segments
                        let segments = Self::generate_dashed_line_segments(
                            start_vec,
                            end_vec,
                            &dash_pattern,
                            color,
                            line_width,
                        );
                        self.line_batches
                            .entry(layer_name)
                            .or_insert_with(Vec::new)
                            .extend(segments);
                    }
                }
                Entity::Circle {
                    center,
                    radius,
                    style,
                    ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);
                    let instance = CircleInstance::new(
                        Vec2::new(center.x as f32, center.y as f32),
                        *radius as f32,
                        color,
                        style.width,
                    );

                    self.circle_batches
                        .entry(layer_name)
                        .or_insert_with(Vec::new)
                        .push(instance);
                }
                Entity::Arc {
                    center,
                    radius,
                    start_angle,
                    end_angle,
                    style,
                    ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);
                    let line_width = self.resolve_lineweight(&style.lineweight, &layer_name, geometry);

                    // Arc tessellation with correct direction handling
                    // DXF arcs are always counter-clockwise (CCW)
                    // When start_angle > end_angle, the arc crosses 0 degrees
                    let sa = *start_angle as f32;
                    let ea = *end_angle as f32;
                    let two_pi = 2.0 * std::f32::consts::PI;
                    
                    // Calculate sweep angle in CCW direction
                    // If end < start, arc crosses 0 degrees, so add 2π to get correct sweep
                    let sweep = if ea >= sa {
                        ea - sa
                    } else {
                        (two_pi - sa) + ea
                    };
                    
                    // Adaptive segment count based on arc size and radius
                    // For small arcs (radius < 10), use more segments for smoothness
                    let r = *radius as f32;
                    let radius_factor = if r < 10.0 { 2.0 } else { 1.0 };
                    
                    // Base: 8 segments per π radians, adjusted for small arcs
                    let base_segs = ((sweep / std::f32::consts::PI) * 8.0 * radius_factor) as usize;
                    // Minimum 8 segments for small arcs, 4 for larger ones
                    let min_segs = if r < 10.0 { 8 } else { 4 };
                    let segs = base_segs.clamp(min_segs, 64);
                    
                    let step = sweep / segs as f32;
                    
                    // Pre-compute center coordinates
                    let cx = center.x as f32;
                    let cy = center.y as f32;
                    
                    let mut prev = Vec2::new(cx + r * sa.cos(), cy + r * sa.sin());
                    
                    // Get or create the batch vector once
                    let batch = self.line_batches
                        .entry(layer_name.clone())
                        .or_insert_with(Vec::new);
                    
                    // Generate vertices in CCW direction from start to end
                    for i in 1..=segs {
                        let a = sa + step * i as f32;
                        let p = Vec2::new(cx + r * a.cos(), cy + r * a.sin());
                        batch.push(LineInstance::new(prev, p, color, line_width));
                        prev = p;
                    }
                }
                Entity::Polyline {
                    points,
                    bulges,
                    closed,
                    style,
                    ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);
                    let line_width = if style.width < 0.01 {
                        1.0
                    } else {
                        style.width.max(0.5)
                    };
                    
                    // Resolve linetype and generate dash pattern
                    let linetype_ref = Self::line_type_to_ref(&style.line_type);
                    let layer = geometry.layers.get(&layer_name);
                    let dash_pattern = self.linetype_resolver.resolve_and_generate(
                        &linetype_ref,
                        layer,
                        None,
                        1.0,
                        1.0,
                    );

                    if points.len() >= 2 {
                        // Collect all segments first to avoid borrow conflicts
                        let mut all_segments = Vec::new();
                            
                        for i in 0..points.len() - 1 {
                            let p0 = Vec2::new(points[i].x as f32, points[i].y as f32);
                            let p1 = Vec2::new(points[i + 1].x as f32, points[i + 1].y as f32);
                            
                            // Check for bulge (arc segment)
                            let bulge = bulges.get(i).copied().unwrap_or(0.0) as f32;
                            
                            if bulge.abs() > 0.0001 {
                                // Arc segment - tessellate using bulge
                                let arc_segments = Self::tessellate_bulge_arc(p0, p1, bulge, color, line_width);
                                all_segments.extend(arc_segments);
                            } else if dash_pattern.is_empty() {
                                // Straight segment, solid line
                                all_segments.push(LineInstance::new(p0, p1, color, line_width));
                            } else {
                                // Straight segment, dashed line
                                let segments = Self::generate_dashed_line_segments(
                                    p0, p1, &dash_pattern, color, line_width
                                );
                                all_segments.extend(segments);
                            }
                        }
                        if *closed && !points.is_empty() {
                            let p0 = Vec2::new(points[points.len() - 1].x as f32, points[points.len() - 1].y as f32);
                            let p1 = Vec2::new(points[0].x as f32, points[0].y as f32);
                            
                            // Check for bulge on closing segment
                            let bulge = bulges.get(points.len() - 1).copied().unwrap_or(0.0) as f32;
                            
                            if bulge.abs() > 0.0001 {
                                let arc_segments = Self::tessellate_bulge_arc(p0, p1, bulge, color, line_width);
                                all_segments.extend(arc_segments);
                            } else if dash_pattern.is_empty() {
                                all_segments.push(LineInstance::new(p0, p1, color, line_width));
                            } else {
                                let segments = Self::generate_dashed_line_segments(
                                    p0, p1, &dash_pattern, color, line_width
                                );
                                all_segments.extend(segments);
                            }
                        }
                        
                        // Now add all segments to the batch
                        self.line_batches
                            .entry(layer_name.clone())
                            .or_insert_with(Vec::new)
                            .extend(all_segments);
                    }
                }
                Entity::Text { .. } => {
                    // Text is now batched directly. The renderer will handle it.
                    self.text_batches
                        .entry(layer_name)
                        .or_insert_with(Vec::new)
                        .push(entity.clone());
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
                    let line_width = self.resolve_lineweight(&style.lineweight, &layer_name, geometry);
                    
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
                    
                    let batch = self.line_batches
                        .entry(layer_name.clone())
                        .or_insert_with(Vec::new);
                    
                    // Add extension lines
                    for (start, end) in &dim_geometry.extension_lines {
                        batch.push(LineInstance::new(
                            Vec2::new(start.x as f32, start.y as f32),
                            Vec2::new(end.x as f32, end.y as f32),
                            color,
                            line_width,
                        ));
                    }
                    
                    // Add dimension line
                    if let Some((start, end)) = &dim_geometry.dimension_line {
                        batch.push(LineInstance::new(
                            Vec2::new(start.x as f32, start.y as f32),
                            Vec2::new(end.x as f32, end.y as f32),
                            color,
                            line_width,
                        ));
                    }
                    
                    // Add arrows using enhanced arrow generator for professional quality
                    let tri_batch = self.triangle_batches
                        .entry(layer_name.clone())
                        .or_insert_with(Vec::new);
                    
                    for arrow in &dim_geometry.arrows {
                        // Generate enhanced arrow geometry
                        let arrow_output = self.arrow_generator.generate(
                            Point2D::new(arrow.tip.x, arrow.tip.y),
                            arrow.direction,
                            arrow.size,
                            arrow.arrow_type,
                        );
                        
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
                    
                    // Add dimension text as a Text entity
                    // Note: The text rendering is handled separately by the text renderer
                    // We store the text entity for later rendering
                    let text_entity = Entity::Text {
                        id: uuid::Uuid::new_v4(),
                        position: dim_geometry.text_position,
                        content: dim_geometry.text_content.clone(),
                        height: dim_geometry.text_height,
                        rotation: dim_geometry.text_rotation,
                        style: style.clone(),
                        layer: layer_name.clone(),
                        text_style: None,
                    };
                    
                    self.text_batches
                        .entry(layer_name)
                        .or_insert_with(Vec::new)
                        .push(text_entity);
                }
                Entity::Hatch {
                    boundary_paths,
                    pattern_name,
                    solid_fill,
                    pattern_angle,
                    pattern_scale,
                    style,
                    ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);
                    let line_width = self.resolve_lineweight(&style.lineweight, &layer_name, geometry);
                    
                    let batch = self.line_batches
                        .entry(layer_name.clone())
                        .or_insert_with(Vec::new);
                    
                    // Render boundary paths
                    for path in boundary_paths {
                        match path {
                            hycad_core_types::HatchBoundaryPath::Polyline { vertices, bulges, closed } => {
                                // Draw polyline boundary
                                if vertices.len() >= 2 {
                                    for i in 0..vertices.len() - 1 {
                                        let p0 = Vec2::new(vertices[i].x as f32, vertices[i].y as f32);
                                        let p1 = Vec2::new(vertices[i + 1].x as f32, vertices[i + 1].y as f32);
                                        
                                        // Check for bulge (arc segment)
                                        let bulge = bulges.get(i).copied().unwrap_or(0.0);
                                        if bulge.abs() > 0.0001 {
                                            // Arc segment - tessellate
                                            let arc_segments = Self::tessellate_bulge_arc(p0, p1, bulge as f32, color, line_width);
                                            batch.extend(arc_segments);
                                        } else {
                                            // Straight segment
                                            batch.push(LineInstance::new(p0, p1, color, line_width));
                                        }
                                    }
                                    
                                    // Close the polyline if needed
                                    if *closed && vertices.len() >= 3 {
                                        let p0 = Vec2::new(vertices[vertices.len() - 1].x as f32, vertices[vertices.len() - 1].y as f32);
                                        let p1 = Vec2::new(vertices[0].x as f32, vertices[0].y as f32);
                                        let bulge = bulges.get(vertices.len() - 1).copied().unwrap_or(0.0);
                                        
                                        if bulge.abs() > 0.0001 {
                                            let arc_segments = Self::tessellate_bulge_arc(p0, p1, bulge as f32, color, line_width);
                                            batch.extend(arc_segments);
                                        } else {
                                            batch.push(LineInstance::new(p0, p1, color, line_width));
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
                                        hycad_core_types::HatchEdge::Arc { center, radius, start_angle, end_angle, ccw } => {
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
                                        hycad_core_types::HatchEdge::EllipticArc { .. } => {
                                            // TODO: Implement elliptic arc tessellation
                                        }
                                        hycad_core_types::HatchEdge::Spline { .. } => {
                                            // TODO: Implement spline tessellation
                                        }
                                    }
                                }
                            }
                        }
                    }
                    
                    // Render solid fill or pattern hatch
                    if *solid_fill {
                        // Solid fill rendering using triangulation (professional quality)
                        let fill_output = self.enhanced_hatch_renderer.render_solid_fill(
                            boundary_paths,
                            color,
                        );
                        
                        // Add triangles to triangle batch
                        let tri_batch = self.triangle_batches
                            .entry(layer_name.clone())
                            .or_insert_with(Vec::new);
                        
                        for tri in &fill_output.triangles {
                            tri_batch.push(TriangleInstance::new(
                                Vec2::new(tri.vertices[0][0], tri.vertices[0][1]),
                                Vec2::new(tri.vertices[1][0], tri.vertices[1][1]),
                                Vec2::new(tri.vertices[2][0], tri.vertices[2][1]),
                                tri.color,
                            ));
                        }
                    } else {
                        // Pattern hatch rendering - generate pattern lines within boundary
                        let pattern_output = self.enhanced_hatch_renderer.render_pattern_hatch(
                            boundary_paths,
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
                }
                Entity::Ellipse { .. }
                | Entity::Point { .. }
                | Entity::Spline { .. }
                | Entity::Insert { .. }
                | Entity::ConstructionLine { .. }
                | Entity::Ray { .. }
                | Entity::Solid { .. }
                | Entity::Leader { .. } => {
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
                log::info!("Geometry Batching: batching={:.2}ms, total={:.2}ms", t_batch, t_total);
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
            self.layer_visibility.insert(layer_name.to_string(), visible);
            self.visibility_dirty = true;
        }
    }

    /// Batch update multiple layer visibilities - more efficient than individual calls
    pub fn set_layer_visibilities(&mut self, updates: &[(&str, bool)]) {
        let mut changed = false;
        for (layer_name, visible) in updates {
            if self.layer_visibility.get(*layer_name) != Some(visible) {
                self.layer_visibility.insert(layer_name.to_string(), *visible);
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

    /// Get combined circle instances for rendering
    pub fn get_circle_instances(&mut self) -> Vec<CircleInstance> {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        self.combined_circles.clone()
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
        let mut culled_texts = Vec::new();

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

        // Cull texts - only if there are text batches
        if !self.text_batches.is_empty() {
            let vb_min_x_f64 = view_bounds.min.x;
            let vb_max_x_f64 = view_bounds.max.x;
            let vb_min_y_f64 = view_bounds.min.y;
            let vb_max_y_f64 = view_bounds.max.y;

            for (layer_name, instances) in &self.text_batches {
                if !self.is_layer_visible(layer_name) {
                    continue;
                }

                for entity in instances {
                    if let Entity::Text {
                        position,
                        content,
                        height,
                        ..
                    } = entity
                    {
                        let width = content.len() as f64 * height * 0.6;
                        
                        if position.x + width >= vb_min_x_f64
                            && position.x <= vb_max_x_f64
                            && position.y + height >= vb_min_y_f64
                            && position.y <= vb_max_y_f64
                        {
                            culled_texts.push(entity.clone());
                        }
                    }
                }
            }
        }

        (culled_lines, culled_circles, culled_texts)
    }
    
    /// Sequential line culling for smaller datasets
    #[inline]
    fn cull_lines_sequential(&self, vb_min_x: f32, vb_max_x: f32, vb_min_y: f32, vb_max_y: f32) -> Vec<LineInstance> {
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
        let mut layer_names: Vec<String> = self.line_batches.keys()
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
        self.combined_triangles.clear();
        self.layer_buffer_info.clear();
        self.sorted_layer_names.clear();
        self.dirty = true;
        self.visibility_dirty = false;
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
