//! Dimension rendering module
//!
//! This module generates geometry for dimension entities, including:
//! - Extension lines
//! - Dimension lines
//! - Arrows/arrowheads
//! - Text positioning
//!
//! **Requirements: 3.3, 3.4, 3.5**

use hycad_core_types::{
    ArrowType, DimensionStyle, DimensionStyleTable, DimensionType, Point2D,
};

/// Generated geometry for a dimension entity
#[derive(Debug, Clone)]
pub struct DimensionGeometry {
    /// Extension lines as (start, end) pairs
    pub extension_lines: Vec<(Point2D, Point2D)>,
    /// Dimension line as (start, end)
    pub dimension_line: Option<(Point2D, Point2D)>,
    /// Arrow geometries
    pub arrows: Vec<ArrowGeometry>,
    /// Text position
    pub text_position: Point2D,
    /// Text content (formatted measurement or override)
    pub text_content: String,
    /// Text height
    pub text_height: f64,
    /// Text rotation in radians
    pub text_rotation: f64,
}

/// Arrow geometry for dimension arrowheads
#[derive(Debug, Clone)]
pub struct ArrowGeometry {
    /// Arrow tip position
    pub tip: Point2D,
    /// Arrow direction (unit vector pointing away from tip)
    pub direction: Point2D,
    /// Arrow size
    pub size: f64,
    /// Arrow type
    pub arrow_type: ArrowType,
}

impl ArrowGeometry {
    /// Generate line segments for this arrow
    /// Returns a vector of (start, end) line pairs
    pub fn to_lines(&self) -> Vec<(Point2D, Point2D)> {
        let size = self.size;
        let dir = self.direction;
        let tip = self.tip;
        
        // Perpendicular direction
        let perp = Point2D::new(-dir.y, dir.x);
        
        match self.arrow_type {
            ArrowType::ClosedFilled | ArrowType::ClosedBlank => {
                // Triangle arrow: tip and two base points
                let base_center = Point2D::new(
                    tip.x + dir.x * size,
                    tip.y + dir.y * size,
                );
                let base_left = Point2D::new(
                    base_center.x + perp.x * size * 0.3,
                    base_center.y + perp.y * size * 0.3,
                );
                let base_right = Point2D::new(
                    base_center.x - perp.x * size * 0.3,
                    base_center.y - perp.y * size * 0.3,
                );
                
                vec![
                    (tip, base_left),
                    (tip, base_right),
                    (base_left, base_right),
                ]
            }
            ArrowType::Open => {
                // Open arrow: two lines from tip
                let left = Point2D::new(
                    tip.x + dir.x * size + perp.x * size * 0.3,
                    tip.y + dir.y * size + perp.y * size * 0.3,
                );
                let right = Point2D::new(
                    tip.x + dir.x * size - perp.x * size * 0.3,
                    tip.y + dir.y * size - perp.y * size * 0.3,
                );
                
                vec![
                    (tip, left),
                    (tip, right),
                ]
            }
            ArrowType::Dot => {
                // Dot: small circle approximated with lines
                let segments = 8;
                let radius = size * 0.3;
                let mut lines = Vec::new();
                
                for i in 0..segments {
                    let angle1 = (i as f64) * 2.0 * std::f64::consts::PI / (segments as f64);
                    let angle2 = ((i + 1) as f64) * 2.0 * std::f64::consts::PI / (segments as f64);
                    
                    let p1 = Point2D::new(
                        tip.x + radius * angle1.cos(),
                        tip.y + radius * angle1.sin(),
                    );
                    let p2 = Point2D::new(
                        tip.x + radius * angle2.cos(),
                        tip.y + radius * angle2.sin(),
                    );
                    
                    lines.push((p1, p2));
                }
                
                lines
            }
            ArrowType::ArchitecturalTick | ArrowType::Oblique => {
                // Tick mark: diagonal line through the point
                let half_size = size * 0.5;
                let p1 = Point2D::new(
                    tip.x - perp.x * half_size - dir.x * half_size,
                    tip.y - perp.y * half_size - dir.y * half_size,
                );
                let p2 = Point2D::new(
                    tip.x + perp.x * half_size + dir.x * half_size,
                    tip.y + perp.y * half_size + dir.y * half_size,
                );
                
                vec![(p1, p2)]
            }
            ArrowType::None => {
                vec![]
            }
        }
    }
}

/// Dimension renderer that generates geometry for dimension entities
#[derive(Debug, Clone)]
pub struct DimensionRenderer {
    /// Dimension style table
    styles: DimensionStyleTable,
}

impl Default for DimensionRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl DimensionRenderer {
    /// Create a new dimension renderer with standard styles
    pub fn new() -> Self {
        Self {
            styles: DimensionStyleTable::with_standard_style(),
        }
    }
    
    /// Create a dimension renderer with a custom style table
    pub fn with_styles(styles: DimensionStyleTable) -> Self {
        Self { styles }
    }
    
    /// Add a dimension style
    pub fn add_style(&mut self, style: DimensionStyle) {
        self.styles.add(style);
    }
    
    /// Get a dimension style by name
    pub fn get_style(&self, name: &str) -> DimensionStyle {
        self.styles.get_or_standard(name)
    }

    /// Render a linear dimension
    /// 
    /// **Requirements: 3.3, 3.4, 3.5**
    pub fn render_linear_dimension(
        &self,
        definition_point: Point2D,
        text_midpoint: Point2D,
        definition_point_1: Option<Point2D>,
        definition_point_2: Option<Point2D>,
        text: &str,
        text_rotation: f64,
        measurement: f64,
        style_name: &str,
    ) -> DimensionGeometry {
        let style = self.get_style(style_name);
        
        // Get the extension line origins
        let ext1_origin = definition_point_1.unwrap_or(definition_point);
        let ext2_origin = definition_point_2.unwrap_or(text_midpoint);
        
        // Calculate dimension line direction
        let dim_dir = Point2D::new(
            ext2_origin.x - ext1_origin.x,
            ext2_origin.y - ext1_origin.y,
        );
        let dim_length = (dim_dir.x * dim_dir.x + dim_dir.y * dim_dir.y).sqrt();
        
        if dim_length < 0.0001 {
            // Degenerate dimension
            return DimensionGeometry {
                extension_lines: vec![],
                dimension_line: None,
                arrows: vec![],
                text_position: text_midpoint,
                text_content: self.format_text(text, measurement, &style),
                text_height: style.text_height,
                text_rotation,
            };
        }
        
        let dim_unit = Point2D::new(dim_dir.x / dim_length, dim_dir.y / dim_length);
        let perp_unit = Point2D::new(-dim_unit.y, dim_unit.x);
        
        // Calculate dimension line position (perpendicular distance from origins)
        let dim_line_y = definition_point.y; // Use definition point Y for horizontal dims
        
        // Extension line endpoints (with offset and extend)
        let ext1_start = Point2D::new(
            ext1_origin.x + perp_unit.x * style.extension_line_offset,
            ext1_origin.y + perp_unit.y * style.extension_line_offset,
        );
        let ext1_end = Point2D::new(
            ext1_origin.x + perp_unit.x * (dim_line_y - ext1_origin.y + style.extension_line_extend),
            dim_line_y + style.extension_line_extend * perp_unit.y,
        );
        
        let ext2_start = Point2D::new(
            ext2_origin.x + perp_unit.x * style.extension_line_offset,
            ext2_origin.y + perp_unit.y * style.extension_line_offset,
        );
        let ext2_end = Point2D::new(
            ext2_origin.x + perp_unit.x * (dim_line_y - ext2_origin.y + style.extension_line_extend),
            dim_line_y + style.extension_line_extend * perp_unit.y,
        );
        
        // Dimension line endpoints
        let dim_start = Point2D::new(ext1_origin.x, dim_line_y);
        let dim_end = Point2D::new(ext2_origin.x, dim_line_y);
        
        // Arrows
        let arrow1 = ArrowGeometry {
            tip: dim_start,
            direction: dim_unit,
            size: style.arrow_size,
            arrow_type: style.arrow_type_1,
        };
        
        let arrow2 = ArrowGeometry {
            tip: dim_end,
            direction: Point2D::new(-dim_unit.x, -dim_unit.y),
            size: style.arrow_size,
            arrow_type: style.arrow_type_2,
        };
        
        // Text position (centered on dimension line)
        let text_pos = Point2D::new(
            (dim_start.x + dim_end.x) / 2.0,
            dim_line_y + style.text_gap,
        );
        
        DimensionGeometry {
            extension_lines: vec![(ext1_start, ext1_end), (ext2_start, ext2_end)],
            dimension_line: Some((dim_start, dim_end)),
            arrows: vec![arrow1, arrow2],
            text_position: text_pos,
            text_content: self.format_text(text, measurement, &style),
            text_height: style.text_height,
            text_rotation,
        }
    }
    
    /// Render a radial or diameter dimension
    pub fn render_radial_dimension(
        &self,
        center: Point2D,
        definition_point: Option<Point2D>,
        text_midpoint: Point2D,
        text: &str,
        text_rotation: f64,
        measurement: f64,
        style_name: &str,
        is_diameter: bool,
    ) -> DimensionGeometry {
        let style = self.get_style(style_name);
        
        let point_on_circle = definition_point.unwrap_or(text_midpoint);
        
        // Direction from center to point on circle
        let dir = Point2D::new(
            point_on_circle.x - center.x,
            point_on_circle.y - center.y,
        );
        let length = (dir.x * dir.x + dir.y * dir.y).sqrt();
        
        if length < 0.0001 {
            return DimensionGeometry {
                extension_lines: vec![],
                dimension_line: None,
                arrows: vec![],
                text_position: text_midpoint,
                text_content: self.format_text(text, measurement, &style),
                text_height: style.text_height,
                text_rotation,
            };
        }
        
        let unit_dir = Point2D::new(dir.x / length, dir.y / length);
        
        // Dimension line from center (or opposite point for diameter) to point on circle
        let dim_start = if is_diameter {
            Point2D::new(
                center.x - unit_dir.x * length,
                center.y - unit_dir.y * length,
            )
        } else {
            center
        };
        let dim_end = point_on_circle;
        
        // Arrow at the point on circle
        let arrow = ArrowGeometry {
            tip: dim_end,
            direction: Point2D::new(-unit_dir.x, -unit_dir.y),
            size: style.arrow_size,
            arrow_type: style.arrow_type_1,
        };
        
        let mut arrows = vec![arrow];
        
        // For diameter, add arrow at opposite end
        if is_diameter {
            arrows.push(ArrowGeometry {
                tip: dim_start,
                direction: unit_dir,
                size: style.arrow_size,
                arrow_type: style.arrow_type_2,
            });
        }
        
        DimensionGeometry {
            extension_lines: vec![],
            dimension_line: Some((dim_start, dim_end)),
            arrows,
            text_position: text_midpoint,
            text_content: self.format_text(text, measurement, &style),
            text_height: style.text_height,
            text_rotation,
        }
    }
    
    /// Format dimension text
    fn format_text(&self, override_text: &str, measurement: f64, style: &DimensionStyle) -> String {
        if override_text.is_empty() || override_text == "<>" {
            // Use measured value
            style.format_measurement(measurement)
        } else if override_text.contains("<>") {
            // Replace <> with measured value
            override_text.replace("<>", &style.format_measurement(measurement))
        } else {
            // Use override text as-is
            override_text.to_string()
        }
    }
    
    /// Render a dimension entity based on its type
    pub fn render_dimension(
        &self,
        dimension_type: DimensionType,
        definition_point: Point2D,
        text_midpoint: Point2D,
        definition_point_1: Option<Point2D>,
        definition_point_2: Option<Point2D>,
        _definition_point_3: Option<Point2D>,
        text: &str,
        text_rotation: f64,
        measurement: f64,
        style_name: &str,
    ) -> DimensionGeometry {
        match dimension_type {
            DimensionType::Linear | DimensionType::Aligned | DimensionType::Ordinate => {
                self.render_linear_dimension(
                    definition_point,
                    text_midpoint,
                    definition_point_1,
                    definition_point_2,
                    text,
                    text_rotation,
                    measurement,
                    style_name,
                )
            }
            DimensionType::Radial => {
                self.render_radial_dimension(
                    definition_point,
                    definition_point_1,
                    text_midpoint,
                    text,
                    text_rotation,
                    measurement,
                    style_name,
                    false,
                )
            }
            DimensionType::Diameter => {
                self.render_radial_dimension(
                    definition_point,
                    definition_point_1,
                    text_midpoint,
                    text,
                    text_rotation,
                    measurement,
                    style_name,
                    true,
                )
            }
            DimensionType::Angular => {
                // Angular dimensions are more complex - simplified for now
                self.render_linear_dimension(
                    definition_point,
                    text_midpoint,
                    definition_point_1,
                    definition_point_2,
                    text,
                    text_rotation,
                    measurement,
                    style_name,
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_dimension_renderer_creation() {
        let renderer = DimensionRenderer::new();
        let style = renderer.get_style("STANDARD");
        assert_eq!(style.name, "STANDARD");
    }
    
    #[test]
    fn test_linear_dimension_rendering() {
        let renderer = DimensionRenderer::new();
        
        let geometry = renderer.render_linear_dimension(
            Point2D::new(0.0, 10.0),  // definition_point
            Point2D::new(50.0, 10.0), // text_midpoint
            Some(Point2D::new(0.0, 0.0)),   // definition_point_1
            Some(Point2D::new(100.0, 0.0)), // definition_point_2
            "",
            0.0,
            100.0,
            "STANDARD",
        );
        
        // Should have 2 extension lines
        assert_eq!(geometry.extension_lines.len(), 2);
        
        // Should have dimension line
        assert!(geometry.dimension_line.is_some());
        
        // Should have 2 arrows
        assert_eq!(geometry.arrows.len(), 2);
        
        // Text should be formatted measurement
        assert!(geometry.text_content.contains("100"));
    }
    
    #[test]
    fn test_radial_dimension_rendering() {
        let renderer = DimensionRenderer::new();
        
        let geometry = renderer.render_radial_dimension(
            Point2D::new(50.0, 50.0),  // center
            Some(Point2D::new(100.0, 50.0)), // point on circle
            Point2D::new(75.0, 50.0),  // text_midpoint
            "",
            0.0,
            50.0,
            "STANDARD",
            false,
        );
        
        // Should have no extension lines for radial
        assert!(geometry.extension_lines.is_empty());
        
        // Should have dimension line
        assert!(geometry.dimension_line.is_some());
        
        // Should have 1 arrow for radial
        assert_eq!(geometry.arrows.len(), 1);
    }
    
    #[test]
    fn test_diameter_dimension_rendering() {
        let renderer = DimensionRenderer::new();
        
        let geometry = renderer.render_radial_dimension(
            Point2D::new(50.0, 50.0),  // center
            Some(Point2D::new(100.0, 50.0)), // point on circle
            Point2D::new(50.0, 50.0),  // text_midpoint
            "",
            0.0,
            100.0,
            "STANDARD",
            true,
        );
        
        // Should have 2 arrows for diameter
        assert_eq!(geometry.arrows.len(), 2);
    }
    
    #[test]
    fn test_text_override() {
        let renderer = DimensionRenderer::new();
        let style = renderer.get_style("STANDARD");
        
        // Empty text uses measurement
        let text = renderer.format_text("", 100.0, &style);
        assert!(text.contains("100"));
        
        // <> uses measurement
        let text = renderer.format_text("<>", 100.0, &style);
        assert!(text.contains("100"));
        
        // Override text is used as-is
        let text = renderer.format_text("CUSTOM", 100.0, &style);
        assert_eq!(text, "CUSTOM");
        
        // <> in override is replaced
        let text = renderer.format_text("Length: <>", 100.0, &style);
        assert!(text.starts_with("Length: "));
        assert!(text.contains("100"));
    }
    
    #[test]
    fn test_arrow_geometry_to_lines() {
        let arrow = ArrowGeometry {
            tip: Point2D::new(0.0, 0.0),
            direction: Point2D::new(1.0, 0.0),
            size: 2.5,
            arrow_type: ArrowType::ClosedFilled,
        };
        
        let lines = arrow.to_lines();
        assert_eq!(lines.len(), 3); // Triangle has 3 sides
    }
    
    #[test]
    fn test_arrow_type_none() {
        let arrow = ArrowGeometry {
            tip: Point2D::new(0.0, 0.0),
            direction: Point2D::new(1.0, 0.0),
            size: 2.5,
            arrow_type: ArrowType::None,
        };
        
        let lines = arrow.to_lines();
        assert!(lines.is_empty());
    }
}
