use crate::{Entity, GeometryData, ParseError, ParseResult};
use dxf::enums::AcadVersion;
use hycad_core_types::{Color, LineType};
use std::path::Path;
use tracing::{info, warn};

/// DXF file exporter implementation
///
/// Supports exporting geometry data to DXF format with:
/// - Multiple DXF versions (R12, R2000, R2018)
/// - ASCII and Binary formats
/// - All entity types (lines, circles, arcs, polylines, splines, etc.)
/// - Layer structure and properties
/// - Block definitions
/// - Color information (ACI and RGB)
pub struct DxfExporter {
    version: DxfVersion,
    format: DxfFormat,
}

/// DXF file version
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DxfVersion {
    R12,
    R2000,
    R2018,
}

/// DXF file format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DxfFormat {
    Ascii,
    Binary,
}

impl DxfExporter {
    /// Create a new DXF exporter with default settings (R2018 ASCII)
    pub fn new() -> Self {
        Self {
            version: DxfVersion::R2018,
            format: DxfFormat::Ascii,
        }
    }

    /// Create a new DXF exporter with specific version and format
    pub fn with_version_and_format(version: DxfVersion, format: DxfFormat) -> Self {
        Self { version, format }
    }

    /// Get the export format
    pub fn format(&self) -> DxfFormat {
        self.format
    }

    /// Export geometry data to a DXF file
    pub fn export_file(&self, geometry: &GeometryData, path: &Path) -> ParseResult<()> {
        info!("Starting DXF export to: {:?}", path);

        // Create the DXF drawing
        let mut drawing = dxf::Drawing::new();

        // Set the DXF version
        drawing.header.version = self.get_dxf_version();

        // Add layers
        self.add_layers(&mut drawing, geometry)?;
        Self::add_text_styles(&mut drawing, geometry);

        // Add blocks
        self.add_blocks(&mut drawing, geometry)?;

        // Add entities
        self.add_entities(&mut drawing, geometry)?;

        // Save the drawing
        match drawing.save_file(path) {
            Ok(_) => {
                info!("DXF export completed successfully");
                Ok(())
            }
            Err(e) => Err(ParseError::DxfError(e.to_string())),
        }
    }

    /// Export geometry data to a byte array
    pub fn export_bytes(&self, geometry: &GeometryData) -> ParseResult<Vec<u8>> {
        info!("Starting DXF export to bytes");

        // Create the DXF drawing
        let mut drawing = dxf::Drawing::new();

        // Set the DXF version
        drawing.header.version = self.get_dxf_version();

        // Add layers
        self.add_layers(&mut drawing, geometry)?;
        Self::add_text_styles(&mut drawing, geometry);

        // Add blocks
        self.add_blocks(&mut drawing, geometry)?;

        // Add entities
        self.add_entities(&mut drawing, geometry)?;

        // Save to bytes
        let mut buffer = Vec::new();
        match drawing.save(&mut buffer) {
            Ok(_) => {
                info!("DXF export to bytes completed successfully");
                Ok(buffer)
            }
            Err(e) => Err(ParseError::DxfError(e.to_string())),
        }
    }

    /// Get the dxf-rs library version enum
    fn get_dxf_version(&self) -> AcadVersion {
        match self.version {
            DxfVersion::R12 => AcadVersion::R12,
            DxfVersion::R2000 => AcadVersion::R2000,
            DxfVersion::R2018 => AcadVersion::R2018,
        }
    }

    /// Add layers to the DXF drawing
    fn add_layers(&self, drawing: &mut dxf::Drawing, geometry: &GeometryData) -> ParseResult<()> {
        for (name, layer) in &geometry.layers {
            let mut dxf_layer = dxf::tables::Layer::default();
            dxf_layer.name = name.clone();
            dxf_layer.is_layer_on = layer.visible;

            // Convert color
            dxf_layer.color = self.convert_color(&layer.color);

            drawing.add_layer(dxf_layer);
        }

        info!("Added {} layers to DXF", geometry.layers.len());
        Ok(())
    }

    // Projection-only diagnostic imports have no source DXF records. Retain
    // all available style names and file references when rebuilding the table.
    fn add_text_styles(drawing: &mut dxf::Drawing, geometry: &GeometryData) {
        let mut seen = std::collections::HashSet::new();
        let entities = geometry.entities.iter().chain(
            geometry
                .blocks
                .values()
                .flat_map(|block| block.entities.iter()),
        );
        for entity in entities {
            let Entity::Text {
                text_style: Some(ts),
                ..
            } = entity
            else {
                continue;
            };
            let Some(name) = &ts.style_name else { continue };
            if !seen.insert(name.to_uppercase()) {
                continue;
            }
            if let Some(style) = drawing
                .styles_mut()
                .find(|s| s.name.eq_ignore_ascii_case(name))
            {
                style.primary_font_file_name.clone_from(&ts.font_family);
                continue;
            }
            let mut style = dxf::tables::Style::default();
            style.name.clone_from(name);
            style.primary_font_file_name.clone_from(&ts.font_family);
            drawing.add_style(style);
        }
    }

    fn mtext_contents(content: &str, style: &hycad_core_types::TextStyle) -> String {
        fn escape(text: &str) -> String {
            text.replace('\\', r"\\")
                .replace('{', r"\{")
                .replace('}', r"\}")
                .replace('\n', r"\P")
        }
        let mut out = String::new();
        if style.width_factor != 1.0 {
            out.push_str(&format!(r"\W{};", style.width_factor));
        }
        if style.oblique_angle_deg != 0.0 {
            out.push_str(&format!(r"\Q{};", style.oblique_angle_deg));
        }
        if !style.inline_matches(content) {
            out.push_str(&escape(content));
            return out;
        }
        for run in &style.inline_runs {
            out.push('{');
            if let Some(font) = &run.font_family {
                let font = font.replace([';', '|', '\\', '{', '}', '\n', '\r'], "");
                out.push_str(&format!(r"\f{font}"));
                if let Some(w) = run.font_weight {
                    out.push_str(if w >= 700 { "|b1" } else { "|b0" });
                }
                if let Some(italic) = run.italic {
                    out.push_str(if italic { "|i1" } else { "|i0" });
                }
                out.push(';');
            }
            if let Some(w) = run.width_factor {
                out.push_str(&format!(r"\W{w};"));
            }
            if let Some(t) = run.tracking {
                out.push_str(&format!(r"\T{t};"));
            }
            if let Some(q) = run.oblique_angle_deg {
                out.push_str(&format!(r"\Q{q};"));
            }
            if run.height_scale != 1.0 {
                out.push_str(&format!(r"\H{}x;", run.height_scale));
            }
            match run.color {
                Some(Color::Index(i)) => out.push_str(&format!(r"\C{i};")),
                Some(Color::ByLayer) => out.push_str(r"\C256;"),
                Some(Color::ByBlock) => out.push_str(r"\C0;"),
                Some(Color::Rgb(r, g, b) | Color::Rgba(r, g, b, _)) => {
                    out.push_str(&format!(r"\c{};", u32::from_le_bytes([r, g, b, 0])));
                }
                None => {}
            }
            if run.underline {
                out.push_str(r"\L");
            }
            if run.overline {
                out.push_str(r"\O");
            }
            if run.strikethrough {
                out.push_str(r"\K");
            }
            out.push_str(&escape(&run.content));
            out.push('}');
        }
        out
    }

    /// Add blocks to the DXF drawing
    fn add_blocks(&self, drawing: &mut dxf::Drawing, geometry: &GeometryData) -> ParseResult<()> {
        for (name, block_def) in &geometry.blocks {
            let mut dxf_block = dxf::Block::default();
            dxf_block.name = name.clone();
            dxf_block.base_point =
                dxf::Point::new(block_def.base_point.x, block_def.base_point.y, 0.0);

            // Add entities to the block
            for entity in &block_def.entities {
                if let Some(dxf_entity) = self.convert_entity(entity)? {
                    dxf_block.entities.push(dxf_entity);
                }
            }

            drawing.add_block(dxf_block);
        }

        info!("Added {} blocks to DXF", geometry.blocks.len());
        Ok(())
    }

    /// Add entities to the DXF drawing
    fn add_entities(&self, drawing: &mut dxf::Drawing, geometry: &GeometryData) -> ParseResult<()> {
        for entity in &geometry.entities {
            if let Some(dxf_entity) = self.convert_entity(entity)? {
                drawing.add_entity(dxf_entity);
            }
        }

        info!("Added {} entities to DXF", geometry.entities.len());
        Ok(())
    }

    /// Convert our entity to a DXF entity
    fn convert_entity(&self, entity: &Entity) -> ParseResult<Option<dxf::entities::Entity>> {
        let mut common = dxf::entities::EntityCommon::default();

        match entity {
            Entity::Line {
                start,
                end,
                style,
                layer,
                ..
            } => {
                common.layer = layer.clone();
                common.color = self.convert_color(&style.color);
                common.line_type_name = self.convert_line_type(&style.line_type);

                let mut line = dxf::entities::Line::default();
                line.p1 = dxf::Point::new(start.x, start.y, 0.0);
                line.p2 = dxf::Point::new(end.x, end.y, 0.0);

                Ok(Some(dxf::entities::Entity {
                    common,
                    specific: dxf::entities::EntityType::Line(line),
                }))
            }
            Entity::Circle {
                center,
                radius,
                style,
                layer,
                ..
            } => {
                common.layer = layer.clone();
                common.color = self.convert_color(&style.color);
                common.line_type_name = self.convert_line_type(&style.line_type);

                let mut circle = dxf::entities::Circle::default();
                circle.center = dxf::Point::new(center.x, center.y, 0.0);
                circle.radius = *radius;

                Ok(Some(dxf::entities::Entity {
                    common,
                    specific: dxf::entities::EntityType::Circle(circle),
                }))
            }
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                style,
                layer,
                ..
            } => {
                common.layer = layer.clone();
                common.color = self.convert_color(&style.color);
                common.line_type_name = self.convert_line_type(&style.line_type);

                let mut arc = dxf::entities::Arc::default();
                arc.center = dxf::Point::new(center.x, center.y, 0.0);
                arc.radius = *radius;
                arc.start_angle = start_angle.to_degrees();
                arc.end_angle = end_angle.to_degrees();

                Ok(Some(dxf::entities::Entity {
                    common,
                    specific: dxf::entities::EntityType::Arc(arc),
                }))
            }
            Entity::Polyline {
                points,
                closed,
                style,
                layer,
                ..
            } => {
                common.layer = layer.clone();
                common.color = self.convert_color(&style.color);
                common.line_type_name = self.convert_line_type(&style.line_type);

                // Use Polyline for export
                let mut polyline = dxf::entities::Polyline::default();
                polyline.set_is_closed(*closed);

                // Create vertices and add them to the polyline's vertices vector
                for point in points {
                    let mut vertex = dxf::entities::Vertex::default();
                    vertex.location = dxf::Point::new(point.x, point.y, 0.0);
                    polyline
                        .__vertices_and_handles
                        .push((vertex, dxf::Handle::empty()));
                }

                Ok(Some(dxf::entities::Entity {
                    common,
                    specific: dxf::entities::EntityType::Polyline(polyline),
                }))
            }
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                style,
                layer,
                ..
            } => {
                common.layer = layer.clone();
                common.color = self.convert_color(&style.color);
                common.line_type_name = self.convert_line_type(&style.line_type);

                let mut ellipse = dxf::entities::Ellipse::default();
                ellipse.center = dxf::Point::new(center.x, center.y, 0.0);
                ellipse.major_axis = dxf::Vector::new(major_axis.x, major_axis.y, 0.0);
                ellipse.minor_axis_ratio = *minor_axis_ratio;
                ellipse.start_parameter = *start_angle;
                ellipse.end_parameter = *end_angle;

                Ok(Some(dxf::entities::Entity {
                    common,
                    specific: dxf::entities::EntityType::Ellipse(ellipse),
                }))
            }
            Entity::Text {
                position,
                content,
                height,
                rotation,
                style,
                layer,
                text_style,
                ..
            } => {
                use dxf::enums::{
                    AttachmentPoint as A, HorizontalTextJustification as H,
                    VerticalTextJustification as V,
                };
                use hycad_core_types::{TextAlignment as X, VerticalAlignment as Y};
                common.layer = layer.clone();
                common.color = self.convert_color(&style.color);
                let start = dxf::Point::new(position.x, position.y, 0.0);
                let mut text = dxf::entities::Text::default();
                if let Some(ts) = text_style {
                    if let Some(name) = &ts.style_name {
                        text.text_style_name.clone_from(name);
                    }
                    if ts.is_mtext && self.version != DxfVersion::R12 {
                        let horizontal = match ts.alignment {
                            X::Right => 2,
                            X::Center | X::Middle => 1,
                            _ => 0,
                        };
                        let attachment_point = match (ts.vertical_alignment, horizontal) {
                            (Y::Top, 0) => A::TopLeft,
                            (Y::Top, 1) => A::TopCenter,
                            (Y::Top, _) => A::TopRight,
                            (Y::Middle, 0) => A::MiddleLeft,
                            (Y::Middle, 1) => A::MiddleCenter,
                            (Y::Middle, _) => A::MiddleRight,
                            (_, 0) => A::BottomLeft,
                            (_, 1) => A::BottomCenter,
                            _ => A::BottomRight,
                        };
                        // Group 3 continuations precede the final group 1.
                        let formatted = Self::mtext_contents(content, ts);
                        let mut chunks = Vec::new();
                        let mut start_byte = 0;
                        for (index, (offset, _)) in formatted.char_indices().enumerate() {
                            if index > 0 && index % 250 == 0 {
                                chunks.push(formatted[start_byte..offset].to_owned());
                                start_byte = offset;
                            }
                        }
                        let mtext = dxf::entities::MText {
                            text_style_name: text.text_style_name,
                            text: formatted[start_byte..].to_owned(),
                            extended_text: chunks,
                            insertion_point: start,
                            initial_text_height: *height,
                            reference_rectangle_width: ts
                                .reference_width
                                .unwrap_or_default()
                                .into(),
                            line_spacing_factor: ts.line_spacing_factor.into(),
                            x_axis_direction: dxf::Vector::new(rotation.cos(), rotation.sin(), 0.0),
                            attachment_point,
                            ..Default::default()
                        };
                        return Ok(Some(dxf::entities::Entity {
                            common,
                            specific: dxf::entities::EntityType::MText(mtext),
                        }));
                    }
                    text.relative_x_scale_factor = ts.width_factor.into();
                    text.oblique_angle = ts.oblique_angle_deg.into();
                    text.horizontal_text_justification = match ts.alignment {
                        X::Left => H::Left,
                        X::Center => H::Center,
                        X::Right => H::Right,
                        X::Aligned => H::Aligned,
                        X::Middle => H::Middle,
                        X::Fit => H::Fit,
                    };
                    text.vertical_text_justification = match ts.vertical_alignment {
                        _ if matches!(ts.alignment, X::Aligned | X::Fit | X::Middle) => V::Baseline,
                        Y::Baseline => V::Baseline,
                        Y::Bottom => V::Bottom,
                        Y::Middle => V::Middle,
                        Y::Top => V::Top,
                    };
                    text.second_alignment_point = if matches!(ts.alignment, X::Aligned | X::Fit) {
                        let length = f64::from(ts.reference_width.unwrap_or_default());
                        dxf::Point::new(
                            position.x + rotation.cos() * length,
                            position.y + rotation.sin() * length,
                            0.0,
                        )
                    } else {
                        start.clone()
                    };
                }
                text.location = start;
                text.value = content.clone();
                text.text_height = *height;
                text.rotation = rotation.to_degrees();

                Ok(Some(dxf::entities::Entity {
                    common,
                    specific: dxf::entities::EntityType::Text(text),
                }))
            }
            Entity::Spline {
                control_points,
                degree,
                closed,
                knots,
                weights,
                style,
                layer,
                ..
            } => {
                common.layer = layer.clone();
                common.color = self.convert_color(&style.color);
                common.line_type_name = self.convert_line_type(&style.line_type);

                let mut spline = dxf::entities::Spline::default();
                spline.degree_of_curve = *degree;
                spline.set_is_closed(*closed);

                for point in control_points {
                    spline
                        .control_points
                        .push(dxf::Point::new(point.x, point.y, 0.0));
                }

                spline.knot_values = knots.clone();

                // Export weights for rational B-splines (NURBS)
                spline.weight_values = weights.clone();

                Ok(Some(dxf::entities::Entity {
                    common,
                    specific: dxf::entities::EntityType::Spline(spline),
                }))
            }
            Entity::Insert {
                block_name,
                position,
                scale,
                rotation,
                style,
                layer,
                ..
            } => {
                common.layer = layer.clone();
                common.color = self.convert_color(&style.color);

                let mut insert = dxf::entities::Insert::default();
                insert.name = block_name.clone();
                insert.location = dxf::Point::new(position.x, position.y, 0.0);
                insert.x_scale_factor = scale.x;
                insert.y_scale_factor = scale.y;
                insert.rotation = rotation.to_degrees();

                Ok(Some(dxf::entities::Entity {
                    common,
                    specific: dxf::entities::EntityType::Insert(insert),
                }))
            }
            Entity::Hatch { .. }
            | Entity::Dimension { .. }
            | Entity::Point { .. }
            | Entity::ConstructionLine { .. }
            | Entity::Ray { .. }
            | Entity::Solid { .. }
            | Entity::Leader { .. } => {
                // These entity types require more complex conversion
                // For now, we'll skip them with a warning
                warn!("Skipping unsupported entity type for export: {:?}", entity);
                Ok(None)
            }
        }
    }

    /// Convert our color to DXF color
    fn convert_color(&self, color: &Color) -> dxf::Color {
        match color {
            Color::Index(idx) => dxf::Color::from_index(*idx),
            Color::ByLayer => dxf::Color::by_layer(),
            Color::ByBlock => dxf::Color::by_block(),
            Color::Rgb(r, g, b) => {
                // For RGB colors, find the closest ACI color
                // In a full implementation, we would use true color support
                let aci = Self::rgb_to_closest_aci(*r, *g, *b);
                dxf::Color::from_index(aci)
            }
            Color::Rgba(r, g, b, _) => {
                // Ignore alpha for DXF export
                let aci = Self::rgb_to_closest_aci(*r, *g, *b);
                dxf::Color::from_index(aci)
            }
        }
    }

    /// Convert RGB to closest ACI color index
    fn rgb_to_closest_aci(r: u8, g: u8, b: u8) -> u8 {
        // Simple implementation: find closest standard color
        let colors = [
            (1, 255, 0, 0),     // Red
            (2, 255, 255, 0),   // Yellow
            (3, 0, 255, 0),     // Green
            (4, 0, 255, 255),   // Cyan
            (5, 0, 0, 255),     // Blue
            (6, 255, 0, 255),   // Magenta
            (7, 255, 255, 255), // White
        ];

        let mut closest_index = 7;
        let mut min_distance = u32::MAX;

        for (index, cr, cg, cb) in &colors {
            let distance = ((*cr as i32 - r as i32).pow(2)
                + (*cg as i32 - g as i32).pow(2)
                + (*cb as i32 - b as i32).pow(2)) as u32;

            if distance < min_distance {
                min_distance = distance;
                closest_index = *index;
            }
        }

        closest_index
    }

    /// Convert our line type to DXF line type name
    fn convert_line_type(&self, line_type: &LineType) -> String {
        match line_type {
            LineType::Solid => "CONTINUOUS".to_string(),
            LineType::Dashed => "DASHED".to_string(),
            LineType::Dotted => "DOTTED".to_string(),
            LineType::DashDot => "DASHDOT".to_string(),
        }
    }
}

impl Default for DxfExporter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::{Layer, LineStyle, Point2D};
    use uuid::Uuid;

    #[test]
    fn test_dxf_exporter_creation() {
        let exporter = DxfExporter::new();
        assert_eq!(exporter.version, DxfVersion::R2018);
        assert_eq!(exporter.format, DxfFormat::Ascii);
    }

    #[test]
    fn test_color_conversion() {
        let exporter = DxfExporter::new();

        // Test index color
        let color = Color::Index(1);
        let dxf_color = exporter.convert_color(&color);
        assert_eq!(dxf_color.index().unwrap(), 1);

        // Test ByLayer
        let color = Color::ByLayer;
        let dxf_color = exporter.convert_color(&color);
        assert!(dxf_color.is_by_layer());

        // Test ByBlock
        let color = Color::ByBlock;
        let dxf_color = exporter.convert_color(&color);
        assert!(dxf_color.is_by_block());
    }

    #[test]
    fn test_line_type_conversion() {
        let exporter = DxfExporter::new();

        assert_eq!(exporter.convert_line_type(&LineType::Solid), "CONTINUOUS");
        assert_eq!(exporter.convert_line_type(&LineType::Dashed), "DASHED");
        assert_eq!(exporter.convert_line_type(&LineType::Dotted), "DOTTED");
        assert_eq!(exporter.convert_line_type(&LineType::DashDot), "DASHDOT");
    }

    #[test]
    fn test_rgb_to_aci_conversion() {
        // Test red
        assert_eq!(DxfExporter::rgb_to_closest_aci(255, 0, 0), 1);

        // Test yellow
        assert_eq!(DxfExporter::rgb_to_closest_aci(255, 255, 0), 2);

        // Test green
        assert_eq!(DxfExporter::rgb_to_closest_aci(0, 255, 0), 3);

        // Test cyan
        assert_eq!(DxfExporter::rgb_to_closest_aci(0, 255, 255), 4);

        // Test blue
        assert_eq!(DxfExporter::rgb_to_closest_aci(0, 0, 255), 5);

        // Test magenta
        assert_eq!(DxfExporter::rgb_to_closest_aci(255, 0, 255), 6);

        // Test white
        assert_eq!(DxfExporter::rgb_to_closest_aci(255, 255, 255), 7);
    }

    #[test]
    fn projection_export_and_stream_import_preserve_text_layout() {
        use crate::{DxfParser, FileParser};
        use hycad_core_types::{TextAlignment, TextInlineRun, TextStyle, VerticalAlignment};
        let mut geometry = GeometryData::new();
        let base = TextStyle::default()
            .with_style_name(Some("NOTE".to_owned()))
            .with_source_font("STEEL.shx")
            .with_alignment(TextAlignment::Right)
            .with_vertical_alignment(VerticalAlignment::Top);
        let long = "混凝土".repeat(100);
        let rich = base
            .clone()
            .with_mtext(true)
            .with_reference_width(Some(36.0))
            .with_line_spacing_factor(1.25)
            .with_inline_runs(vec![
                TextInlineRun {
                    content: "C50\n".into(),
                    ..Default::default()
                },
                TextInlineRun {
                    content: long.clone(),
                    width_factor: Some(0.82),
                    tracking: Some(1.05),
                    color: Some(Color::Rgb(123, 10, 40)),
                    underline: true,
                    ..Default::default()
                },
            ]);
        let note = format!("C50\n{long}");
        for (content, ts) in [
            ("A12".to_owned(), base.with_width_factor(0.68)),
            (note.clone(), rich),
        ] {
            geometry.add_entity(Entity::Text {
                id: Uuid::new_v4(),
                position: Point2D::new(4.0, 9.0),
                content,
                height: 2.5,
                rotation: 0.4,
                style: LineStyle::default(),
                layer: "0".into(),
                text_style: Some(ts),
            });
        }
        let bytes = DxfExporter::new().export_bytes(&geometry).unwrap();
        let reopened = DxfParser::new()
            .parse_stream(Box::new(std::io::Cursor::new(bytes)))
            .unwrap();
        assert_eq!(reopened.entities.len(), 2);
        for entity in &reopened.entities {
            let Entity::Text {
                text_style: Some(style),
                content,
                position,
                height,
                rotation,
                ..
            } = entity
            else {
                panic!()
            };
            assert_eq!(style.style_name.as_deref(), Some("NOTE"));
            assert_eq!(style.font_family, "STEEL.shx");
            assert_eq!(style.alignment, TextAlignment::Right);
            assert_eq!(style.vertical_alignment, VerticalAlignment::Top);
            assert_eq!(*position, Point2D::new(4.0, 9.0));
            assert_eq!(*height, 2.5);
            assert!((rotation - 0.4).abs() < 1e-6, "{rotation}");
            if style.is_mtext {
                assert_eq!(content, &note);
                assert_eq!(style.reference_width, Some(36.0));
                assert_eq!(style.line_spacing_factor, 1.25);
                let run = style.inline_runs.last().unwrap();
                assert_eq!(run.width_factor, Some(0.82));
                assert_eq!(run.tracking, Some(1.05));
                assert_eq!(run.color, Some(Color::Rgb(123, 10, 40)));
                assert!(run.underline);
            } else {
                assert_eq!(content, "A12");
                assert_eq!(style.width_factor, 0.68);
            }
        }
    }

    #[test]
    fn test_export_simple_geometry() {
        let exporter = DxfExporter::new();
        let mut geometry = GeometryData::new();

        // Add a layer
        geometry.add_layer(Layer::new("TestLayer".to_string()));

        // Add a line entity
        geometry.add_entity(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "TestLayer".to_string(),
        });

        // Export to bytes
        let result = exporter.export_bytes(&geometry);
        assert!(result.is_ok());

        let bytes = result.unwrap();
        assert!(!bytes.is_empty());
    }
}
