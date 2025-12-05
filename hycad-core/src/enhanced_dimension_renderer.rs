//! Enhanced Dimension Renderer for professional-quality dimension annotations
//!
//! This module generates high-quality dimension geometry including:
//! - Extension lines with proper offset and extend
//! - Dimension lines with text gaps
//! - Professional arrowheads via EnhancedArrowGenerator
//! - Text positioning with readability adjustments
//!
//! **Requirements: 2.1, 2.2, 2.3, 3.1, 3.2, 3.5**

use crate::{EnhancedArrowGenerator, ArrowGeometryOutput, ArrowBounds};
use hycad_core_types::{
    ArrowType, DimensionStyle, DimensionStyleTable, Point2D,
};
use std::collections::HashMap;

/// Line vertex for GPU rendering with anti-aliasing support
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineVertex {
    /// Position in 2D space
    pub position: [f32; 2],
    /// Normal vector for anti-aliasing
    pub normal: [f32; 2],
}

impl LineVertex {
    pub fn new(x: f32, y: f32, nx: f32, ny: f32) -> Self {
        Self {
            position: [x, y],
            normal: [nx, ny],
        }
    }
    
    pub fn from_point(p: Point2D, nx: f32, ny: f32) -> Self {
        Self::new(p.x as f32, p.y as f32, nx, ny)
    }
}

/// Dimension text information
#[derive(Debug, Clone)]
pub struct DimensionText {
    /// Text position (center point)
    pub position: Point2D,
    /// Text content string
    pub content: String,
    /// Text height in drawing units
    pub height: f64,
    /// Text rotation in radians (adjusted for readability)
    pub rotation: f64,
    /// Text alignment
    pub alignment: DimensionTextAlignment,
}

/// Text alignment options for dimension text
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DimensionTextAlignment {
    Center,
    Left,
    Right,
}

impl Default for DimensionTextAlignment {
    fn default() -> Self {
        Self::Center
    }
}


/// Text metrics for dimension text measurement
#[derive(Debug, Clone, Copy, Default)]
pub struct TextMetrics {
    /// Text width in drawing units
    pub width: f64,
    /// Text height in drawing units
    pub height: f64,
    /// Ascent (distance from baseline to top)
    pub ascent: f64,
    /// Descent (distance from baseline to bottom)
    pub descent: f64,
}

/// Trait for measuring text dimensions
pub trait TextMeasurer {
    fn measure_text(&self, text: &str, height: f64, style: &str) -> TextMetrics;
}

/// Default text measurer that estimates text width
#[derive(Debug, Clone, Default)]
pub struct DefaultTextMeasurer;

impl TextMeasurer for DefaultTextMeasurer {
    fn measure_text(&self, text: &str, height: f64, _style: &str) -> TextMetrics {
        // Estimate width based on character count (average char width ~0.6 of height)
        let char_width = height * 0.6;
        let width = text.len() as f64 * char_width;
        
        TextMetrics {
            width,
            height,
            ascent: height * 0.8,
            descent: height * 0.2,
        }
    }
}

/// Enhanced dimension geometry output
#[derive(Debug, Clone, Default)]
pub struct EnhancedDimensionGeometry {
    /// Extension line vertices (with anti-alias data)
    pub extension_lines: Vec<(Point2D, Point2D)>,
    /// Dimension line segments (may have gap for text)
    pub dimension_line_segments: Vec<(Point2D, Point2D)>,
    /// Arrow geometries
    pub arrows: Vec<ArrowGeometryOutput>,
    /// Text information
    pub text: Option<DimensionText>,
    /// Leader lines (if text is outside)
    pub leader_lines: Vec<(Point2D, Point2D)>,
    /// Bounding box
    pub bounds: ArrowBounds,
}

impl EnhancedDimensionGeometry {
    pub fn empty() -> Self {
        Self::default()
    }
}

/// Cache key for arrow geometry
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
struct ArrowCacheKey {
    arrow_type: u8,
    size_bits: u64,
}

#[allow(dead_code)]
impl ArrowCacheKey {
    fn new(arrow_type: ArrowType, size: f64) -> Self {
        Self {
            arrow_type: arrow_type as u8,
            size_bits: size.to_bits(),
        }
    }
}

/// Enhanced dimension renderer with professional-quality output
pub struct EnhancedDimensionRenderer {
    /// Dimension style table
    styles: DimensionStyleTable,
    /// Arrow generator
    arrow_generator: EnhancedArrowGenerator,
    /// Text measurer
    text_measurer: Box<dyn TextMeasurer + Send + Sync>,
    /// Arrow geometry cache (for future optimization)
    #[allow(dead_code)]
    arrow_cache: HashMap<ArrowCacheKey, ArrowGeometryOutput>,
}

impl Default for EnhancedDimensionRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl EnhancedDimensionRenderer {
    /// Create a new enhanced dimension renderer
    pub fn new() -> Self {
        Self {
            styles: DimensionStyleTable::with_standard_style(),
            arrow_generator: EnhancedArrowGenerator::new(),
            text_measurer: Box::new(DefaultTextMeasurer),
            arrow_cache: HashMap::new(),
        }
    }
    
    /// Create with custom style table
    pub fn with_styles(styles: DimensionStyleTable) -> Self {
        Self {
            styles,
            arrow_generator: EnhancedArrowGenerator::new(),
            text_measurer: Box::new(DefaultTextMeasurer),
            arrow_cache: HashMap::new(),
        }
    }
    
    /// Set custom text measurer
    pub fn with_text_measurer<T: TextMeasurer + Send + Sync + 'static>(mut self, measurer: T) -> Self {
        self.text_measurer = Box::new(measurer);
        self
    }
    
    /// Get a dimension style by name
    pub fn get_style(&self, name: &str) -> DimensionStyle {
        self.styles.get_or_standard(name)
    }
    
    /// Add a dimension style
    pub fn add_style(&mut self, style: DimensionStyle) {
        self.styles.add(style);
    }

    
    /// Render a linear dimension (horizontal, vertical, rotated, or aligned)
    /// 
    /// This method correctly handles DXF dimension definition points:
    /// - definition_point (Group 10,20,30): Point on the dimension line
    /// - definition_point_1 (Group 13,23,33): First extension line origin (measured point 1)
    /// - definition_point_2 (Group 14,24,34): Second extension line origin (measured point 2)
    /// - text_midpoint (Group 11,21,31): Text position
    /// - text_rotation: For RotatedDimension, this is the dimension line angle from X-axis
    /// 
    /// **Requirements: 2.1, 2.2, 2.3, 3.1, 3.2, 3.5**
    pub fn render_linear_dimension(
        &mut self,
        definition_point: Point2D,
        text_midpoint: Point2D,
        definition_point_1: Option<Point2D>,
        definition_point_2: Option<Point2D>,
        text: &str,
        text_rotation: f64,
        measurement: f64,
        style_name: &str,
    ) -> EnhancedDimensionGeometry {
        let style = self.get_style(style_name);
        
        // Get the extension line origins (the actual measured points)
        let ext1_origin = definition_point_1.unwrap_or(definition_point);
        let ext2_origin = definition_point_2.unwrap_or(text_midpoint);
        
        // For RotatedDimension, use the rotation angle to determine dimension line direction
        let cos_r = text_rotation.cos();
        let sin_r = text_rotation.sin();
        let dim_unit = Point2D::new(cos_r, sin_r);
        let perp_unit = Point2D::new(-sin_r, cos_r);
        
        // Project measured points along the dimension line direction
        let ext1_along_dim = (ext1_origin.x - definition_point.x) * dim_unit.x 
                           + (ext1_origin.y - definition_point.y) * dim_unit.y;
        let ext2_along_dim = (ext2_origin.x - definition_point.x) * dim_unit.x 
                           + (ext2_origin.y - definition_point.y) * dim_unit.y;
        
        // Dimension line endpoints - where extension lines meet the dimension line
        let dim_start = Point2D::new(
            definition_point.x + dim_unit.x * ext1_along_dim,
            definition_point.y + dim_unit.y * ext1_along_dim,
        );
        let dim_end = Point2D::new(
            definition_point.x + dim_unit.x * ext2_along_dim,
            definition_point.y + dim_unit.y * ext2_along_dim,
        );
        
        // Extension lines: from measured point to dimension line
        // Calculate actual direction from each measured point to its dim line point
        let ext1_vec = Point2D::new(dim_start.x - ext1_origin.x, dim_start.y - ext1_origin.y);
        let ext1_len = (ext1_vec.x * ext1_vec.x + ext1_vec.y * ext1_vec.y).sqrt();
        let ext2_vec = Point2D::new(dim_end.x - ext2_origin.x, dim_end.y - ext2_origin.y);
        let ext2_len = (ext2_vec.x * ext2_vec.x + ext2_vec.y * ext2_vec.y).sqrt();
        
        // Normalize extension line directions
        let ext1_dir = if ext1_len > 0.0001 {
            Point2D::new(ext1_vec.x / ext1_len, ext1_vec.y / ext1_len)
        } else {
            perp_unit
        };
        let ext2_dir = if ext2_len > 0.0001 {
            Point2D::new(ext2_vec.x / ext2_len, ext2_vec.y / ext2_len)
        } else {
            perp_unit
        };
        
        // Generate extension lines with offset and extend
        let ext1_start = Point2D::new(
            ext1_origin.x + ext1_dir.x * style.extension_line_offset,
            ext1_origin.y + ext1_dir.y * style.extension_line_offset,
        );
        let ext1_end = Point2D::new(
            dim_start.x + ext1_dir.x * style.extension_line_extend,
            dim_start.y + ext1_dir.y * style.extension_line_extend,
        );
        let ext2_start = Point2D::new(
            ext2_origin.x + ext2_dir.x * style.extension_line_offset,
            ext2_origin.y + ext2_dir.y * style.extension_line_offset,
        );
        let ext2_end = Point2D::new(
            dim_end.x + ext2_dir.x * style.extension_line_extend,
            dim_end.y + ext2_dir.y * style.extension_line_extend,
        );
        let extension_lines = vec![(ext1_start, ext1_end), (ext2_start, ext2_end)];
        
        // Arrow direction: arrows point INWARD toward each other
        let dim_vec = Point2D::new(dim_end.x - dim_start.x, dim_end.y - dim_start.y);
        let dim_len = (dim_vec.x * dim_vec.x + dim_vec.y * dim_vec.y).sqrt();
        let arrow_dir = if dim_len > 0.0001 {
            Point2D::new(dim_vec.x / dim_len, dim_vec.y / dim_len)
        } else {
            dim_unit
        };
        
        // Format text
        let text_content = self.format_text(text, measurement, &style);
        
        // Get effective sizes (auto-size if style values are 0)
        let effective_text_height = style.effective_text_height(measurement);
        let effective_arrow_size = style.effective_arrow_size(measurement);
        
        // Measure text
        let text_metrics = self.text_measurer.measure_text(&text_content, effective_text_height, &style.name);
        
        // Generate dimension line with text gap
        let (dimension_line_segments, mut text_position, leader_lines) = self.generate_dimension_line_with_gap(
            dim_start, dim_end, &arrow_dir, &text_metrics, &style
        );
        
        // Use DXF-provided text position if valid
        if text_midpoint.x != 0.0 || text_midpoint.y != 0.0 {
            text_position = text_midpoint;
        }
        
        // Adjust text rotation for readability
        let adjusted_rotation = self.adjust_text_rotation(text_rotation);
        
        // Generate arrows with effective size
        let arrow1 = self.arrow_generator.generate(
            dim_start, arrow_dir, effective_arrow_size, style.arrow_type_1
        );
        let arrow2 = self.arrow_generator.generate(
            dim_end, 
            Point2D::new(-arrow_dir.x, -arrow_dir.y),
            effective_arrow_size, 
            style.arrow_type_2
        );
        
        // Calculate bounds
        let mut bounds = ArrowBounds::empty();
        for (start, end) in &extension_lines {
            bounds.expand(start.x, start.y);
            bounds.expand(end.x, end.y);
        }
        for (start, end) in &dimension_line_segments {
            bounds.expand(start.x, start.y);
            bounds.expand(end.x, end.y);
        }
        
        EnhancedDimensionGeometry {
            extension_lines,
            dimension_line_segments,
            arrows: vec![arrow1, arrow2],
            text: Some(DimensionText {
                position: text_position,
                content: text_content,
                height: effective_text_height,
                rotation: adjusted_rotation,
                alignment: DimensionTextAlignment::Center,
            }),
            leader_lines,
            bounds,
        }
    }
    
    /// Generate extension lines with correct geometry for any angle
    /// 
    /// **Requirements: 2.1, 2.3**
    fn generate_extension_lines_corrected(
        &self,
        ext1_origin: Point2D,
        ext2_origin: Point2D,
        dim_start: Point2D,
        dim_end: Point2D,
        ext_offset_dir: &Point2D,
        style: &DimensionStyle,
    ) -> Vec<(Point2D, Point2D)> {
        let mut lines = Vec::with_capacity(2);
        
        // Extension line 1: from ext1_origin toward dim_start
        let ext1_start = Point2D::new(
            ext1_origin.x + ext_offset_dir.x * style.extension_line_offset,
            ext1_origin.y + ext_offset_dir.y * style.extension_line_offset,
        );
        let ext1_end = Point2D::new(
            dim_start.x + ext_offset_dir.x * style.extension_line_extend,
            dim_start.y + ext_offset_dir.y * style.extension_line_extend,
        );
        lines.push((ext1_start, ext1_end));
        
        // Extension line 2: from ext2_origin toward dim_end
        let ext2_start = Point2D::new(
            ext2_origin.x + ext_offset_dir.x * style.extension_line_offset,
            ext2_origin.y + ext_offset_dir.y * style.extension_line_offset,
        );
        let ext2_end = Point2D::new(
            dim_end.x + ext_offset_dir.x * style.extension_line_extend,
            dim_end.y + ext_offset_dir.y * style.extension_line_extend,
        );
        lines.push((ext2_start, ext2_end));
        
        lines
    }
    
    /// Generate extension lines with proper offset and extend (legacy, kept for compatibility)
    /// 
    /// **Requirements: 2.1, 2.3**
    #[allow(dead_code)]
    fn generate_extension_lines(
        &self,
        ext1_origin: Point2D,
        ext2_origin: Point2D,
        dim_line_y: f64,
        perp_unit: &Point2D,
        style: &DimensionStyle,
    ) -> Vec<(Point2D, Point2D)> {
        let mut lines = Vec::with_capacity(2);
        
        // Extension line 1
        let ext1_start = Point2D::new(
            ext1_origin.x + perp_unit.x * style.extension_line_offset,
            ext1_origin.y + perp_unit.y * style.extension_line_offset,
        );
        let ext1_end = Point2D::new(
            ext1_origin.x,
            dim_line_y + style.extension_line_extend,
        );
        lines.push((ext1_start, ext1_end));
        
        // Extension line 2
        let ext2_start = Point2D::new(
            ext2_origin.x + perp_unit.x * style.extension_line_offset,
            ext2_origin.y + perp_unit.y * style.extension_line_offset,
        );
        let ext2_end = Point2D::new(
            ext2_origin.x,
            dim_line_y + style.extension_line_extend,
        );
        lines.push((ext2_start, ext2_end));
        
        lines
    }

    
    /// Generate dimension line with gap for text
    /// 
    /// **Requirements: 2.2, 3.1, 3.2**
    fn generate_dimension_line_with_gap(
        &self,
        dim_start: Point2D,
        dim_end: Point2D,
        dim_unit: &Point2D,
        text_metrics: &TextMetrics,
        style: &DimensionStyle,
    ) -> (Vec<(Point2D, Point2D)>, Point2D, Vec<(Point2D, Point2D)>) {
        let dim_length = ((dim_end.x - dim_start.x).powi(2) + (dim_end.y - dim_start.y).powi(2)).sqrt();
        let text_gap_width = text_metrics.width + 2.0 * style.text_gap;
        
        // Calculate text position (centered on dimension line)
        let mid_x = (dim_start.x + dim_end.x) / 2.0;
        let mid_y = (dim_start.y + dim_end.y) / 2.0;
        let text_position = Point2D::new(mid_x, mid_y + style.text_gap);
        
        let mut segments = Vec::new();
        let mut leader_lines = Vec::new();
        
        // Check if text fits inside
        if dim_length >= text_gap_width + 2.0 * style.arrow_size {
            // Text fits inside - create gap
            let half_gap = text_gap_width / 2.0;
            let gap_start = Point2D::new(
                mid_x - dim_unit.x * half_gap,
                mid_y - dim_unit.y * half_gap,
            );
            let gap_end = Point2D::new(
                mid_x + dim_unit.x * half_gap,
                mid_y + dim_unit.y * half_gap,
            );
            
            // Two segments with gap
            segments.push((dim_start, gap_start));
            segments.push((gap_end, dim_end));
        } else {
            // Text doesn't fit - place outside with leader
            // Full dimension line
            segments.push((dim_start, dim_end));
            
            // Position text outside (to the right)
            let outside_offset = dim_length / 2.0 + text_metrics.width / 2.0 + style.text_gap * 2.0;
            let text_pos = Point2D::new(
                dim_end.x + dim_unit.x * outside_offset,
                dim_end.y + dim_unit.y * outside_offset,
            );
            
            // Leader line from dimension end to text
            leader_lines.push((dim_end, text_pos));
            
            return (segments, text_pos, leader_lines);
        }
        
        (segments, text_position, leader_lines)
    }
    
    /// Adjust text rotation for readability (keep text right-side up)
    /// 
    /// **Requirements: 3.5**
    pub fn adjust_text_rotation(&self, rotation: f64) -> f64 {
        use std::f64::consts::PI;
        
        // Normalize to [-PI, PI]
        let mut adjusted = rotation % (2.0 * PI);
        if adjusted > PI {
            adjusted -= 2.0 * PI;
        } else if adjusted < -PI {
            adjusted += 2.0 * PI;
        }
        
        // Keep text readable (not upside down)
        // If angle is in the range (90°, 270°), flip it
        if adjusted > PI / 2.0 {
            adjusted -= PI;
        } else if adjusted < -PI / 2.0 {
            adjusted += PI;
        }
        
        adjusted
    }
    
    /// Format dimension text
    fn format_text(&self, override_text: &str, measurement: f64, style: &DimensionStyle) -> String {
        if override_text.is_empty() || override_text == "<>" {
            style.format_measurement(measurement)
        } else if override_text.contains("<>") {
            override_text.replace("<>", &style.format_measurement(measurement))
        } else {
            override_text.to_string()
        }
    }
    
    /// Render a radial dimension
    /// 
    /// **Requirements: 4.1**
    pub fn render_radial_dimension(
        &mut self,
        center: Point2D,
        point_on_arc: Point2D,
        text: &str,
        text_rotation: f64,
        measurement: f64,
        style_name: &str,
    ) -> EnhancedDimensionGeometry {
        let style = self.get_style(style_name);
        
        // Direction from center to arc point
        let dir = Point2D::new(
            point_on_arc.x - center.x,
            point_on_arc.y - center.y,
        );
        let length = (dir.x * dir.x + dir.y * dir.y).sqrt();
        
        if length < 0.0001 {
            return EnhancedDimensionGeometry::empty();
        }
        
        let unit_dir = Point2D::new(dir.x / length, dir.y / length);
        
        // Dimension line from center to arc point
        let dimension_line_segments = vec![(center, point_on_arc)];
        
        // Get effective sizes (auto-size if style values are 0)
        let effective_arrow_size = style.effective_arrow_size(measurement);
        let effective_text_height = style.effective_text_height(measurement);
        
        // Arrow at arc point (pointing toward center)
        let arrow = self.arrow_generator.generate(
            point_on_arc,
            Point2D::new(-unit_dir.x, -unit_dir.y),
            effective_arrow_size,
            style.arrow_type_1,
        );
        
        // Text position (midpoint of line)
        let text_content = self.format_text(text, measurement, &style);
        let text_position = Point2D::new(
            (center.x + point_on_arc.x) / 2.0,
            (center.y + point_on_arc.y) / 2.0 + style.text_gap,
        );
        
        let adjusted_rotation = self.adjust_text_rotation(text_rotation);
        
        let mut bounds = ArrowBounds::empty();
        bounds.expand(center.x, center.y);
        bounds.expand(point_on_arc.x, point_on_arc.y);
        
        EnhancedDimensionGeometry {
            extension_lines: vec![],
            dimension_line_segments,
            arrows: vec![arrow],
            text: Some(DimensionText {
                position: text_position,
                content: text_content,
                height: effective_text_height,
                rotation: adjusted_rotation,
                alignment: DimensionTextAlignment::Center,
            }),
            leader_lines: vec![],
            bounds,
        }
    }

    
    /// Render a diameter dimension
    /// 
    /// **Requirements: 4.2**
    pub fn render_diameter_dimension(
        &mut self,
        center: Point2D,
        point_on_arc: Point2D,
        text: &str,
        text_rotation: f64,
        measurement: f64,
        style_name: &str,
    ) -> EnhancedDimensionGeometry {
        let style = self.get_style(style_name);
        
        // Direction from center to arc point
        let dir = Point2D::new(
            point_on_arc.x - center.x,
            point_on_arc.y - center.y,
        );
        let length = (dir.x * dir.x + dir.y * dir.y).sqrt();
        
        if length < 0.0001 {
            return EnhancedDimensionGeometry::empty();
        }
        
        let unit_dir = Point2D::new(dir.x / length, dir.y / length);
        
        // Opposite point on circle
        let opposite_point = Point2D::new(
            center.x - unit_dir.x * length,
            center.y - unit_dir.y * length,
        );
        
        // Dimension line through center
        let dimension_line_segments = vec![(opposite_point, point_on_arc)];
        
        // Get effective sizes (auto-size if style values are 0)
        let effective_arrow_size = style.effective_arrow_size(measurement);
        let effective_text_height = style.effective_text_height(measurement);
        
        // Arrows at both ends
        let arrow1 = self.arrow_generator.generate(
            point_on_arc,
            Point2D::new(-unit_dir.x, -unit_dir.y),
            effective_arrow_size,
            style.arrow_type_1,
        );
        let arrow2 = self.arrow_generator.generate(
            opposite_point,
            unit_dir,
            effective_arrow_size,
            style.arrow_type_2,
        );
        
        // Text position (at center)
        let text_content = self.format_text(text, measurement, &style);
        let text_position = Point2D::new(center.x, center.y + style.text_gap);
        
        let adjusted_rotation = self.adjust_text_rotation(text_rotation);
        
        let mut bounds = ArrowBounds::empty();
        bounds.expand(opposite_point.x, opposite_point.y);
        bounds.expand(point_on_arc.x, point_on_arc.y);
        
        EnhancedDimensionGeometry {
            extension_lines: vec![],
            dimension_line_segments,
            arrows: vec![arrow1, arrow2],
            text: Some(DimensionText {
                position: text_position,
                content: text_content,
                height: effective_text_height,
                rotation: adjusted_rotation,
                alignment: DimensionTextAlignment::Center,
            }),
            leader_lines: vec![],
            bounds,
        }
    }
    
    /// Render an angular dimension
    /// 
    /// **Requirements: 5.1, 5.2, 5.3**
    pub fn render_angular_dimension(
        &mut self,
        vertex: Point2D,
        line1_point: Point2D,
        line2_point: Point2D,
        arc_radius: f64,
        text: &str,
        measurement: f64,
        style_name: &str,
    ) -> EnhancedDimensionGeometry {
        let style = self.get_style(style_name);
        
        // Calculate angles
        let angle1 = (line1_point.y - vertex.y).atan2(line1_point.x - vertex.x);
        let angle2 = (line2_point.y - vertex.y).atan2(line2_point.x - vertex.x);
        
        // Arc endpoints
        let arc_start = Point2D::new(
            vertex.x + arc_radius * angle1.cos(),
            vertex.y + arc_radius * angle1.sin(),
        );
        let arc_end = Point2D::new(
            vertex.x + arc_radius * angle2.cos(),
            vertex.y + arc_radius * angle2.sin(),
        );
        
        // Generate arc as line segments
        let arc_segments = self.tessellate_arc(vertex, arc_radius, angle1, angle2);
        
        // Get effective sizes (auto-size if style values are 0)
        let effective_arrow_size = style.effective_arrow_size(measurement);
        let effective_text_height = style.effective_text_height(measurement);
        
        // Tangent directions at arc endpoints for arrows
        let tangent1 = Point2D::new(-angle1.sin(), angle1.cos());
        let tangent2 = Point2D::new(angle2.sin(), -angle2.cos());
        
        // Arrows tangent to arc
        let arrow1 = self.arrow_generator.generate(
            arc_start, tangent1, effective_arrow_size, style.arrow_type_1
        );
        let arrow2 = self.arrow_generator.generate(
            arc_end, tangent2, effective_arrow_size, style.arrow_type_2
        );
        
        // Text at arc midpoint
        let mid_angle = (angle1 + angle2) / 2.0;
        let text_content = self.format_text(text, measurement, &style);
        let text_position = Point2D::new(
            vertex.x + (arc_radius + style.text_gap) * mid_angle.cos(),
            vertex.y + (arc_radius + style.text_gap) * mid_angle.sin(),
        );
        
        let mut bounds = ArrowBounds::empty();
        for (start, end) in &arc_segments {
            bounds.expand(start.x, start.y);
            bounds.expand(end.x, end.y);
        }
        
        EnhancedDimensionGeometry {
            extension_lines: vec![],
            dimension_line_segments: arc_segments,
            arrows: vec![arrow1, arrow2],
            text: Some(DimensionText {
                position: text_position,
                content: text_content,
                height: effective_text_height,
                rotation: mid_angle,
                alignment: DimensionTextAlignment::Center,
            }),
            leader_lines: vec![],
            bounds,
        }
    }
    
    /// Tessellate an arc into line segments
    fn tessellate_arc(&self, center: Point2D, radius: f64, start_angle: f64, end_angle: f64) -> Vec<(Point2D, Point2D)> {
        let sweep = end_angle - start_angle;
        let segments = ((sweep.abs() / std::f64::consts::PI) * 16.0).ceil() as usize;
        let segments = segments.max(4);
        let step = sweep / segments as f64;
        
        let mut lines = Vec::with_capacity(segments);
        
        for i in 0..segments {
            let a1 = start_angle + step * i as f64;
            let a2 = start_angle + step * (i + 1) as f64;
            
            let p1 = Point2D::new(
                center.x + radius * a1.cos(),
                center.y + radius * a1.sin(),
            );
            let p2 = Point2D::new(
                center.x + radius * a2.cos(),
                center.y + radius * a2.sin(),
            );
            
            lines.push((p1, p2));
        }
        
        lines
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;
    
    #[test]
    fn test_renderer_creation() {
        let renderer = EnhancedDimensionRenderer::new();
        let style = renderer.get_style("STANDARD");
        assert_eq!(style.name, "STANDARD");
    }
    
    #[test]
    fn test_linear_dimension_rendering() {
        let mut renderer = EnhancedDimensionRenderer::new();
        
        let geometry = renderer.render_linear_dimension(
            Point2D::new(0.0, 10.0),
            Point2D::new(50.0, 10.0),
            Some(Point2D::new(0.0, 0.0)),
            Some(Point2D::new(100.0, 0.0)),
            "",
            0.0,
            100.0,
            "STANDARD",
        );
        
        // Should have 2 extension lines
        assert_eq!(geometry.extension_lines.len(), 2);
        
        // Should have dimension line segments
        assert!(!geometry.dimension_line_segments.is_empty());
        
        // Should have 2 arrows
        assert_eq!(geometry.arrows.len(), 2);
        
        // Should have text
        assert!(geometry.text.is_some());
    }
    
    #[test]
    fn test_text_rotation_adjustment() {
        let renderer = EnhancedDimensionRenderer::new();
        
        // 0 degrees should stay 0
        assert!((renderer.adjust_text_rotation(0.0)).abs() < 0.01);
        
        // 45 degrees should stay 45
        assert!((renderer.adjust_text_rotation(PI / 4.0) - PI / 4.0).abs() < 0.01);
        
        // 135 degrees should flip to -45
        let adjusted = renderer.adjust_text_rotation(3.0 * PI / 4.0);
        assert!((adjusted - (-PI / 4.0)).abs() < 0.01);
        
        // -135 degrees should flip to 45
        let adjusted = renderer.adjust_text_rotation(-3.0 * PI / 4.0);
        assert!((adjusted - (PI / 4.0)).abs() < 0.01);
    }
    
    #[test]
    fn test_radial_dimension_rendering() {
        let mut renderer = EnhancedDimensionRenderer::new();
        
        let geometry = renderer.render_radial_dimension(
            Point2D::new(50.0, 50.0),
            Point2D::new(100.0, 50.0),
            "",
            0.0,
            50.0,
            "STANDARD",
        );
        
        // Should have no extension lines
        assert!(geometry.extension_lines.is_empty());
        
        // Should have 1 dimension line segment
        assert_eq!(geometry.dimension_line_segments.len(), 1);
        
        // Should have 1 arrow
        assert_eq!(geometry.arrows.len(), 1);
    }
    
    #[test]
    fn test_diameter_dimension_rendering() {
        let mut renderer = EnhancedDimensionRenderer::new();
        
        let geometry = renderer.render_diameter_dimension(
            Point2D::new(50.0, 50.0),
            Point2D::new(100.0, 50.0),
            "",
            0.0,
            100.0,
            "STANDARD",
        );
        
        // Should have 2 arrows for diameter
        assert_eq!(geometry.arrows.len(), 2);
    }
    
    #[test]
    fn test_angular_dimension_rendering() {
        let mut renderer = EnhancedDimensionRenderer::new();
        
        let geometry = renderer.render_angular_dimension(
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 0.0),
            Point2D::new(0.0, 100.0),
            50.0,
            "",
            90.0,
            "STANDARD",
        );
        
        // Should have arc segments
        assert!(!geometry.dimension_line_segments.is_empty());
        
        // Should have 2 arrows
        assert_eq!(geometry.arrows.len(), 2);
    }
    
    #[test]
    fn test_default_text_measurer() {
        let measurer = DefaultTextMeasurer;
        let metrics = measurer.measure_text("TEST", 2.5, "STANDARD");
        
        // Width should be approximately 4 chars * 2.5 * 0.6 = 6.0
        assert!((metrics.width - 6.0).abs() < 0.1);
        assert_eq!(metrics.height, 2.5);
    }
}
