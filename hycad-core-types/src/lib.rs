use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub mod error;
pub mod font_mapper;
pub mod geometry;

pub use error::*;
pub use font_mapper::*;
pub use geometry::*;

// Re-export commonly used types
pub use geometry::{BlockDefinition, DimensionType};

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
    
    /// Calculate the Euclidean distance to another point
    pub fn distance_to(&self, other: &Point2D) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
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

/// Color representation supporting AutoCAD color model
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Color {
    /// AutoCAD Color Index (0-255)
    /// Special values: 0 = ByBlock, 256 = ByLayer
    Index(u8),

    /// True color with 24-bit RGB values
    Rgb(u8, u8, u8),

    /// True color with alpha channel (RGBA)
    Rgba(u8, u8, u8, u8),

    /// Use the color of the layer this entity belongs to
    ByLayer,

    /// Use the color of the block this entity is inserted in
    ByBlock,
}

impl Color {
    /// Convert ACI index to RGB values using AutoCAD standard color table
    pub fn aci_to_rgb(index: u8) -> (u8, u8, u8) {
        match index {
            0 => (255, 255, 255), // ByBlock - default to white, should use resolve_with_background
            1 => (255, 0, 0),     // Red
            2 => (255, 255, 0),   // Yellow
            3 => (0, 255, 0),     // Green
            4 => (0, 255, 255),   // Cyan
            5 => (0, 0, 255),     // Blue
            6 => (255, 0, 255),   // Magenta
            7 => (255, 255, 255), // White/Black
            8 => (128, 128, 128),
            9 => (192, 192, 192),
            10 => (255, 0, 0),
            11 => (255, 127, 127),
            12 => (178, 0, 0),
            13 => (178, 89, 89),
            14 => (127, 0, 0),
            15 => (127, 63, 63),
            16 => (76, 0, 0),
            17 => (76, 38, 38),
            18 => (51, 0, 0),
            19 => (51, 25, 25),
            20 => (255, 63, 0),
            21 => (255, 159, 127),
            22 => (178, 44, 0),
            23 => (178, 111, 89),
            24 => (127, 31, 0),
            25 => (127, 79, 63),
            26 => (76, 19, 0),
            27 => (76, 47, 38),
            28 => (51, 12, 0),
            29 => (51, 31, 25),
            30 => (255, 127, 0),
            31 => (255, 191, 127),
            32 => (178, 89, 0),
            33 => (178, 133, 89),
            34 => (127, 63, 0),
            35 => (127, 95, 63),
            36 => (76, 38, 0),
            37 => (76, 57, 38),
            38 => (51, 25, 0),
            39 => (51, 38, 25),
            40 => (255, 191, 0),
            41 => (255, 223, 127),
            42 => (178, 133, 0),
            43 => (178, 156, 89),
            44 => (127, 95, 0),
            45 => (127, 111, 63),
            46 => (76, 57, 0),
            47 => (76, 66, 38),
            48 => (51, 38, 0),
            49 => (51, 44, 25),
            50 => (255, 255, 0),
            51 => (255, 255, 127),
            52 => (178, 178, 0),
            53 => (178, 178, 89),
            54 => (127, 127, 0),
            55 => (127, 127, 63),
            56 => (76, 76, 0),
            57 => (76, 76, 38),
            58 => (51, 51, 0),
            59 => (51, 51, 25),
            60 => (191, 255, 0),
            61 => (223, 255, 127),
            62 => (133, 178, 0),
            63 => (156, 178, 89),
            64 => (95, 127, 0),
            65 => (111, 127, 63),
            66 => (57, 76, 0),
            67 => (66, 76, 38),
            68 => (38, 51, 0),
            69 => (44, 51, 25),
            70 => (127, 255, 0),
            71 => (191, 255, 127),
            72 => (89, 178, 0),
            73 => (133, 178, 89),
            74 => (63, 127, 0),
            75 => (95, 127, 63),
            76 => (38, 76, 0),
            77 => (57, 76, 38),
            78 => (25, 51, 0),
            79 => (38, 51, 25),
            80 => (63, 255, 0),
            81 => (159, 255, 127),
            82 => (44, 178, 0),
            83 => (111, 178, 89),
            84 => (31, 127, 0),
            85 => (79, 127, 63),
            86 => (19, 76, 0),
            87 => (47, 76, 38),
            88 => (12, 51, 0),
            89 => (31, 51, 25),
            90 => (0, 255, 0),
            91 => (127, 255, 127),
            92 => (0, 178, 0),
            93 => (89, 178, 89),
            94 => (0, 127, 0),
            95 => (63, 127, 63),
            96 => (0, 76, 0),
            97 => (38, 76, 38),
            98 => (0, 51, 0),
            99 => (25, 51, 25),
            100 => (0, 255, 63),
            101 => (127, 255, 159),
            102 => (0, 178, 44),
            103 => (89, 178, 111),
            104 => (0, 127, 31),
            105 => (63, 127, 79),
            106 => (0, 76, 19),
            107 => (38, 76, 47),
            108 => (0, 51, 12),
            109 => (25, 51, 31),
            110 => (0, 255, 127),
            111 => (127, 255, 191),
            112 => (0, 178, 89),
            113 => (89, 178, 133),
            114 => (0, 127, 63),
            115 => (63, 127, 95),
            116 => (0, 76, 38),
            117 => (38, 76, 57),
            118 => (0, 51, 25),
            119 => (25, 51, 38),
            120 => (0, 255, 191),
            121 => (127, 255, 223),
            122 => (0, 178, 133),
            123 => (89, 178, 156),
            124 => (0, 127, 95),
            125 => (63, 127, 111),
            126 => (0, 76, 57),
            127 => (38, 76, 66),
            128 => (0, 51, 38),
            129 => (25, 51, 44),
            130 => (0, 255, 255),
            131 => (127, 255, 255),
            132 => (0, 178, 178),
            133 => (89, 178, 178),
            134 => (0, 127, 127),
            135 => (63, 127, 127),
            136 => (0, 76, 76),
            137 => (38, 76, 76),
            138 => (0, 51, 51),
            139 => (25, 51, 51),
            140 => (0, 191, 255),
            141 => (127, 223, 255),
            142 => (0, 133, 178),
            143 => (89, 156, 178),
            144 => (0, 95, 127),
            145 => (63, 111, 127),
            146 => (0, 57, 76),
            147 => (38, 66, 76),
            148 => (0, 38, 51),
            149 => (25, 44, 51),
            150 => (0, 127, 255),
            151 => (127, 191, 255),
            152 => (0, 89, 178),
            153 => (89, 133, 178),
            154 => (0, 63, 127),
            155 => (63, 95, 127),
            156 => (0, 38, 76),
            157 => (38, 57, 76),
            158 => (0, 25, 51),
            159 => (25, 38, 51),
            160 => (0, 63, 255),
            161 => (127, 159, 255),
            162 => (0, 44, 178),
            163 => (89, 111, 178),
            164 => (0, 31, 127),
            165 => (63, 79, 127),
            166 => (0, 19, 76),
            167 => (38, 47, 76),
            168 => (0, 12, 51),
            169 => (25, 31, 51),
            170 => (0, 0, 255),
            171 => (127, 127, 255),
            172 => (0, 0, 178),
            173 => (89, 89, 178),
            174 => (0, 0, 127),
            175 => (63, 63, 127),
            176 => (0, 0, 76),
            177 => (38, 38, 76),
            178 => (0, 0, 51),
            179 => (25, 25, 51),
            180 => (63, 0, 255),
            181 => (159, 127, 255),
            182 => (44, 0, 178),
            183 => (111, 89, 178),
            184 => (31, 0, 127),
            185 => (79, 63, 127),
            186 => (19, 0, 76),
            187 => (47, 38, 76),
            188 => (12, 0, 51),
            189 => (31, 25, 51),
            190 => (127, 0, 255),
            191 => (191, 127, 255),
            192 => (89, 0, 178),
            193 => (133, 89, 178),
            194 => (63, 0, 127),
            195 => (95, 63, 127),
            196 => (38, 0, 76),
            197 => (57, 38, 76),
            198 => (25, 0, 51),
            199 => (38, 25, 51),
            200 => (191, 0, 255),
            201 => (223, 127, 255),
            202 => (133, 0, 178),
            203 => (156, 89, 178),
            204 => (95, 0, 127),
            205 => (111, 63, 127),
            206 => (57, 0, 76),
            207 => (66, 38, 76),
            208 => (38, 0, 51),
            209 => (44, 25, 51),
            210 => (255, 0, 255),
            211 => (255, 127, 255),
            212 => (178, 0, 178),
            213 => (178, 89, 178),
            214 => (127, 0, 127),
            215 => (127, 63, 127),
            216 => (76, 0, 76),
            217 => (76, 38, 76),
            218 => (51, 0, 51),
            219 => (51, 25, 51),
            220 => (255, 0, 191),
            221 => (255, 127, 223),
            222 => (178, 0, 133),
            223 => (178, 89, 156),
            224 => (127, 0, 95),
            225 => (127, 63, 111),
            226 => (76, 0, 57),
            227 => (76, 38, 66),
            228 => (51, 0, 38),
            229 => (51, 25, 44),
            230 => (255, 0, 127),
            231 => (255, 127, 191),
            232 => (178, 0, 89),
            233 => (178, 89, 133),
            234 => (127, 0, 63),
            235 => (127, 63, 95),
            236 => (76, 0, 38),
            237 => (76, 38, 57),
            238 => (51, 0, 25),
            239 => (51, 25, 38),
            240 => (255, 0, 63),
            241 => (255, 127, 159),
            242 => (178, 0, 44),
            243 => (178, 89, 111),
            244 => (127, 0, 31),
            245 => (127, 63, 79),
            246 => (76, 0, 19),
            247 => (76, 38, 47),
            248 => (51, 0, 12),
            249 => (51, 25, 31),
            250 => (89, 89, 89),
            251 => (132, 132, 132),
            252 => (175, 175, 175),
            253 => (218, 218, 218),
            254 => (255, 255, 255),
            255 => (255, 255, 255),
        }
    }

    /// Resolve color to RGBA, given layer context
    ///
    /// This method converts any Color variant to a concrete RGBA value.
    /// For ByLayer colors, it recursively resolves using the layer's color.
    pub fn resolve(&self, layer: Option<&Layer>) -> (u8, u8, u8, u8) {
        match self {
            Color::Index(idx) => {
                let (r, g, b) = Self::aci_to_rgb(*idx);
                (r, g, b, 255)
            }
            Color::Rgb(r, g, b) => (*r, *g, *b, 255),
            Color::Rgba(r, g, b, a) => (*r, *g, *b, *a),
            Color::ByLayer => {
                if let Some(layer) = layer {
                    layer.color.resolve(None)
                } else {
                    // Default to white when no layer context is available
                    (255, 255, 255, 255)
                }
            }
            Color::ByBlock => {
                // Block color resolution handled at insertion time
                // Default to white for now
                (255, 255, 255, 255)
            }
        }
    }

    /// Resolve color to RGBA with background awareness
    ///
    /// This method is similar to resolve() but takes background color into account
    /// for color index 7, which is context-dependent in AutoCAD.
    ///
    /// # Arguments
    /// * `layer` - Optional layer context for ByLayer color resolution
    /// * `background_is_dark` - Whether the background is dark (luminance < 0.5)
    ///
    /// # Returns
    /// RGBA tuple (r, g, b, a) where each component is 0-255
    pub fn resolve_with_background(
        &self,
        layer: Option<&Layer>,
        background_is_dark: bool,
    ) -> (u8, u8, u8, u8) {
        match self {
            Color::Index(0) => {
                // Color index 0 (ByBlock) is context-dependent:
                // - White on dark backgrounds
                // - Black on light backgrounds
                if background_is_dark {
                    (255, 255, 255, 255) // White
                } else {
                    (0, 0, 0, 255) // Black
                }
            }
            Color::Index(6) => {
                // Color index 6 is magenta - render as actual magenta color
                let (r, g, b) = Self::aci_to_rgb(6);
                (r, g, b, 255)
            }
            Color::Index(7) => {
                // Color index 7 is also context-dependent:
                // - White on dark backgrounds
                // - Black on light backgrounds
                if background_is_dark {
                    (255, 255, 255, 255) // White
                } else {
                    (0, 0, 0, 255) // Black
                }
            }
            Color::Index(idx) => {
                let (r, g, b) = Self::aci_to_rgb(*idx);
                (r, g, b, 255)
            }
            Color::Rgb(r, g, b) => (*r, *g, *b, 255),
            Color::Rgba(r, g, b, a) => (*r, *g, *b, *a),
            Color::ByLayer => {
                if let Some(layer) = layer {
                    layer
                        .color
                        .resolve_with_background(None, background_is_dark)
                } else {
                    // Default based on background
                    if background_is_dark {
                        (255, 255, 255, 255) // White on dark
                    } else {
                        (0, 0, 0, 255) // Black on light
                    }
                }
            }
            Color::ByBlock => {
                // ByBlock should behave like ByLayer when not in a block context
                // In block context, it inherits from the INSERT entity's color
                // For now, treat it like color index 7 (auto white/black)
                if background_is_dark {
                    (255, 255, 255, 255) // White on dark
                } else {
                    (0, 0, 0, 255) // Black on light
                }
            }
        }
    }

    /// Check if this is a ByLayer color
    pub fn is_by_layer(&self) -> bool {
        matches!(self, Color::ByLayer)
    }

    /// Check if this is a ByBlock color
    pub fn is_by_block(&self) -> bool {
        matches!(self, Color::ByBlock)
    }
}

impl Default for Color {
    fn default() -> Self {
        Color::ByLayer
    }
}

impl From<dxf::Color> for Color {
    fn from(color: dxf::Color) -> Self {
        if color.is_by_layer() {
            Color::ByLayer
        } else if color.is_by_block() {
            Color::ByBlock
        } else {
            // Try to get the color index
            let index = color.index().unwrap_or(7); // Default to white (7) if no index
            Color::Index(index as u8)
        }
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
            color: Color::ByLayer,
            width: 1.0,
            line_type: LineType::Solid,
        }
    }
}

/// Line type enumeration
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    pub line_type: LineType,
    pub line_weight: f32,
    pub transparency: u8, // 0 = opaque, 255 = fully transparent
    pub printable: bool,  // Whether the layer should be printed
}

impl Layer {
    pub fn new(name: String) -> Self {
        Self {
            name,
            visible: true,
            locked: false,
            color: Color::Index(7), // Default to white/black (ACI 7 - context dependent)
            line_type: LineType::Solid,
            line_weight: 1.0,
            transparency: 0, // Opaque by default
            printable: true, // Printable by default
        }
    }

    /// Create a new layer with a specific color
    pub fn with_color(name: String, color: Color) -> Self {
        Self {
            name,
            visible: true,
            locked: false,
            color,
            line_type: LineType::Solid,
            line_weight: 1.0,
            transparency: 0,
            printable: true,
        }
    }

    /// Get the resolved RGB color for this layer
    pub fn get_rgb_color(&self) -> (u8, u8, u8, u8) {
        self.color.resolve(None)
    }

    /// Get the resolved RGBA color with transparency applied
    pub fn get_rgba_color(&self) -> (u8, u8, u8, u8) {
        let (r, g, b, _) = self.color.resolve(None);
        let alpha = 255 - self.transparency; // Convert transparency to alpha
        (r, g, b, alpha)
    }

    /// Update layer color
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }
    
    /// Update layer line type
    pub fn set_line_type(&mut self, line_type: LineType) {
        self.line_type = line_type;
    }
    
    /// Update layer line weight
    pub fn set_line_weight(&mut self, line_weight: f32) {
        self.line_weight = line_weight.max(0.0); // Ensure non-negative
    }
    
    /// Update layer transparency (0 = opaque, 255 = fully transparent)
    pub fn set_transparency(&mut self, transparency: u8) {
        self.transparency = transparency;
    }
    
    /// Update layer printable flag
    pub fn set_printable(&mut self, printable: bool) {
        self.printable = printable;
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
        let bounds_width = (max_point.x - min_point.x).abs();
        let bounds_height = (max_point.y - min_point.y).abs();
        let bounds_center = Point2D::new(
            (min_point.x + max_point.x) * 0.5,
            (min_point.y + max_point.y) * 0.5,
        );

        // Log bounds information for debugging
        #[cfg(target_arch = "wasm32")]
        web_sys::console::log_1(&format!(
            "fit_to_bounds: bounds=({:.2}, {:.2}) to ({:.2}, {:.2}), size=({:.2} x {:.2}), viewport=({:.0} x {:.0})",
            min_point.x, min_point.y, max_point.x, max_point.y,
            bounds_width, bounds_height, viewport_width, viewport_height
        ).into());

        // Avoid division by zero if the bounds have no area
        if bounds_width < 1e-6 || bounds_height < 1e-6 {
            self.scale = 1.0;
            self.translation = Point2D::new(-bounds_center.x, -bounds_center.y);
            self.rotation = 0.0;
            
            #[cfg(target_arch = "wasm32")]
            web_sys::console::warn_1(&"Bounds too small, using default scale=1.0".into());
            return;
        }

        // Add 10% margin around content (reduced from 20% for better fit)
        let margin_factor = 1.1;
        let content_width = bounds_width * margin_factor;
        let content_height = bounds_height * margin_factor;

        // Calculate scale to fit content in viewport
        // Scale represents pixels per world unit
        let scale_x = viewport_width / content_width;
        let scale_y = viewport_height / content_height;

        // Use the smaller scale to ensure everything fits
        self.scale = scale_x.min(scale_y);

        // Clamp scale to reasonable values
        // For very large drawings (e.g., 10000 units), scale might be 0.08 (800px / 10000 units)
        // This is valid! Don't clamp too aggressively
        self.scale = self.scale.clamp(0.0001, 10000.0);

        // Center the view on the center of the bounds
        self.translation = Point2D::new(-bounds_center.x, -bounds_center.y);
        self.rotation = 0.0;

        #[cfg(target_arch = "wasm32")]
        web_sys::console::log_1(&format!(
            "fit_to_bounds result: scale={:.6}, translation=({:.2}, {:.2})",
            self.scale, self.translation.x, self.translation.y
        ).into());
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
