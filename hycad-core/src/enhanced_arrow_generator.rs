//! Enhanced Arrow Generator for professional-quality dimension arrowheads
//!
//! This module generates high-quality arrow geometry for dimension entities,
//! supporting multiple arrow types with correct proportions and anti-aliasing data.
//!
//! **Requirements: 1.1, 1.2, 1.3, 1.4, 1.6**

use hycad_core_types::{ArrowType, Point2D};

/// Arrow geometry constants matching AutoCAD standards
pub mod arrow_constants {
    /// Closed filled arrow aspect ratio (length:width = 3:1)
    pub const CLOSED_ARROW_ASPECT: f64 = 3.0;
    
    /// Open arrow angle from dimension line (degrees)
    pub const OPEN_ARROW_ANGLE: f64 = 15.0;
    
    /// Dot arrow diameter ratio (relative to arrow_size)
    pub const DOT_DIAMETER_RATIO: f64 = 0.5;
    
    /// Architectural tick angle (degrees)
    pub const TICK_ANGLE: f64 = 45.0;
    
    /// Circle segments for dot arrows
    pub const DOT_SEGMENTS: usize = 16;
}

/// Arrow vertex for GPU rendering with anti-aliasing support
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrowVertex {
    /// Position in 2D space
    pub position: [f32; 2],
    /// Normal vector for anti-aliasing edge detection
    pub normal: [f32; 2],
    /// Whether this vertex is part of fill (true) or stroke (false)
    pub fill: bool,
}

impl ArrowVertex {
    /// Create a new arrow vertex
    pub fn new(position: [f32; 2], normal: [f32; 2], fill: bool) -> Self {
        Self { position, normal, fill }
    }
    
    /// Create a fill vertex (for solid arrows)
    pub fn fill(x: f32, y: f32, nx: f32, ny: f32) -> Self {
        Self::new([x, y], [nx, ny], true)
    }
    
    /// Create a stroke vertex (for open arrows)
    pub fn stroke(x: f32, y: f32, nx: f32, ny: f32) -> Self {
        Self::new([x, y], [nx, ny], false)
    }
}


/// Bounding box for arrow geometry (separate from hycad_core_types::BoundingBox)
#[derive(Debug, Clone, Copy, Default)]
pub struct ArrowBounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl ArrowBounds {
    /// Create a new bounding box
    pub fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self { min_x, min_y, max_x, max_y }
    }
    
    /// Create an empty bounding box
    pub fn empty() -> Self {
        Self {
            min_x: f64::MAX,
            min_y: f64::MAX,
            max_x: f64::MIN,
            max_y: f64::MIN,
        }
    }
    
    /// Expand the bounding box to include a point
    pub fn expand(&mut self, x: f64, y: f64) {
        self.min_x = self.min_x.min(x);
        self.min_y = self.min_y.min(y);
        self.max_x = self.max_x.max(x);
        self.max_y = self.max_y.max(y);
    }
    
    /// Get the width of the bounding box
    pub fn width(&self) -> f64 {
        self.max_x - self.min_x
    }
    
    /// Get the height of the bounding box
    pub fn height(&self) -> f64 {
        self.max_y - self.min_y
    }
    
    /// Check if the bounding box is valid (non-empty)
    pub fn is_valid(&self) -> bool {
        self.min_x <= self.max_x && self.min_y <= self.max_y
    }
}

/// Output from arrow geometry generation
#[derive(Debug, Clone, Default)]
pub struct ArrowGeometryOutput {
    /// Fill triangles for solid arrows (3 vertices per triangle)
    pub fill_triangles: Vec<[Point2D; 3]>,
    /// Stroke lines for open arrows (start, end pairs)
    pub stroke_lines: Vec<(Point2D, Point2D)>,
    /// Vertices with normal data for GPU rendering
    pub vertices: Vec<ArrowVertex>,
    /// Bounding box for culling
    pub bounds: ArrowBounds,
}

impl ArrowGeometryOutput {
    /// Create an empty output
    pub fn empty() -> Self {
        Self::default()
    }
    
    /// Check if the output is empty
    pub fn is_empty(&self) -> bool {
        self.fill_triangles.is_empty() && self.stroke_lines.is_empty()
    }
}

/// Enhanced arrow generator with professional-quality output
/// 
/// Generates arrow geometry for dimension arrowheads with correct proportions
/// and anti-aliasing support.
#[derive(Debug, Clone)]
pub struct EnhancedArrowGenerator {
    /// Number of segments for circular arrows (dots)
    circle_segments: usize,
}

impl Default for EnhancedArrowGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl EnhancedArrowGenerator {
    /// Create a new enhanced arrow generator
    pub fn new() -> Self {
        Self {
            circle_segments: arrow_constants::DOT_SEGMENTS,
        }
    }
    
    /// Create with custom circle segment count
    pub fn with_circle_segments(segments: usize) -> Self {
        Self {
            circle_segments: segments.max(8),
        }
    }
    
    /// Generate arrow geometry for the specified type
    /// 
    /// # Arguments
    /// * `tip` - The tip position of the arrow
    /// * `direction` - Unit vector pointing away from the tip (into the dimension line)
    /// * `size` - The arrow size
    /// * `arrow_type` - The type of arrow to generate
    pub fn generate(
        &self,
        tip: Point2D,
        direction: Point2D,
        size: f64,
        arrow_type: ArrowType,
    ) -> ArrowGeometryOutput {
        // Normalize direction
        let len = (direction.x * direction.x + direction.y * direction.y).sqrt();
        if len < 1e-10 {
            return ArrowGeometryOutput::empty();
        }
        let dir = Point2D::new(direction.x / len, direction.y / len);
        
        match arrow_type {
            ArrowType::ClosedFilled => self.generate_closed_filled(tip, dir, size),
            ArrowType::ClosedBlank => self.generate_closed_blank(tip, dir, size),
            ArrowType::Open => self.generate_open(tip, dir, size),
            ArrowType::Dot => self.generate_dot(tip, size),
            ArrowType::ArchitecturalTick => self.generate_tick(tip, dir, size),
            ArrowType::Oblique => self.generate_oblique(tip, dir, size),
            ArrowType::None => ArrowGeometryOutput::empty(),
        }
    }

    
    /// Generate closed filled arrow (solid triangle)
    /// Aspect ratio: length:width = 3:1
    /// 
    /// **Requirements: 1.1, 1.6**
    fn generate_closed_filled(&self, tip: Point2D, dir: Point2D, size: f64) -> ArrowGeometryOutput {
        // Perpendicular direction
        let perp = Point2D::new(-dir.y, dir.x);
        
        // Arrow length and half-width based on 3:1 aspect ratio
        let length = size;
        let half_width = size / (2.0 * arrow_constants::CLOSED_ARROW_ASPECT);
        
        // Calculate triangle vertices
        // Tip is at the arrow point
        // Base is at tip + dir * length
        let base_center = Point2D::new(
            tip.x + dir.x * length,
            tip.y + dir.y * length,
        );
        let base_left = Point2D::new(
            base_center.x + perp.x * half_width,
            base_center.y + perp.y * half_width,
        );
        let base_right = Point2D::new(
            base_center.x - perp.x * half_width,
            base_center.y - perp.y * half_width,
        );
        
        // Create fill triangle
        let triangle = [tip, base_left, base_right];
        
        // Calculate bounding box
        let mut bounds = ArrowBounds::empty();
        bounds.expand(tip.x, tip.y);
        bounds.expand(base_left.x, base_left.y);
        bounds.expand(base_right.x, base_right.y);
        
        // Create vertices with normals for anti-aliasing
        let mut vertices = Vec::with_capacity(3);
        
        // Tip vertex - normal points toward tip
        vertices.push(ArrowVertex::fill(
            tip.x as f32, tip.y as f32,
            -dir.x as f32, -dir.y as f32,
        ));
        
        // Base left vertex - normal points outward
        let left_normal = Point2D::new(
            perp.x + dir.x * 0.5,
            perp.y + dir.y * 0.5,
        );
        let left_len = (left_normal.x * left_normal.x + left_normal.y * left_normal.y).sqrt();
        vertices.push(ArrowVertex::fill(
            base_left.x as f32, base_left.y as f32,
            (left_normal.x / left_len) as f32, (left_normal.y / left_len) as f32,
        ));
        
        // Base right vertex - normal points outward
        let right_normal = Point2D::new(
            -perp.x + dir.x * 0.5,
            -perp.y + dir.y * 0.5,
        );
        let right_len = (right_normal.x * right_normal.x + right_normal.y * right_normal.y).sqrt();
        vertices.push(ArrowVertex::fill(
            base_right.x as f32, base_right.y as f32,
            (right_normal.x / right_len) as f32, (right_normal.y / right_len) as f32,
        ));
        
        ArrowGeometryOutput {
            fill_triangles: vec![triangle],
            stroke_lines: vec![],
            vertices,
            bounds,
        }
    }
    
    /// Generate closed blank arrow (triangle outline)
    fn generate_closed_blank(&self, tip: Point2D, dir: Point2D, size: f64) -> ArrowGeometryOutput {
        let perp = Point2D::new(-dir.y, dir.x);
        let length = size;
        let half_width = size / (2.0 * arrow_constants::CLOSED_ARROW_ASPECT);
        
        let base_center = Point2D::new(
            tip.x + dir.x * length,
            tip.y + dir.y * length,
        );
        let base_left = Point2D::new(
            base_center.x + perp.x * half_width,
            base_center.y + perp.y * half_width,
        );
        let base_right = Point2D::new(
            base_center.x - perp.x * half_width,
            base_center.y - perp.y * half_width,
        );
        
        // Create stroke lines (triangle outline)
        let stroke_lines = vec![
            (tip, base_left),
            (tip, base_right),
            (base_left, base_right),
        ];
        
        let mut bounds = ArrowBounds::empty();
        bounds.expand(tip.x, tip.y);
        bounds.expand(base_left.x, base_left.y);
        bounds.expand(base_right.x, base_right.y);
        
        ArrowGeometryOutput {
            fill_triangles: vec![],
            stroke_lines,
            vertices: vec![],
            bounds,
        }
    }

    
    /// Generate open arrow (two angled lines)
    /// Angle: 15 degrees from dimension line
    /// 
    /// **Requirements: 1.2**
    fn generate_open(&self, tip: Point2D, dir: Point2D, size: f64) -> ArrowGeometryOutput {
        let angle_rad = arrow_constants::OPEN_ARROW_ANGLE.to_radians();
        let cos_a = angle_rad.cos();
        let sin_a = angle_rad.sin();
        
        // Rotate direction by +/- 15 degrees
        let left_dir = Point2D::new(
            dir.x * cos_a - dir.y * sin_a,
            dir.x * sin_a + dir.y * cos_a,
        );
        let right_dir = Point2D::new(
            dir.x * cos_a + dir.y * sin_a,
            -dir.x * sin_a + dir.y * cos_a,
        );
        
        // Calculate endpoints
        let left_end = Point2D::new(
            tip.x + left_dir.x * size,
            tip.y + left_dir.y * size,
        );
        let right_end = Point2D::new(
            tip.x + right_dir.x * size,
            tip.y + right_dir.y * size,
        );
        
        let stroke_lines = vec![
            (tip, left_end),
            (tip, right_end),
        ];
        
        let mut bounds = ArrowBounds::empty();
        bounds.expand(tip.x, tip.y);
        bounds.expand(left_end.x, left_end.y);
        bounds.expand(right_end.x, right_end.y);
        
        // Create vertices with normals
        let perp = Point2D::new(-dir.y, dir.x);
        let vertices = vec![
            ArrowVertex::stroke(tip.x as f32, tip.y as f32, -dir.x as f32, -dir.y as f32),
            ArrowVertex::stroke(left_end.x as f32, left_end.y as f32, perp.x as f32, perp.y as f32),
            ArrowVertex::stroke(right_end.x as f32, right_end.y as f32, -perp.x as f32, -perp.y as f32),
        ];
        
        ArrowGeometryOutput {
            fill_triangles: vec![],
            stroke_lines,
            vertices,
            bounds,
        }
    }
    
    /// Generate dot arrow (filled circle)
    /// Diameter: arrow_size × 0.5
    /// 
    /// **Requirements: 1.3**
    fn generate_dot(&self, center: Point2D, size: f64) -> ArrowGeometryOutput {
        let radius = size * arrow_constants::DOT_DIAMETER_RATIO / 2.0;
        let segments = self.circle_segments;
        
        let mut fill_triangles = Vec::with_capacity(segments);
        let mut vertices = Vec::with_capacity(segments + 1);
        let mut bounds = ArrowBounds::empty();
        
        // Center vertex
        vertices.push(ArrowVertex::fill(
            center.x as f32, center.y as f32,
            0.0, 0.0,
        ));
        
        // Generate circle triangles (fan from center)
        for i in 0..segments {
            let angle1 = (i as f64) * 2.0 * std::f64::consts::PI / (segments as f64);
            let angle2 = ((i + 1) % segments) as f64 * 2.0 * std::f64::consts::PI / (segments as f64);
            
            let p1 = Point2D::new(
                center.x + radius * angle1.cos(),
                center.y + radius * angle1.sin(),
            );
            let p2 = Point2D::new(
                center.x + radius * angle2.cos(),
                center.y + radius * angle2.sin(),
            );
            
            fill_triangles.push([center, p1, p2]);
            bounds.expand(p1.x, p1.y);
            
            // Add vertex with outward normal
            vertices.push(ArrowVertex::fill(
                p1.x as f32, p1.y as f32,
                angle1.cos() as f32, angle1.sin() as f32,
            ));
        }
        
        ArrowGeometryOutput {
            fill_triangles,
            stroke_lines: vec![],
            vertices,
            bounds,
        }
    }
    
    /// Generate architectural tick (45-degree diagonal line)
    /// 
    /// **Requirements: 1.4**
    fn generate_tick(&self, point: Point2D, dir: Point2D, size: f64) -> ArrowGeometryOutput {
        let angle_rad = arrow_constants::TICK_ANGLE.to_radians();
        let cos_a = angle_rad.cos();
        let sin_a = angle_rad.sin();
        
        // Perpendicular to dimension line
        let perp = Point2D::new(-dir.y, dir.x);
        
        // Rotate perpendicular by 45 degrees to get tick direction
        let tick_dir = Point2D::new(
            perp.x * cos_a - perp.y * sin_a,
            perp.x * sin_a + perp.y * cos_a,
        );
        
        let half_size = size * 0.5;
        let p1 = Point2D::new(
            point.x - tick_dir.x * half_size,
            point.y - tick_dir.y * half_size,
        );
        let p2 = Point2D::new(
            point.x + tick_dir.x * half_size,
            point.y + tick_dir.y * half_size,
        );
        
        let stroke_lines = vec![(p1, p2)];
        
        let mut bounds = ArrowBounds::empty();
        bounds.expand(p1.x, p1.y);
        bounds.expand(p2.x, p2.y);
        
        ArrowGeometryOutput {
            fill_triangles: vec![],
            stroke_lines,
            vertices: vec![],
            bounds,
        }
    }
    
    /// Generate oblique arrow (same as architectural tick)
    fn generate_oblique(&self, point: Point2D, dir: Point2D, size: f64) -> ArrowGeometryOutput {
        self.generate_tick(point, dir, size)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_arrow_generator_creation() {
        let gen = EnhancedArrowGenerator::new();
        assert_eq!(gen.circle_segments, arrow_constants::DOT_SEGMENTS);
    }
    
    #[test]
    fn test_closed_filled_arrow_proportions() {
        let gen = EnhancedArrowGenerator::new();
        let tip = Point2D::new(0.0, 0.0);
        let dir = Point2D::new(1.0, 0.0);
        let size = 3.0;
        
        let output = gen.generate(tip, dir, size, ArrowType::ClosedFilled);
        
        assert_eq!(output.fill_triangles.len(), 1);
        assert!(output.stroke_lines.is_empty());
        
        // Check aspect ratio (length:width = 3:1)
        let bounds = output.bounds;
        let length = bounds.width();
        let width = bounds.height();
        let ratio = length / width;
        
        assert!((ratio - arrow_constants::CLOSED_ARROW_ASPECT).abs() < 0.01,
            "Expected ratio {}, got {}", arrow_constants::CLOSED_ARROW_ASPECT, ratio);
    }
    
    #[test]
    fn test_open_arrow_generates_two_lines() {
        let gen = EnhancedArrowGenerator::new();
        let tip = Point2D::new(0.0, 0.0);
        let dir = Point2D::new(1.0, 0.0);
        let size = 2.5;
        
        let output = gen.generate(tip, dir, size, ArrowType::Open);
        
        assert!(output.fill_triangles.is_empty());
        assert_eq!(output.stroke_lines.len(), 2);
    }
    
    #[test]
    fn test_dot_arrow_generates_circle() {
        let gen = EnhancedArrowGenerator::new();
        let center = Point2D::new(0.0, 0.0);
        let dir = Point2D::new(1.0, 0.0);
        let size = 2.0;
        
        let output = gen.generate(center, dir, size, ArrowType::Dot);
        
        // Should have DOT_SEGMENTS triangles
        assert_eq!(output.fill_triangles.len(), arrow_constants::DOT_SEGMENTS);
        
        // Check diameter
        let expected_diameter = size * arrow_constants::DOT_DIAMETER_RATIO;
        let actual_diameter = output.bounds.width().max(output.bounds.height());
        assert!((actual_diameter - expected_diameter).abs() < 0.01,
            "Expected diameter {}, got {}", expected_diameter, actual_diameter);
    }
    
    #[test]
    fn test_tick_arrow_generates_single_line() {
        let gen = EnhancedArrowGenerator::new();
        let point = Point2D::new(0.0, 0.0);
        let dir = Point2D::new(1.0, 0.0);
        let size = 2.5;
        
        let output = gen.generate(point, dir, size, ArrowType::ArchitecturalTick);
        
        assert!(output.fill_triangles.is_empty());
        assert_eq!(output.stroke_lines.len(), 1);
    }
    
    #[test]
    fn test_none_arrow_generates_empty() {
        let gen = EnhancedArrowGenerator::new();
        let tip = Point2D::new(0.0, 0.0);
        let dir = Point2D::new(1.0, 0.0);
        let size = 2.5;
        
        let output = gen.generate(tip, dir, size, ArrowType::None);
        
        assert!(output.is_empty());
    }
    
    #[test]
    fn test_arrow_scaling() {
        let gen = EnhancedArrowGenerator::new();
        let tip = Point2D::new(0.0, 0.0);
        let dir = Point2D::new(1.0, 0.0);
        
        let output1 = gen.generate(tip, dir, 1.0, ArrowType::ClosedFilled);
        let output2 = gen.generate(tip, dir, 2.0, ArrowType::ClosedFilled);
        
        // Bounds should scale proportionally
        let ratio = output2.bounds.width() / output1.bounds.width();
        assert!((ratio - 2.0).abs() < 0.01, "Expected scale ratio 2.0, got {}", ratio);
    }
    
    #[test]
    fn test_bounding_box_operations() {
        let mut bbox = ArrowBounds::empty();
        assert!(!bbox.is_valid());
        
        bbox.expand(0.0, 0.0);
        bbox.expand(10.0, 5.0);
        
        assert!(bbox.is_valid());
        assert_eq!(bbox.width(), 10.0);
        assert_eq!(bbox.height(), 5.0);
    }
}
