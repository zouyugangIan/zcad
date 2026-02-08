//! HATCH entity parser for DXF files
//!
//! This module provides custom parsing for HATCH entities since dxf-rs 0.6
//! does not support HATCH entity type.
//!
//! DXF HATCH entity structure:
//! - Group 2: Pattern name
//! - Group 70: Solid fill flag (1=solid, 0=pattern)
//! - Group 71: Associativity flag
//! - Group 91: Number of boundary paths
//! - Group 75: Hatch style (0=normal, 1=outer, 2=ignore)
//! - Group 76: Pattern type (0=user, 1=predefined, 2=custom)
//! - Group 52: Pattern angle
//! - Group 41: Pattern scale
//! - Group 77: Pattern double flag
//!
//! Boundary path types:
//! - Type 0: Default (edges)
//! - Type 1: External
//! - Type 2: Polyline
//! - Type 4: Derived
//! - Type 16: Textbox

use hycad_core_types::{
    Entity, HatchBoundaryPath, HatchEdge, HatchFillRule, HatchPathSemantic, HatchPatternType,
    LineStyle, Point2D,
};
use tracing::info;
use uuid::Uuid;

/// Represents a parsed HATCH entity from DXF
#[derive(Debug, Clone)]
pub struct ParsedHatch {
    pub pattern_name: String,
    pub solid_fill: bool,
    pub associative: bool,
    pub boundary_paths: Vec<HatchBoundaryPath>,
    pub boundary_semantics: Vec<HatchPathSemantic>,
    pub fill_rule: HatchFillRule,
    pub hatch_style: i32,
    pub pattern_type: HatchPatternType,
    pub pattern_angle: f64,
    pub pattern_scale: f64,
    pub pattern_double: bool,
    pub layer: String,
}

impl Default for ParsedHatch {
    fn default() -> Self {
        Self {
            pattern_name: "SOLID".to_string(),
            solid_fill: true,
            associative: false,
            boundary_paths: Vec::new(),
            boundary_semantics: Vec::new(),
            fill_rule: HatchFillRule::EvenOdd,
            hatch_style: 0,
            pattern_type: HatchPatternType::Solid,
            pattern_angle: 0.0,
            pattern_scale: 1.0,
            pattern_double: false,
            layer: "0".to_string(),
        }
    }
}

/// HATCH parser that works with raw DXF data
pub struct HatchParser;

impl HatchParser {
    /// Parse HATCH entities from raw DXF content
    ///
    /// This function scans the DXF content for HATCH entities and parses them
    /// into our internal representation.
    pub fn parse_from_dxf_content(content: &str) -> Vec<Entity> {
        let mut hatches = Vec::new();
        let lines: Vec<&str> = content.lines().collect();
        let mut i = 0;

        while i < lines.len() {
            // Look for HATCH entity start
            if i + 1 < lines.len() {
                let code = lines[i].trim();
                let value = lines[i + 1].trim();

                if code == "0" && value == "HATCH" {
                    // Found a HATCH entity, parse it
                    if let Some((hatch, next_idx)) = Self::parse_hatch_entity(&lines, i) {
                        hatches.push(hatch);
                        i = next_idx;
                        continue;
                    }
                }
            }
            i += 1;
        }

        info!("Parsed {} HATCH entities from DXF content", hatches.len());
        hatches
    }

    /// Parse a single HATCH entity starting at the given index
    fn parse_hatch_entity(lines: &[&str], start_idx: usize) -> Option<(Entity, usize)> {
        let mut hatch = ParsedHatch::default();
        let mut i = start_idx + 2; // Skip "0" and "HATCH"

        // Parse hatch properties
        while i + 1 < lines.len() {
            let code = lines[i].trim();
            let value = lines[i + 1].trim();

            // Check for end of entity (next entity or section)
            if code == "0" {
                break;
            }

            match code {
                "8" => {
                    // Layer name
                    hatch.layer = value.to_string();
                }
                "2" => {
                    // Pattern name
                    hatch.pattern_name = value.to_string();
                }
                "70" => {
                    // Solid fill flag
                    hatch.solid_fill = value.parse::<i32>().unwrap_or(0) == 1;
                }
                "71" => {
                    // Associativity flag
                    hatch.associative = value.parse::<i32>().unwrap_or(0) == 1;
                }
                "76" => {
                    // Pattern type
                    let pt = value.parse::<i32>().unwrap_or(0);
                    hatch.pattern_type = match pt {
                        0 => HatchPatternType::UserDefined,
                        1 => HatchPatternType::Predefined,
                        _ => HatchPatternType::Solid,
                    };
                }
                "52" => {
                    // Pattern angle (degrees)
                    hatch.pattern_angle = value.parse::<f64>().unwrap_or(0.0).to_radians();
                }
                "41" => {
                    // Pattern scale
                    hatch.pattern_scale = value.parse::<f64>().unwrap_or(1.0);
                }
                "77" => {
                    // Pattern double flag
                    hatch.pattern_double = value.parse::<i32>().unwrap_or(0) == 1;
                }
                "75" => {
                    hatch.hatch_style = value.parse::<i32>().unwrap_or(0);
                    hatch.fill_rule = Self::fill_rule_from_hatch_style(hatch.hatch_style);
                }
                "91" => {
                    // Number of boundary paths
                    let num_paths = value.parse::<usize>().unwrap_or(0);
                    // Parse boundary paths
                    let (paths, semantics, next_i) =
                        Self::parse_boundary_paths(lines, i + 2, num_paths);
                    hatch.boundary_paths = paths;
                    hatch.boundary_semantics = semantics;
                    Self::normalize_boundary_topology(
                        &mut hatch.boundary_paths,
                        &hatch.boundary_semantics,
                    );
                    i = next_i;
                    continue;
                }
                _ => {}
            }

            i += 2;
        }

        // Convert to Entity
        let entity = Entity::Hatch {
            id: Uuid::new_v4(),
            boundary_paths: hatch.boundary_paths,
            boundary_semantics: hatch.boundary_semantics,
            fill_rule: hatch.fill_rule,
            pattern_name: hatch.pattern_name,
            solid_fill: hatch.solid_fill,
            associative: hatch.associative,
            pattern_type: hatch.pattern_type,
            pattern_angle: hatch.pattern_angle,
            pattern_scale: hatch.pattern_scale,
            pattern_double: hatch.pattern_double,
            style: LineStyle::default(),
            layer: hatch.layer,
        };

        Some((entity, i))
    }

    /// Parse boundary paths from DXF content
    fn parse_boundary_paths(
        lines: &[&str],
        start_idx: usize,
        num_paths: usize,
    ) -> (Vec<HatchBoundaryPath>, Vec<HatchPathSemantic>, usize) {
        let mut paths = Vec::with_capacity(num_paths);
        let mut semantics = Vec::with_capacity(num_paths);
        let mut i = start_idx;
        let mut paths_parsed = 0;

        while i + 1 < lines.len() && paths_parsed < num_paths {
            let code = lines[i].trim();
            let value = lines[i + 1].trim();

            // Check for end of entity
            if code == "0" {
                break;
            }

            if code == "92" {
                // Boundary path type flag
                let path_type = value.parse::<i32>().unwrap_or(0).max(0) as u32;
                let semantic = Self::path_semantic_from_flags(path_type, paths_parsed);

                if path_type & 2 != 0 {
                    // Polyline boundary
                    let (path, next_i) = Self::parse_polyline_boundary(lines, i + 2);
                    paths.push(path);
                    semantics.push(semantic);
                    i = next_i;
                } else {
                    // Edge boundary
                    let (path, next_i) = Self::parse_edge_boundary(lines, i + 2);
                    paths.push(path);
                    semantics.push(semantic);
                    i = next_i;
                }
                paths_parsed += 1;
                continue;
            }

            i += 2;
        }

        (paths, semantics, i)
    }

    /// Parse a polyline boundary path
    fn parse_polyline_boundary(lines: &[&str], start_idx: usize) -> (HatchBoundaryPath, usize) {
        let mut vertices = Vec::new();
        let mut bulges = Vec::new();
        let mut closed = true;
        let mut i = start_idx;
        let mut current_x: Option<f64> = None;

        while i + 1 < lines.len() {
            let code = lines[i].trim();
            let value = lines[i + 1].trim();

            // Check for end of boundary or entity
            if code == "0" || code == "92" || code == "97" {
                break;
            }

            match code {
                "72" => {
                    // Has bulge flag (for polyline boundary)
                }
                "73" => {
                    // Is closed flag
                    closed = value.parse::<i32>().unwrap_or(1) == 1;
                }
                "93" => {
                    // Number of vertices (informational, we parse until boundary ends)
                    let _num_vertices = value.parse::<usize>().unwrap_or(0);
                }
                "10" => {
                    // X coordinate
                    current_x = value.parse::<f64>().ok();
                }
                "20" => {
                    // Y coordinate
                    if let (Some(x), Ok(y)) = (current_x.take(), value.parse::<f64>()) {
                        vertices.push(Point2D::new(x, y));
                        bulges.push(0.0); // Default bulge
                    }
                }
                "42" => {
                    // Bulge value
                    if let Ok(bulge) = value.parse::<f64>() {
                        if let Some(last) = bulges.last_mut() {
                            *last = bulge;
                        }
                    }
                }
                _ => {}
            }

            i += 2;
        }

        (
            HatchBoundaryPath::Polyline {
                vertices,
                bulges,
                closed,
            },
            i,
        )
    }

    /// Parse an edge-based boundary path
    fn parse_edge_boundary(lines: &[&str], start_idx: usize) -> (HatchBoundaryPath, usize) {
        let mut edges = Vec::new();
        let mut i = start_idx;

        while i + 1 < lines.len() {
            let code = lines[i].trim();
            let value = lines[i + 1].trim();

            // Check for end of boundary or entity
            if code == "0" || code == "92" || code == "97" {
                break;
            }

            if code == "93" {
                // Number of edges (informational, we parse until boundary ends)
                let _num_edges = value.parse::<usize>().unwrap_or(0);
                i += 2;
                continue;
            }

            if code == "72" {
                // Edge type
                let edge_type = value.parse::<i32>().unwrap_or(0);
                let (edge, next_i) = Self::parse_edge(lines, i + 2, edge_type);
                if let Some(e) = edge {
                    edges.push(e);
                }
                i = next_i;
                continue;
            }

            i += 2;
        }

        (HatchBoundaryPath::Edges(edges), i)
    }

    /// Parse a single edge
    fn parse_edge(lines: &[&str], start_idx: usize, edge_type: i32) -> (Option<HatchEdge>, usize) {
        match edge_type {
            1 => Self::parse_line_edge(lines, start_idx),
            2 => Self::parse_arc_edge(lines, start_idx),
            3 => Self::parse_ellipse_edge(lines, start_idx),
            4 => Self::parse_spline_edge(lines, start_idx),
            _ => (None, start_idx),
        }
    }

    /// Parse a line edge
    fn parse_line_edge(lines: &[&str], start_idx: usize) -> (Option<HatchEdge>, usize) {
        let mut start_x = 0.0;
        let mut start_y = 0.0;
        let mut end_x = 0.0;
        let mut end_y = 0.0;
        let mut i = start_idx;

        while i + 1 < lines.len() {
            let code = lines[i].trim();
            let value = lines[i + 1].trim();

            // Check for end of edge
            if code == "0" || code == "72" || code == "92" || code == "97" {
                break;
            }

            match code {
                "10" => start_x = value.parse().unwrap_or(0.0),
                "20" => start_y = value.parse().unwrap_or(0.0),
                "11" => end_x = value.parse().unwrap_or(0.0),
                "21" => end_y = value.parse().unwrap_or(0.0),
                _ => {}
            }

            i += 2;
        }

        (
            Some(HatchEdge::Line {
                start: Point2D::new(start_x, start_y),
                end: Point2D::new(end_x, end_y),
            }),
            i,
        )
    }

    /// Parse an arc edge
    fn parse_arc_edge(lines: &[&str], start_idx: usize) -> (Option<HatchEdge>, usize) {
        let mut center_x = 0.0;
        let mut center_y = 0.0;
        let mut radius = 0.0;
        let mut start_angle = 0.0;
        let mut end_angle = 0.0;
        let mut ccw = true;
        let mut i = start_idx;

        while i + 1 < lines.len() {
            let code = lines[i].trim();
            let value = lines[i + 1].trim();

            if code == "0" || code == "72" || code == "92" || code == "97" {
                break;
            }

            match code {
                "10" => center_x = value.parse().unwrap_or(0.0),
                "20" => center_y = value.parse().unwrap_or(0.0),
                "40" => radius = value.parse().unwrap_or(0.0),
                "50" => start_angle = value.parse::<f64>().unwrap_or(0.0).to_radians(),
                "51" => end_angle = value.parse::<f64>().unwrap_or(0.0).to_radians(),
                "73" => ccw = value.parse::<i32>().unwrap_or(1) == 1,
                _ => {}
            }

            i += 2;
        }

        (
            Some(HatchEdge::Arc {
                center: Point2D::new(center_x, center_y),
                radius,
                start_angle,
                end_angle,
                ccw,
            }),
            i,
        )
    }

    /// Parse an ellipse edge
    fn parse_ellipse_edge(lines: &[&str], start_idx: usize) -> (Option<HatchEdge>, usize) {
        let mut center_x = 0.0;
        let mut center_y = 0.0;
        let mut major_x = 1.0;
        let mut major_y = 0.0;
        let mut minor_ratio = 1.0;
        let mut start_param = 0.0;
        let mut end_param = std::f64::consts::TAU;
        let mut i = start_idx;

        while i + 1 < lines.len() {
            let code = lines[i].trim();
            let value = lines[i + 1].trim();

            if code == "0" || code == "72" || code == "92" || code == "97" {
                break;
            }

            match code {
                "10" => center_x = value.parse().unwrap_or(0.0),
                "20" => center_y = value.parse().unwrap_or(0.0),
                "11" => major_x = value.parse().unwrap_or(1.0),
                "21" => major_y = value.parse().unwrap_or(0.0),
                "40" => minor_ratio = value.parse().unwrap_or(1.0),
                "50" => start_param = value.parse().unwrap_or(0.0),
                "51" => end_param = value.parse().unwrap_or(std::f64::consts::TAU),
                _ => {}
            }

            i += 2;
        }

        (
            Some(HatchEdge::EllipticArc {
                center: Point2D::new(center_x, center_y),
                major_axis: Point2D::new(major_x, major_y),
                minor_ratio,
                start_param,
                end_param,
            }),
            i,
        )
    }

    /// Parse a spline edge
    fn parse_spline_edge(lines: &[&str], start_idx: usize) -> (Option<HatchEdge>, usize) {
        let mut degree = 3;
        let mut control_points = Vec::new();
        let mut knots = Vec::new();
        let mut weights = Vec::new();
        let mut i = start_idx;
        let mut current_x: Option<f64> = None;

        while i + 1 < lines.len() {
            let code = lines[i].trim();
            let value = lines[i + 1].trim();

            if code == "0" || code == "72" || code == "92" || code == "97" {
                break;
            }

            match code {
                "94" => degree = value.parse().unwrap_or(3),
                "40" => {
                    if let Ok(k) = value.parse::<f64>() {
                        knots.push(k);
                    }
                }
                "10" => current_x = value.parse().ok(),
                "20" => {
                    if let (Some(x), Ok(y)) = (current_x.take(), value.parse::<f64>()) {
                        control_points.push(Point2D::new(x, y));
                    }
                }
                "42" => {
                    if let Ok(w) = value.parse::<f64>() {
                        weights.push(w);
                    }
                }
                _ => {}
            }

            i += 2;
        }

        (
            Some(HatchEdge::Spline {
                degree,
                control_points,
                knots,
                weights,
            }),
            i,
        )
    }

    fn fill_rule_from_hatch_style(hatch_style: i32) -> HatchFillRule {
        match hatch_style {
            1 => HatchFillRule::NonZero,
            2 => HatchFillRule::NonZero,
            _ => HatchFillRule::EvenOdd,
        }
    }

    fn path_semantic_from_flags(path_flags: u32, path_index: usize) -> HatchPathSemantic {
        let has_external = (path_flags & 1) != 0;
        let has_outermost = (path_flags & 16) != 0;
        let is_outer = has_external || has_outermost || path_index == 0;
        HatchPathSemantic {
            path_flags,
            is_outer,
            is_island: !is_outer,
        }
    }

    fn normalize_boundary_topology(
        boundary_paths: &mut [HatchBoundaryPath],
        semantics: &[HatchPathSemantic],
    ) {
        for (idx, path) in boundary_paths.iter_mut().enumerate() {
            let semantic = semantics.get(idx).cloned().unwrap_or_default();
            let target_ccw = !semantic.is_island;

            if let HatchBoundaryPath::Polyline {
                vertices,
                bulges,
                closed,
            } = path
            {
                if !*closed || vertices.len() < 3 {
                    continue;
                }

                let area = Self::polyline_signed_area(vertices);
                if area.abs() <= 1.0e-9 {
                    continue;
                }

                if (target_ccw && area < 0.0) || (!target_ccw && area > 0.0) {
                    vertices.reverse();

                    if !bulges.is_empty() && bulges.len() == vertices.len() {
                        let n = bulges.len();
                        let original = bulges.clone();
                        for (i, target) in bulges.iter_mut().enumerate() {
                            let src = ((2 * n - 2 - i) % n) as usize;
                            *target = -original[src];
                        }
                    } else {
                        bulges.reverse();
                        for value in bulges.iter_mut() {
                            *value = -*value;
                        }
                    }
                }
            }
        }
    }

    fn polyline_signed_area(vertices: &[Point2D]) -> f64 {
        if vertices.len() < 3 {
            return 0.0;
        }
        let mut twice_area = 0.0f64;
        for i in 0..vertices.len() {
            let p0 = vertices[i];
            let p1 = vertices[(i + 1) % vertices.len()];
            twice_area += p0.x * p1.y - p1.x * p0.y;
        }
        twice_area * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_solid_hatch() {
        let dxf_content = r#"
0
SECTION
2
ENTITIES
0
HATCH
8
0
2
SOLID
70
1
71
0
91
1
92
7
72
0
73
1
93
4
10
0.0
20
0.0
10
100.0
20
0.0
10
100.0
20
100.0
10
0.0
20
100.0
97
0
75
0
76
1
0
ENDSEC
"#;

        let hatches = HatchParser::parse_from_dxf_content(dxf_content);
        assert_eq!(hatches.len(), 1);

        if let Entity::Hatch {
            solid_fill,
            pattern_name,
            boundary_paths,
            ..
        } = &hatches[0]
        {
            assert!(solid_fill);
            assert_eq!(pattern_name, "SOLID");
            assert_eq!(boundary_paths.len(), 1);
        } else {
            panic!("Expected Hatch entity");
        }
    }
}
