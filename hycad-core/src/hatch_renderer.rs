//! Hatch rendering module for solid fill and pattern hatches
//!
//! This module provides triangulation for solid fills and pattern line
//! generation for pattern hatches.

use glam::Vec2;
use hycad_core_types::{HatchBoundaryPath, HatchEdge};

/// Hatch triangle for solid fill rendering (internal use)
#[derive(Debug, Clone, Copy)]
pub struct HatchTriangle {
    pub vertices: [[f32; 2]; 3],
    pub color: [f32; 4],
}

impl HatchTriangle {
    pub fn new(v0: Vec2, v1: Vec2, v2: Vec2, color: [f32; 4]) -> Self {
        Self {
            vertices: [[v0.x, v0.y], [v1.x, v1.y], [v2.x, v2.y]],
            color,
        }
    }
}

/// Pattern line for pattern hatch rendering
#[derive(Debug, Clone)]
pub struct PatternLine {
    pub start: Vec2,
    pub end: Vec2,
}

/// Hatch renderer for generating fill geometry
pub struct HatchRenderer {
    /// Minimum number of segments for arc tessellation
    min_arc_segments: usize,
}

impl Default for HatchRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl HatchRenderer {
    pub fn new() -> Self {
        Self {
            min_arc_segments: 8,
        }
    }

    /// Render a solid fill hatch by triangulating the boundary
    pub fn render_solid_fill(
        &self,
        boundary_paths: &[HatchBoundaryPath],
        color: [f32; 4],
    ) -> Vec<HatchTriangle> {
        let mut triangles = Vec::new();

        for path in boundary_paths {
            let vertices = self.boundary_to_vertices(path);
            if vertices.len() < 3 {
                continue;
            }

            // Triangulate the polygon using ear-clipping algorithm
            let flat_coords: Vec<f64> = vertices
                .iter()
                .flat_map(|v| [v.x as f64, v.y as f64])
                .collect();

            // Use earcutr for triangulation
            if let Ok(indices) = earcutr::earcut(&flat_coords, &[], 2) {
                for chunk in indices.chunks(3) {
                    if chunk.len() == 3 {
                        let v0 = vertices[chunk[0]];
                        let v1 = vertices[chunk[1]];
                        let v2 = vertices[chunk[2]];
                        triangles.push(HatchTriangle::new(v0, v1, v2, color));
                    }
                }
            }
        }

        triangles
    }

    /// Render a pattern hatch by generating pattern lines within the boundary
    pub fn render_pattern_hatch(
        &self,
        boundary_paths: &[HatchBoundaryPath],
        pattern_angle: f64,
        pattern_scale: f64,
        color: [f32; 4],
        line_width: f32,
    ) -> Vec<(Vec2, Vec2, [f32; 4], f32)> {
        let mut lines = Vec::new();

        // Get bounding box of all boundaries
        let vertices: Vec<Vec2> = boundary_paths
            .iter()
            .flat_map(|p| self.boundary_to_vertices(p))
            .collect();

        if vertices.is_empty() {
            return lines;
        }

        let (min_x, max_x, min_y, max_y) = self.compute_bounds(&vertices);

        // Calculate pattern spacing (default 5.0 units, scaled)
        let spacing = 5.0 * pattern_scale as f32;
        if spacing < 0.1 {
            return lines;
        }

        // Generate parallel lines at the pattern angle
        let angle_rad = pattern_angle as f32;
        let cos_a = angle_rad.cos();
        let sin_a = angle_rad.sin();

        // Direction perpendicular to pattern lines
        let perp_x = -sin_a;
        let perp_y = cos_a;

        // Calculate the range of offsets needed
        let diagonal = ((max_x - min_x).powi(2) + (max_y - min_y).powi(2)).sqrt();
        let center_x = (min_x + max_x) / 2.0;
        let center_y = (min_y + max_y) / 2.0;

        let num_lines = (diagonal / spacing).ceil() as i32 + 1;

        for i in -num_lines..=num_lines {
            let offset = i as f32 * spacing;

            // Line passes through center + offset in perpendicular direction
            let line_center_x = center_x + perp_x * offset;
            let line_center_y = center_y + perp_y * offset;

            // Extend line to cover the bounding box
            let half_len = diagonal;
            let start = Vec2::new(
                line_center_x - cos_a * half_len,
                line_center_y - sin_a * half_len,
            );
            let end = Vec2::new(
                line_center_x + cos_a * half_len,
                line_center_y + sin_a * half_len,
            );

            // Clip line to boundary (simplified - just use bounding box for now)
            if let Some((clipped_start, clipped_end)) =
                self.clip_line_to_bounds(start, end, min_x, max_x, min_y, max_y)
            {
                lines.push((clipped_start, clipped_end, color, line_width));
            }
        }

        lines
    }

    /// Convert a boundary path to a list of vertices
    fn boundary_to_vertices(&self, path: &HatchBoundaryPath) -> Vec<Vec2> {
        match path {
            HatchBoundaryPath::Polyline {
                vertices, bulges, ..
            } => {
                let mut result = Vec::new();

                for i in 0..vertices.len() {
                    let v = &vertices[i];
                    result.push(Vec2::new(v.x as f32, v.y as f32));

                    // Handle bulge (arc segment)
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
                            // Simplified: just use control points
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

        // Included angle: θ = 4 * atan(bulge)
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

        let segs = ((sweep / std::f32::consts::PI) * 8.0) as usize;
        let segs = segs.clamp(self.min_arc_segments, 64);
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

            // Rotate point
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

    /// Clip a line to bounding box using Cohen-Sutherland algorithm
    fn clip_line_to_bounds(
        &self,
        start: Vec2,
        end: Vec2,
        min_x: f32,
        max_x: f32,
        min_y: f32,
        max_y: f32,
    ) -> Option<(Vec2, Vec2)> {
        const INSIDE: u8 = 0;
        const LEFT: u8 = 1;
        const RIGHT: u8 = 2;
        const BOTTOM: u8 = 4;
        const TOP: u8 = 8;

        let compute_code = |x: f32, y: f32| -> u8 {
            let mut code = INSIDE;
            if x < min_x {
                code |= LEFT;
            } else if x > max_x {
                code |= RIGHT;
            }
            if y < min_y {
                code |= BOTTOM;
            } else if y > max_y {
                code |= TOP;
            }
            code
        };

        let mut x0 = start.x;
        let mut y0 = start.y;
        let mut x1 = end.x;
        let mut y1 = end.y;

        let mut code0 = compute_code(x0, y0);
        let mut code1 = compute_code(x1, y1);

        loop {
            if (code0 | code1) == 0 {
                return Some((Vec2::new(x0, y0), Vec2::new(x1, y1)));
            }
            if (code0 & code1) != 0 {
                return None;
            }

            let code_out = if code0 != 0 { code0 } else { code1 };
            let (x, y);

            if (code_out & TOP) != 0 {
                x = x0 + (x1 - x0) * (max_y - y0) / (y1 - y0);
                y = max_y;
            } else if (code_out & BOTTOM) != 0 {
                x = x0 + (x1 - x0) * (min_y - y0) / (y1 - y0);
                y = min_y;
            } else if (code_out & RIGHT) != 0 {
                y = y0 + (y1 - y0) * (max_x - x0) / (x1 - x0);
                x = max_x;
            } else {
                y = y0 + (y1 - y0) * (min_x - x0) / (x1 - x0);
                x = min_x;
            }

            if code_out == code0 {
                x0 = x;
                y0 = y;
                code0 = compute_code(x0, y0);
            } else {
                x1 = x;
                y1 = y;
                code1 = compute_code(x1, y1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::Point2D;

    #[test]
    fn test_solid_fill_triangle() {
        let renderer = HatchRenderer::new();
        let path = HatchBoundaryPath::Polyline {
            vertices: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(100.0, 0.0),
                Point2D::new(50.0, 100.0),
            ],
            bulges: vec![0.0, 0.0, 0.0],
            closed: true,
        };

        let triangles = renderer.render_solid_fill(&[path], [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(triangles.len(), 1);
    }

    #[test]
    fn test_solid_fill_rectangle() {
        let renderer = HatchRenderer::new();
        let path = HatchBoundaryPath::Polyline {
            vertices: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(100.0, 0.0),
                Point2D::new(100.0, 100.0),
                Point2D::new(0.0, 100.0),
            ],
            bulges: vec![0.0, 0.0, 0.0, 0.0],
            closed: true,
        };

        let triangles = renderer.render_solid_fill(&[path], [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(triangles.len(), 2); // Rectangle = 2 triangles
    }

    #[test]
    fn test_pattern_hatch_generates_lines() {
        let renderer = HatchRenderer::new();
        let path = HatchBoundaryPath::Polyline {
            vertices: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(100.0, 0.0),
                Point2D::new(100.0, 100.0),
                Point2D::new(0.0, 100.0),
            ],
            bulges: vec![0.0, 0.0, 0.0, 0.0],
            closed: true,
        };

        let lines = renderer.render_pattern_hatch(
            &[path],
            0.0, // angle
            1.0, // scale
            [1.0, 0.0, 0.0, 1.0],
            1.0,
        );

        assert!(!lines.is_empty());
    }
}
