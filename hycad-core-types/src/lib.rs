use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub mod error;
pub mod geometry;
pub mod font_mapper;

pub use error::*;
pub use geometry::*;
pub use font_mapper::*;

/// Unique identifier for entities in the CAD system
pub type EntityId = Uuid;

/// 2D point representation
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

impl Point2D {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn origin() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
}

/// Bounding box for spatial calculations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundingBox {
    pub min: Point2D,
    pub max: Point2D,
}

impl BoundingBox {
    pub fn new(min: Point2D, max: Point2D) -> Self {
        Self { min, max }
    }

    pub fn width(&self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }

    pub fn contains(&self, point: Point2D) -> bool {
        point.x >= self.min.x
            && point.x <= self.max.x
            && point.y >= self.min.y
            && point.y <= self.max.y
    }
}

/// Line style properties
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineStyle {
    pub color: Color,
    pub width: f32,
    pub line_type: LineType,
}

impl Default for LineStyle {
    fn default() -> Self {
        Self {
            color: Color::black(),
            width: 1.0,
            line_type: LineType::Solid,
        }
    }
}

/// Color representation
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn black() -> Self {
        Self::new(0.0, 0.0, 0.0, 1.0)
    }

    pub fn white() -> Self {
        Self::new(1.0, 1.0, 1.0, 1.0)
    }

    pub fn red() -> Self {
        Self::new(1.0, 0.0, 0.0, 1.0)
    }
}

/// Line type enumeration
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LineType {
    Solid,
    Dashed,
    Dotted,
    DashDot,
}

/// Text style properties for modern font rendering
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    /// Font family (e.g., "Roboto", "Noto Sans SC")
    pub font_family: String,
    /// Font weight (100-900)
    pub font_weight: u16,
    /// Italic style
    pub italic: bool,
    /// Text alignment
    pub alignment: TextAlignment,
    /// Vertical alignment
    pub vertical_alignment: VerticalAlignment,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_family: "Roboto".to_string(),
            font_weight: 400,
            italic: false,
            alignment: TextAlignment::Left,
            vertical_alignment: VerticalAlignment::Baseline,
        }
    }
}

impl TextStyle {
    pub fn new(font_family: String) -> Self {
        Self {
            font_family,
            ..Default::default()
        }
    }

    pub fn with_weight(mut self, weight: u16) -> Self {
        self.font_weight = weight.clamp(100, 900);
        self
    }

    pub fn with_italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    pub fn with_alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = alignment;
        self
    }
}

/// Text horizontal alignment
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

/// Text vertical alignment
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerticalAlignment {
    Top,
    Middle,
    Baseline,
    Bottom,
}

/// Layer information
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub color: Color,
}

impl Layer {
    pub fn new(name: String) -> Self {
        Self {
            name,
            visible: true,
            locked: false,
            color: Color::black(),
        }
    }
}

/// View transformation for camera controls
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewTransform {
    pub translation: Point2D,
    pub scale: f64,
    pub rotation: f64,
}

impl ViewTransform {
    pub fn identity() -> Self {
        Self {
            translation: Point2D::origin(),
            scale: 1.0,
            rotation: 0.0,
        }
    }

    pub fn new(translation: Point2D, scale: f64, rotation: f64) -> Self {
        Self {
            translation,
            scale,
            rotation,
        }
    }

    /// Translate the view by the given offset
    pub fn translate(&mut self, dx: f64, dy: f64) {
        self.translation.x += dx;
        self.translation.y += dy;
    }

    /// Zoom the view by the given factor
    pub fn zoom(&mut self, factor: f64) {
        self.scale *= factor;
        // Clamp scale to reasonable bounds
        self.scale = self.scale.clamp(0.01, 100.0);
    }

    /// Zoom at a specific point (like AutoCAD)
    pub fn zoom_at_point(&mut self, factor: f64, _point: Point2D) {
        // Simply scale - translation stays the same
        // This creates the effect of zooming toward/away from center
        self.zoom(factor);
    }

    /// Set aspect ratio for the view
    pub fn set_aspect_ratio(&mut self, _aspect_ratio: f64) {
        // Implementation depends on specific requirements
        // For now, this is a placeholder
    }

    /// Convert screen coordinates to world coordinates
    pub fn screen_to_world(
        &self,
        screen_x: f64,
        screen_y: f64,
        viewport_width: f64,
        viewport_height: f64,
    ) -> Point2D {
        // Convert screen coordinates to normalized device coordinates (-1 to 1)
        let ndc_x = (screen_x / viewport_width) * 2.0 - 1.0;
        let ndc_y = 1.0 - (screen_y / viewport_height) * 2.0; // Flip Y axis

        // Apply inverse view transformation
        let world_x = (ndc_x / self.scale) - self.translation.x;
        let world_y = (ndc_y / self.scale) - self.translation.y;

        Point2D::new(world_x, world_y)
    }

    /// Convert world coordinates to screen coordinates
    pub fn world_to_screen(
        &self,
        world_point: Point2D,
        viewport_width: f64,
        viewport_height: f64,
    ) -> (f64, f64) {
        // Apply view transformation
        let view_x = (world_point.x + self.translation.x) * self.scale;
        let view_y = (world_point.y + self.translation.y) * self.scale;

        // Convert to screen coordinates
        let screen_x = (view_x + 1.0) * viewport_width * 0.5;
        let screen_y = (1.0 - view_y) * viewport_height * 0.5; // Flip Y axis

        (screen_x, screen_y)
    }

    /// Fit view to bounds
    pub fn fit_to_bounds(
        &mut self,
        min_point: Point2D,
        max_point: Point2D,
        viewport_width: f64,
        viewport_height: f64,
    ) {
        let bounds_width = max_point.x - min_point.x;
        let bounds_height = max_point.y - min_point.y;
        let bounds_center = Point2D::new(
            (min_point.x + max_point.x) * 0.5,
            (min_point.y + max_point.y) * 0.5,
        );

        // Avoid division by zero
        if bounds_width < 0.001 || bounds_height < 0.001 {
            self.scale = 1.0;
            self.translation = Point2D::origin();
            self.rotation = 0.0;
            return;
        }

        // Calculate scale to fit bounds with margin
        // The renderer uses ortho_size = 3000.0 / scale
        // We want: ortho_size * 2 = bounds_size / margin_factor
        // So: 3000.0 / scale * 2 = bounds_size / margin_factor
        // Therefore: scale = 3000.0 * 2 * margin_factor / bounds_size
        
        let viewport_aspect = viewport_width / viewport_height;
        let bounds_aspect = bounds_width / bounds_height;
        let margin_factor = 0.85; // 85% fill

        if bounds_aspect > viewport_aspect {
            // Bounds are wider, fit to width
            self.scale = (3000.0 * 2.0 * margin_factor) / bounds_width;
        } else {
            // Bounds are taller, fit to height
            self.scale = (3000.0 * 2.0 * margin_factor) / bounds_height;
        }

        self.scale = self.scale.clamp(0.01, 100.0);

        // Center on bounds
        self.translation = Point2D::new(-bounds_center.x, -bounds_center.y);
        self.rotation = 0.0;
    }
}

/// Scene containing geometry and view state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    geometry: GeometryData,
    view_transform: ViewTransform,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            geometry: GeometryData::new(),
            view_transform: ViewTransform::identity(),
        }
    }

    pub fn get_geometry(&self) -> GeometryData {
        self.geometry.clone()
    }

    pub fn update_geometry(&mut self, geometry: GeometryData) {
        self.geometry = geometry;
    }

    pub fn apply_delta(&mut self, delta: GeometryDelta) {
        delta.apply_to(&mut self.geometry);
    }

    pub fn get_view_transform(&self) -> &ViewTransform {
        &self.view_transform
    }

    pub fn set_view_transform(&mut self, transform: ViewTransform) {
        self.view_transform = transform;
    }
}
