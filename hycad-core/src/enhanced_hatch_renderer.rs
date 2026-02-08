//! Enhanced Hatch Renderer for professional-quality fill patterns
//!
//! This module provides enhanced hatch rendering including:
//! - Solid fills with hole support
//! - Pattern hatches with ANSI standard patterns
//! - Gradient fills (linear and radial)
//! - Precise boundary clipping
//!
//! **Requirements: 6.1, 7.1, 9.1, 9.2**

use glam::Vec2;
use hycad_core_types::{HatchBoundaryPath, HatchEdge, HatchFillRule, HatchPathSemantic, Point2D};
use std::collections::HashMap;

/// Triangle for solid fill rendering
#[derive(Debug, Clone, Copy)]
pub struct FillTriangle {
    pub vertices: [[f32; 2]; 3],
    pub color: [f32; 4],
}

impl FillTriangle {
    pub fn new(v0: Vec2, v1: Vec2, v2: Vec2, color: [f32; 4]) -> Self {
        Self {
            vertices: [[v0.x, v0.y], [v1.x, v1.y], [v2.x, v2.y]],
            color,
        }
    }
}

/// Edge line for anti-aliasing
#[derive(Debug, Clone, Copy)]
pub struct EdgeLine {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub normal: [f32; 2],
}

/// Output from solid fill rendering
#[derive(Debug, Clone, Default)]
pub struct SolidFillOutput {
    pub triangles: Vec<FillTriangle>,
    pub edge_lines: Vec<EdgeLine>,
}

/// Pattern line instance for pattern hatch rendering
#[derive(Debug, Clone)]
pub struct PatternLineInstance {
    pub start: Point2D,
    pub end: Point2D,
    pub color: [f32; 4],
    pub width: f32,
}

/// Output from pattern hatch rendering
#[derive(Debug, Clone, Default)]
pub struct PatternHatchOutput {
    pub lines: Vec<PatternLineInstance>,
}

#[derive(Debug, Clone)]
struct HatchRing {
    points: Vec<Vec2>,
    is_hole: bool,
    area_abs: f32,
}

#[derive(Debug, Clone)]
struct HatchPolygonGroup {
    outer: HatchRing,
    holes: Vec<HatchRing>,
}

/// Gradient type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientType {
    Linear,
    Radial,
    Cylindrical,
    Spherical,
}

impl Default for GradientType {
    fn default() -> Self {
        Self::Linear
    }
}

/// Gradient fill definition
#[derive(Debug, Clone)]
pub struct GradientFill {
    pub gradient_type: GradientType,
    pub color1: [f32; 4],
    pub color2: [f32; 4],
    pub angle: f64,
    pub centered: bool,
}

impl Default for GradientFill {
    fn default() -> Self {
        Self {
            gradient_type: GradientType::Linear,
            color1: [1.0, 1.0, 1.0, 1.0],
            color2: [0.0, 0.0, 0.0, 1.0],
            angle: 0.0,
            centered: false,
        }
    }
}

/// Triangle with per-vertex colors for gradient rendering
#[derive(Debug, Clone)]
pub struct GradientTriangle {
    pub vertices: [[f32; 2]; 3],
    pub colors: [[f32; 4]; 3],
}

/// Output from gradient fill rendering
#[derive(Debug, Clone, Default)]
pub struct GradientFillOutput {
    pub triangles: Vec<GradientTriangle>,
}

/// Hatch pattern definition (matches AutoCAD PAT format)
#[derive(Debug, Clone)]
pub struct HatchPatternDef {
    pub name: String,
    pub lines: Vec<PatternLineDef>,
}

/// Pattern line definition
#[derive(Debug, Clone)]
pub struct PatternLineDef {
    /// Line angle in degrees
    pub angle: f64,
    /// Origin point
    pub origin: Point2D,
    /// Delta offset for next line
    pub delta: Point2D,
    /// Dash pattern (positive = dash, negative = gap, 0 = dot)
    pub dashes: Vec<f64>,
}

/// Pattern library with standard ANSI patterns
#[derive(Debug, Clone, Default)]
pub struct PatternLibrary {
    patterns: HashMap<String, HatchPatternDef>,
}

impl PatternLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create library with standard ANSI patterns
    pub fn with_standard_patterns() -> Self {
        let mut lib = Self::new();

        // ANSI31 - Iron, Brick, Stone masonry (45° lines)
        lib.add_pattern(HatchPatternDef {
            name: "ANSI31".to_string(),
            lines: vec![PatternLineDef {
                angle: 45.0,
                origin: Point2D::new(0.0, 0.0),
                delta: Point2D::new(0.0, 0.125),
                dashes: vec![],
            }],
        });

        // ANSI32 - Steel (45° double lines)
        lib.add_pattern(HatchPatternDef {
            name: "ANSI32".to_string(),
            lines: vec![
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.0),
                    delta: Point2D::new(0.0, 0.375),
                    dashes: vec![],
                },
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.0625),
                    delta: Point2D::new(0.0, 0.375),
                    dashes: vec![],
                },
            ],
        });

        // ANSI33 - Bronze, Brass, Copper (45° triple lines)
        lib.add_pattern(HatchPatternDef {
            name: "ANSI33".to_string(),
            lines: vec![
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.0),
                    delta: Point2D::new(0.0, 0.5),
                    dashes: vec![],
                },
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.0625),
                    delta: Point2D::new(0.0, 0.5),
                    dashes: vec![],
                },
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.125),
                    delta: Point2D::new(0.0, 0.5),
                    dashes: vec![],
                },
            ],
        });

        // ANSI34 - Plastic, Rubber (45° quad lines)
        lib.add_pattern(HatchPatternDef {
            name: "ANSI34".to_string(),
            lines: vec![
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.0),
                    delta: Point2D::new(0.0, 0.625),
                    dashes: vec![],
                },
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.0625),
                    delta: Point2D::new(0.0, 0.625),
                    dashes: vec![],
                },
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.125),
                    delta: Point2D::new(0.0, 0.625),
                    dashes: vec![],
                },
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.1875),
                    delta: Point2D::new(0.0, 0.625),
                    dashes: vec![],
                },
            ],
        });

        // ANSI35 - Fire brick (45° alternating)
        lib.add_pattern(HatchPatternDef {
            name: "ANSI35".to_string(),
            lines: vec![
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.0),
                    delta: Point2D::new(0.0, 0.25),
                    dashes: vec![],
                },
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.1875),
                    delta: Point2D::new(0.0, 0.25),
                    dashes: vec![],
                },
            ],
        });

        // ANSI36 - Marble (45° wide spacing)
        lib.add_pattern(HatchPatternDef {
            name: "ANSI36".to_string(),
            lines: vec![PatternLineDef {
                angle: 45.0,
                origin: Point2D::new(0.0, 0.0),
                delta: Point2D::new(0.0, 0.25),
                dashes: vec![],
            }],
        });

        // ANSI37 - Lead (45° narrow spacing)
        lib.add_pattern(HatchPatternDef {
            name: "ANSI37".to_string(),
            lines: vec![PatternLineDef {
                angle: 45.0,
                origin: Point2D::new(0.0, 0.0),
                delta: Point2D::new(0.0, 0.0625),
                dashes: vec![],
            }],
        });

        // ANSI38 - Aluminum (45° extra-wide spacing)
        lib.add_pattern(HatchPatternDef {
            name: "ANSI38".to_string(),
            lines: vec![PatternLineDef {
                angle: 45.0,
                origin: Point2D::new(0.0, 0.0),
                delta: Point2D::new(0.0, 0.5),
                dashes: vec![],
            }],
        });

        lib
    }

    pub fn add_pattern(&mut self, pattern: HatchPatternDef) {
        self.patterns.insert(pattern.name.clone(), pattern);
    }

    pub fn get_pattern(&self, name: &str) -> Option<&HatchPatternDef> {
        self.patterns.get(name)
    }
}

/// Enhanced hatch renderer with pattern and gradient support
pub struct EnhancedHatchRenderer {
    /// Pattern definitions
    patterns: PatternLibrary,
    /// Minimum arc segments for tessellation
    min_arc_segments: usize,
}

impl Default for EnhancedHatchRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl EnhancedHatchRenderer {
    pub fn new() -> Self {
        Self {
            patterns: PatternLibrary::with_standard_patterns(),
            min_arc_segments: 8,
        }
    }

    /// Render solid fill with anti-aliased edges
    ///
    /// **Requirements: 6.1**
    pub fn render_solid_fill(
        &self,
        boundary_paths: &[HatchBoundaryPath],
        boundary_semantics: &[HatchPathSemantic],
        fill_rule: HatchFillRule,
        color: [f32; 4],
    ) -> SolidFillOutput {
        let mut output = SolidFillOutput::default();

        let rings = self.build_hatch_rings(boundary_paths, boundary_semantics);
        let groups = self.group_rings_with_holes(&rings, fill_rule);
        for group in groups {
            self.triangulate_group_with_holes(&group, color, &mut output);
            self.emit_group_edges(&group, &mut output);
        }

        output
    }

    /// Render pattern hatch with precise boundary clipping
    ///
    /// **Requirements: 7.1, 7.9, 7.10**
    pub fn render_pattern_hatch(
        &self,
        boundary_paths: &[HatchBoundaryPath],
        boundary_semantics: &[HatchPathSemantic],
        fill_rule: HatchFillRule,
        pattern_name: &str,
        angle: f64,
        scale: f64,
        color: [f32; 4],
        line_width: f32,
    ) -> PatternHatchOutput {
        let mut output = PatternHatchOutput::default();

        // Get pattern definition
        let pattern = match self.patterns.get_pattern(pattern_name) {
            Some(p) => p,
            None => return output,
        };

        let rings = self.build_hatch_rings(boundary_paths, boundary_semantics);
        let vertices: Vec<Vec2> = rings
            .iter()
            .flat_map(|ring| ring.points.iter().copied())
            .collect();

        if vertices.is_empty() {
            return output;
        }

        // Compute bounds
        let (min_x, max_x, min_y, max_y) = self.compute_bounds(&vertices);
        let diagonal = ((max_x - min_x).powi(2) + (max_y - min_y).powi(2)).sqrt();
        let center_x = (min_x + max_x) / 2.0;
        let center_y = (min_y + max_y) / 2.0;

        // Generate pattern lines
        for line_def in &pattern.lines {
            let total_angle = (line_def.angle + angle).to_radians() as f32;
            let cos_a = total_angle.cos();
            let sin_a = total_angle.sin();

            // Perpendicular direction
            let perp_x = -sin_a;
            let perp_y = cos_a;

            // Calculate spacing
            let spacing = (line_def.delta.y * scale as f64) as f32;
            if spacing < 0.1 {
                continue;
            }

            let num_lines = (diagonal / spacing).ceil() as i32 + 1;

            for i in -num_lines..=num_lines {
                let offset = i as f32 * spacing;

                let line_center_x = center_x + perp_x * offset;
                let line_center_y = center_y + perp_y * offset;

                let half_len = diagonal;
                let start = Point2D::new(
                    (line_center_x - cos_a * half_len) as f64,
                    (line_center_y - sin_a * half_len) as f64,
                );
                let end = Point2D::new(
                    (line_center_x + cos_a * half_len) as f64,
                    (line_center_y + sin_a * half_len) as f64,
                );

                for (clipped_start, clipped_end) in self.clip_line_to_hatch(
                    Vec2::new(start.x as f32, start.y as f32),
                    Vec2::new(end.x as f32, end.y as f32),
                    &rings,
                    fill_rule,
                ) {
                    output.lines.push(PatternLineInstance {
                        start: Point2D::new(clipped_start.x as f64, clipped_start.y as f64),
                        end: Point2D::new(clipped_end.x as f64, clipped_end.y as f64),
                        color,
                        width: line_width,
                    });
                }
            }
        }

        output
    }

    fn build_hatch_rings(
        &self,
        boundary_paths: &[HatchBoundaryPath],
        boundary_semantics: &[HatchPathSemantic],
    ) -> Vec<HatchRing> {
        let mut rings = Vec::new();

        for (idx, path) in boundary_paths.iter().enumerate() {
            let mut points = self.boundary_to_vertices(path);
            if points.len() < 3 {
                continue;
            }
            if points.first() == points.last() {
                points.pop();
            }
            if points.len() < 3 {
                continue;
            }

            let semantic = boundary_semantics.get(idx).cloned().unwrap_or_default();
            let mut is_hole = semantic.is_island;
            if !semantic.is_outer && !semantic.is_island {
                is_hole = idx != 0;
            }

            let mut area = Self::signed_area(&points);
            if area.abs() <= 1.0e-6 {
                continue;
            }

            let wants_ccw = !is_hole;
            if (wants_ccw && area < 0.0) || (!wants_ccw && area > 0.0) {
                points.reverse();
                area = -area;
            }

            rings.push(HatchRing {
                points,
                is_hole,
                area_abs: area.abs(),
            });
        }

        rings
    }

    fn group_rings_with_holes(
        &self,
        rings: &[HatchRing],
        fill_rule: HatchFillRule,
    ) -> Vec<HatchPolygonGroup> {
        if rings.is_empty() {
            return Vec::new();
        }

        let mut groups = Vec::<HatchPolygonGroup>::new();
        for ring in rings.iter().filter(|ring| !ring.is_hole) {
            groups.push(HatchPolygonGroup {
                outer: ring.clone(),
                holes: Vec::new(),
            });
        }

        if groups.is_empty() {
            groups.push(HatchPolygonGroup {
                outer: rings[0].clone(),
                holes: Vec::new(),
            });
        }

        for hole in rings.iter().filter(|ring| ring.is_hole) {
            let mut target = None::<usize>;
            let hole_anchor = hole.points[0];
            let mut best_area = f32::INFINITY;

            for (idx, group) in groups.iter().enumerate() {
                if Self::point_in_polygon(hole_anchor, &group.outer.points) {
                    if group.outer.area_abs < best_area {
                        best_area = group.outer.area_abs;
                        target = Some(idx);
                    }
                }
            }

            if let Some(idx) = target {
                groups[idx].holes.push(hole.clone());
            } else if fill_rule == HatchFillRule::EvenOdd {
                groups.push(HatchPolygonGroup {
                    outer: hole.clone(),
                    holes: Vec::new(),
                });
            }
        }

        groups
    }

    fn triangulate_group_with_holes(
        &self,
        group: &HatchPolygonGroup,
        color: [f32; 4],
        output: &mut SolidFillOutput,
    ) {
        let mut flat_coords = Vec::<f64>::new();
        let mut holes = Vec::<usize>::new();

        for point in &group.outer.points {
            flat_coords.push(point.x as f64);
            flat_coords.push(point.y as f64);
        }

        let mut vertex_count = group.outer.points.len();
        for hole in &group.holes {
            holes.push(vertex_count);
            for point in &hole.points {
                flat_coords.push(point.x as f64);
                flat_coords.push(point.y as f64);
            }
            vertex_count += hole.points.len();
        }

        if let Ok(indices) = earcutr::earcut(&flat_coords, &holes, 2) {
            let vertices: Vec<Vec2> = flat_coords
                .chunks(2)
                .map(|pair| Vec2::new(pair[0] as f32, pair[1] as f32))
                .collect();

            for chunk in indices.chunks(3) {
                if chunk.len() != 3 {
                    continue;
                }
                output.triangles.push(FillTriangle::new(
                    vertices[chunk[0]],
                    vertices[chunk[1]],
                    vertices[chunk[2]],
                    color,
                ));
            }
        }
    }

    fn emit_group_edges(&self, group: &HatchPolygonGroup, output: &mut SolidFillOutput) {
        self.emit_ring_edges(&group.outer.points, output);
        for hole in &group.holes {
            self.emit_ring_edges(&hole.points, output);
        }
    }

    fn emit_ring_edges(&self, points: &[Vec2], output: &mut SolidFillOutput) {
        for i in 0..points.len() {
            let v0 = points[i];
            let v1 = points[(i + 1) % points.len()];
            let dx = v1.x - v0.x;
            let dy = v1.y - v0.y;
            let len = (dx * dx + dy * dy).sqrt();
            if len > 0.0001 {
                output.edge_lines.push(EdgeLine {
                    start: [v0.x, v0.y],
                    end: [v1.x, v1.y],
                    normal: [-dy / len, dx / len],
                });
            }
        }
    }

    fn signed_area(points: &[Vec2]) -> f32 {
        let mut sum = 0.0f32;
        for i in 0..points.len() {
            let p0 = points[i];
            let p1 = points[(i + 1) % points.len()];
            sum += p0.x * p1.y - p1.x * p0.y;
        }
        sum * 0.5
    }

    fn point_in_polygon(point: Vec2, polygon: &[Vec2]) -> bool {
        let mut inside = false;
        let mut j = polygon.len().saturating_sub(1);
        for i in 0..polygon.len() {
            let pi = polygon[i];
            let pj = polygon[j];
            let intersects = ((pi.y > point.y) != (pj.y > point.y))
                && (point.x < (pj.x - pi.x) * (point.y - pi.y) / (pj.y - pi.y + 1.0e-9) + pi.x);
            if intersects {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    fn clip_line_to_hatch(
        &self,
        start: Vec2,
        end: Vec2,
        rings: &[HatchRing],
        fill_rule: HatchFillRule,
    ) -> Vec<(Vec2, Vec2)> {
        if rings.is_empty() {
            return Vec::new();
        }

        let dir = end - start;
        if dir.length_squared() <= 1.0e-9 {
            return Vec::new();
        }

        let mut cuts = vec![0.0f32, 1.0f32];
        for ring in rings {
            for i in 0..ring.points.len() {
                let a = ring.points[i];
                let b = ring.points[(i + 1) % ring.points.len()];
                if let Some(t) = Self::segment_intersection_t(start, end, a, b) {
                    cuts.push(t);
                }
            }
        }

        cuts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        cuts.dedup_by(|a, b| (*a - *b).abs() < 1.0e-5);

        let mut segments = Vec::new();
        for pair in cuts.windows(2) {
            let t0 = pair[0];
            let t1 = pair[1];
            if t1 - t0 <= 1.0e-5 {
                continue;
            }

            let mid_t = (t0 + t1) * 0.5;
            let mid = start + dir * mid_t;
            if Self::point_inside_hatch(mid, rings, fill_rule) {
                let seg_start = start + dir * t0;
                let seg_end = start + dir * t1;
                if (seg_end - seg_start).length_squared() > 1.0e-7 {
                    segments.push((seg_start, seg_end));
                }
            }
        }

        segments
    }

    fn point_inside_hatch(point: Vec2, rings: &[HatchRing], fill_rule: HatchFillRule) -> bool {
        match fill_rule {
            HatchFillRule::EvenOdd => {
                let mut inside = false;
                for ring in rings {
                    if Self::point_in_polygon(point, &ring.points) {
                        inside = !inside;
                    }
                }
                inside
            }
            HatchFillRule::NonZero => {
                let mut winding = 0i32;
                for ring in rings {
                    winding += Self::winding_number(point, &ring.points);
                }
                winding != 0
            }
        }
    }

    fn winding_number(point: Vec2, polygon: &[Vec2]) -> i32 {
        let mut winding = 0i32;
        for i in 0..polygon.len() {
            let p0 = polygon[i];
            let p1 = polygon[(i + 1) % polygon.len()];
            if p0.y <= point.y {
                if p1.y > point.y && Self::is_left(p0, p1, point) > 0.0 {
                    winding += 1;
                }
            } else if p1.y <= point.y && Self::is_left(p0, p1, point) < 0.0 {
                winding -= 1;
            }
        }
        winding
    }

    fn is_left(a: Vec2, b: Vec2, point: Vec2) -> f32 {
        (b.x - a.x) * (point.y - a.y) - (point.x - a.x) * (b.y - a.y)
    }

    fn segment_intersection_t(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> Option<f32> {
        let r = a1 - a0;
        let s = b1 - b0;
        let denom = r.perp_dot(s);
        if denom.abs() <= 1.0e-9 {
            return None;
        }

        let qp = b0 - a0;
        let t = qp.perp_dot(s) / denom;
        let u = qp.perp_dot(r) / denom;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            Some(t)
        } else {
            None
        }
    }

    /// Render gradient fill
    ///
    /// **Requirements: 9.1, 9.2**
    pub fn render_gradient_fill(
        &self,
        boundary_paths: &[HatchBoundaryPath],
        gradient: &GradientFill,
    ) -> GradientFillOutput {
        let mut output = GradientFillOutput::default();

        for path in boundary_paths {
            let vertices = self.boundary_to_vertices(path);
            if vertices.len() < 3 {
                continue;
            }

            // Compute bounds for gradient calculation
            let (min_x, max_x, min_y, max_y) = self.compute_bounds(&vertices);
            let center = Vec2::new((min_x + max_x) / 2.0, (min_y + max_y) / 2.0);
            let max_radius = ((max_x - min_x).powi(2) + (max_y - min_y).powi(2)).sqrt() / 2.0;

            // Triangulate
            let flat_coords: Vec<f64> = vertices
                .iter()
                .flat_map(|v| [v.x as f64, v.y as f64])
                .collect();

            if let Ok(indices) = earcutr::earcut(&flat_coords, &[], 2) {
                for chunk in indices.chunks(3) {
                    if chunk.len() == 3 {
                        let v0 = vertices[chunk[0]];
                        let v1 = vertices[chunk[1]];
                        let v2 = vertices[chunk[2]];

                        // Calculate colors based on gradient type
                        let c0 = self.calculate_gradient_color(
                            v0, gradient, center, max_radius, min_x, max_x,
                        );
                        let c1 = self.calculate_gradient_color(
                            v1, gradient, center, max_radius, min_x, max_x,
                        );
                        let c2 = self.calculate_gradient_color(
                            v2, gradient, center, max_radius, min_x, max_x,
                        );

                        output.triangles.push(GradientTriangle {
                            vertices: [[v0.x, v0.y], [v1.x, v1.y], [v2.x, v2.y]],
                            colors: [c0, c1, c2],
                        });
                    }
                }
            }
        }

        output
    }

    /// Calculate gradient color at a point
    fn calculate_gradient_color(
        &self,
        point: Vec2,
        gradient: &GradientFill,
        center: Vec2,
        max_radius: f32,
        min_x: f32,
        max_x: f32,
    ) -> [f32; 4] {
        let t = match gradient.gradient_type {
            GradientType::Linear => {
                // Linear gradient along rotated axis
                let angle = gradient.angle as f32;
                let cos_a = angle.to_radians().cos();
                let sin_a = angle.to_radians().sin();

                // Project point onto gradient direction
                let dx = point.x - center.x;
                let dy = point.y - center.y;
                let proj = dx * cos_a + dy * sin_a;

                // Normalize to [0, 1]
                let range = (max_x - min_x) / 2.0;
                if range > 0.0 {
                    (proj / range + 1.0) / 2.0
                } else {
                    0.5
                }
            }
            GradientType::Radial => {
                // Radial gradient from center
                let dist = ((point.x - center.x).powi(2) + (point.y - center.y).powi(2)).sqrt();
                if max_radius > 0.0 {
                    dist / max_radius
                } else {
                    0.0
                }
            }
            GradientType::Cylindrical | GradientType::Spherical => {
                // Simplified - treat as radial
                let dist = ((point.x - center.x).powi(2) + (point.y - center.y).powi(2)).sqrt();
                if max_radius > 0.0 {
                    dist / max_radius
                } else {
                    0.0
                }
            }
        };

        // Clamp t to [0, 1]
        let t = t.clamp(0.0, 1.0);

        // Interpolate colors
        [
            gradient.color1[0] * (1.0 - t) + gradient.color2[0] * t,
            gradient.color1[1] * (1.0 - t) + gradient.color2[1] * t,
            gradient.color1[2] * (1.0 - t) + gradient.color2[2] * t,
            gradient.color1[3] * (1.0 - t) + gradient.color2[3] * t,
        ]
    }

    /// Convert boundary path to vertices
    fn boundary_to_vertices(&self, path: &HatchBoundaryPath) -> Vec<Vec2> {
        match path {
            HatchBoundaryPath::Polyline {
                vertices, bulges, ..
            } => {
                let mut result = Vec::new();

                for i in 0..vertices.len() {
                    let v = &vertices[i];
                    result.push(Vec2::new(v.x as f32, v.y as f32));

                    if i < vertices.len() - 1 {
                        let bulge = bulges.get(i).copied().unwrap_or(0.0);
                        if bulge.abs() > 0.0001 {
                            let next_v = &vertices[i + 1];
                            let arc_points = self.tessellate_bulge(
                                Vec2::new(v.x as f32, v.y as f32),
                                Vec2::new(next_v.x as f32, next_v.y as f32),
                                bulge as f32,
                            );
                            result.extend(arc_points);
                        }
                    }
                }

                result
            }
            HatchBoundaryPath::Edges(edges) => {
                let mut result = Vec::new();

                for edge in edges {
                    match edge {
                        HatchEdge::Line { start, end } => {
                            result.push(Vec2::new(start.x as f32, start.y as f32));
                            result.push(Vec2::new(end.x as f32, end.y as f32));
                        }
                        HatchEdge::Arc {
                            center,
                            radius,
                            start_angle,
                            end_angle,
                            ccw,
                        } => {
                            let arc_points = self.tessellate_arc(
                                Vec2::new(center.x as f32, center.y as f32),
                                *radius as f32,
                                *start_angle as f32,
                                *end_angle as f32,
                                *ccw,
                            );
                            result.extend(arc_points);
                        }
                        HatchEdge::EllipticArc {
                            center,
                            major_axis,
                            minor_ratio,
                            start_param,
                            end_param,
                        } => {
                            let ellipse_points = self.tessellate_ellipse(
                                Vec2::new(center.x as f32, center.y as f32),
                                Vec2::new(major_axis.x as f32, major_axis.y as f32),
                                *minor_ratio as f32,
                                *start_param as f32,
                                *end_param as f32,
                            );
                            result.extend(ellipse_points);
                        }
                        HatchEdge::Spline { control_points, .. } => {
                            for cp in control_points {
                                result.push(Vec2::new(cp.x as f32, cp.y as f32));
                            }
                        }
                    }
                }

                result
            }
        }
    }

    /// Tessellate a bulge arc segment
    fn tessellate_bulge(&self, start: Vec2, end: Vec2, bulge: f32) -> Vec<Vec2> {
        if bulge.abs() < 0.0001 {
            return vec![];
        }

        let chord = end - start;
        let chord_length = chord.length();
        if chord_length < 0.0001 {
            return vec![];
        }

        let theta = 4.0 * bulge.atan();
        let half_theta = theta / 2.0;
        let sin_half = half_theta.sin();

        if sin_half.abs() < 0.0001 {
            return vec![];
        }

        let radius = chord_length / (2.0 * sin_half.abs());
        let sagitta = radius * (1.0 - half_theta.cos());

        let mid = (start + end) / 2.0;
        let chord_dir = chord / chord_length;
        let perp = if bulge > 0.0 {
            Vec2::new(-chord_dir.y, chord_dir.x)
        } else {
            Vec2::new(chord_dir.y, -chord_dir.x)
        };
        let center = mid + perp * (radius - sagitta);

        let start_angle = (start.y - center.y).atan2(start.x - center.x);
        let end_angle = (end.y - center.y).atan2(end.x - center.x);

        self.tessellate_arc(center, radius, start_angle, end_angle, bulge > 0.0)
    }

    /// Tessellate an arc into line segments
    ///
    /// Handles both CCW and CW arcs correctly for DXF compatibility.
    /// **Requirements: 6.3**
    fn tessellate_arc(
        &self,
        center: Vec2,
        radius: f32,
        start_angle: f32,
        end_angle: f32,
        ccw: bool,
    ) -> Vec<Vec2> {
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
        let sweep = if ccw {
            // Counter-clockwise: positive direction
            if ea >= sa {
                ea - sa
            } else {
                (two_pi - sa) + ea
            }
        } else {
            // Clockwise: negative direction (sweep is positive magnitude)
            if sa >= ea {
                sa - ea
            } else {
                (two_pi - ea) + sa
            }
        };

        // Handle degenerate arc
        if sweep < 0.0001 {
            return vec![];
        }

        // Calculate segments based on arc angle (at least ceil(arc_angle / 15°))
        let min_segs_by_angle = (sweep.to_degrees() / 15.0).ceil() as usize;
        let segs = min_segs_by_angle.max(self.min_arc_segments).min(64);
        let step = sweep / segs as f32;

        let mut points = Vec::with_capacity(segs);

        for i in 1..segs {
            let angle = if ccw {
                start_angle + step * i as f32
            } else {
                start_angle - step * i as f32
            };
            points.push(Vec2::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            ));
        }

        points
    }

    /// Tessellate an ellipse arc
    fn tessellate_ellipse(
        &self,
        center: Vec2,
        major_axis: Vec2,
        minor_ratio: f32,
        start_param: f32,
        end_param: f32,
    ) -> Vec<Vec2> {
        let major_len = major_axis.length();
        let minor_len = major_len * minor_ratio;
        let rotation = major_axis.y.atan2(major_axis.x);

        let sweep = (end_param - start_param).abs();
        let segs = ((sweep / std::f32::consts::PI) * 16.0) as usize;
        let segs = segs.clamp(self.min_arc_segments, 64);
        let step = (end_param - start_param) / segs as f32;

        let mut points = Vec::with_capacity(segs);

        for i in 0..=segs {
            let t = start_param + step * i as f32;
            let x = major_len * t.cos();
            let y = minor_len * t.sin();

            let cos_r = rotation.cos();
            let sin_r = rotation.sin();
            let rx = x * cos_r - y * sin_r;
            let ry = x * sin_r + y * cos_r;

            points.push(Vec2::new(center.x + rx, center.y + ry));
        }

        points
    }

    /// Compute bounding box of vertices
    fn compute_bounds(&self, vertices: &[Vec2]) -> (f32, f32, f32, f32) {
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;

        for v in vertices {
            min_x = min_x.min(v.x);
            max_x = max_x.max(v.x);
            min_y = min_y.min(v.y);
            max_y = max_y.max(v.y);
        }

        (min_x, max_x, min_y, max_y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outer_semantics(count: usize) -> Vec<HatchPathSemantic> {
        vec![
            HatchPathSemantic {
                path_flags: 1,
                is_outer: true,
                is_island: false,
            };
            count
        ]
    }

    fn create_rectangle_boundary(x: f64, y: f64, w: f64, h: f64) -> HatchBoundaryPath {
        HatchBoundaryPath::Polyline {
            vertices: vec![
                Point2D::new(x, y),
                Point2D::new(x + w, y),
                Point2D::new(x + w, y + h),
                Point2D::new(x, y + h),
            ],
            bulges: vec![0.0, 0.0, 0.0, 0.0],
            closed: true,
        }
    }

    #[test]
    fn test_solid_fill_triangle() {
        let renderer = EnhancedHatchRenderer::new();
        let path = HatchBoundaryPath::Polyline {
            vertices: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(100.0, 0.0),
                Point2D::new(50.0, 100.0),
            ],
            bulges: vec![0.0, 0.0, 0.0],
            closed: true,
        };

        let output = renderer.render_solid_fill(
            &[path],
            &outer_semantics(1),
            HatchFillRule::EvenOdd,
            [1.0, 0.0, 0.0, 1.0],
        );
        assert_eq!(output.triangles.len(), 1);
    }

    #[test]
    fn test_solid_fill_rectangle() {
        let renderer = EnhancedHatchRenderer::new();
        let path = create_rectangle_boundary(0.0, 0.0, 100.0, 100.0);

        let output = renderer.render_solid_fill(
            &[path],
            &outer_semantics(1),
            HatchFillRule::EvenOdd,
            [1.0, 0.0, 0.0, 1.0],
        );
        assert_eq!(output.triangles.len(), 2); // Rectangle = 2 triangles
    }

    #[test]
    fn test_solid_fill_with_hole_avoids_inner_region() {
        let renderer = EnhancedHatchRenderer::new();
        let outer = create_rectangle_boundary(0.0, 0.0, 120.0, 80.0);
        let hole = create_rectangle_boundary(35.0, 25.0, 50.0, 30.0);
        let semantics = vec![
            HatchPathSemantic {
                path_flags: 17,
                is_outer: true,
                is_island: false,
            },
            HatchPathSemantic {
                path_flags: 2,
                is_outer: false,
                is_island: true,
            },
        ];

        let output = renderer.render_solid_fill(
            &[outer, hole],
            &semantics,
            HatchFillRule::EvenOdd,
            [1.0, 0.0, 0.0, 1.0],
        );
        assert!(!output.triangles.is_empty());

        // Ensure no triangle centroid falls into the declared hole rectangle.
        for tri in output.triangles {
            let cx = (tri.vertices[0][0] + tri.vertices[1][0] + tri.vertices[2][0]) / 3.0;
            let cy = (tri.vertices[0][1] + tri.vertices[1][1] + tri.vertices[2][1]) / 3.0;
            let inside_hole = cx > 35.0 && cx < 85.0 && cy > 25.0 && cy < 55.0;
            assert!(
                !inside_hole,
                "triangle centroid leaked into hole: ({cx}, {cy})"
            );
        }
    }

    #[test]
    fn test_pattern_library() {
        let lib = PatternLibrary::with_standard_patterns();

        assert!(lib.get_pattern("ANSI31").is_some());
        assert!(lib.get_pattern("ANSI32").is_some());
        assert!(lib.get_pattern("ANSI33").is_some());
        assert!(lib.get_pattern("ANSI34").is_some());
        assert!(lib.get_pattern("ANSI35").is_some());
        assert!(lib.get_pattern("ANSI36").is_some());
        assert!(lib.get_pattern("ANSI37").is_some());
        assert!(lib.get_pattern("ANSI38").is_some());
    }

    #[test]
    fn test_pattern_hatch_generates_lines() {
        let renderer = EnhancedHatchRenderer::new();
        let path = create_rectangle_boundary(0.0, 0.0, 100.0, 100.0);

        let output = renderer.render_pattern_hatch(
            &[path],
            &outer_semantics(1),
            HatchFillRule::EvenOdd,
            "ANSI31",
            0.0,
            1.0,
            [1.0, 0.0, 0.0, 1.0],
            1.0,
        );

        assert!(!output.lines.is_empty());
    }

    #[test]
    fn test_gradient_fill_linear() {
        let renderer = EnhancedHatchRenderer::new();
        let path = create_rectangle_boundary(0.0, 0.0, 100.0, 100.0);

        let gradient = GradientFill {
            gradient_type: GradientType::Linear,
            color1: [1.0, 0.0, 0.0, 1.0],
            color2: [0.0, 0.0, 1.0, 1.0],
            angle: 0.0,
            centered: false,
        };

        let output = renderer.render_gradient_fill(&[path], &gradient);

        assert_eq!(output.triangles.len(), 2);

        // Check that colors are interpolated
        for tri in &output.triangles {
            for color in &tri.colors {
                // Colors should be valid (between 0 and 1)
                for c in color {
                    assert!(*c >= 0.0 && *c <= 1.0);
                }
            }
        }
    }

    #[test]
    fn test_gradient_fill_radial() {
        let renderer = EnhancedHatchRenderer::new();
        let path = create_rectangle_boundary(0.0, 0.0, 100.0, 100.0);

        let gradient = GradientFill {
            gradient_type: GradientType::Radial,
            color1: [1.0, 1.0, 1.0, 1.0],
            color2: [0.0, 0.0, 0.0, 1.0],
            angle: 0.0,
            centered: true,
        };

        let output = renderer.render_gradient_fill(&[path], &gradient);

        assert_eq!(output.triangles.len(), 2);
    }

    #[test]
    fn test_arc_tessellation_resolution() {
        let renderer = EnhancedHatchRenderer::new();

        // 90 degree arc should have at least ceil(90/15) = 6 segments
        let points = renderer.tessellate_arc(
            Vec2::new(0.0, 0.0),
            100.0,
            0.0,
            std::f32::consts::FRAC_PI_2,
            true,
        );

        // Should have at least 6 intermediate points
        assert!(points.len() >= 5);
    }
}
