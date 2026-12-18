use crate::{
    Color, Entity, FileFormat, FileParser, GeometryData, Layer, LineStyle, LineType, ParseConfig,
    ParseError, ParseResult, Point2D,
};
use hycad_core_types::{
    BlockAttributeInstance, FontMapper, TextAlignment, TextFlowDirection, TextInlineRun, TextStyle,
    VerticalAlignment,
};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use tracing::{error, info, warn};

#[cfg(feature = "parallel")]
use rayon::prelude::*;
use uuid::Uuid;

static UNSUPPORTED_LOG_COUNT: AtomicUsize = AtomicUsize::new(0);

/// DXF file parser implementation with streaming support
///
/// # Color Parsing Support
///
/// This parser fully supports AutoCAD's color model including:
///
/// - **ACI Colors (1-255)**: AutoCAD Color Index with standard color mapping
/// - **ByLayer**: Entities inherit color from their layer
/// - **ByBlock**: Entities inherit color from their block (for block references)
/// - **True Color (RGB)**: 24-bit RGB colors (when supported by dxf-rs library)
/// - **Negative Color Values**: Layer off state (absolute value used for color)
///
/// ## DXF Color Group Codes
///
/// - Group code 62: ACI color index (0-255, or 256 for ByLayer)
/// - Group code 420: True color (24-bit RGB as integer 0x00RRGGBB)
/// - Negative values in group code 62: Indicate layer is off
///
/// ## Color Resolution
///
/// Colors are resolved in the following order:
/// 1. If entity has explicit color (ACI or RGB), use it
/// 2. If entity has ByLayer color, use layer's color
/// 3. If entity has ByBlock color, use block's color (or default)
///
/// ## Examples
///
/// ```rust,no_run
/// use hycad_parser::{DxfParser, FileParser};
/// use hycad_core_types::Entity;
/// use std::path::Path;
///
/// let parser = DxfParser::new();
/// let geometry = parser.parse_file(Path::new("drawing.dxf")).unwrap();
///
/// // Check entity colors
/// for entity in &geometry.entities {
///     match entity {
///         Entity::Line { style, .. } => {
///             println!("Line color: {:?}", style.color);
///         }
///         Entity::Circle { style, .. } => {
///             println!("Circle color: {:?}", style.color);
///         }
///         _ => {}
///     }
/// }
///
/// // Check layer colors
/// for (name, layer) in &geometry.layers {
///     println!("Layer {} color: {:?}", name, layer.color);
/// }
/// ```
pub struct DxfParser {
    config: ParseConfig,
    font_mapper: FontMapper,
}

#[derive(Debug, Clone, Default)]
struct DxfTextStyleDef {
    name: String,
    primary_font: Option<String>,
    big_font: Option<String>,
    fixed_height: Option<f64>,
    width_factor: Option<f32>,
    oblique_angle_deg: Option<f32>,
    flags: u16,
}

#[derive(Debug, Clone, Default)]
struct MTextControlOverrides {
    content: String,
    font_family: Option<String>,
    bold: Option<bool>,
    italic: Option<bool>,
    width_factor: Option<f32>,
    tracking: Option<f32>,
    oblique_angle_deg: Option<f32>,
    line_spacing_factor: Option<f32>,
    inline_runs: Vec<TextInlineRun>,
}

#[derive(Debug, Clone, PartialEq)]
struct MTextRunState {
    font_family: Option<String>,
    font_weight: Option<u16>,
    italic: Option<bool>,
    width_factor: Option<f32>,
    tracking: Option<f32>,
    oblique_angle_deg: Option<f32>,
    height_scale: f32,
    color: Option<Color>,
    underline: bool,
    overline: bool,
    strikethrough: bool,
}

impl Default for MTextRunState {
    fn default() -> Self {
        Self {
            font_family: None,
            font_weight: None,
            italic: None,
            width_factor: None,
            tracking: None,
            oblique_angle_deg: None,
            height_scale: 1.0,
            color: None,
            underline: false,
            overline: false,
            strikethrough: false,
        }
    }
}

impl DxfParser {
    /// Create a new DXF parser with default configuration
    pub fn new() -> Self {
        Self {
            config: ParseConfig::default(),
            font_mapper: FontMapper::new(),
        }
    }

    /// Create a new DXF parser with custom configuration
    pub fn with_config(config: ParseConfig) -> Self {
        Self {
            config,
            font_mapper: FontMapper::new(),
        }
    }

    /// Parse DXF entities from the drawing
    fn parse_entities(
        &self,
        drawing: &dxf::Drawing,
        style_defs: &HashMap<String, DxfTextStyleDef>,
    ) -> ParseResult<Vec<Entity>> {
        let raw_entities: Vec<&dxf::entities::Entity> =
            drawing.entities().take(self.config.max_entities).collect();

        if raw_entities.len() >= self.config.max_entities {
            warn!(
                "Reached maximum entity limit of {}",
                self.config.max_entities
            );
        }

        #[cfg(feature = "parallel")]
        let results: Vec<ParseResult<Option<Entity>>> = raw_entities
            .par_iter()
            .map(|entity| self.convert_dxf_entity(*entity, drawing, style_defs))
            .collect();

        #[cfg(not(feature = "parallel"))]
        let results: Vec<ParseResult<Option<Entity>>> = raw_entities
            .iter()
            .map(|entity| self.convert_dxf_entity(*entity, drawing, style_defs))
            .collect();

        let mut entities = Vec::new();
        for result in results {
            match result {
                Ok(Some(cad_entity)) => {
                    entities.push(cad_entity);
                }
                Ok(None) => {
                    // Entity type not supported, skip silently
                }
                Err(e) => {
                    if self.config.error_recovery {
                        warn!("Failed to parse entity, skipping: {}", e);
                        continue;
                    } else {
                        return Err(e);
                    }
                }
            }
        }

        Ok(entities)
    }

    /// Convert a DXF entity to our internal entity representation
    fn convert_dxf_entity(
        &self,
        entity: &dxf::entities::Entity,
        drawing: &dxf::Drawing,
        style_defs: &HashMap<String, DxfTextStyleDef>,
    ) -> ParseResult<Option<Entity>> {
        let layer_name = entity.common.layer.clone();
        let style = self.create_line_style(&entity.common, drawing);

        match &entity.specific {
            dxf::entities::EntityType::Line(line) => Ok(Some(Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(line.p1.x, line.p1.y),
                end: Point2D::new(line.p2.x, line.p2.y),
                style,
                layer: layer_name,
            })),
            dxf::entities::EntityType::Circle(circle) => Ok(Some(Entity::Circle {
                id: Uuid::new_v4(),
                center: Point2D::new(circle.center.x, circle.center.y),
                radius: circle.radius,
                style,
                layer: layer_name,
            })),
            dxf::entities::EntityType::Arc(arc) => Ok(Some(Entity::Arc {
                id: Uuid::new_v4(),
                center: Point2D::new(arc.center.x, arc.center.y),
                radius: arc.radius,
                start_angle: arc.start_angle.to_radians(),
                end_angle: arc.end_angle.to_radians(),
                style,
                layer: layer_name,
            })),
            dxf::entities::EntityType::Polyline(polyline) => {
                let mut points = Vec::new();
                let mut bulges = Vec::new();
                for vertex in polyline.vertices() {
                    points.push(Point2D::new(vertex.location.x, vertex.location.y));
                    bulges.push(vertex.bulge);
                }
                if !points.is_empty() {
                    Ok(Some(Entity::Polyline {
                        id: Uuid::new_v4(),
                        points,
                        bulges,
                        closed: polyline.is_closed(),
                        style,
                        layer: layer_name,
                    }))
                } else {
                    Ok(None)
                }
            }
            dxf::entities::EntityType::LwPolyline(lwpolyline) => {
                let mut points = Vec::new();
                let mut bulges = Vec::new();
                for vertex in &lwpolyline.vertices {
                    points.push(Point2D::new(vertex.x, vertex.y));
                    bulges.push(vertex.bulge);
                }
                if !points.is_empty() {
                    Ok(Some(Entity::Polyline {
                        id: Uuid::new_v4(),
                        points,
                        bulges,
                        closed: lwpolyline.is_closed(),
                        style,
                        layer: layer_name,
                    }))
                } else {
                    Ok(None)
                }
            }
            dxf::entities::EntityType::Ellipse(ellipse) => Ok(Some(Entity::Ellipse {
                id: Uuid::new_v4(),
                center: Point2D::new(ellipse.center.x, ellipse.center.y),
                major_axis: Point2D::new(ellipse.major_axis.x, ellipse.major_axis.y),
                minor_axis_ratio: ellipse.minor_axis_ratio,
                start_angle: ellipse.start_parameter,
                end_angle: ellipse.end_parameter,
                style,
                layer: layer_name,
            })),
            dxf::entities::EntityType::Text(text) => {
                let mut text_style =
                    self.extract_text_style(&text.text_style_name, style_defs, None);
                let text_width_factor = Some(text.relative_x_scale_factor as f32)
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .unwrap_or(text_style.width_factor);
                let horizontal_alignment =
                    Self::map_text_alignment(text.horizontal_text_justification);
                let vertical_alignment = if matches!(
                    text.horizontal_text_justification,
                    dxf::enums::HorizontalTextJustification::Middle
                ) {
                    // DXF's special "Middle" mode centers on the alignment
                    // point in both axes, independently of group 73.
                    VerticalAlignment::Middle
                } else {
                    Self::map_text_vertical_alignment(text.vertical_text_justification)
                };
                text_style = text_style
                    .with_mtext(false)
                    .with_alignment(horizontal_alignment)
                    .with_vertical_alignment(vertical_alignment)
                    .with_width_factor(text_width_factor)
                    .with_oblique_angle(text.oblique_angle as f32);

                let is_two_point_alignment = matches!(
                    text.horizontal_text_justification,
                    dxf::enums::HorizontalTextJustification::Aligned
                        | dxf::enums::HorizontalTextJustification::Fit
                );
                let use_second_anchor = !is_two_point_alignment
                    && (text.horizontal_text_justification
                        != dxf::enums::HorizontalTextJustification::Left
                        || text.vertical_text_justification
                            != dxf::enums::VerticalTextJustification::Baseline);
                let anchor_point = if use_second_anchor {
                    &text.second_alignment_point
                } else {
                    &text.location
                };
                let rotation = if is_two_point_alignment {
                    let dx = text.second_alignment_point.x - text.location.x;
                    let dy = text.second_alignment_point.y - text.location.y;
                    if dx.hypot(dy) > 1.0e-12 {
                        text_style = text_style.with_reference_width(Some(dx.hypot(dy) as f32));
                        dy.atan2(dx)
                    } else {
                        text.rotation.to_radians()
                    }
                } else {
                    text.rotation.to_radians()
                };
                let content = self.decode_text_with_font(&text.value, &text_style.font_family);
                Ok(Some(Entity::Text {
                    id: Uuid::new_v4(),
                    position: Point2D::new(anchor_point.x, anchor_point.y),
                    content,
                    height: text.text_height,
                    rotation,
                    style,
                    layer: layer_name,
                    text_style: Some(text_style),
                }))
            }
            dxf::entities::EntityType::MText(mtext) => {
                let base = self.extract_text_style(&mtext.text_style_name, style_defs, None);
                let mut raw = mtext.extended_text.concat();
                raw.push_str(&mtext.text);
                let (content, mut text_style) =
                    self.project_mtext_at_height(&raw, base, mtext.initial_text_height as f32);
                let (alignment, vertical_alignment) =
                    Self::map_mtext_attachment(mtext.attachment_point);
                text_style = text_style
                    .with_mtext(true)
                    .with_alignment(alignment)
                    .with_vertical_alignment(vertical_alignment)
                    .with_reference_width(
                        Some(mtext.reference_rectangle_width as f32)
                            .filter(|value| value.is_finite() && *value > 0.0),
                    )
                    .with_reference_height(
                        Some(mtext.vertical_height as f32)
                            .filter(|value| value.is_finite() && *value > 0.0),
                    )
                    .with_drawing_direction(Some(Self::map_mtext_drawing_direction(
                        mtext.drawing_direction,
                    )));

                if mtext.line_spacing_factor.is_finite() && mtext.line_spacing_factor > 0.0 {
                    text_style =
                        text_style.with_line_spacing_factor(mtext.line_spacing_factor as f32);
                }
                Ok(Some(Entity::Text {
                    id: Uuid::new_v4(),
                    position: Point2D::new(mtext.insertion_point.x, mtext.insertion_point.y),
                    content,
                    height: mtext.initial_text_height,
                    rotation: Self::mtext_rotation_radians(mtext),
                    style,
                    layer: layer_name,
                    text_style: Some(text_style),
                }))
            }
            dxf::entities::EntityType::Spline(spline) => {
                let mut control_points = Vec::new();
                for point in &spline.control_points {
                    control_points.push(Point2D::new(point.x, point.y));
                }

                // Parse weights for rational B-splines (NURBS)
                // Empty weights Vec indicates non-rational B-spline
                let weights = spline.weight_values.clone();

                if !control_points.is_empty() {
                    Ok(Some(Entity::Spline {
                        id: Uuid::new_v4(),
                        control_points,
                        degree: spline.degree_of_curve,
                        closed: spline.is_closed(),
                        knots: spline.knot_values.clone(),
                        weights,
                        style,
                        layer: layer_name,
                    }))
                } else {
                    Ok(None)
                }
            }
            dxf::entities::EntityType::RotatedDimension(dim) => {
                // RotatedDimension has a rotation_angle that defines the angle of the dimension line
                // relative to the X-axis. This is crucial for correct rendering.
                //
                // DXF definition points for RotatedDimension:
                // - definition_point_1 (base, Group 10,20,30): Point on the dimension line
                // - definition_point_2 (Group 13,23,33): First extension line origin
                // - definition_point_3 (Group 14,24,34): Second extension line origin
                // - text_mid_point (Group 11,21,31): Text position
                // - rotation_angle: Angle of dimension line from X-axis (in degrees in DXF)

                let rotation_rad = dim.rotation_angle.to_radians();

                Ok(Some(Entity::Dimension {
                    id: Uuid::new_v4(),
                    dimension_type: hycad_core_types::DimensionType::Linear,
                    geometry_block: Self::dimension_geometry_block(&dim.dimension_base.block_name),
                    definition_point: Point2D::new(
                        dim.dimension_base.definition_point_1.x,
                        dim.dimension_base.definition_point_1.y,
                    ),
                    text_midpoint: Point2D::new(
                        dim.dimension_base.text_mid_point.x,
                        dim.dimension_base.text_mid_point.y,
                    ),
                    definition_point_1: Some(Point2D::new(
                        dim.definition_point_2.x,
                        dim.definition_point_2.y,
                    )),
                    definition_point_2: Some(Point2D::new(
                        dim.definition_point_3.x,
                        dim.definition_point_3.y,
                    )),
                    definition_point_3: None,
                    text: dim.dimension_base.text.clone(),
                    text_rotation: rotation_rad,
                    dimension_style: dim.dimension_base.dimension_style_name.clone(),
                    measurement: dim.dimension_base.actual_measurement,
                    style,
                    layer: layer_name,
                }))
            }
            dxf::entities::EntityType::RadialDimension(dim) => Ok(Some(Entity::Dimension {
                id: Uuid::new_v4(),
                dimension_type: hycad_core_types::DimensionType::Radial,
                geometry_block: Self::dimension_geometry_block(&dim.dimension_base.block_name),
                definition_point: Point2D::new(
                    dim.dimension_base.definition_point_1.x,
                    dim.dimension_base.definition_point_1.y,
                ),
                text_midpoint: Point2D::new(
                    dim.dimension_base.text_mid_point.x,
                    dim.dimension_base.text_mid_point.y,
                ),
                definition_point_1: Some(Point2D::new(
                    dim.definition_point_2.x,
                    dim.definition_point_2.y,
                )),
                definition_point_2: None,
                definition_point_3: None,
                text: dim.dimension_base.text.clone(),
                text_rotation: 0.0, // DXF text rotation not directly available in dxf-rs
                dimension_style: dim.dimension_base.dimension_style_name.clone(),
                measurement: dim.dimension_base.actual_measurement,
                style,
                layer: layer_name,
            })),
            dxf::entities::EntityType::DiameterDimension(dim) => Ok(Some(Entity::Dimension {
                id: Uuid::new_v4(),
                dimension_type: hycad_core_types::DimensionType::Diameter,
                geometry_block: Self::dimension_geometry_block(&dim.dimension_base.block_name),
                definition_point: Point2D::new(
                    dim.dimension_base.definition_point_1.x,
                    dim.dimension_base.definition_point_1.y,
                ),
                text_midpoint: Point2D::new(
                    dim.dimension_base.text_mid_point.x,
                    dim.dimension_base.text_mid_point.y,
                ),
                definition_point_1: Some(Point2D::new(
                    dim.definition_point_2.x,
                    dim.definition_point_2.y,
                )),
                definition_point_2: None,
                definition_point_3: None,
                text: dim.dimension_base.text.clone(),
                text_rotation: 0.0,
                dimension_style: dim.dimension_base.dimension_style_name.clone(),
                measurement: dim.dimension_base.actual_measurement,
                style,
                layer: layer_name,
            })),
            dxf::entities::EntityType::Insert(insert) => Ok(Some(Entity::Insert {
                id: Uuid::new_v4(),
                block_name: insert.name.clone(),
                position: Point2D::new(insert.location.x, insert.location.y),
                scale: Point2D::new(insert.x_scale_factor, insert.y_scale_factor),
                rotation: insert.rotation.to_radians(),
                style,
                layer: layer_name,
                attributes: insert
                    .attributes()
                    .map(|attribute| BlockAttributeInstance {
                        tag: attribute.attribute_tag.clone(),
                        value: attribute.value.clone(),
                    })
                    .collect(),
            })),
            dxf::entities::EntityType::Solid(solid) => Ok(Some(Entity::Solid {
                id: Uuid::new_v4(),
                point1: Point2D::new(solid.first_corner.x, solid.first_corner.y),
                point2: Point2D::new(solid.second_corner.x, solid.second_corner.y),
                point3: Point2D::new(solid.fourth_corner.x, solid.fourth_corner.y), // DXF order: 1-2-4-3
                point4: Point2D::new(solid.third_corner.x, solid.third_corner.y),
                style,
                layer: layer_name,
            })),
            dxf::entities::EntityType::Leader(leader) => {
                let vertices: Vec<Point2D> = leader
                    .vertices
                    .iter()
                    .map(|v| Point2D::new(v.x, v.y))
                    .collect();
                if vertices.len() >= 2 {
                    Ok(Some(Entity::Leader {
                        id: Uuid::new_v4(),
                        vertices,
                        arrow_type: hycad_core_types::ArrowType::ClosedFilled,
                        arrow_size: 2.5,
                        annotation_text: None,
                        annotation_position: None,
                        style,
                        layer: layer_name,
                    }))
                } else {
                    Ok(None)
                }
            }
            // Point entity not available in dxf 0.6, skip for now
            _ => {
                // Log unsupported entity types with details for analysis
                let log_index = UNSUPPORTED_LOG_COUNT.fetch_add(1, Ordering::Relaxed);
                if log_index < 10 {
                    warn!(
                        "Unsupported entity #{}: layer='{}', color={:?} (This could be SOLID/HATCH/IMAGE - likely text background)",
                        log_index + 1,
                        entity.common.layer,
                        self.resolve_entity_color(&entity.common)
                    );

                    if log_index == 9 {
                        info!("(Further unsupported entities will not be logged)");
                    }
                }
                Ok(None)
            }
        }
    }

    /// Extract text style from DXF text style table + inline MTEXT control overrides.
    fn extract_text_style(
        &self,
        style_name: &str,
        style_defs: &HashMap<String, DxfTextStyleDef>,
        mtext_overrides: Option<&MTextControlOverrides>,
    ) -> TextStyle {
        let style_key = style_name.trim().to_uppercase();
        let style_def = style_defs.get(&style_key);

        let mut source_font_name = if let Some(def) = style_def {
            def.primary_font
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .or_else(|| {
                    def.big_font
                        .as_deref()
                        .filter(|value| !value.trim().is_empty())
                })
                .unwrap_or(style_name)
                .trim()
                .to_string()
        } else {
            style_name.trim().to_string()
        };

        if source_font_name.is_empty() {
            source_font_name = "txt".to_string();
        }

        if let Some(overrides) =
            mtext_overrides.filter(|overrides| overrides.inline_runs.is_empty())
        {
            if let Some(font) = &overrides.font_family {
                if !font.trim().is_empty() {
                    source_font_name = font.trim().to_string();
                }
            }
        }

        let resolved = self.font_mapper.resolve_font_chain(&source_font_name);

        let mut text_style = TextStyle::new(resolved.primary)
            .with_fallback_chain(resolved.fallbacks)
            .with_script_hint(resolved.script_hint)
            .with_shx(resolved.is_shx)
            .with_weight(400)
            .with_alignment(TextAlignment::Left)
            .with_style_name({
                let trimmed = style_name.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            });

        if let Some(def) = style_def {
            if let Some(font) = def
                .primary_font
                .as_deref()
                .filter(|font| font.trim() == source_font_name)
            {
                text_style = text_style.with_source_font(font);
            }
            if let Some(width_factor) = def.width_factor {
                text_style = text_style.with_width_factor(width_factor);
            }
            if let Some(oblique) = def.oblique_angle_deg {
                text_style = text_style.with_oblique_angle(oblique);
            }
            if let Some(fixed_height) = def.fixed_height {
                if fixed_height > 0.0 {
                    text_style = text_style.with_line_spacing_factor(1.0);
                }
            }
            if (def.flags & 4) != 0 {
                text_style =
                    text_style.with_vertical_alignment(hycad_core_types::VerticalAlignment::Middle);
            }
        }

        // Try to infer properties from style name when metadata is incomplete.
        let style_lower = style_name.to_lowercase();
        if style_lower.contains("bold") {
            text_style = text_style.with_weight(700);
        }
        if style_lower.contains("italic") || style_lower.contains("oblique") {
            text_style = text_style.with_italic(true);
        }

        // Once scoped runs exist, applying their last override to the whole
        // entity would retroactively restyle preceding text. Plain legacy
        // overrides keep the former whole-style fallback behavior.
        if let Some(overrides) =
            mtext_overrides.filter(|overrides| overrides.inline_runs.is_empty())
        {
            if let Some(bold) = overrides.bold {
                text_style = text_style.with_weight(if bold { 700 } else { 400 });
            }
            if let Some(italic) = overrides.italic {
                text_style = text_style.with_italic(italic);
            }
            if let Some(width_factor) = overrides.width_factor {
                text_style = text_style.with_width_factor(width_factor);
            }
            if let Some(tracking) = overrides.tracking {
                text_style = text_style.with_tracking(tracking);
            }
            if let Some(oblique_angle_deg) = overrides.oblique_angle_deg {
                text_style = text_style.with_oblique_angle(oblique_angle_deg);
            }
            if let Some(line_spacing_factor) = overrides.line_spacing_factor {
                text_style = text_style.with_line_spacing_factor(line_spacing_factor);
            }
        }

        text_style
    }

    fn map_text_alignment(alignment: dxf::enums::HorizontalTextJustification) -> TextAlignment {
        match alignment {
            dxf::enums::HorizontalTextJustification::Left => TextAlignment::Left,
            dxf::enums::HorizontalTextJustification::Center => TextAlignment::Center,
            dxf::enums::HorizontalTextJustification::Right => TextAlignment::Right,
            dxf::enums::HorizontalTextJustification::Aligned => TextAlignment::Aligned,
            dxf::enums::HorizontalTextJustification::Middle => TextAlignment::Middle,
            dxf::enums::HorizontalTextJustification::Fit => TextAlignment::Fit,
        }
    }

    fn mtext_rotation_radians(mtext: &dxf::entities::MText) -> f64 {
        // AutoCAD may encode MTEXT orientation as group 11/21/31 or group 50.
        // Its normal serialized representation is the X-axis direction vector,
        // so a non-default vector is authoritative. Unlike TEXT rotation,
        // MTEXT group 50 is defined in radians and dxf-rs preserves that raw
        // value; converting it as degrees would silently flatten rotations.
        let x = mtext.x_axis_direction.x;
        let y = mtext.x_axis_direction.y;
        if x.is_finite()
            && y.is_finite()
            && x.hypot(y) > 1.0e-12
            && ((x - 1.0).abs() > 1.0e-12 || y.abs() > 1.0e-12)
        {
            y.atan2(x)
        } else if mtext.rotation_angle.is_finite() && mtext.rotation_angle.abs() > 1.0e-12 {
            mtext.rotation_angle
        } else {
            0.0
        }
    }

    fn dimension_geometry_block(block_name: &str) -> Option<String> {
        let block_name = block_name.trim();
        if block_name.is_empty() || block_name.eq_ignore_ascii_case("*MODEL_SPACE") {
            None
        } else {
            Some(block_name.to_string())
        }
    }

    fn map_text_vertical_alignment(
        alignment: dxf::enums::VerticalTextJustification,
    ) -> VerticalAlignment {
        match alignment {
            dxf::enums::VerticalTextJustification::Baseline => VerticalAlignment::Baseline,
            dxf::enums::VerticalTextJustification::Bottom => VerticalAlignment::Bottom,
            dxf::enums::VerticalTextJustification::Middle => VerticalAlignment::Middle,
            dxf::enums::VerticalTextJustification::Top => VerticalAlignment::Top,
        }
    }

    fn map_mtext_attachment(
        attachment: dxf::enums::AttachmentPoint,
    ) -> (TextAlignment, VerticalAlignment) {
        match attachment {
            dxf::enums::AttachmentPoint::TopLeft => (TextAlignment::Left, VerticalAlignment::Top),
            dxf::enums::AttachmentPoint::TopCenter => {
                (TextAlignment::Center, VerticalAlignment::Top)
            }
            dxf::enums::AttachmentPoint::TopRight => (TextAlignment::Right, VerticalAlignment::Top),
            dxf::enums::AttachmentPoint::MiddleLeft => {
                (TextAlignment::Left, VerticalAlignment::Middle)
            }
            dxf::enums::AttachmentPoint::MiddleCenter => {
                (TextAlignment::Center, VerticalAlignment::Middle)
            }
            dxf::enums::AttachmentPoint::MiddleRight => {
                (TextAlignment::Right, VerticalAlignment::Middle)
            }
            dxf::enums::AttachmentPoint::BottomLeft => {
                (TextAlignment::Left, VerticalAlignment::Bottom)
            }
            dxf::enums::AttachmentPoint::BottomCenter => {
                (TextAlignment::Center, VerticalAlignment::Bottom)
            }
            dxf::enums::AttachmentPoint::BottomRight => {
                (TextAlignment::Right, VerticalAlignment::Bottom)
            }
        }
    }

    fn map_mtext_drawing_direction(direction: dxf::enums::DrawingDirection) -> TextFlowDirection {
        match direction {
            dxf::enums::DrawingDirection::LeftToRight => TextFlowDirection::LeftToRight,
            dxf::enums::DrawingDirection::TopToBottom => TextFlowDirection::TopToBottom,
            dxf::enums::DrawingDirection::ByStyle => TextFlowDirection::ByStyle,
        }
    }

    /// Create line style from DXF entity common properties
    fn create_line_style(
        &self,
        common: &dxf::entities::EntityCommon,
        _drawing: &dxf::Drawing,
    ) -> LineStyle {
        use hycad_core_types::Lineweight;

        let color = self.resolve_entity_color(common);
        let line_type = self.convert_dxf_line_type(&common.line_type_name);

        // DXF lineweight_enum_value:
        // - -3: Default
        // - -2: ByBlock
        // - -1: ByLayer
        // - 0: 0.00mm (but often means "not set" in DXF files, treat as ByLayer)
        // - 1-211: lineweight in 1/100 mm
        //
        // Many DXF files don't explicitly set lineweight (value = 0), which should
        // be treated as ByLayer for proper AutoCAD compatibility.
        let raw_value = common.lineweight_enum_value;
        let lineweight = if raw_value == 0 {
            // Treat 0 as ByLayer (most common case in DXF files)
            Lineweight::ByLayer
        } else {
            Lineweight::from_dxf_enum(raw_value)
        };

        // Get width for backward compatibility
        let width = lineweight.to_millimeters().unwrap_or(0.25);

        // Store original linetype name for accurate rendering
        let linetype_name = if common.line_type_name.is_empty()
            || common.line_type_name.eq_ignore_ascii_case("BYLAYER")
            || common.line_type_name.eq_ignore_ascii_case("BYBLOCK")
        {
            None
        } else {
            Some(common.line_type_name.to_uppercase())
        };

        LineStyle {
            color,
            width,
            line_type,
            lineweight,
            linetype_name,
        }
    }

    /// Resolves the color of an entity, prioritizing True Color over ACI.
    fn resolve_entity_color(&self, common: &dxf::entities::EntityCommon) -> Color {
        // Prioritize true color (group code 420) if it exists and is non-zero
        // DXF stores true color as 24-bit integer: 0x00RRGGBB
        if common.color_24_bit != 0 {
            let r = ((common.color_24_bit >> 16) & 0xFF) as u8;
            let g = ((common.color_24_bit >> 8) & 0xFF) as u8;
            let b = (common.color_24_bit & 0xFF) as u8;
            return Color::Rgb(r, g, b);
        }

        // Fallback to ACI color (group code 62)
        if common.color.is_by_layer() {
            Color::ByLayer
        } else if common.color.is_by_block() {
            Color::ByBlock
        } else {
            let index = common.color.index().unwrap_or(7); // Default to white (7)
            Color::Index(index as u8)
        }
    }

    /// Parse true color from DXF entity (group code 420: 24-bit RGB)
    /// Parse layer color from DXF layer definition
    /// Handles:
    /// - Standard ACI color indices (1-255)
    /// - Negative color values (indicates layer is off, we use absolute value)
    /// - ByLayer/ByBlock special cases
    fn parse_layer_color(&self, layer: &dxf::tables::Layer) -> Color {
        // Check for special color types first
        if layer.color.is_by_layer() {
            return Color::ByLayer;
        }
        if layer.color.is_by_block() {
            return Color::ByBlock;
        }

        // Get the color index
        // In DXF, negative color values indicate the layer is off
        // We take the absolute value for the color itself
        let color_index = layer.color.index().unwrap_or(7);

        // Note: The layer on/off state is handled separately via layer.is_layer_on
        // We just extract the color value here
        Color::Index(color_index)
    }

    /// Convert DXF line type to our line type representation
    fn convert_dxf_line_type(&self, line_type_name: &str) -> LineType {
        match line_type_name.to_uppercase().as_str() {
            "CONTINUOUS" | "BYLAYER" | "BYBLOCK" => LineType::Solid,
            "DASHED" => LineType::Dashed,
            "DOTTED" => LineType::Dotted,
            "DASHDOT" => LineType::DashDot,
            _ => LineType::Solid, // Default to solid for unknown types
        }
    }

    /// Parse blocks from the DXF drawing
    fn parse_blocks(
        &self,
        drawing: &dxf::Drawing,
        style_defs: &HashMap<String, DxfTextStyleDef>,
    ) -> ParseResult<HashMap<String, hycad_core_types::BlockDefinition>> {
        let mut blocks = HashMap::new();

        for block in drawing.blocks() {
            let mut block_def = hycad_core_types::BlockDefinition::new(
                block.name.clone(),
                Point2D::new(block.base_point.x, block.base_point.y),
            );

            // Parse entities in the block
            for entity in &block.entities {
                match self.convert_dxf_entity(entity, drawing, style_defs) {
                    Ok(Some(cad_entity)) => {
                        block_def.entities.push(cad_entity);
                    }
                    Ok(None) => {
                        // Entity type not supported, skip
                    }
                    Err(e) => {
                        if self.config.error_recovery {
                            warn!("Failed to parse block entity, skipping: {}", e);
                            continue;
                        } else {
                            return Err(e);
                        }
                    }
                }
            }

            blocks.insert(block.name.clone(), block_def);
        }

        Ok(blocks)
    }

    /// Parse layers from the DXF drawing
    fn parse_layers(&self, drawing: &dxf::Drawing) -> ParseResult<HashMap<String, Layer>> {
        use hycad_core_types::Lineweight;

        let mut layers = HashMap::new();

        // Add default layer
        layers.insert("0".to_string(), Layer::new("0".to_string()));

        for layer in drawing.layers() {
            let mut cad_layer = Layer::new(layer.name.clone());
            // Defpoints layer should be hidden by default (used for dimension definition points)
            cad_layer.visible = if layer.name.to_uppercase() == "DEFPOINTS" {
                false
            } else {
                layer.is_layer_on
            };
            cad_layer.locked = false; // DXF 0.6 doesn't expose lock status directly

            // Parse layer color
            cad_layer.color = self.parse_layer_color(layer);

            // Parse layer linetype name
            // Store the original linetype name for accurate rendering
            let linetype_name = &layer.line_type_name;
            if !linetype_name.is_empty()
                && !linetype_name.eq_ignore_ascii_case("CONTINUOUS")
                && !linetype_name.eq_ignore_ascii_case("BYLAYER")
                && !linetype_name.eq_ignore_ascii_case("BYBLOCK")
            {
                cad_layer.linetype_name = Some(linetype_name.to_uppercase());
                // Also set line_type enum for backward compatibility
                cad_layer.line_type = self.convert_dxf_line_type(linetype_name);
            }

            // Parse layer lineweight
            // dxf-rs library uses different conventions than DXF standard:
            // dxf-rs: -1=ByBlock, -2=ByLayer, 0=Default, >0=lineweight in 1/100 mm
            let lw_raw = layer.line_weight.raw_value();
            let lineweight = Lineweight::from_dxf_rs_raw(lw_raw);
            cad_layer.set_lineweight(lineweight);

            layers.insert(layer.name.clone(), cad_layer);
        }

        #[cfg(target_arch = "wasm32")]
        web_sys::console::log_1(&format!("[LAYER-PARSE] Parsed {} layers", layers.len()).into());
        #[cfg(not(target_arch = "wasm32"))]
        info!("Parsed {} layers", layers.len());

        Ok(layers)
    }

    /// Parse linetypes from the DXF drawing LTYPE table
    fn parse_linetypes(
        &self,
        drawing: &dxf::Drawing,
    ) -> ParseResult<hycad_core_types::LinetypeTable> {
        use hycad_core_types::{LinetypeDefinition, LinetypeElement, LinetypeTable};

        let mut table = LinetypeTable::with_standard_linetypes();

        // Parse linetypes from the drawing
        for linetype in drawing.line_types() {
            let name = linetype.name.to_uppercase();

            // Skip if already have standard definition
            if table.contains(&name) && name != "CONTINUOUS" {
                continue;
            }

            let mut elements = Vec::new();
            let mut pattern_length = 0.0;

            // Parse dash-dot pattern from the linetype
            // dxf-rs provides dash_dot_space_lengths as a vector of f64
            // Positive values = dash (pen down)
            // Negative values = gap (pen up)
            // Zero = dot
            for &length in &linetype.dash_dot_space_lengths {
                if length > 0.0 {
                    elements.push(LinetypeElement::Dash(length));
                    pattern_length += length;
                } else if length < 0.0 {
                    elements.push(LinetypeElement::Gap(-length)); // Store as positive
                    pattern_length += -length;
                } else {
                    elements.push(LinetypeElement::Dot);
                    pattern_length += 0.1; // Small value for dot
                }
            }

            let definition = LinetypeDefinition {
                name: name.clone(),
                description: linetype.description.clone(),
                pattern_length,
                elements,
            };

            table.add(definition);

            #[cfg(not(target_arch = "wasm32"))]
            info!(
                "Parsed linetype '{}': {} elements, pattern_length={:.2}",
                name,
                table.get(&name).map(|lt| lt.elements.len()).unwrap_or(0),
                pattern_length
            );
        }

        Ok(table)
    }

    // Stream and binary inputs have no UTF-8 table to scan. dxf-rs
    // exposes the font files and metrics but omits the STYLE flags (70).
    fn drawing_styles(drawing: &dxf::Drawing) -> HashMap<String, DxfTextStyleDef> {
        drawing
            .styles()
            .map(|style| {
                let name = style.name.trim().to_owned();
                let def = DxfTextStyleDef {
                    name: name.clone(),
                    primary_font: Some(style.primary_font_file_name.clone()),
                    big_font: Some(style.big_font_file_name.clone()),
                    fixed_height: Some(style.text_height),
                    width_factor: Some(style.width_factor as f32),
                    oblique_angle_deg: Some(style.oblique_angle as f32),
                    flags: 0,
                };
                (name.to_uppercase(), def)
            })
            .collect()
    }

    /// Parse STYLE table definitions from raw DXF text.
    ///
    /// dxf-rs does not expose all text style fields in a stable, cross-version API,
    /// so we keep a lightweight table parser for STYLE records (group codes 2/3/4/40/41/50/70).
    fn parse_text_style_table_from_dxf_content(
        &self,
        content: &str,
    ) -> HashMap<String, DxfTextStyleDef> {
        let mut styles = HashMap::new();

        let mut lines = content.lines();
        let mut in_style_table = false;
        let mut pending_table_name = false;
        let mut current_style: Option<DxfTextStyleDef> = None;

        while let Some(code_line) = lines.next() {
            let Some(value_line) = lines.next() else {
                break;
            };

            let code = code_line.trim().parse::<i32>().unwrap_or(-1);
            let value = value_line.trim();

            if code == 0 && value.eq_ignore_ascii_case("TABLE") {
                pending_table_name = true;
                continue;
            }

            if pending_table_name {
                pending_table_name = false;
                if code == 2 && value.eq_ignore_ascii_case("STYLE") {
                    in_style_table = true;
                }
                continue;
            }

            if !in_style_table {
                continue;
            }

            if code == 0 && value.eq_ignore_ascii_case("ENDTAB") {
                if let Some(style) = current_style.take() {
                    if !style.name.is_empty() {
                        styles.insert(style.name.to_uppercase(), style);
                    }
                }
                in_style_table = false;
                continue;
            }

            if code == 0 && value.eq_ignore_ascii_case("STYLE") {
                if let Some(style) = current_style.take() {
                    if !style.name.is_empty() {
                        styles.insert(style.name.to_uppercase(), style);
                    }
                }
                current_style = Some(DxfTextStyleDef::default());
                continue;
            }

            let Some(style) = current_style.as_mut() else {
                continue;
            };

            match code {
                2 => style.name = value.to_string(),
                3 => {
                    if !value.is_empty() {
                        style.primary_font = Some(value.to_string());
                    }
                }
                4 => {
                    if !value.is_empty() {
                        style.big_font = Some(value.to_string());
                    }
                }
                40 => style.fixed_height = value.parse::<f64>().ok(),
                41 => style.width_factor = value.parse::<f32>().ok(),
                50 => style.oblique_angle_deg = value.parse::<f32>().ok(),
                70 => {
                    style.flags = value
                        .parse::<i32>()
                        .map(|raw| raw.max(0) as u16)
                        .unwrap_or(0)
                }
                _ => {}
            }
        }

        if let Some(style) = current_style {
            if !style.name.is_empty() {
                styles.insert(style.name.to_uppercase(), style);
            }
        }

        styles
    }

    /// Check file size before parsing
    fn check_file_size(&self, path: &Path) -> ParseResult<()> {
        let metadata = std::fs::metadata(path)?;
        let size = metadata.len();

        if size > self.config.max_file_size {
            return Err(ParseError::FileTooLarge {
                size,
                max: self.config.max_file_size,
            });
        }

        info!("File size: {} bytes", size);
        Ok(())
    }

    /// Decode text for a display projection without reparsing a DXF document.
    pub fn decode_display_text(&self, text: &str) -> String {
        self.decode_text(text)
    }

    /// Numeric SHX shape numbers are font-specific. Use explicit grade labels
    /// for known TSSD codes only. Preserve ambiguous codes (including %%133).
    pub fn decode_text_with_font(&self, raw: &str, font: &str) -> String {
        Self::map_rebar_codes(self.decode_text(raw), font)
    }

    fn map_rebar_codes(text: String, font: &str) -> String {
        if !text.contains("%%13") {
            return text;
        }
        let name = font.trim().rsplit(['/', '\\']).next().unwrap_or_default();
        if name.eq_ignore_ascii_case("tssdeng.shx") || name.eq_ignore_ascii_case("tssdeng") {
            text.replace("%%130", "ⅠΦ")
                .replace("%%131", "ⅡΦ")
                .replace("%%132", "ⅢΦ")
        } else {
            text
        }
    }

    pub fn project_mtext(&self, raw: &str, style: TextStyle) -> (String, TextStyle) {
        self.project_mtext_at_height(raw, style, 1.0)
    }

    /// Reuse the same MTEXT control parser for imported and newly edited text.
    pub fn project_mtext_at_height(
        &self,
        raw: &str,
        mut style: TextStyle,
        height: f32,
    ) -> (String, TextStyle) {
        let mut controls = self.parse_mtext_at_size(raw, style.width_factor, height);
        // MTEXT can switch SHX fonts inside a group. Interpret shape codes
        // only within the font scope that defines them.
        if controls.content.contains("%%13") {
            if controls.inline_runs.is_empty() {
                controls.content = Self::map_rebar_codes(controls.content, &style.font_family);
            } else {
                controls.content.clear();
                for run in &mut controls.inline_runs {
                    run.content = Self::map_rebar_codes(
                        std::mem::take(&mut run.content),
                        run.font_family.as_deref().unwrap_or(&style.font_family),
                    );
                    controls.content.push_str(&run.content);
                }
            }
        }
        if controls.inline_runs.is_empty() {
            if let Some(font) = controls.font_family.as_deref() {
                let resolved = self.font_mapper.resolve_font_chain(font);
                style.font_family = resolved.primary;
                style.fallback_chain = resolved.fallbacks;
                style = style.with_source_font(font);
            }
            if let Some(bold) = controls.bold {
                style.font_weight = if bold { 700 } else { 400 };
            }
            if let Some(italic) = controls.italic {
                style.italic = italic;
            }
            if let Some(width) = controls.width_factor {
                style.width_factor = width;
            }
            if let Some(tracking) = controls.tracking {
                style.tracking = tracking;
            }
            if let Some(angle) = controls.oblique_angle_deg {
                style.oblique_angle_deg = angle;
            }
            if let Some(spacing) = controls.line_spacing_factor {
                style.line_spacing_factor = spacing;
            }
        }
        style.inline_runs = controls.inline_runs;
        (controls.content, style)
    }

    fn decode_text(&self, text: &str) -> String {
        use encoding_rs::*;

        // Handle HTML entities first
        let decoded = text
            .replace("&#39;", "'")
            .replace("&quot;", "\"")
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">");

        // Check if this looks like double-encoded UTF-8 (common DXF issue)
        let bytes = decoded.as_bytes();

        // Try to decode as if UTF-8 bytes were interpreted as Latin-1 then re-encoded
        // Never discard valid CJK, Greek or script characters in mixed text.
        // Only try byte recovery when every character is representable and
        // there are at least two suspect bytes (not e.g. a single Ø or ²).
        if !bytes.is_ascii()
            && decoded.chars().all(|c| c as u32 <= 255)
            && decoded.chars().filter(|c| !c.is_ascii()).count() >= 2
            && !decoded.contains(['Ø', '±', '°', '¹', '²', '³'])
        {
            // Convert UTF-8 string back to bytes, then try to decode as GBK
            let utf8_bytes: Vec<u8> = decoded
                .chars()
                .filter_map(|c| {
                    let code = c as u32;
                    if code <= 255 { Some(code as u8) } else { None }
                })
                .collect();

            if !utf8_bytes.is_empty() {
                // Try GBK decode on the raw bytes
                if let (decoded_text, _, false) = GBK.decode(&utf8_bytes) {
                    if decoded_text
                        .chars()
                        .any(|c| c >= '\u{4e00}' && c <= '\u{9fff}')
                    {
                        return self.decode_dxf_text_escapes(&decoded_text);
                    }
                }

                // Try GB18030 decode
                if let (decoded_text, _, false) = GB18030.decode(&utf8_bytes) {
                    if decoded_text
                        .chars()
                        .any(|c| c >= '\u{4e00}' && c <= '\u{9fff}')
                    {
                        return self.decode_dxf_text_escapes(&decoded_text);
                    }
                }
            }
        }

        self.decode_dxf_text_escapes(&decoded)
    }

    fn decode_dxf_text_escapes(&self, text: &str) -> String {
        Self::decode_dxf_unicode_escapes(text)
            .replace("%%d", "°")
            .replace("%%D", "°")
            .replace("%%p", "±")
            .replace("%%P", "±")
            .replace("%%c", "Ø")
            .replace("%%C", "Ø")
    }

    fn decode_dxf_unicode_escapes(text: &str) -> String {
        let mut decoded = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();

        while let Some(ch) = chars.next() {
            if ch == '\\' {
                let mut probe = chars.clone();
                let is_unicode_escape = probe
                    .next()
                    .map(|cmd| cmd == 'U' || cmd == 'u')
                    .unwrap_or(false);

                if is_unicode_escape {
                    let parsed = Self::parse_unicode_escape_from_stream(&mut probe);
                    if let Some(unicode_char) = parsed {
                        chars = probe;
                        decoded.push(unicode_char);
                        continue;
                    }
                }
            }

            decoded.push(ch);
        }

        decoded
    }

    fn parse_unicode_escape_from_stream(
        chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    ) -> Option<char> {
        if chars.next()? != '+' {
            return None;
        }

        // DXF encodes exactly four hex digits per UTF-16 unit. Further
        // digits can be a diameter or grade immediately after the escape.
        fn unit(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<u16> {
            let mut u = 0_u16;
            for _ in 0..4 {
                u = (u << 4) | chars.next()?.to_digit(16)? as u16;
            }
            Some(u)
        }
        let first = unit(chars)?;
        let ch = if (0xd800..=0xdbff).contains(&first) {
            if chars.next()? != '\\' || !matches!(chars.next()?, 'U' | 'u') || chars.next()? != '+'
            {
                return None;
            }
            char::decode_utf16([first, unit(chars)?]).next()?.ok()?
        } else {
            char::from_u32(first.into())?
        };
        chars.next_if_eq(&';');
        Some(ch)
    }

    /// Parse MTEXT control sequences into plain content plus scoped inline runs.
    ///
    /// Unescaped braces are formatting scopes, never display glyphs. Escaped
    /// braces are literals. This distinction is essential for AutoCAD MTEXT such
    /// as `m\H0.7x;\S3^ ;`, which represents m³ rather than visible control
    /// syntax.
    #[cfg(test)]
    fn parse_mtext_controls(&self, raw: &str) -> MTextControlOverrides {
        self.parse_mtext_at_size(raw, 1.0, 1.0)
    }

    fn parse_mtext_at_size(
        &self,
        raw: &str,
        base_width: f32,
        base_height: f32,
    ) -> MTextControlOverrides {
        let decoded = self.decode_text(raw);
        let mut result = MTextControlOverrides::default();
        let mut state = MTextRunState::default();
        let mut state_stack = Vec::<MTextRunState>::new();
        let mut run_content = String::new();
        let mut chars = decoded.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch != '\\' {
                match ch {
                    '{' => {
                        self.flush_mtext_run(&mut result, &mut run_content, &state);
                        state_stack.push(state.clone());
                    }
                    '}' => {
                        self.flush_mtext_run(&mut result, &mut run_content, &state);
                        if let Some(parent) = state_stack.pop() {
                            state = parent;
                        }
                    }
                    _ => run_content.push(ch),
                }
                continue;
            }

            let Some(cmd) = chars.next() else {
                break;
            };

            match cmd {
                '\\' => run_content.push('\\'),
                '~' => run_content.push('\u{00a0}'),
                'P' | 'X' => run_content.push('\n'),
                '{' => run_content.push('{'),
                '}' => run_content.push('}'),
                ';' => run_content.push(';'),
                'S' => {
                    let stacked = Self::read_until_semicolon(&mut chars);
                    run_content.push_str(&Self::flatten_stacked_text(&stacked));
                }
                'f' | 'F' => {
                    let font_spec = Self::read_until_semicolon(&mut chars);
                    if font_spec.is_empty() {
                        continue;
                    }

                    self.flush_mtext_run(&mut result, &mut run_content, &state);
                    for (i, token) in font_spec.split('|').enumerate() {
                        if i == 0 {
                            if !token.trim().is_empty() {
                                let family = token.trim().to_string();
                                result.font_family = Some(family.clone());
                                state.font_family = Some(family);
                            }
                            continue;
                        }

                        if let Some(value) = token.strip_prefix('b') {
                            let bold = value == "1";
                            result.bold = Some(bold);
                            state.font_weight = Some(if bold { 700 } else { 400 });
                        } else if let Some(value) = token.strip_prefix('i') {
                            let italic = value == "1";
                            result.italic = Some(italic);
                            state.italic = Some(italic);
                        }
                    }
                }
                'H' | 'W' => {
                    let value = Self::read_until_semicolon(&mut chars);
                    let relative = value.strip_suffix(['x', 'X']);
                    if let Ok(v) = relative.unwrap_or(&value).parse::<f32>()
                        && v.is_finite()
                        && v > 0.0
                    {
                        self.flush_mtext_run(&mut result, &mut run_content, &state);
                        if cmd == 'H' {
                            let scale = if relative.is_some() {
                                state.height_scale * v
                            } else {
                                v / base_height.max(f32::EPSILON)
                            };
                            state.height_scale = scale.clamp(0.05, 100.0);
                        } else {
                            let width = if relative.is_some() {
                                state.width_factor.unwrap_or(base_width) * v
                            } else {
                                v
                            };
                            state.width_factor = Some(width.clamp(0.01, 100.0));
                            result.width_factor = state.width_factor;
                        }
                    }
                }
                'T' => {
                    let value = Self::read_until_semicolon(&mut chars);
                    if let Ok(v) = value.parse::<f32>() {
                        if v.is_finite() && v > 0.0 {
                            self.flush_mtext_run(&mut result, &mut run_content, &state);
                            let value = v.clamp(0.01, 10.0);
                            result.tracking = Some(value);
                            state.tracking = Some(value);
                        }
                    }
                }
                'Q' => {
                    let value = Self::read_until_semicolon(&mut chars);
                    if let Ok(v) = value.parse::<f32>() {
                        if v.is_finite() {
                            self.flush_mtext_run(&mut result, &mut run_content, &state);
                            let value = v.clamp(-85.0, 85.0);
                            result.oblique_angle_deg = Some(value);
                            state.oblique_angle_deg = Some(value);
                        }
                    }
                }
                'C' => {
                    let value = Self::read_until_semicolon(&mut chars);
                    if let Ok(index) = value.parse::<u16>() {
                        self.flush_mtext_run(&mut result, &mut run_content, &state);
                        state.color = match index {
                            0 => Some(Color::ByBlock),
                            1..=255 => Some(Color::Index(index as u8)),
                            256 => Some(Color::ByLayer),
                            _ => state.color,
                        };
                    }
                }
                'c' => {
                    let value = Self::read_until_semicolon(&mut chars);
                    if let Ok(colorref) = value.parse::<u32>() {
                        self.flush_mtext_run(&mut result, &mut run_content, &state);
                        state.color = Some(Color::Rgb(
                            (colorref & 0xff) as u8,
                            ((colorref >> 8) & 0xff) as u8,
                            ((colorref >> 16) & 0xff) as u8,
                        ));
                    }
                }
                'L' | 'l' | 'O' | 'o' | 'K' | 'k' => {
                    self.flush_mtext_run(&mut result, &mut run_content, &state);
                    match cmd {
                        'L' => state.underline = true,
                        'l' => state.underline = false,
                        'O' => state.overline = true,
                        'o' => state.overline = false,
                        'K' => state.strikethrough = true,
                        'k' => state.strikethrough = false,
                        _ => unreachable!(),
                    }
                }
                // Paragraph/alignment controls affect layout but have no visible
                // payload. Consume them so they never leak into drawing text.
                'A' | 'p' => {
                    let _ = Self::read_until_semicolon(&mut chars);
                }
                'U' | 'u' => {
                    let mut probe = chars.clone();
                    if let Some(unicode_char) = Self::parse_unicode_escape_from_stream(&mut probe) {
                        chars = probe;
                        run_content.push(unicode_char);
                        continue;
                    }
                }
                _ => {
                    // Unknown semicolon-terminated controls are presentation
                    // metadata. Consume them defensively; a literal backslash is
                    // represented by `\\\\` in MTEXT.
                    let mut probe = chars.clone();
                    let mut consume_payload = false;
                    while let Some(&next) = probe.peek() {
                        if next == ';' {
                            consume_payload = true;
                            break;
                        }
                        if next == '\\' || next == '\n' || next == '\r' {
                            break;
                        }
                        probe.next();
                    }

                    if consume_payload {
                        let _ = Self::read_until_semicolon(&mut chars);
                    }
                }
            }
        }

        self.flush_mtext_run(&mut result, &mut run_content, &state);

        let has_inline_formatting = result.inline_runs.len() > 1
            || result.inline_runs.iter().any(|run| {
                run.font_family.is_some()
                    || run.font_weight.is_some()
                    || run.italic.is_some()
                    || run.width_factor.is_some()
                    || run.oblique_angle_deg.is_some()
                    || run.tracking.is_some()
                    || (run.height_scale - 1.0).abs() > f32::EPSILON
                    || run.color.is_some()
                    || run.underline
                    || run.overline
                    || run.strikethrough
            });
        if !has_inline_formatting {
            result.inline_runs.clear();
        }
        result
    }

    fn flush_mtext_run(
        &self,
        result: &mut MTextControlOverrides,
        content: &mut String,
        state: &MTextRunState,
    ) {
        if content.is_empty() {
            return;
        }

        let run = TextInlineRun {
            content: std::mem::take(content),
            font_family: state.font_family.clone(),
            font_weight: state.font_weight,
            italic: state.italic,
            width_factor: state.width_factor,
            oblique_angle_deg: state.oblique_angle_deg,
            tracking: state.tracking,
            height_scale: state.height_scale,
            color: state.color,
            underline: state.underline,
            overline: state.overline,
            strikethrough: state.strikethrough,
        };
        result.content.push_str(&run.content);
        result.inline_runs.push(run);
    }

    fn flatten_stacked_text(value: &str) -> String {
        let delimiter = value
            .char_indices()
            .find(|(_, ch)| matches!(ch, '/' | '#' | '^'));
        let Some((index, delimiter)) = delimiter else {
            return value.to_string();
        };
        let numerator = value[..index].trim();
        let denominator = value[index + delimiter.len_utf8()..].trim();

        if delimiter == '^' && denominator.is_empty() {
            if let Some(superscript) = Self::script_text(numerator, true) {
                return superscript;
            }
        }
        if delimiter == '^' && numerator.is_empty() {
            if let Some(subscript) = Self::script_text(denominator, false) {
                return subscript;
            }
        }
        if denominator.is_empty() {
            return numerator.to_string();
        }
        if numerator.is_empty() {
            return denominator.to_string();
        }

        // Unicode fraction slash preserves the intended stacked relationship in
        // a single atomic text entity when the shaping backend has no fraction
        // layout primitive.
        format!("{}⁄{}", numerator, denominator)
    }

    fn script_text(value: &str, superscript: bool) -> Option<String> {
        value
            .chars()
            .map(|ch| match (superscript, ch) {
                (true, '0') => Some('⁰'),
                (true, '1') => Some('¹'),
                (true, '2') => Some('²'),
                (true, '3') => Some('³'),
                (true, '4') => Some('⁴'),
                (true, '5') => Some('⁵'),
                (true, '6') => Some('⁶'),
                (true, '7') => Some('⁷'),
                (true, '8') => Some('⁸'),
                (true, '9') => Some('⁹'),
                (true, '+') => Some('⁺'),
                (true, '-') => Some('⁻'),
                (true, '=') => Some('⁼'),
                (true, '(') => Some('⁽'),
                (true, ')') => Some('⁾'),
                (true, 'n') => Some('ⁿ'),
                (false, '0') => Some('₀'),
                (false, '1') => Some('₁'),
                (false, '2') => Some('₂'),
                (false, '3') => Some('₃'),
                (false, '4') => Some('₄'),
                (false, '5') => Some('₅'),
                (false, '6') => Some('₆'),
                (false, '7') => Some('₇'),
                (false, '8') => Some('₈'),
                (false, '9') => Some('₉'),
                (false, '+') => Some('₊'),
                (false, '-') => Some('₋'),
                (false, '=') => Some('₌'),
                (false, '(') => Some('₍'),
                (false, ')') => Some('₎'),
                _ => None,
            })
            .collect()
    }

    fn read_until_semicolon(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
        let mut buf = String::new();
        while let Some(&next) = chars.peek() {
            chars.next();
            if next == ';' {
                break;
            }
            buf.push(next);
        }
        buf
    }
}

impl Default for DxfParser {
    fn default() -> Self {
        Self::new()
    }
}

impl DxfParser {
    /// Parse DXF data from a byte array
    pub fn parse_bytes(&self, data: &[u8]) -> ParseResult<GeometryData> {
        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();

        info!("Starting DXF byte array parsing");

        // Create a cursor from the byte data
        #[cfg(target_arch = "wasm32")]
        let t_cursor_start = js_sys::Date::now();
        let mut cursor = std::io::Cursor::new(data);
        #[cfg(target_arch = "wasm32")]
        {
            let t_cursor = js_sys::Date::now() - t_cursor_start;
            web_sys::console::log_1(
                &format!("[PERF-DXF] Cursor creation: {:.2}ms", t_cursor).into(),
            );
        }

        // Parse the DXF from the cursor
        #[cfg(target_arch = "wasm32")]
        let t_load_start = js_sys::Date::now();
        let drawing = match dxf::Drawing::load(&mut cursor) {
            Ok(drawing) => drawing,
            Err(e) => {
                error!("Failed to load DXF from bytes: {}", e);
                return Err(ParseError::DxfError(e.to_string()));
            }
        };
        #[cfg(target_arch = "wasm32")]
        {
            let t_load = js_sys::Date::now() - t_load_start;
            web_sys::console::log_1(
                &format!("[PERF-DXF] dxf::Drawing::load: {:.2}ms", t_load).into(),
            );
        }

        info!(
            "DXF bytes loaded successfully, version: {:?}",
            drawing.header.version
        );

        let raw_dxf_text = std::str::from_utf8(data).ok();
        let style_defs = raw_dxf_text
            .map(|content| self.parse_text_style_table_from_dxf_content(content))
            .filter(|styles| !styles.is_empty())
            .unwrap_or_else(|| Self::drawing_styles(&drawing));

        // Parse layers
        #[cfg(target_arch = "wasm32")]
        let t_layers_start = js_sys::Date::now();
        let layers = self.parse_layers(&drawing)?;
        #[cfg(target_arch = "wasm32")]
        {
            let t_layers = js_sys::Date::now() - t_layers_start;
            web_sys::console::log_1(
                &format!(
                    "[PERF-DXF] Parse layers: {:.2}ms ({} layers)",
                    t_layers,
                    layers.len()
                )
                .into(),
            );
        }

        // Parse blocks
        #[cfg(target_arch = "wasm32")]
        let t_blocks_start = js_sys::Date::now();
        let blocks = self.parse_blocks(&drawing, &style_defs)?;
        #[cfg(target_arch = "wasm32")]
        {
            let t_blocks = js_sys::Date::now() - t_blocks_start;
            web_sys::console::log_1(
                &format!(
                    "[PERF-DXF] Parse blocks: {:.2}ms ({} blocks)",
                    t_blocks,
                    blocks.len()
                )
                .into(),
            );
        }

        // Parse entities
        #[cfg(target_arch = "wasm32")]
        let t_entities_start = js_sys::Date::now();
        let entities = self.parse_entities(&drawing, &style_defs)?;
        #[cfg(target_arch = "wasm32")]
        {
            let t_entities = js_sys::Date::now() - t_entities_start;
            web_sys::console::log_1(
                &format!(
                    "[PERF-DXF] Parse entities: {:.2}ms ({} entities)",
                    t_entities,
                    entities.len()
                )
                .into(),
            );
        }

        // Parse linetypes
        #[cfg(target_arch = "wasm32")]
        let t_linetypes_start = js_sys::Date::now();
        let linetypes = self.parse_linetypes(&drawing)?;
        #[cfg(target_arch = "wasm32")]
        {
            let t_linetypes = js_sys::Date::now() - t_linetypes_start;
            web_sys::console::log_1(
                &format!(
                    "[PERF-DXF] Parse linetypes: {:.2}ms ({} linetypes)",
                    t_linetypes,
                    linetypes.linetypes.len()
                )
                .into(),
            );
        }

        // Create geometry data
        #[cfg(target_arch = "wasm32")]
        let t_geometry_start = js_sys::Date::now();
        let mut geometry = GeometryData::new();
        geometry.layers = layers;
        geometry.blocks = blocks;
        geometry.linetypes = linetypes;

        // Directly set entities (optimized - avoid repeated add_entity calls)
        geometry.entities = entities;

        // Parse HATCH entities from raw DXF content (dxf-rs doesn't support HATCH)
        #[cfg(target_arch = "wasm32")]
        let t_hatch_start = js_sys::Date::now();

        if let Some(content) = raw_dxf_text {
            let hatch_entities = crate::hatch_parser::HatchParser::parse_from_dxf_content(content);
            if !hatch_entities.is_empty() {
                info!("Parsed {} HATCH entities", hatch_entities.len());
                geometry.entities.extend(hatch_entities);
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_hatch = js_sys::Date::now() - t_hatch_start;
            web_sys::console::log_1(
                &format!("[PERF-DXF] Parse HATCH entities: {:.2}ms", t_hatch).into(),
            );
        }

        // Update bounds after setting entities
        geometry.update_bounds();

        #[cfg(target_arch = "wasm32")]
        {
            web_sys::console::log_1(
                &format!(
                    "[PERF-DXF] Bounds after update: min=({:.2}, {:.2}), max=({:.2}, {:.2})",
                    geometry.bounds.min.x,
                    geometry.bounds.min.y,
                    geometry.bounds.max.x,
                    geometry.bounds.max.y
                )
                .into(),
            );
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_geometry = js_sys::Date::now() - t_geometry_start;
            web_sys::console::log_1(
                &format!("[PERF-DXF] Build geometry: {:.2}ms", t_geometry).into(),
            );
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_total = js_sys::Date::now() - t_start;
            web_sys::console::log_1(
                &format!("[PERF-DXF] ⚡ TOTAL parse_bytes: {:.2}ms", t_total).into(),
            );
        }

        info!(
            "DXF byte parsing completed successfully. Entities: {}, Layers: {}, Blocks: {}",
            geometry.entities.len(),
            geometry.layers.len(),
            geometry.blocks.len()
        );

        Ok(geometry)
    }

    /// Async parse DXF data from bytes (tokio)
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn parse_bytes_async(&self, data: Vec<u8>) -> ParseResult<GeometryData> {
        self.parse_bytes(&data)
    }

    /// Async parse DXF data from file (tokio)
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn parse_file_async(&self, path: &Path) -> ParseResult<GeometryData> {
        use tokio::io::AsyncReadExt;

        info!("Starting async DXF file parsing: {:?}", path);
        self.check_file_size(path)?;

        let mut file = tokio::fs::File::open(path).await.map_err(ParseError::Io)?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)
            .await
            .map_err(ParseError::Io)?;
        self.parse_bytes(&buffer)
    }
}

impl FileParser for DxfParser {
    fn parse_file(&self, path: &Path) -> ParseResult<GeometryData> {
        info!("Starting DXF file parsing: {:?}", path);

        // Check file size
        self.check_file_size(path)?;

        // Parse the DXF file
        let drawing = match dxf::Drawing::load_file(path) {
            Ok(drawing) => drawing,
            Err(e) => {
                error!("Failed to load DXF file: {}", e);
                return Err(ParseError::DxfError(e.to_string()));
            }
        };

        info!(
            "DXF file loaded successfully, version: {:?}",
            drawing.header.version
        );

        let raw_dxf_text = std::fs::read_to_string(path).ok();
        let style_defs = raw_dxf_text
            .as_deref()
            .map(|content| self.parse_text_style_table_from_dxf_content(content))
            .filter(|styles| !styles.is_empty())
            .unwrap_or_else(|| Self::drawing_styles(&drawing));

        // Parse layers
        let layers = self.parse_layers(&drawing)?;

        // Parse blocks
        let blocks = self.parse_blocks(&drawing, &style_defs)?;

        // Parse linetypes
        let linetypes = self.parse_linetypes(&drawing)?;

        // Parse entities
        let entities = self.parse_entities(&drawing, &style_defs)?;

        // Create geometry data
        let mut geometry = GeometryData::new();
        geometry.layers = layers;
        geometry.blocks = blocks;
        geometry.linetypes = linetypes;

        // Add entities
        for entity in entities {
            geometry.add_entity(entity);
        }

        // Parse HATCH entities from raw DXF content (dxf-rs doesn't support HATCH)
        if let Some(content) = raw_dxf_text.as_deref() {
            let hatch_entities = crate::hatch_parser::HatchParser::parse_from_dxf_content(content);
            if !hatch_entities.is_empty() {
                info!("Parsed {} HATCH entities from file", hatch_entities.len());
                for entity in hatch_entities {
                    geometry.add_entity(entity);
                }
            }
        }

        info!(
            "DXF parsing completed successfully. Entities: {}, Layers: {}, Blocks: {}, Linetypes: {}",
            geometry.entities.len(),
            geometry.layers.len(),
            geometry.blocks.len(),
            geometry.linetypes.linetypes.len()
        );

        Ok(geometry)
    }

    fn parse_stream(&self, reader: Box<dyn Read + Send>) -> ParseResult<GeometryData> {
        info!("Starting DXF stream parsing");

        // Parse the DXF from stream
        let mut reader = reader;
        let drawing = match dxf::Drawing::load(&mut reader) {
            Ok(drawing) => drawing,
            Err(e) => {
                error!("Failed to load DXF from stream: {}", e);
                return Err(ParseError::DxfError(e.to_string()));
            }
        };

        info!(
            "DXF stream loaded successfully, version: {:?}",
            drawing.header.version
        );

        // Parse layers
        let layers = self.parse_layers(&drawing)?;

        let style_defs = Self::drawing_styles(&drawing);

        // Parse blocks
        let blocks = self.parse_blocks(&drawing, &style_defs)?;

        // Parse linetypes
        let linetypes = self.parse_linetypes(&drawing)?;

        // Parse entities
        let entities = self.parse_entities(&drawing, &style_defs)?;

        // Create geometry data
        let mut geometry = GeometryData::new();
        geometry.layers = layers;
        geometry.blocks = blocks;
        geometry.linetypes = linetypes;

        // Add entities and update bounds
        for entity in entities {
            geometry.add_entity(entity);
        }

        info!(
            "DXF stream parsing completed successfully. Entities: {}, Layers: {}, Blocks: {}, Linetypes: {}",
            geometry.entities.len(),
            geometry.layers.len(),
            geometry.blocks.len(),
            geometry.linetypes.linetypes.len()
        );

        Ok(geometry)
    }

    fn supported_formats(&self) -> Vec<FileFormat> {
        vec![FileFormat::Dxf]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::Color;

    #[test]
    fn test_dxf_parser_creation() {
        let parser = DxfParser::new();
        assert!(parser.supports_format(&FileFormat::Dxf));
        assert!(!parser.supports_format(&FileFormat::Dwg));
    }

    #[test]
    fn test_layer_color_parsing() {
        let parser = DxfParser::new();

        // Create a mock layer with different colors
        let mut layer = dxf::tables::Layer::default();

        // Test standard color
        layer.color = dxf::Color::from_index(1); // Red
        let color = parser.parse_layer_color(&layer);
        assert!(matches!(color, Color::Index(1)));

        // Test ByLayer
        layer.color = dxf::Color::by_layer();
        let color = parser.parse_layer_color(&layer);
        assert!(matches!(color, Color::ByLayer));

        // Test ByBlock
        layer.color = dxf::Color::by_block();
        let color = parser.parse_layer_color(&layer);
        assert!(matches!(color, Color::ByBlock));
    }

    #[test]
    fn test_color_resolution_with_layer_context() {
        // Test that colors resolve correctly with layer context
        let layer = Layer::with_color("TestLayer".to_string(), Color::Index(1));

        // Test ByLayer resolution
        let by_layer_color = Color::ByLayer;
        let (r, g, b, a) = by_layer_color.resolve(Some(&layer));
        assert_eq!((r, g, b, a), (255, 0, 0, 255)); // Should resolve to red

        // Test explicit color (should ignore layer)
        let explicit_color = Color::Index(2); // Yellow
        let (r, g, b, a) = explicit_color.resolve(Some(&layer));
        assert_eq!((r, g, b, a), (255, 255, 0, 255)); // Should be yellow

        // Test ByLayer without layer context (should default to white)
        let (r, g, b, a) = by_layer_color.resolve(None);
        assert_eq!((r, g, b, a), (255, 255, 255, 255)); // Default white
    }

    #[test]
    fn test_aci_to_rgb_conversion() {
        // Test standard colors
        assert_eq!(Color::aci_to_rgb(1), (255, 0, 0)); // Red
        assert_eq!(Color::aci_to_rgb(2), (255, 255, 0)); // Yellow
        assert_eq!(Color::aci_to_rgb(3), (0, 255, 0)); // Green
        assert_eq!(Color::aci_to_rgb(4), (0, 255, 255)); // Cyan
        assert_eq!(Color::aci_to_rgb(5), (0, 0, 255)); // Blue
        assert_eq!(Color::aci_to_rgb(6), (255, 0, 255)); // Magenta
        assert_eq!(Color::aci_to_rgb(7), (255, 255, 255)); // White
        assert_eq!(Color::aci_to_rgb(8), (128, 128, 128)); // Dark Gray
        assert_eq!(Color::aci_to_rgb(9), (192, 192, 192)); // Light Gray

        // Test grayscale colors (values match hycad-core-types ACI table)
        assert_eq!(Color::aci_to_rgb(250), (89, 89, 89));
        assert_eq!(Color::aci_to_rgb(251), (132, 132, 132));
        assert_eq!(Color::aci_to_rgb(252), (175, 175, 175));
        assert_eq!(Color::aci_to_rgb(253), (218, 218, 218));
        assert_eq!(Color::aci_to_rgb(254), (255, 255, 255));
        assert_eq!(Color::aci_to_rgb(255), (255, 255, 255));

        // Test that all ACI colors produce valid RGB values
        // (u8 values are always 0-255, so we just verify the function doesn't panic)
        for i in 0..=255 {
            let (_r, _g, _b) = Color::aci_to_rgb(i);
            // Successfully converted all ACI colors
        }
    }

    #[test]
    fn test_colors_dxf_preserves_selection_repro_colors() {
        let parser = DxfParser::new();
        let geometry = parser
            .parse_bytes(include_bytes!("../../test_colors.dxf"))
            .expect("test_colors.dxf should parse");

        assert_eq!(geometry.entities.len(), 8);
        assert_eq!(
            geometry.layers.get("RED").map(|layer| layer.color),
            Some(Color::Index(1))
        );
        assert_eq!(
            geometry.layers.get("YELLOW").map(|layer| layer.color),
            Some(Color::Index(2))
        );
        assert_eq!(
            geometry.layers.get("GREEN").map(|layer| layer.color),
            Some(Color::Index(3))
        );
        assert_eq!(
            geometry.layers.get("CYAN").map(|layer| layer.color),
            Some(Color::Index(4))
        );
        assert_eq!(
            geometry.layers.get("BLUE").map(|layer| layer.color),
            Some(Color::Index(5))
        );

        let mut lines: Vec<(i64, String, Color)> = Vec::new();
        let mut circles: Vec<(i64, String, Color)> = Vec::new();
        for entity in &geometry.entities {
            match entity {
                Entity::Line {
                    start,
                    style,
                    layer,
                    ..
                } => lines.push((start.y.round() as i64, layer.clone(), style.color)),
                Entity::Circle {
                    center,
                    style,
                    layer,
                    ..
                } => circles.push((center.x.round() as i64, layer.clone(), style.color)),
                other => panic!("unexpected entity in test_colors.dxf: {other:?}"),
            }
        }
        lines.sort_by_key(|(y, _, _)| *y);
        circles.sort_by_key(|(x, _, _)| *x);

        assert_eq!(
            lines,
            vec![
                (0, "RED".to_string(), Color::Index(1)),
                (20, "YELLOW".to_string(), Color::Index(2)),
                (40, "GREEN".to_string(), Color::Index(3)),
                (60, "CYAN".to_string(), Color::Index(4)),
                (80, "BLUE".to_string(), Color::Index(5)),
                (100, "RED".to_string(), Color::ByLayer),
            ]
        );
        assert_eq!(
            circles,
            vec![
                (150, "YELLOW".to_string(), Color::Index(2)),
                (250, "GREEN".to_string(), Color::ByLayer),
            ]
        );
    }

    #[test]
    fn test_line_type_conversion() {
        let parser = DxfParser::new();

        assert_eq!(parser.convert_dxf_line_type("CONTINUOUS"), LineType::Solid);
        assert_eq!(parser.convert_dxf_line_type("DASHED"), LineType::Dashed);
        assert_eq!(parser.convert_dxf_line_type("DOTTED"), LineType::Dotted);
        assert_eq!(parser.convert_dxf_line_type("DASHDOT"), LineType::DashDot);
        assert_eq!(parser.convert_dxf_line_type("UNKNOWN"), LineType::Solid);

        // Test case insensitivity
        assert_eq!(parser.convert_dxf_line_type("continuous"), LineType::Solid);
        assert_eq!(parser.convert_dxf_line_type("Dashed"), LineType::Dashed);
    }

    #[test]
    fn test_parse_config() {
        let config = ParseConfig {
            max_file_size: 50 * 1024 * 1024, // 50MB
            max_entities: 500_000,
            progressive_loading: false,
            buffer_size: 4096,
            error_recovery: false,
            filter_text_backgrounds: false,
        };

        let parser = DxfParser::with_config(config.clone());
        assert_eq!(parser.config.max_file_size, config.max_file_size);
        assert_eq!(parser.config.max_entities, config.max_entities);
    }

    #[test]
    fn test_file_too_large_reports_actual_and_configured_sizes() {
        let file = tempfile::NamedTempFile::new().expect("create temporary DXF");
        file.as_file().set_len(2).expect("resize temporary DXF");
        let parser = DxfParser::with_config(ParseConfig {
            max_file_size: 1,
            ..ParseConfig::default()
        });

        let error = parser
            .check_file_size(file.path())
            .expect_err("oversized file must be rejected");
        assert!(matches!(
            error,
            ParseError::FileTooLarge { size: 2, max: 1 }
        ));
    }

    #[test]
    fn test_line_style_creation() {
        let parser = DxfParser::new();

        // Create a mock entity common with specific color
        let mut common = dxf::entities::EntityCommon::default();
        common.color = dxf::Color::from_index(1); // Red
        common.line_type_name = "CONTINUOUS".to_string();

        let drawing = dxf::Drawing::new();
        let style = parser.create_line_style(&common, &drawing);

        assert!(matches!(style.color, Color::Index(1)));
        assert_eq!(style.line_type, LineType::Solid);
        // Default lineweight is 0.25mm (matches LineStyle::default())
        assert_eq!(style.width, 0.25);
    }

    #[test]
    fn test_parse_text_style_table_from_raw_dxf() {
        let parser = DxfParser::new();
        let content = "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nSTYLE\n0\nSTYLE\n2\nROAD_TEXT\n3\nsimplex.shx\n41\n0.75\n50\n8.5\n70\n0\n0\nENDTAB\n0\nENDSEC\n0\nEOF\n";

        let styles = parser.parse_text_style_table_from_dxf_content(content);
        let style = styles.get("ROAD_TEXT").expect("style should exist");
        assert_eq!(style.primary_font.as_deref(), Some("simplex.shx"));
        assert_eq!(style.width_factor, Some(0.75));
        assert_eq!(style.oblique_angle_deg, Some(8.5));
    }

    #[test]
    fn test_parse_mtext_controls_extracts_overrides() {
        let parser = DxfParser::new();
        let parsed = parser
            .parse_mtext_controls("\\fArial|b1|i1;\\H1.2x;\\W0.9;\\T0.15;Main\\~Deck\\P%%d 12");

        assert_eq!(parsed.font_family.as_deref(), Some("Arial"));
        assert_eq!(parsed.bold, Some(true));
        assert_eq!(parsed.italic, Some(true));
        assert_eq!(parsed.width_factor, Some(0.9));
        assert_eq!(parsed.tracking, Some(0.15));
        assert_eq!(parsed.line_spacing_factor, None);
        assert!(
            parsed
                .inline_runs
                .iter()
                .any(|run| (run.height_scale - 1.2).abs() < f32::EPSILON)
        );
        assert!(parsed.content.contains("Main\u{00a0}Deck"));
        assert!(parsed.content.contains('\n'));
        assert!(parsed.content.contains('°'));
    }

    #[test]
    fn engineering_symbols_are_font_scoped_and_unicode_is_preserved() {
        let parser = DxfParser::new();
        let raw = "%%1308 %%13112 %%13220 %%133 %%c50 %%d %%p m² 混凝土";
        assert_eq!(
            parser.decode_text_with_font(raw, r"C:\Fonts\TSSDENG.SHX"),
            "ⅠΦ8 ⅡΦ12 ⅢΦ20 %%133 Ø50 ° ± m² 混凝土"
        );
        assert_eq!(
            parser.decode_text_with_font("%%13220", "simplex.shx"),
            "%%13220"
        );
        assert_eq!(
            parser.decode_display_text("板厚±0.5m² H₂O Ø16"),
            "板厚±0.5m² H₂O Ø16"
        );
        let (plain, _) = parser.project_mtext(r"m\S2^ ; H\S^2;O %%C16", TextStyle::default());
        assert_eq!(plain, "m² H₂O Ø16");
        assert_eq!(
            parser.decode_display_text(r"\U+220516 \U+230020 \U+D840\U+DC00"),
            "∅16 ⌀20 𠀀"
        );
        let (scoped, style) = parser.project_mtext(
            r"%%13116 {\Ftssdeng.shx;%%13218} %%13322",
            TextStyle::default(),
        );
        assert_eq!(scoped, "%%13116 ⅢΦ18 %%13322");
        assert!(style.inline_matches(&scoped));
    }

    #[test]
    fn relative_mtext_factors_compose_locally_and_absolute_height_uses_drawing_units() {
        let parser = DxfParser::new();
        let (text, style) = parser.project_mtext_at_height(
            r"A{\W0.8x;\H2;B{\W0.5X;\H0.5x;\T1;C}D}E",
            TextStyle::default().with_width_factor(0.75),
            4.0,
        );
        assert_eq!(text, "ABCDE");
        let runs = &style.inline_runs;
        assert_eq!(runs[0].width_factor, None);
        assert_eq!(runs[1].width_factor, Some(0.6));
        assert_eq!(runs[2].width_factor, Some(0.3));
        assert_eq!(runs[2].tracking, Some(1.0));
        assert_eq!(runs[2].height_scale, 0.25);
        assert_eq!(runs[3].width_factor, Some(0.6));
        assert_eq!(runs[3].height_scale, 0.5);
        assert_eq!(runs[4].width_factor, None);
    }

    #[test]
    fn test_decode_text_decodes_unicode_escapes() {
        let parser = DxfParser::new();
        let decoded = parser.decode_text("\\U+4E2D\\U+6587 %%C50");

        assert!(decoded.contains("中文"));
        assert!(decoded.contains("Ø50"));
    }

    #[test]
    fn test_parse_mtext_controls_keeps_chinese_unicode_escapes() {
        let parser = DxfParser::new();
        let parsed = parser.parse_mtext_controls("Bridge\\P\\U+4E2D\\U+6587\\PWidth=%%D30");

        assert!(parsed.content.contains("Bridge"));
        assert!(parsed.content.contains("中文"));
        assert!(parsed.content.contains("°30"));
    }

    #[test]
    fn test_mtext_groups_and_stacked_exponents_do_not_leak_control_text() {
        let parser = DxfParser::new();

        let cubic = parser.parse_mtext_controls("218.84{\\A1;  m\\H0.7x;\\S3^ ;}");
        assert_eq!(cubic.content, "218.84  m³");
        assert!(!cubic.content.contains(['{', '}', '\\']));
        assert!(
            cubic
                .inline_runs
                .iter()
                .any(|run| run.content == "³" && (run.height_scale - 0.7).abs() < f32::EPSILON)
        );

        let square = parser.parse_mtext_controls("\\A1;2188.40  m{\\H0.7x;\\S2^ ;}");
        assert_eq!(square.content, "2188.40  m²");

        let grouped = parser.parse_mtext_controls("38844.1 {\\A1;  kg}");
        assert_eq!(grouped.content, "38844.1   kg");
    }

    #[test]
    fn test_mtext_escaped_braces_remain_literal() {
        let parser = DxfParser::new();
        let parsed = parser.parse_mtext_controls("set \\{A\\} and {hidden grouping}");
        assert_eq!(parsed.content, "set {A} and hidden grouping");
    }

    #[test]
    fn test_mtext_group_style_does_not_retroactively_change_sibling_runs() {
        let parser = DxfParser::new();
        let parsed = parser.parse_mtext_controls("base{\\fArial|b1;bold}base");
        assert_eq!(parsed.content, "baseboldbase");
        assert_eq!(parsed.inline_runs.len(), 3);
        assert_eq!(parsed.inline_runs[0].font_weight, None);
        assert_eq!(parsed.inline_runs[1].font_weight, Some(700));
        assert_eq!(parsed.inline_runs[2].font_weight, None);

        let outer_style = parser.extract_text_style("STANDARD", &HashMap::new(), Some(&parsed));
        assert_eq!(outer_style.font_weight, 400);
        assert_ne!(outer_style.font_family, "Arial");
    }

    #[test]
    fn test_mtext_rotation_uses_x_axis_direction_when_group_50_is_absent() {
        let parser = DxfParser::new();
        let drawing = dxf::Drawing::new();
        let mut mtext = dxf::entities::MText::default();
        mtext.text = "1046".to_string();
        mtext.initial_text_height = 2.5;
        mtext.x_axis_direction.x = 0.0;
        mtext.x_axis_direction.y = 1.0;
        let entity = dxf::entities::Entity {
            common: dxf::entities::EntityCommon::default(),
            specific: dxf::entities::EntityType::MText(mtext),
        };

        let parsed = parser
            .convert_dxf_entity(&entity, &drawing, &HashMap::new())
            .expect("MTEXT conversion should succeed")
            .expect("MTEXT should map to text");
        let Entity::Text { rotation, .. } = parsed else {
            panic!("expected text entity");
        };
        assert!((rotation - std::f64::consts::FRAC_PI_2).abs() < 1.0e-12);
    }

    #[test]
    fn test_mtext_rotation_falls_back_to_group_50_with_default_direction() {
        let parser = DxfParser::new();
        let drawing = dxf::Drawing::new();
        let mut mtext = dxf::entities::MText::default();
        mtext.text = "VERTICAL".to_string();
        mtext.initial_text_height = 2.5;
        mtext.rotation_angle = std::f64::consts::FRAC_PI_2;
        let entity = dxf::entities::Entity {
            common: dxf::entities::EntityCommon::default(),
            specific: dxf::entities::EntityType::MText(mtext),
        };

        let parsed = parser
            .convert_dxf_entity(&entity, &drawing, &HashMap::new())
            .expect("MTEXT conversion should succeed")
            .expect("MTEXT should map to text");
        let Entity::Text { rotation, .. } = parsed else {
            panic!("expected text entity");
        };
        assert!((rotation - std::f64::consts::FRAC_PI_2).abs() < 1.0e-12);
    }

    #[test]
    fn test_text_middle_alignment_uses_second_anchor_and_centers_both_axes() {
        let parser = DxfParser::new();
        let drawing = dxf::Drawing::new();
        let mut text = dxf::entities::Text::default();
        text.value = "TITLE".to_string();
        text.text_height = 3.5;
        text.location = dxf::Point::new(1.0, 2.0, 0.0);
        text.second_alignment_point = dxf::Point::new(50.0, 60.0, 0.0);
        text.horizontal_text_justification = dxf::enums::HorizontalTextJustification::Middle;
        text.vertical_text_justification = dxf::enums::VerticalTextJustification::Baseline;
        let entity = dxf::entities::Entity {
            common: dxf::entities::EntityCommon::default(),
            specific: dxf::entities::EntityType::Text(text),
        };

        let parsed = parser
            .convert_dxf_entity(&entity, &drawing, &HashMap::new())
            .expect("TEXT conversion should succeed")
            .expect("TEXT should map to text");
        let Entity::Text {
            position,
            text_style: Some(style),
            ..
        } = parsed
        else {
            panic!("expected styled text entity");
        };
        assert_eq!(position, Point2D::new(50.0, 60.0));
        assert_eq!(style.alignment, TextAlignment::Middle);
        assert_eq!(style.vertical_alignment, VerticalAlignment::Middle);
    }

    #[test]
    fn test_aligned_text_uses_first_anchor_and_two_point_baseline_rotation() {
        let parser = DxfParser::new();
        let drawing = dxf::Drawing::new();
        let mut text = dxf::entities::Text::default();
        text.value = "ALIGNED".to_string();
        text.text_height = 2.5;
        text.location = dxf::Point::new(10.0, 20.0, 0.0);
        text.second_alignment_point = dxf::Point::new(10.0, 40.0, 0.0);
        text.horizontal_text_justification = dxf::enums::HorizontalTextJustification::Aligned;
        let entity = dxf::entities::Entity {
            common: dxf::entities::EntityCommon::default(),
            specific: dxf::entities::EntityType::Text(text),
        };

        let parsed = parser
            .convert_dxf_entity(&entity, &drawing, &HashMap::new())
            .expect("aligned TEXT conversion should succeed")
            .expect("aligned TEXT should map to text");
        let Entity::Text {
            position, rotation, ..
        } = parsed
        else {
            panic!("expected text entity");
        };
        assert_eq!(position, Point2D::new(10.0, 20.0));
        assert!((rotation - std::f64::consts::FRAC_PI_2).abs() < 1.0e-12);
    }

    #[test]
    fn test_extract_text_style_prefers_mtext_override() {
        let parser = DxfParser::new();
        let mut defs = HashMap::new();
        defs.insert(
            "ANNOT".to_string(),
            DxfTextStyleDef {
                name: "ANNOT".to_string(),
                primary_font: Some("simplex.shx".to_string()),
                big_font: None,
                fixed_height: Some(2.5),
                width_factor: Some(0.8),
                oblique_angle_deg: Some(5.0),
                flags: 0,
            },
        );

        let overrides = MTextControlOverrides {
            content: "Bridge".to_string(),
            font_family: Some("simhei".to_string()),
            bold: Some(false),
            italic: Some(true),
            width_factor: Some(1.1),
            tracking: Some(0.2),
            oblique_angle_deg: Some(2.0),
            line_spacing_factor: Some(1.3),
            inline_runs: Vec::new(),
        };

        let style = parser.extract_text_style("ANNOT", &defs, Some(&overrides));
        assert_eq!(style.font_family, "Noto Sans SC");
        assert_eq!(style.script_hint, Some(hycad_core_types::TextScript::Cjk));
        assert!(!style.is_shx);
        assert_eq!(style.width_factor, 1.1);
        assert!(style.italic);
        assert_eq!(style.tracking, 0.2);
        assert_eq!(style.line_spacing_factor, 1.3);
    }

    #[test]
    fn test_shx_style_keeps_source_and_bundled_substitutes() {
        let parser = DxfParser::new();
        let mut defs = HashMap::new();
        defs.insert(
            "FSDB".to_string(),
            DxfTextStyleDef {
                name: "FSDB".to_string(),
                primary_font: Some("hztxt.shx".to_string()),
                ..Default::default()
            },
        );

        let style = parser.extract_text_style("FSDB", &defs, None);
        assert!(style.is_shx);
        assert_eq!(style.font_family, "hztxt.shx");
        assert_eq!(
            style.fallback_chain[0],
            hycad_core_types::CAD_CJK_FONT_FAMILY
        );
        assert!(style.fallback_chain.iter().all(|family| matches!(
            family.as_str(),
            hycad_core_types::CAD_LATIN_FONT_FAMILY
                | hycad_core_types::CAD_SYMBOL_FONT_FAMILY
                | hycad_core_types::CAD_CJK_FONT_FAMILY
        )));
    }

    #[test]
    fn test_dimension_preserves_authoritative_geometry_block() {
        let parser = DxfParser::new();
        let drawing = dxf::Drawing::new();
        let mut dimension = dxf::entities::RotatedDimension::default();
        dimension.dimension_base.block_name = "*D42".to_string();
        let entity = dxf::entities::Entity {
            common: dxf::entities::EntityCommon::default(),
            specific: dxf::entities::EntityType::RotatedDimension(dimension),
        };

        let parsed = parser
            .convert_dxf_entity(&entity, &drawing, &HashMap::new())
            .expect("dimension conversion should succeed")
            .expect("dimension should map to entity");

        assert!(matches!(
            parsed,
            Entity::Dimension {
                geometry_block: Some(ref block_name),
                ..
            } if block_name == "*D42"
        ));
    }

    #[test]
    fn test_rgb_color_resolution() {
        // Test RGB color resolution
        let rgb_color = Color::Rgb(128, 200, 255);
        let (r, g, b, a) = rgb_color.resolve(None);
        assert_eq!((r, g, b, a), (128, 200, 255, 255));
    }

    #[test]
    fn test_rgba_color_resolution() {
        // Test RGBA color resolution with transparency
        let rgba_color = Color::Rgba(128, 200, 255, 128);
        let (r, g, b, a) = rgba_color.resolve(None);
        assert_eq!((r, g, b, a), (128, 200, 255, 128));
    }

    #[test]
    fn test_by_block_color_resolution() {
        // Test ByBlock color resolution (should default to white)
        let by_block_color = Color::ByBlock;
        let (r, g, b, a) = by_block_color.resolve(None);
        assert_eq!((r, g, b, a), (255, 255, 255, 255));
    }

    #[test]
    fn test_parse_dxf_file_with_colors() {
        // Test parsing a DXF file with various color assignments
        let parser = DxfParser::new();
        let test_file = Path::new("test_files/color_test.dxf");

        // Only run this test if the test file exists
        if !test_file.exists() {
            println!("Skipping test - test file not found: {:?}", test_file);
            return;
        }

        let result = parser.parse_file(test_file);
        assert!(
            result.is_ok(),
            "Failed to parse test DXF file: {:?}",
            result.err()
        );

        let geometry = result.unwrap();

        // Verify layers were parsed with correct colors
        assert!(geometry.layers.contains_key("RED_LAYER"));
        assert!(geometry.layers.contains_key("YELLOW_LAYER"));
        assert!(geometry.layers.contains_key("GREEN_LAYER"));

        let red_layer = geometry.layers.get("RED_LAYER").unwrap();
        assert!(matches!(red_layer.color, Color::Index(1)));

        let yellow_layer = geometry.layers.get("YELLOW_LAYER").unwrap();
        assert!(matches!(yellow_layer.color, Color::Index(2)));

        let green_layer = geometry.layers.get("GREEN_LAYER").unwrap();
        assert!(matches!(green_layer.color, Color::Index(3)));

        // Verify entities were parsed with correct colors
        assert!(geometry.entities.len() >= 5, "Expected at least 5 entities");

        // Check that entities have color information
        for entity in &geometry.entities {
            match entity {
                Entity::Line { style, .. } => {
                    // Verify color is set (not default)
                    assert!(
                        matches!(style.color, Color::Index(_))
                            || matches!(style.color, Color::ByLayer)
                            || matches!(style.color, Color::ByBlock)
                    );
                }
                Entity::Circle { style, .. } => {
                    assert!(
                        matches!(style.color, Color::Index(_))
                            || matches!(style.color, Color::ByLayer)
                            || matches!(style.color, Color::ByBlock)
                    );
                }
                _ => {}
            }
        }
    }

    #[test]
    fn test_insert_attributes_are_parsed() {
        let parser = DxfParser::new();
        let mut drawing = dxf::Drawing::new();

        let mut insert = dxf::entities::Insert::default();
        insert.name = "BLOCK_REF".to_string();
        insert.location.x = 10.0;
        insert.location.y = 20.0;

        let mut attribute = dxf::entities::Attribute::default();
        attribute.attribute_tag = "TAG_NO".to_string();
        attribute.value = "A-01".to_string();
        insert.add_attribute(&mut drawing, attribute);

        let entity = dxf::entities::Entity {
            common: dxf::entities::EntityCommon::default(),
            specific: dxf::entities::EntityType::Insert(insert),
        };

        let parsed = parser
            .convert_dxf_entity(&entity, &drawing, &HashMap::new())
            .expect("insert conversion should succeed")
            .expect("insert should map to entity");

        match parsed {
            Entity::Insert { attributes, .. } => {
                assert_eq!(attributes.len(), 1);
                assert_eq!(attributes[0].tag, "TAG_NO");
                assert_eq!(attributes[0].value, "A-01");
            }
            other => panic!("expected Entity::Insert, got {other:?}"),
        }
    }
}
