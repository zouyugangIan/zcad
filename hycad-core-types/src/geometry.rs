use crate::rkyv_codec::{self, RkyvCodecError, RkyvDecode, RkyvEncode};
use crate::{BoundingBox, EntityId, Layer, LineStyle, Point2D, TextStyle};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use thiserror::Error;

/// Dimension type enumeration
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum DimensionType {
    Linear,
    Aligned,
    Angular,
    Radial,
    Diameter,
    Ordinate,
    ArcLength,
}

/// Arrow type for dimension lines
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    Default,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum ArrowType {
    #[default]
    ClosedFilled,
    ClosedBlank,
    Open,
    Dot,
    ArchitecturalTick,
    Oblique,
    None,
}

/// Dimension style settings (DIMSTYLE table)
///
/// This structure contains the settings that control how dimensions are displayed.
/// It corresponds to the DIMSTYLE table in DXF files.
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
pub struct DimensionStyle {
    /// Style name
    pub name: String,

    // Arrow settings
    /// Arrow size (DIMASZ) - size of arrowheads in drawing units
    pub arrow_size: f64,
    /// Arrow type for first arrow
    pub arrow_type_1: ArrowType,
    /// Arrow type for second arrow
    pub arrow_type_2: ArrowType,
    /// Custom arrow block name for first arrow (DIMBLK1)
    pub arrow_block_1: Option<String>,
    /// Custom arrow block name for second arrow (DIMBLK2)
    pub arrow_block_2: Option<String>,

    // Text settings
    /// Text height (DIMTXT)
    pub text_height: f64,
    /// Gap between dimension line and text (DIMGAP)
    pub text_gap: f64,
    /// Text style name (DIMTXSTY)
    pub text_style: String,

    // Line settings
    /// Extension line offset from origin (DIMEXO)
    pub extension_line_offset: f64,
    /// Extension line extension beyond dimension line (DIMEXE)
    pub extension_line_extend: f64,
    /// Dimension line extension beyond extension lines (DIMDLE)
    pub dimension_line_gap: f64,

    // Unit settings
    /// Number of decimal places (DIMDEC)
    pub decimal_places: i32,
    /// Linear scale factor (DIMLFAC)
    pub linear_scale: f64,
    /// Prefix for dimension text (from DIMPOST)
    pub prefix: String,
    /// Suffix for dimension text (from DIMPOST)
    pub suffix: String,
}

impl Default for DimensionStyle {
    fn default() -> Self {
        Self {
            name: "STANDARD".to_string(),
            // AutoCAD's STANDARD baseline uses fixed model-space sizes. Scaling
            // these as a percentage of the measured length makes otherwise
            // identical dimensions render at visibly different sizes.
            arrow_size: 2.5,
            arrow_type_1: ArrowType::ClosedFilled,
            arrow_type_2: ArrowType::ClosedFilled,
            arrow_block_1: None,
            arrow_block_2: None,
            text_height: 2.5,
            text_gap: 0.625,
            text_style: "STANDARD".to_string(),
            extension_line_offset: 0.625,
            extension_line_extend: 1.25,
            dimension_line_gap: 0.0,
            decimal_places: 2, // More reasonable default
            linear_scale: 1.0,
            prefix: String::new(),
            suffix: String::new(),
        }
    }
}

impl DimensionStyle {
    /// Create a new dimension style with the given name
    pub fn new(name: String) -> Self {
        Self {
            name,
            ..Default::default()
        }
    }

    /// Get effective arrow size, falling back to the STANDARD DIMASZ value.
    pub fn effective_arrow_size(&self, _measurement: f64) -> f64 {
        if self.arrow_size > 0.0 {
            self.arrow_size
        } else {
            2.5
        }
    }

    /// Get effective text height, falling back to the STANDARD DIMTXT value.
    pub fn effective_text_height(&self, _measurement: f64) -> f64 {
        if self.text_height > 0.0 {
            self.text_height
        } else {
            2.5
        }
    }

    /// Format a measurement value according to this style's settings
    pub fn format_measurement(&self, value: f64) -> String {
        let scaled = value * self.linear_scale;
        let formatted = format!("{:.prec$}", scaled, prec = self.decimal_places as usize);
        format!("{}{}{}", self.prefix, formatted, self.suffix)
    }
}

/// Dimension style table from DXF drawing
#[derive(
    Debug, Clone, Serialize, Deserialize, Default, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,
)]
pub struct DimensionStyleTable {
    pub styles: HashMap<String, DimensionStyle>,
}

impl DimensionStyleTable {
    /// Create a new empty dimension style table
    pub fn new() -> Self {
        Self {
            styles: HashMap::new(),
        }
    }

    /// Create a dimension style table with the standard style
    pub fn with_standard_style() -> Self {
        let mut table = Self::new();
        table.add(DimensionStyle::default());
        table
    }

    /// Add a dimension style to the table
    pub fn add(&mut self, style: DimensionStyle) {
        self.styles.insert(style.name.to_uppercase(), style);
    }

    /// Get a dimension style by name (case-insensitive)
    pub fn get(&self, name: &str) -> Option<&DimensionStyle> {
        self.styles.get(&name.to_uppercase())
    }

    /// Get dimension style or return STANDARD as fallback
    pub fn get_or_standard(&self, name: &str) -> DimensionStyle {
        self.styles
            .get(&name.to_uppercase())
            .cloned()
            .unwrap_or_default()
    }
}

/// Hatch pattern type
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    Default,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum HatchPatternType {
    /// Solid fill
    #[default]
    Solid,
    /// Predefined AutoCAD pattern (ANSI31, etc.)
    Predefined,
    /// User-defined line pattern
    UserDefined,
}

/// Hatch fill rule used when resolving nested rings.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    Default,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum HatchFillRule {
    /// Alternate/even-odd rule (AutoCAD style 0 default).
    #[default]
    EvenOdd,
    /// Non-zero winding rule.
    NonZero,
}

/// Additional boundary semantic tags parsed from DXF group 92.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    Default,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct HatchPathSemantic {
    /// Raw DXF path flags (group 92).
    pub path_flags: u32,
    /// Whether this ring is treated as an outer ring.
    pub is_outer: bool,
    /// Whether this ring is treated as an island/hole.
    pub is_island: bool,
}

/// Hatch boundary path types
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
pub enum HatchBoundaryPath {
    /// Polyline boundary (most common)
    Polyline {
        vertices: Vec<Point2D>,
        bulges: Vec<f64>,
        closed: bool,
    },
    /// Edge-based boundary (lines, arcs, ellipses, splines)
    Edges(Vec<HatchEdge>),
}

impl Default for HatchBoundaryPath {
    fn default() -> Self {
        HatchBoundaryPath::Polyline {
            vertices: Vec::new(),
            bulges: Vec::new(),
            closed: true,
        }
    }
}

/// Hatch edge types for edge-based boundaries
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
pub enum HatchEdge {
    Line {
        start: Point2D,
        end: Point2D,
    },
    Arc {
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        ccw: bool,
    },
    EllipticArc {
        center: Point2D,
        major_axis: Point2D,
        minor_ratio: f64,
        start_param: f64,
        end_param: f64,
    },
    Spline {
        degree: i32,
        control_points: Vec<Point2D>,
        knots: Vec<f64>,
        weights: Vec<f64>,
    },
}

/// Geometric entity types supported by the CAD system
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
pub enum Entity {
    Line {
        id: EntityId,
        start: Point2D,
        end: Point2D,
        style: LineStyle,
        layer: String,
    },
    Circle {
        id: EntityId,
        center: Point2D,
        radius: f64,
        style: LineStyle,
        layer: String,
    },
    Arc {
        id: EntityId,
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        style: LineStyle,
        layer: String,
    },
    Polyline {
        id: EntityId,
        points: Vec<Point2D>,
        /// Bulge values for each vertex (arc segments)
        /// Bulge = tan(θ/4) where θ is the included angle
        /// Positive = CCW arc, Negative = CW arc, 0 = straight line
        bulges: Vec<f64>,
        closed: bool,
        style: LineStyle,
        layer: String,
    },
    Ellipse {
        id: EntityId,
        center: Point2D,
        major_axis: Point2D,
        minor_axis_ratio: f64,
        start_angle: f64,
        end_angle: f64,
        style: LineStyle,
        layer: String,
    },
    Text {
        id: EntityId,
        position: Point2D,
        content: String,
        height: f64,
        rotation: f64,
        style: LineStyle,
        layer: String,
        text_style: Option<TextStyle>,
    },
    Point {
        id: EntityId,
        position: Point2D,
        style: LineStyle,
        layer: String,
    },
    Spline {
        id: EntityId,
        control_points: Vec<Point2D>,
        degree: i32,
        closed: bool,
        knots: Vec<f64>,
        /// Weights for rational B-splines (NURBS)
        /// Empty Vec indicates non-rational B-spline (all weights = 1.0)
        /// When present, length must equal control_points.len()
        #[serde(default)]
        weights: Vec<f64>,
        style: LineStyle,
        layer: String,
    },
    Hatch {
        id: EntityId,
        /// Boundary paths defining the hatch area
        boundary_paths: Vec<HatchBoundaryPath>,
        /// Semantic hints for each boundary path (same length as `boundary_paths`).
        #[serde(default)]
        boundary_semantics: Vec<HatchPathSemantic>,
        /// Fill rule for ring composition.
        #[serde(default)]
        fill_rule: HatchFillRule,
        /// Pattern name (e.g., "SOLID", "ANSI31")
        pattern_name: String,
        /// Whether this is a solid fill (true) or pattern hatch (false)
        solid_fill: bool,
        /// Whether the hatch is associative (updates with boundary changes)
        associative: bool,
        /// Pattern type (solid, predefined, user-defined)
        pattern_type: HatchPatternType,
        /// Pattern angle in radians
        pattern_angle: f64,
        /// Pattern scale factor
        pattern_scale: f64,
        /// Whether pattern is double-hatched
        pattern_double: bool,
        style: LineStyle,
        layer: String,
    },
    Dimension {
        id: EntityId,
        dimension_type: DimensionType,
        /// DXF anonymous block containing the authoritative dimension picture.
        ///
        /// Imported dimensions keep their semantic fields for editing/export,
        /// while renderers prefer this block when present for source fidelity.
        #[serde(default)]
        geometry_block: Option<String>,
        /// Definition point (DXF Group 10,20,30) - dimension line location
        definition_point: Point2D,
        /// Text midpoint (DXF Group 11,21,31) - text position
        text_midpoint: Point2D,
        /// First extension line origin (DXF Group 13,23,33)
        definition_point_1: Option<Point2D>,
        /// Second extension line origin (DXF Group 14,24,34)
        definition_point_2: Option<Point2D>,
        /// Third definition point for angular dimensions (DXF Group 15,25,35)
        definition_point_3: Option<Point2D>,
        /// Override text (DXF Group 1) - empty means use measured value, "<>" means measured
        text: String,
        /// Text rotation angle in radians (DXF Group 53)
        text_rotation: f64,
        /// Dimension style name (DXF Group 3)
        dimension_style: String,
        /// Actual measurement value (DXF Group 42)
        measurement: f64,
        style: LineStyle,
        layer: String,
    },
    Insert {
        id: EntityId,
        block_name: String,
        position: Point2D,
        scale: Point2D,
        rotation: f64,
        style: LineStyle,
        layer: String,
        attributes: Vec<BlockAttributeInstance>,
    },
    ConstructionLine {
        id: EntityId,
        position: Point2D,
        direction: Point2D,
        style: LineStyle,
        layer: String,
    },
    Ray {
        id: EntityId,
        start: Point2D,
        direction: Point2D,
        style: LineStyle,
        layer: String,
    },
    /// SOLID entity - 3 or 4 point filled polygon (DXF SOLID/TRACE)
    /// Used for filled triangles and quadrilaterals
    Solid {
        id: EntityId,
        /// First corner point (DXF Group 10,20,30)
        point1: Point2D,
        /// Second corner point (DXF Group 11,21,31)
        point2: Point2D,
        /// Third corner point (DXF Group 12,22,32)
        point3: Point2D,
        /// Fourth corner point (DXF Group 13,23,33) - same as point3 for triangles
        point4: Point2D,
        style: LineStyle,
        layer: String,
    },
    /// LEADER entity - annotation leader line with arrowhead
    Leader {
        id: EntityId,
        /// Leader vertices from arrowhead to annotation
        vertices: Vec<Point2D>,
        /// Arrow type at the start
        arrow_type: ArrowType,
        /// Arrow size
        arrow_size: f64,
        /// Associated annotation text (if any)
        annotation_text: Option<String>,
        /// Annotation position
        annotation_position: Option<Point2D>,
        style: LineStyle,
        layer: String,
    },
}

/// Estimate a text box before the viewport has access to the resolved fonts.
/// Exact drawing and viewport culling use the shaped layout in hycad-core.
pub fn estimated_text_size(content: &str, height: f64, style: Option<&TextStyle>) -> (f64, f64) {
    let height = height.abs();
    let base_width = style.map_or(1.0, |s| s.width_factor);
    let tracking = style.map_or(0.0, |s| s.tracking);
    let mtext = style.is_some_and(|s| s.is_mtext);
    let reference = style
        .and_then(|s| s.reference_width)
        .filter(|&w| w > 0.0)
        .map(f64::from);
    let mut line_width = 0.0_f64;
    let mut width = 0.0_f64;
    let mut lines = 1;
    let mut max_height = height;
    let mut shear_padding = 0.0_f64;
    let mut measure = |text: &str, run: Option<&crate::TextInlineRun>| {
        let size = height * f64::from(run.map_or(1.0, |r| r.height_scale));
        max_height = max_height.max(size);
        let factor = run.and_then(|r| r.width_factor).unwrap_or(base_width);
        let weight = run
            .and_then(|r| r.font_weight)
            .or_else(|| style.map(|s| s.font_weight))
            .unwrap_or(400);
        let bold = if weight >= 700 { 1.1 } else { 1.0 };
        let angle = run
            .and_then(|r| r.oblique_angle_deg)
            .or_else(|| style.map(|s| s.oblique_angle_deg))
            .unwrap_or_default();
        shear_padding = shear_padding.max(size * f64::from(angle).to_radians().tan().abs());
        let advance = size * bold * f64::from(factor * run.and_then(|r| r.tracking).unwrap_or(1.0));
        for ch in text.chars() {
            let em = if ch.is_ascii() { 0.6 } else { 1.0 };
            let step = advance * (em + f64::from(tracking)).max(0.0);
            if ch == '\n'
                || (mtext && line_width > 0.0 && reference.is_some_and(|w| line_width + step > w))
            {
                lines += 1;
                line_width = 0.0;
            }
            if ch != '\n' {
                line_width += step;
                width = width.max(line_width);
            }
        }
    };
    if let Some(style) = style.filter(|style| style.inline_matches(content)) {
        for run in &style.inline_runs {
            measure(&run.content, Some(run));
        }
    } else {
        measure(content, None);
    }
    if let Some(style) = style {
        if mtext {
            width = width.max(reference.unwrap_or_default());
            max_height *=
                1.0 + f64::from(lines - 1) * f64::from(style.line_spacing_factor) * 5.0 / 3.0;
            max_height = max_height.max(f64::from(style.reference_height.unwrap_or_default()));
        } else if let Some(target) = reference {
            if style.alignment == crate::TextAlignment::Aligned && width > 0.0 {
                max_height *= target / width;
            }
            if matches!(
                style.alignment,
                crate::TextAlignment::Aligned | crate::TextAlignment::Fit
            ) {
                width = target;
            }
        }
    }
    (width + shear_padding, max_height)
}

impl Entity {
    /// Get the unique identifier of the entity
    pub fn id(&self) -> EntityId {
        match self {
            Entity::Line { id, .. } => *id,
            Entity::Circle { id, .. } => *id,
            Entity::Arc { id, .. } => *id,
            Entity::Polyline { id, .. } => *id,
            Entity::Ellipse { id, .. } => *id,
            Entity::Text { id, .. } => *id,
            Entity::Point { id, .. } => *id,
            Entity::Spline { id, .. } => *id,
            Entity::Hatch { id, .. } => *id,
            Entity::Dimension { id, .. } => *id,
            Entity::Insert { id, .. } => *id,
            Entity::ConstructionLine { id, .. } => *id,
            Entity::Ray { id, .. } => *id,
            Entity::Solid { id, .. } => *id,
            Entity::Leader { id, .. } => *id,
        }
    }

    /// Get the layer name of the entity
    pub fn layer(&self) -> &str {
        match self {
            Entity::Line { layer, .. } => layer,
            Entity::Circle { layer, .. } => layer,
            Entity::Arc { layer, .. } => layer,
            Entity::Polyline { layer, .. } => layer,
            Entity::Ellipse { layer, .. } => layer,
            Entity::Text { layer, .. } => layer,
            Entity::Point { layer, .. } => layer,
            Entity::Spline { layer, .. } => layer,
            Entity::Hatch { layer, .. } => layer,
            Entity::Dimension { layer, .. } => layer,
            Entity::Insert { layer, .. } => layer,
            Entity::ConstructionLine { layer, .. } => layer,
            Entity::Ray { layer, .. } => layer,
            Entity::Solid { layer, .. } => layer,
            Entity::Leader { layer, .. } => layer,
        }
    }

    /// Calculate the bounding box of the entity
    pub fn bounding_box(&self) -> BoundingBox {
        match self {
            Entity::Line { start, end, .. } => {
                let min_x = start.x.min(end.x);
                let max_x = start.x.max(end.x);
                let min_y = start.y.min(end.y);
                let max_y = start.y.max(end.y);
                BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
            }
            Entity::Circle { center, radius, .. } => BoundingBox::new(
                Point2D::new(center.x - radius, center.y - radius),
                Point2D::new(center.x + radius, center.y + radius),
            ),
            Entity::Arc { center, radius, .. } => {
                // Simplified bounding box for arc (full circle bounds)
                BoundingBox::new(
                    Point2D::new(center.x - radius, center.y - radius),
                    Point2D::new(center.x + radius, center.y + radius),
                )
            }
            Entity::Polyline {
                points,
                bulges,
                closed,
                ..
            } => Self::polyline_bounding_box(points, bulges, *closed),
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                ..
            } => {
                let major_length =
                    (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt();
                let minor_length = major_length * minor_axis_ratio;
                let max_radius = major_length.max(minor_length);
                BoundingBox::new(
                    Point2D::new(center.x - max_radius, center.y - max_radius),
                    Point2D::new(center.x + max_radius, center.y + max_radius),
                )
            }
            Entity::Text {
                position,
                height,
                content,
                text_style,
                rotation,
                ..
            } => {
                use crate::{TextAlignment as H, VerticalAlignment as V};
                let (w, h) = estimated_text_size(content, *height, text_style.as_ref());
                let x = match text_style.as_ref().map(|s| s.alignment) {
                    Some(H::Right) => -w,
                    Some(H::Center | H::Middle) => -w * 0.5,
                    _ => 0.0,
                };
                let y = match text_style.as_ref().map(|s| s.vertical_alignment) {
                    Some(V::Top) => -h,
                    Some(V::Middle) => -h * 0.5,
                    _ => 0.0,
                };
                let (sin, cos) = rotation.sin_cos();
                let cx = position.x + (x + w * 0.5) * cos - (y + h * 0.5) * sin;
                let cy = position.y + (x + w * 0.5) * sin + (y + h * 0.5) * cos;
                let padding = height.abs() * 0.2;
                let dx = (w * cos.abs() + h * sin.abs()) * 0.5 + padding;
                let dy = (h * cos.abs() + w * sin.abs()) * 0.5 + padding;
                BoundingBox::new(
                    Point2D::new(cx - dx, cy - dy),
                    Point2D::new(cx + dx, cy + dy),
                )
            }
            Entity::Point { position, .. } => BoundingBox::new(*position, *position),
            Entity::Spline { control_points, .. } => {
                if control_points.is_empty() {
                    return BoundingBox::new(Point2D::origin(), Point2D::origin());
                }
                let mut min_x = control_points[0].x;
                let mut max_x = control_points[0].x;
                let mut min_y = control_points[0].y;
                let mut max_y = control_points[0].y;
                for point in control_points {
                    min_x = min_x.min(point.x);
                    max_x = max_x.max(point.x);
                    min_y = min_y.min(point.y);
                    max_y = max_y.max(point.y);
                }
                BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
            }
            Entity::Hatch { boundary_paths, .. } => {
                if boundary_paths.is_empty() {
                    return BoundingBox::new(Point2D::origin(), Point2D::origin());
                }
                let mut min_x = f64::MAX;
                let mut max_x = f64::MIN;
                let mut min_y = f64::MAX;
                let mut max_y = f64::MIN;

                for path in boundary_paths {
                    match path {
                        HatchBoundaryPath::Polyline {
                            vertices,
                            bulges,
                            closed,
                        } => {
                            let path_bounds =
                                Self::polyline_bounding_box(vertices, bulges, *closed);
                            min_x = min_x.min(path_bounds.min.x);
                            max_x = max_x.max(path_bounds.max.x);
                            min_y = min_y.min(path_bounds.min.y);
                            max_y = max_y.max(path_bounds.max.y);
                        }
                        HatchBoundaryPath::Edges(edges) => {
                            for edge in edges {
                                match edge {
                                    HatchEdge::Line { start, end } => {
                                        min_x = min_x.min(start.x).min(end.x);
                                        max_x = max_x.max(start.x).max(end.x);
                                        min_y = min_y.min(start.y).min(end.y);
                                        max_y = max_y.max(start.y).max(end.y);
                                    }
                                    HatchEdge::Arc { center, radius, .. } => {
                                        min_x = min_x.min(center.x - radius);
                                        max_x = max_x.max(center.x + radius);
                                        min_y = min_y.min(center.y - radius);
                                        max_y = max_y.max(center.y + radius);
                                    }
                                    HatchEdge::EllipticArc {
                                        center,
                                        major_axis,
                                        minor_ratio,
                                        ..
                                    } => {
                                        let major_len = (major_axis.x * major_axis.x
                                            + major_axis.y * major_axis.y)
                                            .sqrt();
                                        let max_extent = major_len.max(major_len * minor_ratio);
                                        min_x = min_x.min(center.x - max_extent);
                                        max_x = max_x.max(center.x + max_extent);
                                        min_y = min_y.min(center.y - max_extent);
                                        max_y = max_y.max(center.y + max_extent);
                                    }
                                    HatchEdge::Spline { control_points, .. } => {
                                        for point in control_points {
                                            min_x = min_x.min(point.x);
                                            max_x = max_x.max(point.x);
                                            min_y = min_y.min(point.y);
                                            max_y = max_y.max(point.y);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
            }
            Entity::Dimension {
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                definition_point_3,
                ..
            } => {
                let mut min_x = definition_point.x.min(text_midpoint.x);
                let mut max_x = definition_point.x.max(text_midpoint.x);
                let mut min_y = definition_point.y.min(text_midpoint.y);
                let mut max_y = definition_point.y.max(text_midpoint.y);

                // Include optional definition points in bounds
                if let Some(p) = definition_point_1 {
                    min_x = min_x.min(p.x);
                    max_x = max_x.max(p.x);
                    min_y = min_y.min(p.y);
                    max_y = max_y.max(p.y);
                }
                if let Some(p) = definition_point_2 {
                    min_x = min_x.min(p.x);
                    max_x = max_x.max(p.x);
                    min_y = min_y.min(p.y);
                    max_y = max_y.max(p.y);
                }
                if let Some(p) = definition_point_3 {
                    min_x = min_x.min(p.x);
                    max_x = max_x.max(p.x);
                    min_y = min_y.min(p.y);
                    max_y = max_y.max(p.y);
                }

                BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
            }
            Entity::Insert { position, .. } => {
                // Simplified bounding box for block insert
                // In a full implementation, this would need to resolve the block definition
                let size = 10.0; // Placeholder size
                BoundingBox::new(
                    Point2D::new(position.x - size, position.y - size),
                    Point2D::new(position.x + size, position.y + size),
                )
            }
            Entity::ConstructionLine {
                position,
                direction,
                ..
            } => {
                // Construction lines are infinite, so return a large bounding box
                let large_value = 1e6;
                let normalized_dir = {
                    let len = (direction.x * direction.x + direction.y * direction.y).sqrt();
                    if len > 0.0 {
                        Point2D::new(direction.x / len, direction.y / len)
                    } else {
                        Point2D::new(1.0, 0.0)
                    }
                };
                BoundingBox::new(
                    Point2D::new(
                        position.x - large_value * normalized_dir.x.abs(),
                        position.y - large_value * normalized_dir.y.abs(),
                    ),
                    Point2D::new(
                        position.x + large_value * normalized_dir.x.abs(),
                        position.y + large_value * normalized_dir.y.abs(),
                    ),
                )
            }
            Entity::Ray {
                start, direction, ..
            } => {
                // Rays are semi-infinite, so return a large bounding box in the direction
                let large_value = 1e6;
                let normalized_dir = {
                    let len = (direction.x * direction.x + direction.y * direction.y).sqrt();
                    if len > 0.0 {
                        Point2D::new(direction.x / len, direction.y / len)
                    } else {
                        Point2D::new(1.0, 0.0)
                    }
                };
                let end = Point2D::new(
                    start.x + large_value * normalized_dir.x,
                    start.y + large_value * normalized_dir.y,
                );
                BoundingBox::new(
                    Point2D::new(start.x.min(end.x), start.y.min(end.y)),
                    Point2D::new(start.x.max(end.x), start.y.max(end.y)),
                )
            }
            Entity::Solid {
                point1,
                point2,
                point3,
                point4,
                ..
            } => {
                let min_x = point1.x.min(point2.x).min(point3.x).min(point4.x);
                let max_x = point1.x.max(point2.x).max(point3.x).max(point4.x);
                let min_y = point1.y.min(point2.y).min(point3.y).min(point4.y);
                let max_y = point1.y.max(point2.y).max(point3.y).max(point4.y);
                BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
            }
            Entity::Leader { vertices, .. } => {
                if vertices.is_empty() {
                    return BoundingBox::new(Point2D::origin(), Point2D::origin());
                }
                let mut min_x = vertices[0].x;
                let mut max_x = vertices[0].x;
                let mut min_y = vertices[0].y;
                let mut max_y = vertices[0].y;
                for point in vertices {
                    min_x = min_x.min(point.x);
                    max_x = max_x.max(point.x);
                    min_y = min_y.min(point.y);
                    max_y = max_y.max(point.y);
                }
                BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
            }
        }
    }

    fn polyline_bounding_box(points: &[Point2D], bulges: &[f64], closed: bool) -> BoundingBox {
        if points.is_empty() {
            return BoundingBox::new(Point2D::origin(), Point2D::origin());
        }

        let mut bounds = BoundingBox::new(points[0], points[0]);

        for i in 0..points.len().saturating_sub(1) {
            let start = points[i];
            let end = points[i + 1];
            let bulge = bulges.get(i).copied().unwrap_or(0.0);
            Self::extend_bounds_with_segment(&mut bounds, start, end, bulge);
        }

        if closed && points.len() > 1 {
            let start = points[points.len() - 1];
            let end = points[0];
            let bulge = bulges.get(points.len() - 1).copied().unwrap_or(0.0);
            Self::extend_bounds_with_segment(&mut bounds, start, end, bulge);
        }

        bounds
    }

    fn extend_bounds_with_segment(
        bounds: &mut BoundingBox,
        start: Point2D,
        end: Point2D,
        bulge: f64,
    ) {
        if bulge.abs() < 1e-12 {
            Self::extend_bounds_with_point(bounds, start);
            Self::extend_bounds_with_point(bounds, end);
            return;
        }

        if let Some(arc_bounds) = Self::bulge_arc_bounds(start, end, bulge) {
            bounds.min.x = bounds.min.x.min(arc_bounds.min.x);
            bounds.min.y = bounds.min.y.min(arc_bounds.min.y);
            bounds.max.x = bounds.max.x.max(arc_bounds.max.x);
            bounds.max.y = bounds.max.y.max(arc_bounds.max.y);
        } else {
            Self::extend_bounds_with_point(bounds, start);
            Self::extend_bounds_with_point(bounds, end);
        }
    }

    fn extend_bounds_with_point(bounds: &mut BoundingBox, point: Point2D) {
        bounds.min.x = bounds.min.x.min(point.x);
        bounds.min.y = bounds.min.y.min(point.y);
        bounds.max.x = bounds.max.x.max(point.x);
        bounds.max.y = bounds.max.y.max(point.y);
    }

    fn bulge_arc_bounds(start: Point2D, end: Point2D, bulge: f64) -> Option<BoundingBox> {
        let chord_x = end.x - start.x;
        let chord_y = end.y - start.y;
        let chord_length = (chord_x * chord_x + chord_y * chord_y).sqrt();
        if chord_length < 1e-12 {
            return None;
        }

        let theta = 4.0 * bulge.atan();
        let half_theta = theta / 2.0;
        let sin_half = half_theta.sin();
        if sin_half.abs() < 1e-12 {
            return None;
        }

        let radius = chord_length / (2.0 * sin_half.abs());
        let sagitta = radius * (1.0 - half_theta.cos());
        let mid = Point2D::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);

        let chord_dir_x = chord_x / chord_length;
        let chord_dir_y = chord_y / chord_length;
        let (perp_x, perp_y) = if bulge > 0.0 {
            (-chord_dir_y, chord_dir_x)
        } else {
            (chord_dir_y, -chord_dir_x)
        };

        let center = Point2D::new(
            mid.x + perp_x * (radius - sagitta),
            mid.y + perp_y * (radius - sagitta),
        );

        let start_angle = (start.y - center.y).atan2(start.x - center.x);
        let end_angle = (end.y - center.y).atan2(end.x - center.x);
        let ccw = bulge > 0.0;

        Some(Self::arc_bounds(
            center,
            radius,
            start_angle,
            end_angle,
            ccw,
        ))
    }

    fn arc_bounds(
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        ccw: bool,
    ) -> BoundingBox {
        let start_point = Point2D::new(
            center.x + radius * start_angle.cos(),
            center.y + radius * start_angle.sin(),
        );
        let end_point = Point2D::new(
            center.x + radius * end_angle.cos(),
            center.y + radius * end_angle.sin(),
        );

        let mut min_x = start_point.x.min(end_point.x);
        let mut max_x = start_point.x.max(end_point.x);
        let mut min_y = start_point.y.min(end_point.y);
        let mut max_y = start_point.y.max(end_point.y);

        let angles = [
            0.0,
            std::f64::consts::PI / 2.0,
            std::f64::consts::PI,
            3.0 * std::f64::consts::PI / 2.0,
        ];
        for &angle in &angles {
            if Self::angle_in_arc_range(angle, start_angle, end_angle, ccw) {
                let x = center.x + radius * angle.cos();
                let y = center.y + radius * angle.sin();
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }

        BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
    }

    fn angle_in_arc_range(angle: f64, start_angle: f64, end_angle: f64, ccw: bool) -> bool {
        if ccw {
            Self::angle_in_arc_range_ccw(angle, start_angle, end_angle)
        } else {
            Self::angle_in_arc_range_ccw(angle, end_angle, start_angle)
        }
    }

    fn angle_in_arc_range_ccw(angle: f64, start_angle: f64, end_angle: f64) -> bool {
        let two_pi = 2.0 * std::f64::consts::PI;
        let normalize = |a: f64| {
            let mut n = a % two_pi;
            if n < 0.0 {
                n += two_pi;
            }
            n
        };

        let angle = normalize(angle);
        let start = normalize(start_angle);
        let end = normalize(end_angle);

        if start <= end {
            angle >= start && angle <= end
        } else {
            angle >= start || angle <= end
        }
    }
}

/// Block attribute definition (text fields in blocks)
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
pub struct BlockAttribute {
    pub tag: String,
    pub prompt: String,
    pub default_value: String,
    pub position: Point2D,
    pub height: f64,
    pub rotation: f64,
    pub invisible: bool,
    pub constant: bool,
    pub verify: bool,
    pub preset: bool,
}

impl BlockAttribute {
    pub fn new(tag: String, prompt: String, position: Point2D) -> Self {
        Self {
            tag,
            prompt,
            default_value: String::new(),
            position,
            height: 1.0,
            rotation: 0.0,
            invisible: false,
            constant: false,
            verify: false,
            preset: false,
        }
    }
}

/// Block attribute instance (actual value in an Insert entity)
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
pub struct BlockAttributeInstance {
    pub tag: String,
    pub value: String,
}

/// Block definition containing entities and attributes
#[derive(
    Debug, Clone, Serialize, Deserialize, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,
)]
pub struct BlockDefinition {
    pub name: String,
    pub base_point: Point2D,
    pub entities: Vec<Entity>,
    pub attributes: Vec<BlockAttribute>,
    pub description: Option<String>,
}

impl BlockDefinition {
    pub fn new(name: String, base_point: Point2D) -> Self {
        Self {
            name,
            base_point,
            entities: Vec::new(),
            attributes: Vec::new(),
            description: None,
        }
    }

    pub fn with_description(mut self, description: String) -> Self {
        self.description = Some(description);
        self
    }

    pub fn add_attribute(&mut self, attribute: BlockAttribute) {
        self.attributes.push(attribute);
    }
}

/// Complete geometry data structure containing all CAD entities and layers
#[derive(
    Debug, Clone, Serialize, Deserialize, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,
)]
pub struct GeometryData {
    pub entities: Vec<Entity>,
    pub layers: HashMap<String, Layer>,
    pub blocks: HashMap<String, BlockDefinition>,
    pub bounds: BoundingBox,
    /// Linetype definitions from DXF LTYPE table
    #[serde(default)]
    pub linetypes: crate::LinetypeTable,
}

/// Snapshot-side spatial index seed to avoid re-deriving bounds/Lod from full entities.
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
pub struct SpatialIndexEntrySnapshot {
    pub id: EntityId,
    pub bounds: BoundingBox,
    pub lod_level: u8,
}

#[derive(
    Debug, Clone, Serialize, Deserialize, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,
)]
pub struct GeometrySnapshotEnvelope {
    pub geometry: GeometryData,
    pub spatial_index: Vec<SpatialIndexEntrySnapshot>,
}

impl GeometrySnapshotEnvelope {
    pub fn from_geometry(geometry: &GeometryData) -> Self {
        let mut spatial_index = Vec::with_capacity(geometry.entities.len());
        for entity in &geometry.entities {
            let bounds = entity.bounding_box();
            spatial_index.push(SpatialIndexEntrySnapshot {
                id: entity.id(),
                lod_level: default_lod_level_for_entity(entity, &bounds),
                bounds,
            });
        }

        Self {
            geometry: geometry.clone(),
            spatial_index,
        }
    }

    pub fn into_geometry(self) -> GeometryData {
        self.geometry
    }
}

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
pub struct TextRunMetadata {
    pub id: EntityId,
    pub layer: String,
    pub content_hash: u64,
    pub style_key: String,
    pub height: f64,
    pub rotation: f64,
}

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
pub struct TextMetadataSnapshot {
    pub style_table: HashMap<String, TextStyle>,
    pub runs: Vec<TextRunMetadata>,
    pub total_texts: usize,
    pub shx_texts: usize,
}

impl GeometryData {
    /// Create a new empty geometry data structure with default layer "0" (AutoCAD-style)
    pub fn new() -> Self {
        let mut layers = HashMap::new();

        // Add default layer "0" like AutoCAD
        // Layer 0 is white (color index 7), continuous linetype
        let default_layer = Layer::new("0".to_string());
        layers.insert("0".to_string(), default_layer);

        Self {
            entities: Vec::new(),
            layers,
            blocks: HashMap::new(),
            bounds: BoundingBox::new(Point2D::origin(), Point2D::origin()),
            linetypes: crate::LinetypeTable::with_standard_linetypes(),
        }
    }

    fn text_style_cache_key(style: &TextStyle) -> String {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        style.font_family.hash(&mut hasher);
        style.fallback_chain.hash(&mut hasher);
        style.font_weight.hash(&mut hasher);
        style.italic.hash(&mut hasher);
        style.width_factor.to_bits().hash(&mut hasher);
        style.oblique_angle_deg.to_bits().hash(&mut hasher);
        style.tracking.to_bits().hash(&mut hasher);
        style.line_spacing_factor.to_bits().hash(&mut hasher);
        style.is_mtext.hash(&mut hasher);
        style.reference_width.map(f32::to_bits).hash(&mut hasher);
        style.reference_height.map(f32::to_bits).hash(&mut hasher);
        style.drawing_direction.hash(&mut hasher);
        style.style_name.hash(&mut hasher);
        style.script_hint.hash(&mut hasher);
        style.is_shx.hash(&mut hasher);
        style.alignment.hash(&mut hasher);
        style.vertical_alignment.hash(&mut hasher);
        for run in &style.inline_runs {
            run.content.hash(&mut hasher);
            run.font_family.hash(&mut hasher);
            run.font_weight.hash(&mut hasher);
            run.italic.hash(&mut hasher);
            run.width_factor.map(f32::to_bits).hash(&mut hasher);
            run.oblique_angle_deg.map(f32::to_bits).hash(&mut hasher);
            run.tracking.map(f32::to_bits).hash(&mut hasher);
            run.height_scale.to_bits().hash(&mut hasher);
            run.color.hash(&mut hasher);
            run.underline.hash(&mut hasher);
            run.overline.hash(&mut hasher);
            run.strikethrough.hash(&mut hasher);
        }
        format!("TXT-{:016x}", hasher.finish())
    }

    /// Build text metadata snapshot used by rkyv cache warmup paths.
    pub fn build_text_metadata_snapshot(&self) -> TextMetadataSnapshot {
        let mut style_table = HashMap::new();
        let mut runs = Vec::new();
        let mut shx_texts = 0usize;

        for entity in &self.entities {
            if let Entity::Text {
                id,
                content,
                height,
                rotation,
                layer,
                text_style,
                ..
            } = entity
            {
                let style = text_style.clone().unwrap_or_default();
                if style.is_shx {
                    shx_texts += 1;
                }

                let style_key = Self::text_style_cache_key(&style);
                style_table.entry(style_key.clone()).or_insert(style);

                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                content.hash(&mut hasher);
                let content_hash = hasher.finish();

                runs.push(TextRunMetadata {
                    id: *id,
                    layer: layer.clone(),
                    content_hash,
                    style_key,
                    height: *height,
                    rotation: *rotation,
                });
            }
        }

        TextMetadataSnapshot {
            style_table,
            total_texts: runs.len(),
            runs,
            shx_texts,
        }
    }

    /// Serialize text metadata snapshot using versioned rkyv envelope.
    pub fn serialize_text_metadata_snapshot(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        self.build_text_metadata_snapshot().serialize_snapshot()
    }

    /// Deserialize text metadata snapshot from versioned rkyv envelope.
    pub fn deserialize_text_metadata_snapshot(
        bytes: &[u8],
    ) -> Result<TextMetadataSnapshot, RkyvGeometryError> {
        TextMetadataSnapshot::deserialize_snapshot(bytes)
    }

    /// Add an entity to the geometry data
    pub fn add_entity(&mut self, entity: Entity) {
        self.entities.push(entity);
        self.update_bounds();
    }

    /// Remove an entity by ID
    pub fn remove_entity(&mut self, id: EntityId) -> Option<Entity> {
        if let Some(pos) = self.entities.iter().position(|e| e.id() == id) {
            let entity = self.entities.remove(pos);
            self.update_bounds();
            Some(entity)
        } else {
            None
        }
    }

    /// Find an entity by ID
    pub fn find_entity(&self, id: EntityId) -> Option<&Entity> {
        self.entities.iter().find(|e| e.id() == id)
    }

    /// Find a mutable entity by ID
    pub fn find_entity_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
        self.entities.iter_mut().find(|e| e.id() == id)
    }

    /// Add a layer to the geometry data
    pub fn add_layer(&mut self, layer: Layer) {
        self.layers.insert(layer.name.clone(), layer);
    }

    /// Add a block definition to the geometry data
    pub fn add_block(&mut self, block: BlockDefinition) {
        self.blocks.insert(block.name.clone(), block);
    }

    /// Get a block definition by name
    pub fn get_block(&self, name: &str) -> Option<&BlockDefinition> {
        self.blocks.get(name)
    }

    /// Get entities on a specific layer
    pub fn entities_on_layer(&self, layer_name: &str) -> Vec<&Entity> {
        self.entities
            .iter()
            .filter(|e| e.layer() == layer_name)
            .collect()
    }

    /// Update the overall bounding box based on all entities
    pub fn update_bounds(&mut self) {
        if self.entities.is_empty() {
            self.bounds = BoundingBox::new(Point2D::origin(), Point2D::origin());
            return;
        }

        let first_bounds = self.entities[0].bounding_box();
        let mut min_x = first_bounds.min.x;
        let mut max_x = first_bounds.max.x;
        let mut min_y = first_bounds.min.y;
        let mut max_y = first_bounds.max.y;

        for entity in &self.entities[1..] {
            let bounds = entity.bounding_box();
            min_x = min_x.min(bounds.min.x);
            max_x = max_x.max(bounds.max.x);
            min_y = min_y.min(bounds.min.y);
            max_y = max_y.max(bounds.max.y);
        }

        self.bounds = BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y));
    }
}

impl Default for GeometryData {
    fn default() -> Self {
        Self::new()
    }
}

impl GeometryData {
    /// Count entities per layer and return a HashMap
    /// This is used for pre-computing entity counts during parsing
    /// **Requirements: 2.3**
    pub fn count_entities_per_layer(&self) -> HashMap<String, u32> {
        let mut counts: HashMap<String, u32> = HashMap::new();

        for entity in &self.entities {
            let layer_name = entity.layer();
            *counts.entry(layer_name.to_string()).or_insert(0) += 1;
        }

        counts
    }

    /// Build a LayerIndex with pre-computed entity counts
    /// This creates an optimized index for O(1) layer operations
    /// **Requirements: 2.1, 2.3**
    pub fn build_layer_index(&self) -> crate::LayerIndex {
        use crate::LayerIndex;

        let mut layer_index = LayerIndex::from_layers(&self.layers);

        // Count entities per layer
        let entity_counts = self.count_entities_per_layer();

        // Update entity counts in LayerIndex
        for (layer_name, count) in entity_counts {
            if let Some(idx) = layer_index.get_index(&layer_name) {
                layer_index.set_entity_count(idx, count);
            }
        }

        layer_index
    }

    /// Update entity counts in an existing LayerIndex
    /// Call this after modifying entities to keep counts in sync
    /// **Requirements: 2.3**
    pub fn update_layer_entity_counts(&self, layer_index: &mut crate::LayerIndex) {
        let entity_counts = self.count_entities_per_layer();

        for (layer_name, count) in entity_counts {
            if let Some(idx) = layer_index.get_index(&layer_name) {
                layer_index.set_entity_count(idx, count);
            }
        }
    }
}

/// Represents incremental changes to geometry data for efficient updates
#[derive(
    Debug, Clone, Serialize, Deserialize, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,
)]
pub struct GeometryDelta {
    pub added: Vec<Entity>,
    pub modified: Vec<(EntityId, Entity)>,
    pub removed: Vec<EntityId>,
    pub view_transform: Option<crate::ViewTransform>,
}

/// Errors during rkyv serialization/deserialization of geometry data
#[derive(Debug, Error)]
pub enum RkyvGeometryError {
    #[error("rkyv serialize error: {0}")]
    Serialize(String),
    #[error("rkyv validation error: {0}")]
    Validate(String),
    #[error("rkyv deserialize error: {0}")]
    Deserialize(String),
    #[error("rkyv header too short")]
    HeaderTooShort,
    #[error("rkyv header version mismatch: expected {expected}, got {found}")]
    HeaderVersionMismatch { expected: u16, found: u16 },
    #[error("rkyv header checksum mismatch: expected {expected}, got {found}")]
    HeaderChecksumMismatch { expected: u32, found: u32 },
    #[error("rkyv header payload mismatch: expected {expected}, got {found}")]
    HeaderPayloadMismatch {
        expected: &'static str,
        found: &'static str,
    },
    #[error("rkyv payload too large: {size} bytes exceeds {max}")]
    PayloadTooLarge { size: usize, max: usize },
}

impl From<RkyvCodecError> for RkyvGeometryError {
    fn from(value: RkyvCodecError) -> Self {
        match value {
            RkyvCodecError::Serialize(msg) => Self::Serialize(msg),
            RkyvCodecError::Validate(msg) => Self::Validate(msg),
            RkyvCodecError::Deserialize(msg) => Self::Deserialize(msg),
        }
    }
}

pub const MAX_EXTERNAL_RKYV_BYTES: usize = 256 * 1024 * 1024;

const SNAPSHOT_MAGIC: [u8; 4] = *b"HYCD";
// Version 2 adds structured MTEXT inline runs to TextStyle. rkyv layouts are
// schema-dependent, so stale v1 caches must be rejected instead of decoded as
// the new layout.
const SNAPSHOT_VERSION: u16 = 2;
const SNAPSHOT_FLAG_DELTA: u16 = 1 << 0;
const SNAPSHOT_FLAG_SPATIAL_INDEX: u16 = 1 << 1;
const SNAPSHOT_HEADER_LEN: usize = 12;

pub(crate) fn snapshot_has_spatial_index(flags: u16) -> bool {
    (flags & SNAPSHOT_FLAG_SPATIAL_INDEX) != 0
}

pub(crate) fn validate_external_payload_size(size: usize) -> Result<(), RkyvGeometryError> {
    if size > MAX_EXTERNAL_RKYV_BYTES {
        return Err(RkyvGeometryError::PayloadTooLarge {
            size,
            max: MAX_EXTERNAL_RKYV_BYTES,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct SnapshotHeader {
    magic: [u8; 4],
    version: u16,
    flags: u16,
    checksum: u32,
}

impl SnapshotHeader {
    fn to_bytes(self) -> [u8; SNAPSHOT_HEADER_LEN] {
        let mut buf = [0u8; SNAPSHOT_HEADER_LEN];
        buf[0..4].copy_from_slice(&self.magic);
        buf[4..6].copy_from_slice(&self.version.to_le_bytes());
        buf[6..8].copy_from_slice(&self.flags.to_le_bytes());
        buf[8..12].copy_from_slice(&self.checksum.to_le_bytes());
        buf
    }
}

fn fnv1a32(bytes: &[u8]) -> u32 {
    const OFFSET_BASIS: u32 = 0x811C9DC5;
    const PRIME: u32 = 0x0100_0193;
    let mut hash = OFFSET_BASIS;
    for byte in bytes {
        hash ^= *byte as u32;
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

fn parse_snapshot_header(
    bytes: &[u8],
) -> Result<Option<(SnapshotHeader, &[u8])>, RkyvGeometryError> {
    if bytes.len() < SNAPSHOT_HEADER_LEN {
        if bytes.len() >= SNAPSHOT_MAGIC.len() && bytes[0..4] == SNAPSHOT_MAGIC {
            return Err(RkyvGeometryError::HeaderTooShort);
        }
        return Ok(None);
    }

    if bytes[0..4] != SNAPSHOT_MAGIC {
        return Ok(None);
    }

    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    let flags = u16::from_le_bytes([bytes[6], bytes[7]]);
    let checksum = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let header = SnapshotHeader {
        magic: SNAPSHOT_MAGIC,
        version,
        flags,
        checksum,
    };
    Ok(Some((header, &bytes[SNAPSHOT_HEADER_LEN..])))
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SnapshotPayload<'a> {
    pub flags: u16,
    pub payload: &'a [u8],
    pub has_header: bool,
}

pub(crate) fn extract_snapshot_payload(
    bytes: &[u8],
    expect_delta: bool,
) -> Result<SnapshotPayload<'_>, RkyvGeometryError> {
    if let Some((header, payload)) = parse_snapshot_header(bytes)? {
        validate_snapshot_header(header, payload, expect_delta)?;
        return Ok(SnapshotPayload {
            flags: header.flags,
            payload,
            has_header: true,
        });
    }

    Ok(SnapshotPayload {
        flags: 0,
        payload: bytes,
        has_header: false,
    })
}

pub(crate) fn extract_snapshot_payload_and_flags(
    bytes: &[u8],
    expect_delta: bool,
) -> Result<(u16, &[u8]), RkyvGeometryError> {
    let snapshot = extract_snapshot_payload(bytes, expect_delta)?;
    Ok((snapshot.flags, snapshot.payload))
}

fn validate_snapshot_header(
    header: SnapshotHeader,
    payload: &[u8],
    expect_delta: bool,
) -> Result<(), RkyvGeometryError> {
    if header.version != SNAPSHOT_VERSION {
        return Err(RkyvGeometryError::HeaderVersionMismatch {
            expected: SNAPSHOT_VERSION,
            found: header.version,
        });
    }

    let is_delta = (header.flags & SNAPSHOT_FLAG_DELTA) != 0;
    if is_delta != expect_delta {
        return Err(RkyvGeometryError::HeaderPayloadMismatch {
            expected: if expect_delta { "delta" } else { "snapshot" },
            found: if is_delta { "delta" } else { "snapshot" },
        });
    }

    let checksum = fnv1a32(payload);
    if checksum != header.checksum {
        return Err(RkyvGeometryError::HeaderChecksumMismatch {
            expected: header.checksum,
            found: checksum,
        });
    }

    Ok(())
}

pub(crate) fn wrap_snapshot_bytes(payload: &[u8], flags: u16) -> Vec<u8> {
    let header = SnapshotHeader {
        magic: SNAPSHOT_MAGIC,
        version: SNAPSHOT_VERSION,
        flags,
        checksum: fnv1a32(payload),
    };

    let mut out = Vec::with_capacity(SNAPSHOT_HEADER_LEN + payload.len());
    out.extend_from_slice(&header.to_bytes());
    out.extend_from_slice(payload);
    out
}

fn rkyv_to_bytes<T>(value: &T) -> Result<Vec<u8>, RkyvGeometryError>
where
    T: RkyvEncode,
{
    rkyv_codec::encode(value).map_err(RkyvGeometryError::from)
}

fn rkyv_from_bytes<T>(bytes: &[u8]) -> Result<T, RkyvGeometryError>
where
    T: RkyvDecode,
{
    rkyv_codec::decode(bytes).map_err(RkyvGeometryError::from)
}

pub fn default_lod_level_for_entity(entity: &Entity, bounds: &BoundingBox) -> u8 {
    let size = bounds.width().max(bounds.height());

    match entity {
        Entity::Line { .. } => {
            if size < 1.0 {
                3
            } else if size < 10.0 {
                2
            } else if size < 100.0 {
                1
            } else {
                0
            }
        }
        Entity::Circle { radius, .. } | Entity::Arc { radius, .. } => {
            if *radius < 1.0 {
                3
            } else if *radius < 10.0 {
                2
            } else if *radius < 100.0 {
                1
            } else {
                0
            }
        }
        Entity::Polyline { .. }
        | Entity::Ellipse { .. }
        | Entity::Text { .. }
        | Entity::Point { .. }
        | Entity::Spline { .. }
        | Entity::Hatch { .. }
        | Entity::Dimension { .. }
        | Entity::Insert { .. }
        | Entity::ConstructionLine { .. }
        | Entity::Ray { .. }
        | Entity::Solid { .. }
        | Entity::Leader { .. } => {
            if size < 10.0 {
                2
            } else {
                1
            }
        }
    }
}

impl GeometryDelta {
    /// Create a new empty geometry delta
    pub fn new() -> Self {
        Self {
            added: Vec::new(),
            modified: Vec::new(),
            removed: Vec::new(),
            view_transform: None,
        }
    }

    /// Create a delta with only a view transform change
    pub fn view_changed(transform: crate::ViewTransform) -> Self {
        Self {
            added: Vec::new(),
            modified: Vec::new(),
            removed: Vec::new(),
            view_transform: Some(transform),
        }
    }

    /// Add an entity to the delta
    pub fn add_entity(&mut self, entity: Entity) {
        self.added.push(entity);
    }

    /// Mark an entity as modified
    pub fn modify_entity(&mut self, id: EntityId, entity: Entity) {
        self.modified.push((id, entity));
    }

    /// Mark an entity as removed
    pub fn remove_entity(&mut self, id: EntityId) {
        self.removed.push(id);
    }

    /// Set the view transform
    pub fn set_view_transform(&mut self, transform: crate::ViewTransform) {
        self.view_transform = Some(transform);
    }

    /// Check if the delta is empty (no changes)
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.modified.is_empty()
            && self.removed.is_empty()
            && self.view_transform.is_none()
    }

    /// Apply this delta to a geometry data structure
    pub fn apply_to(&self, geometry: &mut GeometryData) {
        // Batch updates can replace thousands of strokes of one hatch. Recompute
        // the scene bounds once and retain draw order for surviving primitives.
        geometry.entities.extend(self.added.iter().cloned());
        if self.modified.len() + self.removed.len() <= 3 {
            for (id, part) in &self.modified {
                if let Some(target) = geometry.find_entity_mut(*id) {
                    *target = part.clone();
                }
            }
            if !self.removed.is_empty() {
                geometry
                    .entities
                    .retain(|e| !self.removed.contains(&e.id()));
            }
        } else {
            let modified: HashMap<_, _> = self.modified.iter().map(|(id, e)| (*id, e)).collect();
            let removed: std::collections::HashSet<_> = self.removed.iter().copied().collect();
            geometry.entities.retain_mut(|e| {
                if let Some(part) = modified.get(&e.id()) {
                    e.clone_from(part);
                }
                !removed.contains(&e.id())
            });
        }
        geometry.update_bounds();
    }

    /// Merge another delta into this one
    pub fn merge(&mut self, other: GeometryDelta) {
        self.added.extend(other.added);
        self.modified.extend(other.modified);
        self.removed.extend(other.removed);
    }
}

impl GeometryData {
    /// Serialize geometry data into rkyv bytes (validated on decode)
    pub fn to_rkyv_bytes(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        rkyv_to_bytes(self)
    }

    /// Deserialize geometry data from rkyv bytes with validation
    pub fn from_rkyv_bytes(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        validate_external_payload_size(bytes.len())?;
        rkyv_from_bytes(bytes)
    }

    /// Serialize geometry data with a versioned snapshot header
    pub fn serialize_snapshot(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        let envelope = GeometrySnapshotEnvelope::from_geometry(self);
        let payload = rkyv_to_bytes(&envelope)?;
        Ok(wrap_snapshot_bytes(&payload, SNAPSHOT_FLAG_SPATIAL_INDEX))
    }

    /// Deserialize geometry data from a versioned snapshot header
    /// Falls back to raw rkyv bytes when no header is present.
    pub fn deserialize_snapshot(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        let (flags, payload) = extract_snapshot_payload_and_flags(bytes, false)?;
        validate_external_payload_size(payload.len())?;

        if snapshot_has_spatial_index(flags) {
            let envelope: GeometrySnapshotEnvelope = rkyv_from_bytes(payload)?;
            return Ok(envelope.into_geometry());
        }

        rkyv_from_bytes(payload)
    }

    /// Serialize geometry into layer-based snapshot shards.
    ///
    /// This is a compatibility-first sharding path: each shard is a valid snapshot and can be
    /// loaded independently, while `deserialize_snapshot_shards` can merge them back losslessly.
    pub fn serialize_snapshot_layer_shards(
        &self,
        max_entities_per_shard: usize,
    ) -> Result<Vec<Vec<u8>>, RkyvGeometryError> {
        let shard_size = max_entities_per_shard.max(1);

        let mut by_layer: HashMap<String, Vec<Entity>> = HashMap::new();
        for entity in &self.entities {
            by_layer
                .entry(entity.layer().to_string())
                .or_default()
                .push(entity.clone());
        }

        let mut shards = Vec::new();
        for (layer_name, entities) in by_layer {
            for chunk in entities.chunks(shard_size) {
                let mut shard = GeometryData::new();
                shard.entities = chunk.to_vec();
                shard.layers.clear();
                if let Some(layer) = self.layers.get(&layer_name) {
                    shard.layers.insert(layer_name.clone(), layer.clone());
                }
                // Keep default layer if source layer is missing for robustness.
                if shard.layers.is_empty() {
                    shard
                        .layers
                        .insert("0".to_string(), Layer::new("0".to_string()));
                }
                // Preserve shared definitions for INSERT/linetype consistency.
                shard.blocks = self.blocks.clone();
                shard.linetypes = self.linetypes.clone();
                shard.update_bounds();
                shards.push(shard.serialize_snapshot()?);
            }
        }

        if shards.is_empty() {
            return Ok(vec![self.serialize_snapshot()?]);
        }

        Ok(shards)
    }

    /// Merge multiple snapshot shards into one geometry dataset.
    pub fn deserialize_snapshot_shards(shards: &[Vec<u8>]) -> Result<Self, RkyvGeometryError> {
        if shards.is_empty() {
            return Ok(GeometryData::new());
        }

        let mut merged = GeometryData::new();
        merged.entities.clear();
        merged.layers.clear();
        merged.blocks.clear();

        for shard_bytes in shards {
            let shard = GeometryData::deserialize_snapshot(shard_bytes)?;
            merged.entities.extend(shard.entities);
            for (name, layer) in shard.layers {
                merged.layers.entry(name).or_insert(layer);
            }
            for (name, block) in shard.blocks {
                merged.blocks.entry(name).or_insert(block);
            }
            for (name, linetype) in shard.linetypes.linetypes {
                merged.linetypes.linetypes.entry(name).or_insert(linetype);
            }
        }

        if merged.layers.is_empty() {
            merged
                .layers
                .insert("0".to_string(), Layer::new("0".to_string()));
        }
        merged.update_bounds();
        Ok(merged)
    }
}

impl TextMetadataSnapshot {
    /// Serialize text metadata into rkyv bytes.
    pub fn to_rkyv_bytes(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        rkyv_to_bytes(self)
    }

    /// Deserialize text metadata from rkyv bytes.
    pub fn from_rkyv_bytes(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        validate_external_payload_size(bytes.len())?;
        rkyv_from_bytes(bytes)
    }

    /// Serialize text metadata with versioned snapshot header.
    pub fn serialize_snapshot(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        let payload = rkyv_to_bytes(self)?;
        Ok(wrap_snapshot_bytes(&payload, 0))
    }

    /// Deserialize text metadata from versioned snapshot header.
    pub fn deserialize_snapshot(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        if let Some((header, payload)) = parse_snapshot_header(bytes)? {
            validate_external_payload_size(payload.len())?;
            validate_snapshot_header(header, payload, false)?;
            return rkyv_from_bytes(payload);
        }

        validate_external_payload_size(bytes.len())?;
        rkyv_from_bytes(bytes)
    }
}

impl GeometryDelta {
    /// Serialize geometry delta into rkyv bytes (validated on decode)
    pub fn to_rkyv_bytes(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        rkyv_to_bytes(self)
    }

    /// Deserialize geometry delta from rkyv bytes with validation
    pub fn from_rkyv_bytes(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        validate_external_payload_size(bytes.len())?;
        rkyv_from_bytes(bytes)
    }

    /// Serialize geometry delta with a versioned snapshot header
    pub fn serialize_delta(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        let payload = rkyv_to_bytes(self)?;
        Ok(wrap_snapshot_bytes(&payload, SNAPSHOT_FLAG_DELTA))
    }

    /// Deserialize geometry delta from a versioned snapshot header
    /// Falls back to raw rkyv bytes when no header is present.
    pub fn deserialize_delta(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        if let Some((header, payload)) = parse_snapshot_header(bytes)? {
            validate_external_payload_size(payload.len())?;
            validate_snapshot_header(header, payload, true)?;
            return rkyv_from_bytes(payload);
        }

        validate_external_payload_size(bytes.len())?;
        rkyv_from_bytes(bytes)
    }
}

impl Default for GeometryDelta {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn test_entity_creation_and_id() {
        let id = Uuid::new_v4();
        let entity = Entity::Line {
            id,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "default".to_string(),
        };

        assert_eq!(entity.id(), id);
        assert_eq!(entity.layer(), "default");
    }

    #[test]
    fn test_geometry_data_operations() {
        let mut geometry = GeometryData::new();
        assert!(geometry.entities.is_empty());

        let entity = Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(5.0, 5.0),
            radius: 2.0,
            style: LineStyle::default(),
            layer: "circles".to_string(),
        };

        let entity_id = entity.id();
        geometry.add_entity(entity);

        assert_eq!(geometry.entities.len(), 1);
        assert!(geometry.find_entity(entity_id).is_some());

        let removed = geometry.remove_entity(entity_id);
        assert!(removed.is_some());
        assert!(geometry.entities.is_empty());
    }

    #[test]
    fn test_geometry_delta_operations() {
        let mut delta = GeometryDelta::new();
        assert!(delta.is_empty());

        let entity = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(5.0, 5.0),
            style: LineStyle::default(),
            layer: "lines".to_string(),
        };

        delta.add_entity(entity);
        assert!(!delta.is_empty());
        assert_eq!(delta.added.len(), 1);
    }

    #[test]
    fn test_bounding_box_calculations() {
        let line = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(1.0, 2.0),
            end: Point2D::new(5.0, 8.0),
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let bounds = line.bounding_box();
        assert_eq!(bounds.min.x, 1.0);
        assert_eq!(bounds.min.y, 2.0);
        assert_eq!(bounds.max.x, 5.0);
        assert_eq!(bounds.max.y, 8.0);
    }

    #[test]
    fn test_serialization() {
        let entity = Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(10.0, 20.0),
            radius: 5.0,
            style: LineStyle::default(),
            layer: "test_layer".to_string(),
        };

        // Test JSON serialization
        let json = serde_json::to_string(&entity).expect("Failed to serialize entity");
        let deserialized: Entity =
            serde_json::from_str(&json).expect("Failed to deserialize entity");

        assert_eq!(entity.id(), deserialized.id());
        assert_eq!(entity.layer(), deserialized.layer());
    }

    #[test]
    fn test_geometry_data_serialization() {
        let mut geometry = GeometryData::new();
        geometry.add_entity(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "lines".to_string(),
        });

        let json = serde_json::to_string(&geometry).expect("Failed to serialize geometry data");
        let deserialized: GeometryData =
            serde_json::from_str(&json).expect("Failed to deserialize geometry data");

        assert_eq!(geometry.entities.len(), deserialized.entities.len());
    }

    #[test]
    fn test_update_bounds_with_multiple_entities() {
        let mut geometry = GeometryData::new();

        // Add a line
        geometry.add_entity(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(10.0, 20.0),
            end: Point2D::new(50.0, 80.0),
            style: LineStyle::default(),
            layer: "lines".to_string(),
        });

        // Add a circle
        geometry.add_entity(Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(100.0, 100.0),
            radius: 25.0,
            style: LineStyle::default(),
            layer: "circles".to_string(),
        });

        // Bounds should encompass both entities
        assert_eq!(geometry.bounds.min.x, 10.0);
        assert_eq!(geometry.bounds.min.y, 20.0);
        assert_eq!(geometry.bounds.max.x, 125.0); // circle center + radius
        assert_eq!(geometry.bounds.max.y, 125.0);
    }

    #[test]
    fn test_update_bounds_after_direct_entity_assignment() {
        // This test simulates the DXF parser optimization where entities
        // are directly assigned instead of using add_entity()
        let mut geometry = GeometryData::new();

        let entities = vec![
            Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(10278.94, -137707.08),
                end: Point2D::new(932938.23, 648.21),
                style: LineStyle::default(),
                layer: "test".to_string(),
            },
            Entity::Circle {
                id: Uuid::new_v4(),
                center: Point2D::new(500000.0, -50000.0),
                radius: 1000.0,
                style: LineStyle::default(),
                layer: "test".to_string(),
            },
        ];

        // Directly assign entities (like DXF parser does)
        geometry.entities = entities;

        // Manually call update_bounds (like DXF parser does)
        geometry.update_bounds();

        // Verify bounds are calculated correctly
        assert_eq!(geometry.bounds.min.x, 10278.94);
        assert_eq!(geometry.bounds.min.y, -137707.08);
        assert_eq!(geometry.bounds.max.x, 932938.23);
        assert_eq!(geometry.bounds.max.y, 648.21);
    }

    #[test]
    fn test_empty_geometry_bounds() {
        let geometry = GeometryData::new();

        // Empty geometry should have origin bounds
        assert_eq!(geometry.bounds.min.x, 0.0);
        assert_eq!(geometry.bounds.min.y, 0.0);
        assert_eq!(geometry.bounds.max.x, 0.0);
        assert_eq!(geometry.bounds.max.y, 0.0);
    }

    #[test]
    fn test_text_entity_bounding_box() {
        let text = Entity::Text {
            id: Uuid::new_v4(),
            position: Point2D::new(100.0, 200.0),
            content: "Test".to_string(),
            height: 10.0,
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "text".to_string(),
            text_style: None,
        };

        let bounds = text.bounding_box();

        // Text should have estimated width based on character count
        // 4 chars * 0.6 * 10.0 height = 24.0 width + padding
        assert!(bounds.max.x > bounds.min.x);
        assert!(bounds.max.y > bounds.min.y);
        assert!(bounds.max.x - bounds.min.x > 20.0); // At least 20 units wide
    }

    #[test]
    fn rotated_right_aligned_text_bounds_include_the_compressed_label() {
        let text = Entity::Text {
            id: Uuid::new_v4(),
            position: Point2D::new(100.0, 200.0),
            content: "钢筋".into(),
            height: 10.0,
            rotation: std::f64::consts::FRAC_PI_2,
            style: LineStyle::default(),
            layer: "0".into(),
            text_style: Some(
                TextStyle::default()
                    .with_width_factor(0.75)
                    .with_alignment(crate::TextAlignment::Right),
            ),
        };
        let bounds = text.bounding_box();
        assert!((bounds.min.y - 183.0).abs() < 1e-6);
        assert!((bounds.max.y - 202.0).abs() < 1e-6);
        assert!((bounds.min.x - 88.0).abs() < 1e-6);
        assert!((bounds.max.x - 102.0).abs() < 1e-6);
    }

    #[test]
    fn test_circle_bounding_box() {
        let circle = Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(50.0, 50.0),
            radius: 10.0,
            style: LineStyle::default(),
            layer: "circles".to_string(),
        };

        let bounds = circle.bounding_box();

        assert_eq!(bounds.min.x, 40.0); // center - radius
        assert_eq!(bounds.min.y, 40.0);
        assert_eq!(bounds.max.x, 60.0); // center + radius
        assert_eq!(bounds.max.y, 60.0);
    }

    #[test]
    fn test_polyline_bounding_box() {
        let polyline = Entity::Polyline {
            id: Uuid::new_v4(),
            points: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(100.0, 50.0),
                Point2D::new(50.0, 100.0),
            ],
            bulges: vec![0.0, 0.0, 0.0],
            closed: false,
            style: LineStyle::default(),
            layer: "polylines".to_string(),
        };

        let bounds = polyline.bounding_box();

        assert_eq!(bounds.min.x, 0.0);
        assert_eq!(bounds.min.y, 0.0);
        assert_eq!(bounds.max.x, 100.0);
        assert_eq!(bounds.max.y, 100.0);
    }

    #[test]
    fn test_polyline_bounding_box_with_bulge() {
        let polyline = Entity::Polyline {
            id: Uuid::new_v4(),
            points: vec![Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0)],
            bulges: vec![1.0, 0.0],
            closed: false,
            style: LineStyle::default(),
            layer: "polylines".to_string(),
        };

        let bounds = polyline.bounding_box();

        assert!((bounds.min.x - 0.0).abs() < 1e-6);
        assert!((bounds.max.x - 10.0).abs() < 1e-6);
        assert!((bounds.min.y + 5.0).abs() < 1e-6);
        assert!((bounds.max.y - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_text_metadata_snapshot_roundtrip() {
        let mut geometry = GeometryData::new();
        let text_style = TextStyle::new("Noto Sans SC".to_string())
            .with_fallback_chain(vec!["WenQuanYi Micro Hei".to_string()])
            .with_script_hint(Some(crate::TextScript::Cjk))
            .with_shx(false)
            .with_style_name(Some("ANNOT".to_string()));

        geometry.add_entity(Entity::Text {
            id: Uuid::new_v4(),
            position: Point2D::new(10.0, 20.0),
            content: "桥梁标注".to_string(),
            height: 2.5,
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "TEXT".to_string(),
            text_style: Some(text_style),
        });

        let snapshot = geometry.build_text_metadata_snapshot();
        assert_eq!(snapshot.total_texts, 1);
        assert_eq!(snapshot.shx_texts, 0);
        assert_eq!(snapshot.runs.len(), 1);
        assert_eq!(snapshot.style_table.len(), 1);

        let bytes = geometry
            .serialize_text_metadata_snapshot()
            .expect("serialize text metadata");
        let decoded = GeometryData::deserialize_text_metadata_snapshot(&bytes)
            .expect("deserialize text metadata");

        assert_eq!(decoded.total_texts, 1);
        assert_eq!(decoded.runs.len(), 1);
        assert_eq!(decoded.style_table.len(), 1);
    }

    #[test]
    fn test_snapshot_layer_shards_roundtrip() {
        let mut geometry = GeometryData::new();
        geometry
            .layers
            .insert("A".to_string(), Layer::new("A".to_string()));
        geometry
            .layers
            .insert("B".to_string(), Layer::new("B".to_string()));

        geometry.add_entity(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 0.0),
            style: LineStyle::default(),
            layer: "A".to_string(),
        });
        geometry.add_entity(Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(5.0, 5.0),
            radius: 2.0,
            style: LineStyle::default(),
            layer: "A".to_string(),
        });
        geometry.add_entity(Entity::Text {
            id: Uuid::new_v4(),
            position: Point2D::new(20.0, 10.0),
            content: "Shard".to_string(),
            height: 2.5,
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "B".to_string(),
            text_style: None,
        });

        let shards = geometry
            .serialize_snapshot_layer_shards(1)
            .expect("serialize layer shards");
        assert!(shards.len() >= 3);

        let merged =
            GeometryData::deserialize_snapshot_shards(&shards).expect("deserialize layer shards");
        assert_eq!(merged.entities.len(), geometry.entities.len());
        assert!(merged.layers.contains_key("A"));
        assert!(merged.layers.contains_key("B"));
    }
}
