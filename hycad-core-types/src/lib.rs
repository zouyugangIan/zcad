use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub mod collab_protocol;
pub mod error;
pub mod font_mapper;
pub mod geometry;
pub mod geometry_store;
pub mod layer_index;
pub mod linetype;
pub mod rkyv_codec;

pub use error::*;
pub use font_mapper::*;
pub use geometry::*;
pub use geometry_store::{AlignedBytes, GeometryStore, GeometryStoreView};
pub use layer_index::*;
pub use linetype::*;

// Re-export commonly used types
pub use geometry::{
    ArrowType, BlockDefinition, DimensionStyle, DimensionStyleTable, DimensionType,
    HatchBoundaryPath, HatchEdge, HatchPatternType,
};

/// Unique identifier for entities in the CAD system
pub type EntityId = Uuid;

/// 2D point representation
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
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
#[derive(
    Debug,
    Clone,
    PartialEq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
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
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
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
#[derive(
    Debug,
    Clone,
    PartialEq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct LineStyle {
    pub color: Color,
    /// Lineweight value (use `lineweight` field for new code)
    /// Kept for backward compatibility - represents resolved width in mm
    pub width: f32,
    pub line_type: LineType,
    /// Lineweight with full AutoCAD support (ByLayer, ByBlock, Default, or specific value)
    #[serde(default)]
    pub lineweight: Lineweight,
    /// Original linetype name from DXF (e.g., "CENTER", "HIDDEN", "PHANTOM")
    /// Used for accurate linetype rendering when line_type enum is insufficient
    #[serde(default)]
    pub linetype_name: Option<String>,
}

impl Default for LineStyle {
    fn default() -> Self {
        Self {
            color: Color::ByLayer,
            width: 0.25, // Default lineweight in mm
            line_type: LineType::Solid,
            lineweight: Lineweight::ByLayer,
            linetype_name: None,
        }
    }
}

impl LineStyle {
    /// Create a new LineStyle with specific lineweight
    pub fn with_lineweight(mut self, lineweight: Lineweight) -> Self {
        self.lineweight = lineweight;
        // Also update width for backward compatibility
        if let Some(mm) = lineweight.to_millimeters() {
            self.width = mm;
        }
        self
    }

    /// Get the effective width in millimeters
    /// For ByLayer/ByBlock/Default, returns the stored width value
    pub fn effective_width(&self) -> f32 {
        self.lineweight.to_millimeters().unwrap_or(self.width)
    }
}

/// Line type enumeration
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum LineType {
    Solid,
    Dashed,
    Dotted,
    DashDot,
}

/// Lineweight representation supporting AutoCAD lineweight model
///
/// AutoCAD uses 24 standard lineweight values from 0.00mm to 2.11mm,
/// plus special values for ByLayer, ByBlock, and Default inheritance.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum Lineweight {
    /// Use the lineweight of the layer this entity belongs to
    ByLayer,
    /// Use the lineweight of the block this entity is inserted in
    ByBlock,
    /// Use the system default lineweight
    Default,
    /// Specific lineweight value in millimeters
    Millimeters(f32),
}

impl Lineweight {
    /// AutoCAD standard lineweight values (24 values in millimeters)
    pub const STANDARD_VALUES: [f32; 24] = [
        0.00, 0.05, 0.09, 0.13, 0.15, 0.18, 0.20, 0.25, 0.30, 0.35, 0.40, 0.50, 0.53, 0.60, 0.70,
        0.80, 0.90, 1.00, 1.06, 1.20, 1.40, 1.58, 2.00, 2.11,
    ];

    /// DXF lineweight enum value to Lineweight conversion
    ///
    /// DXF group code 370 uses these values:
    /// - -3: Default
    /// - -2: ByBlock
    /// - -1: ByLayer
    /// - 0-211: Lineweight in 1/100 mm
    pub fn from_dxf_enum(value: i16) -> Self {
        match value {
            -3 => Lineweight::Default,
            -2 => Lineweight::ByBlock,
            -1 => Lineweight::ByLayer,
            0 => Lineweight::Millimeters(0.00),
            5 => Lineweight::Millimeters(0.05),
            9 => Lineweight::Millimeters(0.09),
            13 => Lineweight::Millimeters(0.13),
            15 => Lineweight::Millimeters(0.15),
            18 => Lineweight::Millimeters(0.18),
            20 => Lineweight::Millimeters(0.20),
            25 => Lineweight::Millimeters(0.25),
            30 => Lineweight::Millimeters(0.30),
            35 => Lineweight::Millimeters(0.35),
            40 => Lineweight::Millimeters(0.40),
            50 => Lineweight::Millimeters(0.50),
            53 => Lineweight::Millimeters(0.53),
            60 => Lineweight::Millimeters(0.60),
            70 => Lineweight::Millimeters(0.70),
            80 => Lineweight::Millimeters(0.80),
            90 => Lineweight::Millimeters(0.90),
            100 => Lineweight::Millimeters(1.00),
            106 => Lineweight::Millimeters(1.06),
            120 => Lineweight::Millimeters(1.20),
            140 => Lineweight::Millimeters(1.40),
            158 => Lineweight::Millimeters(1.58),
            200 => Lineweight::Millimeters(2.00),
            211 => Lineweight::Millimeters(2.11),
            // For non-standard values, convert directly (value is in 1/100 mm)
            v if v > 0 => Lineweight::Millimeters(v as f32 / 100.0),
            _ => Lineweight::Default,
        }
    }

    /// Convert from dxf-rs library LineWeight raw value
    ///
    /// dxf-rs uses its own conventions that differ from DXF standard:
    /// - dxf-rs: -1=ByBlock, -2=ByLayer (swapped from DXF standard!)
    /// - DXF standard: -1=ByLayer, -2=ByBlock, -3=Default
    ///
    /// When DXF file doesn't have lineweight info, dxf-rs returns -3 as default.
    /// We map -3 to ByBlock to match AutoCAD's default layer lineweight behavior.
    ///
    /// Values:
    /// - -3: ByBlock (dxf-rs default when no lineweight in file)
    /// - -2: ByLayer (dxf-rs convention)
    /// - -1: ByBlock (dxf-rs convention)
    /// - 0: 0.00mm lineweight (hairline)
    /// - >0: Lineweight in 1/100 mm
    pub fn from_dxf_rs_raw(value: i16) -> Self {
        match value {
            -3 => Lineweight::ByBlock, // dxf-rs default -> ByBlock (AutoCAD default)
            -2 => Lineweight::ByLayer, // dxf-rs ByLayer
            -1 => Lineweight::ByBlock, // dxf-rs ByBlock
            0 => Lineweight::Millimeters(0.00), // 0.00mm (hairline)
            5 => Lineweight::Millimeters(0.05),
            9 => Lineweight::Millimeters(0.09),
            13 => Lineweight::Millimeters(0.13),
            15 => Lineweight::Millimeters(0.15),
            18 => Lineweight::Millimeters(0.18),
            20 => Lineweight::Millimeters(0.20),
            25 => Lineweight::Millimeters(0.25),
            30 => Lineweight::Millimeters(0.30),
            35 => Lineweight::Millimeters(0.35),
            40 => Lineweight::Millimeters(0.40),
            50 => Lineweight::Millimeters(0.50),
            53 => Lineweight::Millimeters(0.53),
            60 => Lineweight::Millimeters(0.60),
            70 => Lineweight::Millimeters(0.70),
            80 => Lineweight::Millimeters(0.80),
            90 => Lineweight::Millimeters(0.90),
            100 => Lineweight::Millimeters(1.00),
            106 => Lineweight::Millimeters(1.06),
            120 => Lineweight::Millimeters(1.20),
            140 => Lineweight::Millimeters(1.40),
            158 => Lineweight::Millimeters(1.58),
            200 => Lineweight::Millimeters(2.00),
            211 => Lineweight::Millimeters(2.11),
            // For non-standard positive values, convert directly (value is in 1/100 mm)
            v if v > 0 => Lineweight::Millimeters(v as f32 / 100.0),
            _ => Lineweight::ByBlock, // Unknown values default to ByBlock
        }
    }

    /// Convert Lineweight to DXF enum value
    pub fn to_dxf_enum(&self) -> i16 {
        match self {
            Lineweight::Default => -3,
            Lineweight::ByBlock => -2,
            Lineweight::ByLayer => -1,
            Lineweight::Millimeters(mm) => {
                // Convert mm to 1/100 mm and find nearest standard value
                let scaled = (*mm * 100.0).round() as i16;
                scaled.max(0).min(211)
            }
        }
    }

    /// Get the millimeter value if this is a concrete lineweight
    /// Returns None for ByLayer, ByBlock, and Default (need context to resolve)
    pub fn to_millimeters(&self) -> Option<f32> {
        match self {
            Lineweight::Millimeters(mm) => Some(*mm),
            _ => None,
        }
    }

    /// Check if this lineweight needs resolution (ByLayer, ByBlock, or Default)
    pub fn needs_resolution(&self) -> bool {
        !matches!(self, Lineweight::Millimeters(_))
    }

    /// Get the nearest standard lineweight value
    pub fn nearest_standard(mm: f32) -> f32 {
        Self::STANDARD_VALUES
            .iter()
            .min_by(|a, b| {
                ((*a - mm).abs())
                    .partial_cmp(&((*b - mm).abs()))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .copied()
            .unwrap_or(0.25)
    }

    /// Format lineweight for display
    pub fn format_display(&self) -> String {
        match self {
            Lineweight::ByLayer => "ByLayer".to_string(),
            Lineweight::ByBlock => "ByBlock".to_string(),
            Lineweight::Default => "Default".to_string(),
            Lineweight::Millimeters(mm) => format!("{:.2} mm", mm),
        }
    }
}

impl Default for Lineweight {
    fn default() -> Self {
        Lineweight::ByLayer
    }
}

impl std::fmt::Display for Lineweight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.format_display())
    }
}

/// Text script hint used for language-aware fallback chains.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum TextScript {
    Latin,
    Cjk,
    Symbol,
}

/// MTEXT drawing direction (DXF group 72).
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum TextFlowDirection {
    LeftToRight,
    TopToBottom,
    ByStyle,
}

/// A resolved inline formatting run inside an MTEXT entity.
///
/// MTEXT control codes are scoped by `{...}` groups.  Keeping those scopes as
/// structured runs prevents formatting syntax from leaking into the displayed
/// text and lets the renderer apply font/height/color changes without exploding
/// one MTEXT entity into independently selectable text objects.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct TextInlineRun {
    pub content: String,
    pub font_family: Option<String>,
    pub font_weight: Option<u16>,
    pub italic: Option<bool>,
    pub width_factor: Option<f32>,
    pub oblique_angle_deg: Option<f32>,
    /// MTEXT \T advance multiplier, where 1 is normal spacing.
    pub tracking: Option<f32>,
    /// Height relative to the MTEXT entity's base height.
    pub height_scale: f32,
    pub color: Option<Color>,
    pub underline: bool,
    pub overline: bool,
    pub strikethrough: bool,
}

impl Default for TextInlineRun {
    fn default() -> Self {
        Self {
            content: String::new(),
            font_family: None,
            font_weight: None,
            italic: None,
            width_factor: None,
            oblique_angle_deg: None,
            tracking: None,
            height_scale: 1.0,
            color: None,
            underline: false,
            overline: false,
            strikethrough: false,
        }
    }
}

/// Text style properties for modern font rendering
#[derive(
    Debug,
    Clone,
    PartialEq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct TextStyle {
    /// Source font name/file when available, otherwise the mapped family.
    pub font_family: String,
    /// Ordered fallback chain for multi-script rendering
    pub fallback_chain: Vec<String>,
    /// Font weight (100-900)
    pub font_weight: u16,
    /// Italic style
    pub italic: bool,
    /// Width factor (AutoCAD style), where 1.0 is normal width.
    pub width_factor: f32,
    /// Oblique angle in degrees.
    pub oblique_angle_deg: f32,
    /// Additional tracking between glyphs (em-like scalar).
    pub tracking: f32,
    /// Line spacing multiplier for multi-line text.
    pub line_spacing_factor: f32,
    /// Whether this run originated from MTEXT.
    pub is_mtext: bool,
    /// MTEXT wrap width (group 41), or endpoint distance for FIT/ALIGNED TEXT.
    pub reference_width: Option<f32>,
    /// MTEXT reference height in drawing units (DXF group 43).
    pub reference_height: Option<f32>,
    /// MTEXT drawing direction (DXF group 72).
    pub drawing_direction: Option<TextFlowDirection>,
    /// Original CAD text style name when available.
    pub style_name: Option<String>,
    /// Script hint for language-aware fallback.
    pub script_hint: Option<TextScript>,
    /// Whether the original style maps to SHX-like vector text.
    pub is_shx: bool,
    /// Text alignment
    pub alignment: TextAlignment,
    /// Vertical alignment
    pub vertical_alignment: VerticalAlignment,
    /// Resolved MTEXT inline runs. Empty for plain TEXT and unformatted MTEXT.
    #[serde(default)]
    pub inline_runs: Vec<TextInlineRun>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_family: CAD_LATIN_FONT_FAMILY.to_string(),
            fallback_chain: vec![
                CAD_CJK_FONT_FAMILY.to_string(),
                CAD_SYMBOL_FONT_FAMILY.to_string(),
            ],
            font_weight: 400,
            italic: false,
            width_factor: 1.0,
            oblique_angle_deg: 0.0,
            tracking: 0.0,
            line_spacing_factor: 1.0,
            is_mtext: false,
            reference_width: None,
            reference_height: None,
            drawing_direction: Some(TextFlowDirection::LeftToRight),
            style_name: None,
            // Content-aware run splitting decides the actual script. Keeping
            // this unset prevents a default Latin hint from masking CJK text.
            script_hint: None,
            is_shx: false,
            alignment: TextAlignment::Left,
            vertical_alignment: VerticalAlignment::Baseline,
            inline_runs: Vec::new(),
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

    /// Keep the requested face separate from the ordered bundled substitutes.
    pub fn with_source_font(mut self, source: &str) -> Self {
        if !source.trim().is_empty() && source != self.font_family {
            self.fallback_chain.retain(|family| family != source);
            self.fallback_chain.insert(
                0,
                std::mem::replace(&mut self.font_family, source.to_owned()),
            );
        }
        self
    }

    pub fn with_weight(mut self, weight: u16) -> Self {
        self.font_weight = weight.clamp(100, 900);
        self
    }

    pub fn with_italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    pub fn with_width_factor(mut self, width_factor: f32) -> Self {
        if width_factor.is_finite() && width_factor > 0.0 {
            self.width_factor = width_factor.clamp(0.01, 100.0);
        }
        self
    }

    pub fn with_oblique_angle(mut self, oblique_angle_deg: f32) -> Self {
        if oblique_angle_deg.is_finite() {
            self.oblique_angle_deg = oblique_angle_deg.clamp(-85.0, 85.0);
        }
        self
    }

    pub fn with_tracking(mut self, tracking: f32) -> Self {
        if tracking.is_finite() {
            self.tracking = tracking.clamp(-2.0, 5.0);
        }
        self
    }

    pub fn with_line_spacing_factor(mut self, line_spacing_factor: f32) -> Self {
        if line_spacing_factor.is_finite() {
            self.line_spacing_factor = line_spacing_factor.clamp(0.25, 4.0);
        }
        self
    }

    pub fn with_mtext(mut self, is_mtext: bool) -> Self {
        self.is_mtext = is_mtext;
        self
    }

    pub fn with_reference_width(mut self, reference_width: Option<f32>) -> Self {
        self.reference_width = reference_width.filter(|value| value.is_finite() && *value > 0.0);
        self
    }

    pub fn with_reference_height(mut self, reference_height: Option<f32>) -> Self {
        self.reference_height = reference_height.filter(|value| value.is_finite() && *value > 0.0);
        self
    }

    pub fn with_drawing_direction(mut self, drawing_direction: Option<TextFlowDirection>) -> Self {
        self.drawing_direction = drawing_direction;
        self
    }

    pub fn with_style_name(mut self, style_name: Option<String>) -> Self {
        self.style_name = style_name;
        self
    }

    pub fn with_script_hint(mut self, script_hint: Option<TextScript>) -> Self {
        self.script_hint = script_hint;
        self
    }

    pub fn with_shx(mut self, is_shx: bool) -> Self {
        self.is_shx = is_shx;
        self
    }

    pub fn with_fallback_chain(mut self, fallback_chain: Vec<String>) -> Self {
        self.fallback_chain = fallback_chain;
        self
    }

    pub fn with_alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    pub fn with_vertical_alignment(mut self, vertical_alignment: VerticalAlignment) -> Self {
        self.vertical_alignment = vertical_alignment;
        self
    }

    pub fn inline_matches(&self, content: &str) -> bool {
        !self.inline_runs.is_empty()
            && self
                .inline_runs
                .iter()
                .flat_map(|run| run.content.bytes())
                .eq(content.bytes())
    }

    pub fn with_inline_runs(mut self, inline_runs: Vec<TextInlineRun>) -> Self {
        self.inline_runs = inline_runs;
        self
    }
}

/// Text horizontal alignment
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum TextAlignment {
    Left,
    Center,
    Right,
    Aligned,
    Middle,
    Fit,
}

/// Text vertical alignment
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum VerticalAlignment {
    Top,
    Middle,
    Baseline,
    Bottom,
}

/// Layer information
/// Layer information
#[derive(
    Debug,
    Clone,
    PartialEq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub color: Color,
    pub line_type: LineType,
    /// Original linetype name from DXF (e.g., "CENTER", "HIDDEN", "PHANTOM")
    /// Used for accurate linetype rendering when line_type enum is insufficient
    #[serde(default)]
    pub linetype_name: Option<String>,
    /// Historical line weight field (kept for backward compatibility)
    pub line_weight: f32,
    /// Lineweight with full AutoCAD support
    #[serde(default)]
    pub lineweight: Lineweight,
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
            linetype_name: None,
            line_weight: 0.25, // Default lineweight in mm
            lineweight: Lineweight::Millimeters(0.25),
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
            linetype_name: None,
            line_weight: 0.25,
            lineweight: Lineweight::Millimeters(0.25),
            transparency: 0,
            printable: true,
        }
    }

    /// Set the linetype name for this layer
    pub fn with_linetype_name(mut self, linetype_name: Option<String>) -> Self {
        self.linetype_name = linetype_name;
        self
    }

    /// Create a new layer with a specific lineweight
    pub fn with_lineweight(mut self, lineweight: Lineweight) -> Self {
        self.lineweight = lineweight;
        if let Some(mm) = lineweight.to_millimeters() {
            self.line_weight = mm;
        }
        self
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

    /// Update layer line weight (compat method, use set_lineweight for new code)
    pub fn set_line_weight(&mut self, line_weight: f32) {
        self.line_weight = line_weight.max(0.0);
        self.lineweight = Lineweight::Millimeters(line_weight.max(0.0));
    }

    /// Update layer lineweight
    pub fn set_lineweight(&mut self, lineweight: Lineweight) {
        self.lineweight = lineweight;
        if let Some(mm) = lineweight.to_millimeters() {
            self.line_weight = mm;
        }
    }

    /// Get the effective lineweight in millimeters
    pub fn effective_lineweight(&self) -> f32 {
        self.lineweight.to_millimeters().unwrap_or(self.line_weight)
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
#[derive(
    Debug,
    Clone,
    PartialEq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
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
    ///
    /// Scale range is very wide (1e-8 to 1e8) to support:
    /// - Large drawings (e.g., city maps with millions of units)
    /// - Extreme zoom-in for precision work
    /// - AutoCAD-like behavior where zoom limits are very generous
    pub fn zoom(&mut self, factor: f64) {
        self.scale *= factor;
        // Wide scale range for CAD applications (like AutoCAD)
        // 1e-8 allows viewing drawings up to 100 million units wide
        // 1e8 allows zooming in to see 0.00000001 unit details
        self.scale = self.scale.clamp(1e-8, 1e8);
    }

    /// Zoom around a world-space anchor point.
    ///
    /// The anchor is kept at the same screen position after zooming,
    /// which matches CAD-style wheel zoom behavior.
    pub fn zoom_at_point(&mut self, factor: f64, point: Point2D) {
        let old_scale = self.scale;
        let proposed_scale = old_scale * factor;

        // Ignore invalid zoom factors to avoid corrupting view state.
        if !proposed_scale.is_finite() || proposed_scale <= 0.0 {
            return;
        }

        let new_scale = proposed_scale.clamp(1e-8, 1e8);
        if (new_scale - old_scale).abs() <= f64::EPSILON {
            return;
        }

        // Keep (rotated_point + translation) * scale invariant.
        let cos_r = self.rotation.cos();
        let sin_r = self.rotation.sin();
        let rot_x = point.x * cos_r - point.y * sin_r;
        let rot_y = point.x * sin_r + point.y * cos_r;

        let old_view_x = rot_x + self.translation.x;
        let old_view_y = rot_y + self.translation.y;

        let scale_ratio = old_scale / new_scale;
        self.translation.x = old_view_x * scale_ratio - rot_x;
        self.translation.y = old_view_y * scale_ratio - rot_y;
        self.scale = new_scale;
    }

    /// Set aspect ratio for the view
    pub fn set_aspect_ratio(&mut self, _aspect_ratio: f64) {
        // Implementation depends on specific requirements
        // For now, this is a placeholder
    }

    /// Convert screen coordinates to world coordinates
    ///
    /// Renderer transform chain (from renderer.rs to_matrix):
    /// P_clip = Projection * Translation_matrix * Rotation_matrix * P_world
    ///
    /// Where:
    /// - Projection is orthographic with half_width = viewport_width / scale / 2
    /// - Translation_matrix translates by (translation.x, translation.y)
    /// - Rotation_matrix rotates by rotation angle (usually 0)
    ///
    /// Inverse: P_world = Rotation^-1 * Translation^-1 * Projection^-1 * P_clip
    pub fn screen_to_world(
        &self,
        screen_x: f64,
        screen_y: f64,
        viewport_width: f64,
        viewport_height: f64,
    ) -> Point2D {
        // Step 1: Screen → NDC
        let ndc_x = (screen_x / viewport_width) * 2.0 - 1.0;
        let ndc_y = 1.0 - (screen_y / viewport_height) * 2.0; // Flip Y (screen Y down, world Y up)

        // Step 2: NDC → View (inverse projection)
        // Projection maps [-half_width, half_width] to [-1, 1]
        let half_width = viewport_width / self.scale / 2.0;
        let half_height = viewport_height / self.scale / 2.0;

        let view_x = ndc_x * half_width;
        let view_y = ndc_y * half_height;

        // Step 3: View → World (inverse translation, then inverse rotation)
        // Translation matrix adds translation, so inverse subtracts
        // Rotation is usually 0, but handle it properly
        let cos_r = self.rotation.cos();
        let sin_r = self.rotation.sin();

        // First undo translation
        let tx = view_x - self.translation.x;
        let ty = view_y - self.translation.y;

        // Then undo rotation (rotate by -rotation)
        let world_x = tx * cos_r + ty * sin_r;
        let world_y = -tx * sin_r + ty * cos_r;

        Point2D::new(world_x, world_y)
    }

    /// Convert world coordinates to screen coordinates
    ///
    /// Renderer transform chain:
    /// P_clip = Projection * Translation_matrix * Rotation_matrix * P_world
    pub fn world_to_screen(
        &self,
        world_point: Point2D,
        viewport_width: f64,
        viewport_height: f64,
    ) -> (f64, f64) {
        // Step 1: Apply rotation
        let cos_r = self.rotation.cos();
        let sin_r = self.rotation.sin();
        let rot_x = world_point.x * cos_r - world_point.y * sin_r;
        let rot_y = world_point.x * sin_r + world_point.y * cos_r;

        // Step 2: Apply translation
        let view_x = rot_x + self.translation.x;
        let view_y = rot_y + self.translation.y;

        // Step 3: Apply projection (view → NDC)
        let half_width = viewport_width / self.scale / 2.0;
        let half_height = viewport_height / self.scale / 2.0;

        let ndc_x = view_x / half_width;
        let ndc_y = view_y / half_height;

        // Step 4: NDC → Screen
        let screen_x = (ndc_x + 1.0) * viewport_width * 0.5;
        let screen_y = (1.0 - ndc_y) * viewport_height * 0.5; // Flip Y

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
        // This is valid! Use wide range like AutoCAD
        self.scale = self.scale.clamp(1e-8, 1e8);

        // Center the view on the center of the bounds
        self.translation = Point2D::new(-bounds_center.x, -bounds_center.y);
        self.rotation = 0.0;

        #[cfg(target_arch = "wasm32")]
        web_sys::console::log_1(
            &format!(
                "fit_to_bounds result: scale={:.6}, translation=({:.2}, {:.2})",
                self.scale, self.translation.x, self.translation.y
            )
            .into(),
        );
    }
}

/// Scene containing geometry and view state
#[derive(
    Debug, Clone, Serialize, Deserialize, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,
)]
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

    /// Get immutable reference to geometry (zero-copy)
    pub fn geometry(&self) -> &GeometryData {
        &self.geometry
    }

    /// Get mutable reference to geometry (zero-copy)
    pub fn geometry_mut(&mut self) -> &mut GeometryData {
        &mut self.geometry
    }

    /// Toggle layer visibility in-place (zero-copy operation)
    /// Returns the new visibility state, or None if layer not found
    pub fn toggle_layer_visibility(&mut self, layer_name: &str) -> Option<bool> {
        if let Some(layer) = self.geometry.layers.get_mut(layer_name) {
            layer.visible = !layer.visible;
            Some(layer.visible)
        } else {
            None
        }
    }

    /// Set layer visibility in-place (zero-copy operation)
    pub fn set_layer_visibility(&mut self, layer_name: &str, visible: bool) -> bool {
        if let Some(layer) = self.geometry.layers.get_mut(layer_name) {
            layer.visible = visible;
            true
        } else {
            false
        }
    }

    /// Toggle layer lock in-place (zero-copy operation)
    pub fn toggle_layer_lock(&mut self, layer_name: &str) -> Option<bool> {
        if let Some(layer) = self.geometry.layers.get_mut(layer_name) {
            layer.locked = !layer.locked;
            Some(layer.locked)
        } else {
            None
        }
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

#[cfg(test)]
mod view_transform_tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64, epsilon: f64) {
        assert!(
            (actual - expected).abs() <= epsilon,
            "expected {expected}, got {actual}, diff={} (eps={epsilon})",
            (actual - expected).abs()
        );
    }

    #[test]
    fn zoom_at_point_keeps_anchor_screen_position() {
        let mut transform = ViewTransform::new(Point2D::new(12.0, -7.0), 2.0, 0.0);
        let viewport_width = 1600.0;
        let viewport_height = 900.0;
        let screen_x = 530.0;
        let screen_y = 240.0;

        let anchor_world =
            transform.screen_to_world(screen_x, screen_y, viewport_width, viewport_height);
        transform.zoom_at_point(1.6, anchor_world);
        let (after_x, after_y) =
            transform.world_to_screen(anchor_world, viewport_width, viewport_height);

        assert_close(after_x, screen_x, 1e-6);
        assert_close(after_y, screen_y, 1e-6);
    }

    #[test]
    fn zoom_at_point_keeps_anchor_with_rotation() {
        let mut transform = ViewTransform::new(Point2D::new(-20.0, 15.0), 3.5, 0.35);
        let viewport_width = 1920.0;
        let viewport_height = 1080.0;
        let screen_x = 1234.0;
        let screen_y = 321.0;

        let anchor_world =
            transform.screen_to_world(screen_x, screen_y, viewport_width, viewport_height);
        transform.zoom_at_point(0.7, anchor_world);
        let (after_x, after_y) =
            transform.world_to_screen(anchor_world, viewport_width, viewport_height);

        assert_close(after_x, screen_x, 1e-6);
        assert_close(after_y, screen_y, 1e-6);
    }
}

#[cfg(test)]
mod lineweight_tests {
    use super::*;

    #[test]
    fn test_standard_lineweight_values() {
        // Verify all 24 standard values are defined
        assert_eq!(Lineweight::STANDARD_VALUES.len(), 24);
        assert_eq!(Lineweight::STANDARD_VALUES[0], 0.00);
        assert_eq!(Lineweight::STANDARD_VALUES[23], 2.11);
    }

    #[test]
    fn test_dxf_enum_special_values() {
        assert_eq!(Lineweight::from_dxf_enum(-3), Lineweight::Default);
        assert_eq!(Lineweight::from_dxf_enum(-2), Lineweight::ByBlock);
        assert_eq!(Lineweight::from_dxf_enum(-1), Lineweight::ByLayer);
    }

    #[test]
    fn test_dxf_enum_standard_values() {
        assert_eq!(Lineweight::from_dxf_enum(0), Lineweight::Millimeters(0.00));
        assert_eq!(Lineweight::from_dxf_enum(25), Lineweight::Millimeters(0.25));
        assert_eq!(
            Lineweight::from_dxf_enum(100),
            Lineweight::Millimeters(1.00)
        );
        assert_eq!(
            Lineweight::from_dxf_enum(211),
            Lineweight::Millimeters(2.11)
        );
    }

    #[test]
    fn test_to_dxf_enum_roundtrip_special() {
        assert_eq!(Lineweight::Default.to_dxf_enum(), -3);
        assert_eq!(Lineweight::ByBlock.to_dxf_enum(), -2);
        assert_eq!(Lineweight::ByLayer.to_dxf_enum(), -1);
    }

    #[test]
    fn test_to_millimeters() {
        assert_eq!(Lineweight::Millimeters(0.25).to_millimeters(), Some(0.25));
        assert_eq!(Lineweight::ByLayer.to_millimeters(), None);
        assert_eq!(Lineweight::ByBlock.to_millimeters(), None);
        assert_eq!(Lineweight::Default.to_millimeters(), None);
    }

    #[test]
    fn test_needs_resolution() {
        assert!(!Lineweight::Millimeters(0.25).needs_resolution());
        assert!(Lineweight::ByLayer.needs_resolution());
        assert!(Lineweight::ByBlock.needs_resolution());
        assert!(Lineweight::Default.needs_resolution());
    }

    #[test]
    fn test_format_display() {
        assert_eq!(Lineweight::ByLayer.format_display(), "ByLayer");
        assert_eq!(Lineweight::ByBlock.format_display(), "ByBlock");
        assert_eq!(Lineweight::Default.format_display(), "Default");
        assert_eq!(Lineweight::Millimeters(0.25).format_display(), "0.25 mm");
        assert_eq!(Lineweight::Millimeters(1.00).format_display(), "1.00 mm");
    }

    #[test]
    fn test_nearest_standard() {
        assert_eq!(Lineweight::nearest_standard(0.24), 0.25);
        assert_eq!(Lineweight::nearest_standard(0.26), 0.25);
        assert_eq!(Lineweight::nearest_standard(0.00), 0.00);
        assert_eq!(Lineweight::nearest_standard(2.11), 2.11);
    }

    #[test]
    fn test_linestyle_with_lineweight() {
        let style = LineStyle::default().with_lineweight(Lineweight::Millimeters(0.50));
        assert_eq!(style.lineweight, Lineweight::Millimeters(0.50));
        assert_eq!(style.width, 0.50);
    }

    #[test]
    fn test_linestyle_effective_width() {
        let style1 = LineStyle::default().with_lineweight(Lineweight::Millimeters(0.35));
        assert_eq!(style1.effective_width(), 0.35);

        let style2 = LineStyle {
            width: 0.50,
            lineweight: Lineweight::ByLayer,
            ..Default::default()
        };
        assert_eq!(style2.effective_width(), 0.50); // Falls back to width
    }
}

#[cfg(test)]
mod lineweight_property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        /// **Feature: lineweight-enhancement, Property 1: DXF Lineweight Conversion Round-Trip**
        /// For standard DXF enum values, converting to Lineweight and back should preserve the value
        #[test]
        fn prop_dxf_lineweight_roundtrip_standard(value in prop::sample::select(&[
            -3i16, -2, -1, 0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211
        ])) {
            let lw = Lineweight::from_dxf_enum(value);
            let back = lw.to_dxf_enum();
            prop_assert_eq!(value, back, "Round-trip failed for value {}", value);
        }

        /// **Feature: lineweight-enhancement, Property 1: DXF Lineweight Conversion Round-Trip**
        /// For any DXF enum value, the result should be a valid Lineweight
        #[test]
        fn prop_dxf_lineweight_always_valid(value in -10i16..=250i16) {
            let lw = Lineweight::from_dxf_enum(value);
            // Should always produce a valid Lineweight
            match lw {
                Lineweight::ByLayer | Lineweight::ByBlock | Lineweight::Default => {
                    // Special values are valid
                }
                Lineweight::Millimeters(mm) => {
                    // Millimeter values should be non-negative
                    prop_assert!(mm >= 0.0, "Negative lineweight: {}", mm);
                }
            }
        }

        /// **Feature: lineweight-enhancement, Property 1: DXF Lineweight Conversion Round-Trip**
        /// to_dxf_enum should always produce a value in valid range
        #[test]
        fn prop_to_dxf_enum_valid_range(mm in 0.0f32..=3.0f32) {
            let lw = Lineweight::Millimeters(mm);
            let dxf_value = lw.to_dxf_enum();
            prop_assert!(dxf_value >= 0 && dxf_value <= 211,
                "DXF value {} out of range for mm={}", dxf_value, mm);
        }
    }
}

#[cfg(test)]
mod lineweight_format_property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        /// **Feature: lineweight-enhancement, Property 6: Lineweight Format Display**
        /// For any lineweight value in millimeters, the formatted display string
        /// should correctly represent the value with 2 decimal places
        #[test]
        fn prop_lineweight_format_precision(mm in 0.0f32..=2.5f32) {
            let lw = Lineweight::Millimeters(mm);
            let formatted = lw.format_display();

            // Should end with " mm"
            prop_assert!(formatted.ends_with(" mm"),
                "Format should end with ' mm': {}", formatted);

            // Should contain the value with 2 decimal places
            let expected = format!("{:.2} mm", mm);
            prop_assert_eq!(formatted, expected,
                "Format mismatch for mm={}", mm);
        }

        /// **Feature: lineweight-enhancement, Property 6: Lineweight Format Display**
        /// Special lineweight values should format to their names
        #[test]
        fn prop_special_lineweight_format(_dummy in 0..10i32) {
            prop_assert_eq!(Lineweight::ByLayer.format_display(), "ByLayer");
            prop_assert_eq!(Lineweight::ByBlock.format_display(), "ByBlock");
            prop_assert_eq!(Lineweight::Default.format_display(), "Default");
        }
    }
}
