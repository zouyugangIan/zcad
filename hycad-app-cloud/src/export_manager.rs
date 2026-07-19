use hycad_core_types::{BoundingBox, Entity, GeometryData, HatchBoundaryPath, HatchEdge, Point2D};
use js_sys::{Array, Uint8Array};
use serde::Serialize;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, Url};

/// Export manager for browser file downloads with multiple format support
pub struct ExportManager {
    supported_formats: HashMap<String, ExportFormat>,
    compression_enabled: bool,
    progress_callback: Option<js_sys::Function>,
}

const EXPORT_FORMAT_PRIORITY: &[&str] = &["dxf", "svg", "pdf", "png", "json"];

#[derive(Debug, Clone)]
pub struct ExportFormat {
    pub name: String,
    pub extension: String,
    pub mime_type: String,
    pub description: String,
    pub supports_compression: bool,
}

#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub format: String,
    pub filename: Option<String>,
    pub compress: bool,
    pub include_layers: Vec<String>,
    pub exclude_layers: Vec<String>,
    pub scale_factor: f64,
    pub precision: u32,
}

#[derive(Debug, Clone, Serialize)]
struct ExportEntityFailure {
    entity_id: String,
    entity_type: &'static str,
    reason: String,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            format: "dxf".to_string(),
            filename: None,
            compress: false,
            include_layers: Vec::new(),
            exclude_layers: Vec::new(),
            scale_factor: 1.0,
            precision: 6,
        }
    }
}

impl ExportManager {
    pub fn new() -> Self {
        let mut supported_formats = HashMap::new();

        // DXF format
        supported_formats.insert(
            "dxf".to_string(),
            ExportFormat {
                name: "AutoCAD DXF".to_string(),
                extension: "dxf".to_string(),
                mime_type: "application/dxf".to_string(),
                description: "AutoCAD Drawing Exchange Format".to_string(),
                supports_compression: true,
            },
        );

        // SVG format
        supported_formats.insert(
            "svg".to_string(),
            ExportFormat {
                name: "Scalable Vector Graphics".to_string(),
                extension: "svg".to_string(),
                mime_type: "image/svg+xml".to_string(),
                description: "Web-compatible vector graphics".to_string(),
                supports_compression: true,
            },
        );

        // PDF format
        supported_formats.insert(
            "pdf".to_string(),
            ExportFormat {
                name: "Portable Document Format".to_string(),
                extension: "pdf".to_string(),
                mime_type: "application/pdf".to_string(),
                description: "Portable document with vector graphics".to_string(),
                supports_compression: false,
            },
        );

        // PNG format
        supported_formats.insert(
            "png".to_string(),
            ExportFormat {
                name: "Portable Network Graphics".to_string(),
                extension: "png".to_string(),
                mime_type: "image/png".to_string(),
                description: "Raster image format".to_string(),
                supports_compression: false,
            },
        );

        // JSON format (for data exchange)
        supported_formats.insert(
            "json".to_string(),
            ExportFormat {
                name: "JSON Data".to_string(),
                extension: "json".to_string(),
                mime_type: "application/json".to_string(),
                description: "Structured data format".to_string(),
                supports_compression: true,
            },
        );

        Self {
            supported_formats,
            compression_enabled: true,
            progress_callback: None,
        }
    }

    /// Export geometry data to the specified format
    pub async fn export_geometry(
        &self,
        geometry: &GeometryData,
        options: ExportOptions,
    ) -> Result<(), JsValue> {
        let normalized_format = options.format.trim().to_lowercase();

        // Validate format
        let format = self
            .supported_formats
            .get(&normalized_format)
            .ok_or_else(|| JsValue::from_str(&format!("Unsupported format: {}", options.format)))?;

        // Generate filename if not provided
        let filename = match &options.filename {
            Some(name) => name.clone(),
            None => format!("drawing.{}", format.extension),
        };

        // Filter geometry based on layer options
        let filtered_geometry = self.filter_geometry_by_layers(geometry, &options);

        // Generate export data based on format
        let export_data = match normalized_format.as_str() {
            "dxf" => self.export_to_dxf(&filtered_geometry, &options).await?,
            "svg" => self.export_to_svg(&filtered_geometry, &options).await?,
            "pdf" => self.export_to_pdf(&filtered_geometry, &options).await?,
            "png" => self.export_to_png(&filtered_geometry, &options).await?,
            "json" => self.export_to_json(&filtered_geometry, &options).await?,
            _ => return Err(JsValue::from_str("Format not implemented")),
        };

        // Compress if requested and supported
        let final_data =
            if options.compress && format.supports_compression && self.compression_enabled {
                self.compress_data(&export_data).await?
            } else {
                export_data
            };

        // Trigger download
        self.download_file(&final_data, &filename, &format.mime_type)?;

        Ok(())
    }

    fn filter_geometry_by_layers(
        &self,
        geometry: &GeometryData,
        options: &ExportOptions,
    ) -> GeometryData {
        let mut filtered = geometry.clone();

        // If include_layers is specified, only include those layers
        if !options.include_layers.is_empty() {
            filtered
                .entities
                .retain(|entity| options.include_layers.contains(&entity.layer().to_string()));
        }

        // Exclude specified layers
        if !options.exclude_layers.is_empty() {
            filtered
                .entities
                .retain(|entity| !options.exclude_layers.contains(&entity.layer().to_string()));
        }

        // Update bounds after filtering
        filtered.update_bounds();
        filtered
    }

    async fn export_to_dxf(
        &self,
        geometry: &GeometryData,
        options: &ExportOptions,
    ) -> Result<Vec<u8>, JsValue> {
        self.report_progress(10.0);
        let mut errors: Vec<ExportEntityFailure> = Vec::new();

        // Generate DXF content
        let mut dxf_content = String::new();

        // DXF header
        dxf_content.push_str("0\nSECTION\n2\nHEADER\n");
        dxf_content.push_str("9\n$ACADVER\n1\nAC1015\n"); // AutoCAD 2000 format
        dxf_content.push_str("0\nENDSEC\n");

        self.report_progress(30.0);

        // Tables section (layers)
        dxf_content.push_str("0\nSECTION\n2\nTABLES\n");
        dxf_content.push_str("0\nTABLE\n2\nLAYER\n70\n1\n");

        for layer in geometry.layers.values() {
            dxf_content.push_str(&format!(
                "0\nLAYER\n2\n{}\n70\n0\n62\n7\n6\nCONTINUOUS\n",
                layer.name
            ));
        }

        dxf_content.push_str("0\nENDTAB\n0\nENDSEC\n");

        self.report_progress(50.0);

        // Entities section
        dxf_content.push_str("0\nSECTION\n2\nENTITIES\n");

        for entity in &geometry.entities {
            match entity {
                Entity::Line {
                    start, end, layer, ..
                } => {
                    dxf_content.push_str(&format!(
                        "0\nLINE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n11\n{:.6}\n21\n{:.6}\n",
                        layer,
                        start.x * options.scale_factor,
                        start.y * options.scale_factor,
                        end.x * options.scale_factor,
                        end.y * options.scale_factor
                    ));
                }
                Entity::Circle {
                    center,
                    radius,
                    layer,
                    ..
                } => {
                    dxf_content.push_str(&format!(
                        "0\nCIRCLE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n40\n{:.6}\n",
                        layer,
                        center.x * options.scale_factor,
                        center.y * options.scale_factor,
                        radius * options.scale_factor
                    ));
                }
                Entity::Arc {
                    center,
                    radius,
                    start_angle,
                    end_angle,
                    layer,
                    ..
                } => {
                    dxf_content.push_str(&format!(
                        "0\nARC\n8\n{}\n10\n{:.6}\n20\n{:.6}\n40\n{:.6}\n50\n{:.6}\n51\n{:.6}\n",
                        layer,
                        center.x * options.scale_factor,
                        center.y * options.scale_factor,
                        radius * options.scale_factor,
                        start_angle.to_degrees(),
                        end_angle.to_degrees()
                    ));
                }
                Entity::Polyline {
                    points,
                    bulges,
                    closed,
                    layer,
                    ..
                } => {
                    if points.len() < 2 {
                        continue;
                    }

                    dxf_content.push_str(&format!(
                        "0\nLWPOLYLINE\n8\n{}\n90\n{}\n70\n{}\n",
                        layer,
                        points.len(),
                        if *closed { 1 } else { 0 }
                    ));

                    for (index, point) in points.iter().enumerate() {
                        dxf_content.push_str(&format!(
                            "10\n{:.6}\n20\n{:.6}\n",
                            point.x * options.scale_factor,
                            point.y * options.scale_factor
                        ));
                        let bulge = bulges.get(index).copied().unwrap_or(0.0);
                        if bulge.abs() > f64::EPSILON {
                            dxf_content.push_str(&format!("42\n{:.6}\n", bulge));
                        }
                    }
                }
                Entity::Ellipse {
                    center,
                    major_axis,
                    minor_axis_ratio,
                    start_angle,
                    end_angle,
                    layer,
                    ..
                } => {
                    dxf_content.push_str(&format!(
                        concat!(
                            "0\nELLIPSE\n8\n{}\n",
                            "10\n{:.6}\n20\n{:.6}\n",
                            "11\n{:.6}\n21\n{:.6}\n",
                            "40\n{:.6}\n41\n{:.6}\n42\n{:.6}\n"
                        ),
                        layer,
                        center.x * options.scale_factor,
                        center.y * options.scale_factor,
                        major_axis.x * options.scale_factor,
                        major_axis.y * options.scale_factor,
                        minor_axis_ratio,
                        start_angle,
                        end_angle
                    ));
                }
                Entity::Text {
                    position,
                    content,
                    height,
                    rotation,
                    layer,
                    ..
                } => {
                    dxf_content.push_str(&format!(
                        concat!(
                            "0\nTEXT\n8\n{}\n",
                            "10\n{:.6}\n20\n{:.6}\n",
                            "40\n{:.6}\n1\n{}\n50\n{:.6}\n"
                        ),
                        layer,
                        position.x * options.scale_factor,
                        position.y * options.scale_factor,
                        (height * options.scale_factor).max(0.001),
                        content,
                        rotation.to_degrees(),
                    ));
                }
                Entity::Point {
                    position, layer, ..
                } => {
                    dxf_content.push_str(&format!(
                        "0\nPOINT\n8\n{}\n10\n{:.6}\n20\n{:.6}\n",
                        layer,
                        position.x * options.scale_factor,
                        position.y * options.scale_factor
                    ));
                }
                Entity::Hatch { boundary_paths, .. } => {
                    // Fallback strategy for interoperability: export hatch boundaries as
                    // closed LWPOLYLINE records so downstream CAD tools retain geometry
                    // even when native hatch payload is unavailable.
                    for path in boundary_paths {
                        let polylines = Self::hatch_path_to_polylines(path, 32);
                        for polyline in polylines {
                            if polyline.len() < 3 {
                                continue;
                            }
                            dxf_content.push_str(&format!(
                                "0\nLWPOLYLINE\n8\n{}\n90\n{}\n70\n1\n",
                                entity.layer(),
                                polyline.len()
                            ));
                            for point in polyline {
                                dxf_content.push_str(&format!(
                                    "10\n{:.6}\n20\n{:.6}\n",
                                    point.x * options.scale_factor,
                                    point.y * options.scale_factor
                                ));
                            }
                        }
                    }
                }
                Entity::Spline {
                    control_points,
                    degree,
                    closed,
                    knots,
                    weights,
                    layer,
                    ..
                } => {
                    if control_points.len() < 2 {
                        Self::push_export_failure(
                            &mut errors,
                            entity,
                            "invalid_spline_control_points",
                        );
                        continue;
                    }

                    let knot_vec =
                        Self::normalize_knot_vector(control_points.len(), *degree, knots);
                    dxf_content.push_str(&format!(
                        "0\nSPLINE\n8\n{}\n70\n{}\n71\n{}\n72\n{}\n73\n{}\n74\n0\n",
                        layer,
                        if *closed { 1 } else { 0 },
                        (*degree).max(1),
                        knot_vec.len(),
                        control_points.len(),
                    ));
                    for knot in &knot_vec {
                        dxf_content.push_str(&format!("40\n{:.6}\n", knot));
                    }
                    if weights.len() == control_points.len() {
                        for weight in weights {
                            dxf_content.push_str(&format!("41\n{:.6}\n", weight));
                        }
                    }
                    for point in control_points {
                        dxf_content.push_str(&format!(
                            "10\n{:.6}\n20\n{:.6}\n",
                            point.x * options.scale_factor,
                            point.y * options.scale_factor
                        ));
                    }
                }
                Entity::Dimension {
                    dimension_type,
                    definition_point,
                    text_midpoint,
                    definition_point_1,
                    definition_point_2,
                    definition_point_3,
                    text,
                    text_rotation,
                    dimension_style,
                    measurement,
                    layer,
                    ..
                } => {
                    let dimension_code = match dimension_type {
                        hycad_core_types::DimensionType::Linear => 0,
                        hycad_core_types::DimensionType::Aligned => 1,
                        hycad_core_types::DimensionType::Angular => 2,
                        hycad_core_types::DimensionType::Radial => 3,
                        hycad_core_types::DimensionType::Diameter => 4,
                        hycad_core_types::DimensionType::Ordinate => 6,
                        hycad_core_types::DimensionType::ArcLength => 8,
                    };
                    dxf_content.push_str(&format!(
                        concat!(
                            "0\nDIMENSION\n8\n{}\n70\n{}\n",
                            "10\n{:.6}\n20\n{:.6}\n",
                            "11\n{:.6}\n21\n{:.6}\n",
                            "1\n{}\n3\n{}\n42\n{:.6}\n53\n{:.6}\n"
                        ),
                        layer,
                        dimension_code,
                        definition_point.x * options.scale_factor,
                        definition_point.y * options.scale_factor,
                        text_midpoint.x * options.scale_factor,
                        text_midpoint.y * options.scale_factor,
                        Self::sanitize_dxf_text(text),
                        Self::sanitize_dxf_text(dimension_style),
                        measurement,
                        text_rotation.to_degrees(),
                    ));
                    if let Some(point) = definition_point_1 {
                        dxf_content.push_str(&format!(
                            "13\n{:.6}\n23\n{:.6}\n",
                            point.x * options.scale_factor,
                            point.y * options.scale_factor
                        ));
                    }
                    if let Some(point) = definition_point_2 {
                        dxf_content.push_str(&format!(
                            "14\n{:.6}\n24\n{:.6}\n",
                            point.x * options.scale_factor,
                            point.y * options.scale_factor
                        ));
                    }
                    if let Some(point) = definition_point_3 {
                        dxf_content.push_str(&format!(
                            "15\n{:.6}\n25\n{:.6}\n",
                            point.x * options.scale_factor,
                            point.y * options.scale_factor
                        ));
                    }
                }
                Entity::Insert {
                    block_name,
                    position,
                    scale,
                    rotation,
                    layer,
                    attributes,
                    ..
                } => {
                    dxf_content.push_str(&format!(
                        concat!(
                            "0\nINSERT\n8\n{}\n2\n{}\n",
                            "10\n{:.6}\n20\n{:.6}\n",
                            "41\n{:.6}\n42\n{:.6}\n50\n{:.6}\n66\n{}\n"
                        ),
                        layer,
                        Self::sanitize_dxf_text(block_name),
                        position.x * options.scale_factor,
                        position.y * options.scale_factor,
                        scale.x.max(1e-6),
                        scale.y.max(1e-6),
                        rotation.to_degrees(),
                        if attributes.is_empty() { 0 } else { 1 },
                    ));

                    for (index, attribute) in attributes.iter().enumerate() {
                        let text_y = position.y - (index as f64 * 2.5);
                        dxf_content.push_str(&format!(
                            concat!(
                                "0\nATTRIB\n8\n{}\n",
                                "10\n{:.6}\n20\n{:.6}\n40\n2.5\n",
                                "1\n{}\n2\n{}\n"
                            ),
                            layer,
                            position.x * options.scale_factor,
                            text_y * options.scale_factor,
                            Self::sanitize_dxf_text(&attribute.value),
                            Self::sanitize_dxf_text(&attribute.tag),
                        ));
                    }
                    if !attributes.is_empty() {
                        dxf_content.push_str("0\nSEQEND\n8\n0\n");
                    }
                }
                Entity::ConstructionLine {
                    position,
                    direction,
                    layer,
                    ..
                } => {
                    if direction.x.abs() < 1e-9 && direction.y.abs() < 1e-9 {
                        Self::push_export_failure(&mut errors, entity, "invalid_direction");
                        continue;
                    }
                    dxf_content.push_str(&format!(
                        concat!(
                            "0\nXLINE\n8\n{}\n",
                            "10\n{:.6}\n20\n{:.6}\n",
                            "11\n{:.6}\n21\n{:.6}\n"
                        ),
                        layer,
                        position.x * options.scale_factor,
                        position.y * options.scale_factor,
                        direction.x,
                        direction.y
                    ));
                }
                Entity::Ray {
                    start,
                    direction,
                    layer,
                    ..
                } => {
                    if direction.x.abs() < 1e-9 && direction.y.abs() < 1e-9 {
                        Self::push_export_failure(&mut errors, entity, "invalid_direction");
                        continue;
                    }
                    dxf_content.push_str(&format!(
                        concat!(
                            "0\nRAY\n8\n{}\n",
                            "10\n{:.6}\n20\n{:.6}\n",
                            "11\n{:.6}\n21\n{:.6}\n"
                        ),
                        layer,
                        start.x * options.scale_factor,
                        start.y * options.scale_factor,
                        direction.x,
                        direction.y
                    ));
                }
                Entity::Solid {
                    point1,
                    point2,
                    point3,
                    point4,
                    layer,
                    ..
                } => {
                    dxf_content.push_str(&format!(
                        concat!(
                            "0\nSOLID\n8\n{}\n",
                            "10\n{:.6}\n20\n{:.6}\n",
                            "11\n{:.6}\n21\n{:.6}\n",
                            "12\n{:.6}\n22\n{:.6}\n",
                            "13\n{:.6}\n23\n{:.6}\n"
                        ),
                        layer,
                        point1.x * options.scale_factor,
                        point1.y * options.scale_factor,
                        point2.x * options.scale_factor,
                        point2.y * options.scale_factor,
                        point3.x * options.scale_factor,
                        point3.y * options.scale_factor,
                        point4.x * options.scale_factor,
                        point4.y * options.scale_factor,
                    ));
                }
                Entity::Leader {
                    vertices, layer, ..
                } => {
                    if vertices.len() < 2 {
                        Self::push_export_failure(&mut errors, entity, "insufficient_vertices");
                        continue;
                    }
                    dxf_content.push_str(&format!(
                        "0\nLEADER\n8\n{}\n71\n1\n72\n0\n76\n{}\n",
                        layer,
                        vertices.len()
                    ));
                    for vertex in vertices {
                        dxf_content.push_str(&format!(
                            "10\n{:.6}\n20\n{:.6}\n",
                            vertex.x * options.scale_factor,
                            vertex.y * options.scale_factor
                        ));
                    }
                }
            }
        }

        if !errors.is_empty() {
            return Err(Self::structured_export_error("dxf", errors));
        }

        dxf_content.push_str("0\nENDSEC\n0\nEOF\n");

        self.report_progress(90.0);

        Ok(dxf_content.into_bytes())
    }

    async fn export_to_svg(
        &self,
        geometry: &GeometryData,
        options: &ExportOptions,
    ) -> Result<Vec<u8>, JsValue> {
        self.report_progress(10.0);
        let mut errors: Vec<ExportEntityFailure> = Vec::new();

        let bounds = &geometry.bounds;
        let width = bounds.width() * options.scale_factor;
        let height = bounds.height() * options.scale_factor;

        let mut svg_content = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="{} {} {} {}">
"#,
            width,
            height,
            bounds.min.x * options.scale_factor,
            bounds.min.y * options.scale_factor,
            width,
            height
        );

        self.report_progress(30.0);

        // Group entities by layer
        let mut layers: HashMap<String, Vec<&Entity>> = HashMap::new();
        for entity in &geometry.entities {
            layers
                .entry(entity.layer().to_string())
                .or_default()
                .push(entity);
        }

        self.report_progress(50.0);

        // Generate SVG elements for each layer
        for (layer_name, entities) in layers {
            svg_content.push_str(&format!(r#"<g id="layer-{}" class="layer">"#, layer_name));

            for entity in entities {
                match entity {
                    Entity::Line { start, end, .. } => {
                        svg_content.push_str(&format!(
                            r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="black" stroke-width="1" fill="none"/>"#,
                            start.x * options.scale_factor,
                            start.y * options.scale_factor,
                            end.x * options.scale_factor,
                            end.y * options.scale_factor
                        ));
                    }
                    Entity::Circle { center, radius, .. } => {
                        svg_content.push_str(&format!(
                            r#"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" stroke="black" stroke-width="1" fill="none"/>"#,
                            center.x * options.scale_factor,
                            center.y * options.scale_factor,
                            radius * options.scale_factor
                        ));
                    }
                    Entity::Arc {
                        center,
                        radius,
                        start_angle,
                        end_angle,
                        ..
                    } => {
                        // Convert arc to SVG path
                        let start_x = center.x + radius * start_angle.cos();
                        let start_y = center.y + radius * start_angle.sin();
                        let end_x = center.x + radius * end_angle.cos();
                        let end_y = center.y + radius * end_angle.sin();
                        let large_arc = if (end_angle - start_angle).abs() > std::f64::consts::PI {
                            1
                        } else {
                            0
                        };

                        svg_content.push_str(&format!(
                            r#"<path d="M {:.3} {:.3} A {:.3} {:.3} 0 {} 1 {:.3} {:.3}" stroke="black" stroke-width="1" fill="none"/>"#,
                            start_x * options.scale_factor,
                            start_y * options.scale_factor,
                            radius * options.scale_factor,
                            radius * options.scale_factor,
                            large_arc,
                            end_x * options.scale_factor,
                            end_y * options.scale_factor
                        ));
                    }
                    Entity::Polyline { points, closed, .. } => {
                        if points.len() < 2 {
                            continue;
                        }

                        let points_attr = points
                            .iter()
                            .map(|point| {
                                format!(
                                    "{:.3},{:.3}",
                                    point.x * options.scale_factor,
                                    point.y * options.scale_factor
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(" ");

                        if *closed {
                            svg_content.push_str(&format!(
                                r#"<polygon points="{}" stroke="black" stroke-width="1" fill="none"/>"#,
                                points_attr
                            ));
                        } else {
                            svg_content.push_str(&format!(
                                r#"<polyline points="{}" stroke="black" stroke-width="1" fill="none"/>"#,
                                points_attr
                            ));
                        }
                    }
                    Entity::Ellipse {
                        center,
                        major_axis,
                        minor_axis_ratio,
                        ..
                    } => {
                        let rx = (major_axis.x.powi(2) + major_axis.y.powi(2)).sqrt()
                            * options.scale_factor;
                        let ry = (rx * minor_axis_ratio).abs();
                        let rotation_deg = major_axis.y.atan2(major_axis.x).to_degrees();

                        svg_content.push_str(&format!(
                            concat!(
                                r#"<ellipse cx="{:.3}" cy="{:.3}" rx="{:.3}" ry="{:.3}" "#,
                                r#"transform="rotate({:.3} {:.3} {:.3})" stroke="black" "#,
                                r#"stroke-width="1" fill="none"/>"#
                            ),
                            center.x * options.scale_factor,
                            center.y * options.scale_factor,
                            rx.max(0.001),
                            ry.max(0.001),
                            rotation_deg,
                            center.x * options.scale_factor,
                            center.y * options.scale_factor
                        ));
                    }
                    Entity::Text {
                        position,
                        content,
                        height,
                        rotation,
                        ..
                    } => {
                        let escaped = Self::escape_svg_text(content);
                        svg_content.push_str(&format!(
                            concat!(
                                r#"<text x="{:.3}" y="{:.3}" font-size="{:.3}" "#,
                                r#"transform="rotate({:.3} {:.3} {:.3})" fill="black">{}"#,
                                r#"</text>"#
                            ),
                            position.x * options.scale_factor,
                            position.y * options.scale_factor,
                            (height * options.scale_factor).max(0.1),
                            rotation.to_degrees(),
                            position.x * options.scale_factor,
                            position.y * options.scale_factor,
                            escaped,
                        ));
                    }
                    Entity::Point { position, .. } => {
                        svg_content.push_str(&format!(
                            r#"<circle cx="{:.3}" cy="{:.3}" r="1.5" fill="black"/>"#,
                            position.x * options.scale_factor,
                            position.y * options.scale_factor
                        ));
                    }
                    Entity::Hatch {
                        boundary_paths,
                        solid_fill,
                        ..
                    } => {
                        let hatch_fill = if *solid_fill {
                            "rgba(0,0,0,0.22)"
                        } else {
                            "rgba(0,0,0,0.12)"
                        };

                        for path in boundary_paths {
                            let polygons = Self::hatch_path_to_polylines(path, 40);
                            for polygon in polygons {
                                if polygon.len() < 3 {
                                    continue;
                                }
                                let points_attr = polygon
                                    .iter()
                                    .map(|point| {
                                        format!(
                                            "{:.3},{:.3}",
                                            point.x * options.scale_factor,
                                            point.y * options.scale_factor
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join(" ");

                                svg_content.push_str(&format!(
                                    r#"<polygon points="{}" stroke="black" stroke-width="1" fill="{}" fill-rule="evenodd"/>"#,
                                    points_attr, hatch_fill
                                ));
                            }
                        }
                    }
                    Entity::Spline {
                        control_points,
                        degree,
                        knots,
                        weights,
                        ..
                    } => {
                        if control_points.len() < 2 {
                            Self::push_export_failure(
                                &mut errors,
                                entity,
                                "invalid_spline_control_points",
                            );
                            continue;
                        }
                        let spline_points =
                            Self::sample_spline_points(control_points, knots, weights, *degree, 64);
                        if spline_points.len() < 2 {
                            Self::push_export_failure(
                                &mut errors,
                                entity,
                                "invalid_spline_tessellation",
                            );
                            continue;
                        }
                        let points_attr = spline_points
                            .iter()
                            .map(|point| {
                                format!(
                                    "{:.3},{:.3}",
                                    point.x * options.scale_factor,
                                    point.y * options.scale_factor
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(" ");
                        svg_content.push_str(&format!(
                            r#"<polyline points="{}" stroke="black" stroke-width="1" fill="none"/>"#,
                            points_attr
                        ));
                    }
                    Entity::Dimension {
                        definition_point,
                        text_midpoint,
                        definition_point_1,
                        definition_point_2,
                        text,
                        ..
                    } => {
                        svg_content.push_str(&format!(
                            r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="black" stroke-width="1.2"/>"#,
                            definition_point.x * options.scale_factor,
                            definition_point.y * options.scale_factor,
                            text_midpoint.x * options.scale_factor,
                            text_midpoint.y * options.scale_factor
                        ));
                        if let (Some(p1), Some(p2)) = (definition_point_1, definition_point_2) {
                            svg_content.push_str(&format!(
                                r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="black" stroke-width="1"/>"#,
                                p1.x * options.scale_factor,
                                p1.y * options.scale_factor,
                                p2.x * options.scale_factor,
                                p2.y * options.scale_factor
                            ));
                        }
                        if !text.is_empty() {
                            let escaped = Self::escape_svg_text(text);
                            svg_content.push_str(&format!(
                                r#"<text x="{:.3}" y="{:.3}" font-size="10" fill="black">{}</text>"#,
                                text_midpoint.x * options.scale_factor,
                                text_midpoint.y * options.scale_factor,
                                escaped
                            ));
                        }
                    }
                    Entity::Insert {
                        position,
                        rotation,
                        scale,
                        attributes,
                        ..
                    } => {
                        let px = position.x * options.scale_factor;
                        let py = position.y * options.scale_factor;
                        let marker = (scale.x.abs().max(scale.y.abs()) * 4.0).max(3.0);
                        svg_content.push_str(&format!(
                            r#"<g transform="rotate({:.3} {:.3} {:.3})">"#,
                            rotation.to_degrees(),
                            px,
                            py
                        ));
                        svg_content.push_str(&format!(
                            r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="black" stroke-width="1"/>"#,
                            px - marker,
                            py,
                            px + marker,
                            py
                        ));
                        svg_content.push_str(&format!(
                            r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="black" stroke-width="1"/>"#,
                            px,
                            py - marker,
                            px,
                            py + marker
                        ));
                        for (index, attribute) in attributes.iter().enumerate() {
                            let text_y = py + (index as f64 + 1.0) * 10.0;
                            let escaped = Self::escape_svg_text(&format!(
                                "{}={}",
                                attribute.tag, attribute.value
                            ));
                            svg_content.push_str(&format!(
                                r#"<text x="{:.3}" y="{:.3}" font-size="9" fill="black">{}</text>"#,
                                px + marker + 2.0,
                                text_y,
                                escaped
                            ));
                        }
                        svg_content.push_str("</g>");
                    }
                    Entity::ConstructionLine {
                        position,
                        direction,
                        ..
                    } => {
                        let length = bounds.width().max(bounds.height()).max(1.0) * 2.0;
                        let dir_len =
                            (direction.x * direction.x + direction.y * direction.y).sqrt();
                        if dir_len <= 1e-9 {
                            Self::push_export_failure(&mut errors, entity, "invalid_direction");
                            continue;
                        }
                        let dx = direction.x / dir_len;
                        let dy = direction.y / dir_len;
                        svg_content.push_str(&format!(
                            r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="black" stroke-width="1" stroke-dasharray="6 3"/>"#,
                            (position.x - dx * length) * options.scale_factor,
                            (position.y - dy * length) * options.scale_factor,
                            (position.x + dx * length) * options.scale_factor,
                            (position.y + dy * length) * options.scale_factor
                        ));
                    }
                    Entity::Ray {
                        start, direction, ..
                    } => {
                        let length = bounds.width().max(bounds.height()).max(1.0) * 2.0;
                        let dir_len =
                            (direction.x * direction.x + direction.y * direction.y).sqrt();
                        if dir_len <= 1e-9 {
                            Self::push_export_failure(&mut errors, entity, "invalid_direction");
                            continue;
                        }
                        let dx = direction.x / dir_len;
                        let dy = direction.y / dir_len;
                        svg_content.push_str(&format!(
                            r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="black" stroke-width="1.2"/>"#,
                            start.x * options.scale_factor,
                            start.y * options.scale_factor,
                            (start.x + dx * length) * options.scale_factor,
                            (start.y + dy * length) * options.scale_factor
                        ));
                    }
                    Entity::Leader {
                        vertices,
                        annotation_text,
                        ..
                    } => {
                        if vertices.len() < 2 {
                            Self::push_export_failure(&mut errors, entity, "insufficient_vertices");
                            continue;
                        }
                        let points_attr = vertices
                            .iter()
                            .map(|point| {
                                format!(
                                    "{:.3},{:.3}",
                                    point.x * options.scale_factor,
                                    point.y * options.scale_factor
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(" ");
                        svg_content.push_str(&format!(
                            r#"<polyline points="{}" stroke="black" stroke-width="1.1" fill="none"/>"#,
                            points_attr
                        ));
                        if let Some(text) = annotation_text {
                            let escaped = Self::escape_svg_text(text);
                            let tip = vertices[vertices.len() - 1];
                            svg_content.push_str(&format!(
                                r#"<text x="{:.3}" y="{:.3}" font-size="10" fill="black">{}</text>"#,
                                tip.x * options.scale_factor + 4.0,
                                tip.y * options.scale_factor - 4.0,
                                escaped
                            ));
                        }
                    }
                    Entity::Solid {
                        point1,
                        point2,
                        point3,
                        point4,
                        ..
                    } => {
                        svg_content.push_str(&format!(
                            concat!(
                                r#"<polygon points="{:.3},{:.3} {:.3},{:.3} {:.3},{:.3} {:.3},{:.3}" "#,
                                r#"stroke="black" stroke-width="1" fill="rgba(0,0,0,0.2)"/>"#
                            ),
                            point1.x * options.scale_factor,
                            point1.y * options.scale_factor,
                            point2.x * options.scale_factor,
                            point2.y * options.scale_factor,
                            point3.x * options.scale_factor,
                            point3.y * options.scale_factor,
                            point4.x * options.scale_factor,
                            point4.y * options.scale_factor,
                        ));
                    }
                }
            }

            svg_content.push_str("</g>\n");
        }

        if !errors.is_empty() {
            return Err(Self::structured_export_error("svg", errors));
        }

        svg_content.push_str("</svg>");

        self.report_progress(90.0);

        Ok(svg_content.into_bytes())
    }

    async fn export_to_pdf(
        &self,
        geometry: &GeometryData,
        options: &ExportOptions,
    ) -> Result<Vec<u8>, JsValue> {
        self.report_progress(20.0);
        let mut errors: Vec<ExportEntityFailure> = Vec::new();

        let page_width = 595.0;
        let page_height = 842.0;
        let margin = 24.0;
        let drawable_width = page_width - margin * 2.0;
        let drawable_height = page_height - margin * 2.0;
        let transform = Self::compute_canvas_transform(
            &geometry.bounds,
            drawable_width,
            drawable_height,
            options.scale_factor,
        );

        let mut stream = String::from("0 0 0 RG\n0 0 0 rg\n1 w\n");

        for entity in &geometry.entities {
            for polygon in Self::entity_fill_polygons(entity, 48) {
                if polygon.len() < 3 {
                    continue;
                }
                let (x0, y0) = Self::map_point_to_canvas(
                    polygon[0],
                    &geometry.bounds,
                    &transform,
                    margin,
                    page_height,
                    true,
                );
                stream.push_str(&format!("{:.3} {:.3} m ", x0, y0));
                for point in polygon.iter().skip(1) {
                    let (x, y) = Self::map_point_to_canvas(
                        *point,
                        &geometry.bounds,
                        &transform,
                        margin,
                        page_height,
                        true,
                    );
                    stream.push_str(&format!("{:.3} {:.3} l ", x, y));
                }
                stream.push_str("h f\n");
            }

            match Self::entity_stroke_polylines(entity, &geometry.bounds, 64) {
                Ok(polylines) => {
                    for polyline in polylines {
                        if polyline.len() < 2 {
                            continue;
                        }
                        let (x0, y0) = Self::map_point_to_canvas(
                            polyline[0],
                            &geometry.bounds,
                            &transform,
                            margin,
                            page_height,
                            true,
                        );
                        stream.push_str(&format!("{:.3} {:.3} m ", x0, y0));
                        for point in polyline.iter().skip(1) {
                            let (x, y) = Self::map_point_to_canvas(
                                *point,
                                &geometry.bounds,
                                &transform,
                                margin,
                                page_height,
                                true,
                            );
                            stream.push_str(&format!("{:.3} {:.3} l ", x, y));
                        }
                        stream.push_str("S\n");
                    }
                }
                Err(reason) => {
                    Self::push_export_failure(&mut errors, entity, reason);
                }
            }

            for (position, text, height) in Self::entity_text_labels(entity) {
                let (x, y) = Self::map_point_to_canvas(
                    position,
                    &geometry.bounds,
                    &transform,
                    margin,
                    page_height,
                    true,
                );
                let font_size = (height * transform).clamp(6.0, 24.0);
                stream.push_str(&format!(
                    "BT /F1 {:.3} Tf {:.3} {:.3} Td ({}) Tj ET\n",
                    font_size,
                    x,
                    y,
                    Self::escape_pdf_text(&text)
                ));
            }
        }

        if !errors.is_empty() {
            return Err(Self::structured_export_error("pdf", errors));
        }

        let summary = format!(
            "HyCAD PDF Export | entities={} layers={} scale={:.3}",
            geometry.entities.len(),
            geometry.layers.len(),
            options.scale_factor
        );
        stream.push_str(&format!(
            "BT /F1 9 Tf 24 20 Td ({}) Tj ET\n",
            Self::escape_pdf_text(&summary)
        ));

        let pdf = Self::build_pdf_document(page_width, page_height, &stream);
        self.report_progress(90.0);
        Ok(pdf)
    }

    async fn export_to_png(
        &self,
        geometry: &GeometryData,
        options: &ExportOptions,
    ) -> Result<Vec<u8>, JsValue> {
        self.report_progress(20.0);
        let mut errors: Vec<ExportEntityFailure> = Vec::new();

        let bounds = &geometry.bounds;
        let width = ((bounds.width().abs().max(1.0)
            / bounds.width().abs().max(bounds.height().abs()).max(1.0))
            * 1024.0
            * options.scale_factor)
            .clamp(128.0, 2048.0) as usize;
        let height = ((bounds.height().abs().max(1.0)
            / bounds.width().abs().max(bounds.height().abs()).max(1.0))
            * 1024.0
            * options.scale_factor)
            .clamp(128.0, 2048.0) as usize;

        let canvas_width = width.max(128);
        let canvas_height = height.max(128);
        let transform = Self::compute_canvas_transform(
            bounds,
            canvas_width as f64 - 2.0,
            canvas_height as f64 - 2.0,
            options.scale_factor,
        );

        let mut rgba = vec![255u8; canvas_width * canvas_height * 4];

        for entity in &geometry.entities {
            for polygon in Self::entity_fill_polygons(entity, 48) {
                if polygon.len() < 3 {
                    continue;
                }
                let mapped = polygon
                    .iter()
                    .map(|point| {
                        Self::map_point_to_canvas(
                            *point,
                            bounds,
                            &transform,
                            1.0,
                            canvas_height as f64 - 1.0,
                            false,
                        )
                    })
                    .collect::<Vec<_>>();
                Self::draw_filled_polygon(
                    &mut rgba,
                    canvas_width,
                    canvas_height,
                    &mapped,
                    [32, 32, 32, 64],
                );
            }

            match Self::entity_stroke_polylines(entity, bounds, 64) {
                Ok(polylines) => {
                    for polyline in polylines {
                        for pair in polyline.windows(2) {
                            let (x0, y0) = Self::map_point_to_canvas(
                                pair[0],
                                bounds,
                                &transform,
                                1.0,
                                canvas_height as f64 - 1.0,
                                false,
                            );
                            let (x1, y1) = Self::map_point_to_canvas(
                                pair[1],
                                bounds,
                                &transform,
                                1.0,
                                canvas_height as f64 - 1.0,
                                false,
                            );
                            Self::draw_line(
                                &mut rgba,
                                canvas_width,
                                canvas_height,
                                x0 as i32,
                                y0 as i32,
                                x1 as i32,
                                y1 as i32,
                                [0, 0, 0, 255],
                            );
                        }
                    }
                }
                Err(reason) => {
                    Self::push_export_failure(&mut errors, entity, reason);
                }
            }

            for (position, text, height) in Self::entity_text_labels(entity) {
                let (x, y) = Self::map_point_to_canvas(
                    position,
                    bounds,
                    &transform,
                    1.0,
                    canvas_height as f64 - 1.0,
                    false,
                );
                Self::draw_text_blocks(
                    &mut rgba,
                    canvas_width,
                    canvas_height,
                    x as i32,
                    y as i32,
                    &text,
                    height * transform,
                    [0, 0, 0, 255],
                );
            }
        }

        if !errors.is_empty() {
            return Err(Self::structured_export_error("png", errors));
        }

        let png = Self::encode_png_rgba(canvas_width as u32, canvas_height as u32, &rgba)?;

        self.report_progress(90.0);
        Ok(png)
    }

    async fn export_to_json(
        &self,
        geometry: &GeometryData,
        _options: &ExportOptions,
    ) -> Result<Vec<u8>, JsValue> {
        self.report_progress(50.0);

        let json_string = serde_json::to_string_pretty(geometry)
            .map_err(|e| JsValue::from_str(&format!("JSON serialization error: {}", e)))?;

        self.report_progress(90.0);

        Ok(json_string.into_bytes())
    }

    async fn compress_data(&self, data: &[u8]) -> Result<Vec<u8>, JsValue> {
        // Use browser's compression API if available
        if let Some(window) = web_sys::window() {
            if let Ok(compression_stream) =
                js_sys::Reflect::get(&window, &"CompressionStream".into())
            {
                if !compression_stream.is_undefined() {
                    // Use native compression (simplified implementation)
                    web_sys::console::log_1(&"Using native compression".into());
                    return Ok(data.to_vec()); // Placeholder - would implement actual compression
                }
            }
        }

        // Fallback: return uncompressed data
        Ok(data.to_vec())
    }

    fn download_file(&self, data: &[u8], filename: &str, mime_type: &str) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;
        let document = window.document().ok_or("No document found")?;

        // Create blob from data
        let uint8_array = Uint8Array::from(data);
        let array = Array::new();
        array.push(&uint8_array);

        let blob_options = BlobPropertyBag::new();
        blob_options.set_type(mime_type);

        let blob = Blob::new_with_u8_array_sequence_and_options(&array, &blob_options)?;

        // Create download URL
        let url = Url::create_object_url_with_blob(&blob)?;

        // Create temporary download link
        let link = document.create_element("a")?;
        let html_link = link.dyn_into::<HtmlAnchorElement>()?;

        html_link.set_href(&url);
        html_link.set_download(filename);
        html_link.style().set_property("display", "none")?;

        document
            .body()
            .ok_or("No body element")?
            .append_child(&html_link)?;

        // Trigger download
        html_link.click();

        // Clean up
        document
            .body()
            .ok_or("No body element")?
            .remove_child(&html_link)?;
        Url::revoke_object_url(&url)?;

        self.report_progress(100.0);

        Ok(())
    }

    fn escape_svg_text(value: &str) -> String {
        value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    }

    fn structured_export_error(format: &str, failures: Vec<ExportEntityFailure>) -> JsValue {
        let payload = Self::structured_export_error_payload(format, &failures);
        #[cfg(all(target_arch = "wasm32", any(target_os = "unknown", target_os = "none")))]
        {
            return JsValue::from_str(&payload);
        }
        #[cfg(not(all(target_arch = "wasm32", any(target_os = "unknown", target_os = "none"))))]
        {
            let _ = payload;
            JsValue::NULL
        }
    }

    fn structured_export_error_payload(format: &str, failures: &[ExportEntityFailure]) -> String {
        serde_json::json!({
            "error": "export_failed",
            "format": format,
            "failed_entities": failures,
        })
        .to_string()
    }

    fn push_export_failure(
        errors: &mut Vec<ExportEntityFailure>,
        entity: &Entity,
        reason: impl Into<String>,
    ) {
        errors.push(ExportEntityFailure {
            entity_id: entity.id().to_string(),
            entity_type: Self::entity_type_name(entity),
            reason: reason.into(),
        });
    }

    fn entity_type_name(entity: &Entity) -> &'static str {
        match entity {
            Entity::Line { .. } => "Line",
            Entity::Circle { .. } => "Circle",
            Entity::Arc { .. } => "Arc",
            Entity::Polyline { .. } => "Polyline",
            Entity::Ellipse { .. } => "Ellipse",
            Entity::Text { .. } => "Text",
            Entity::Point { .. } => "Point",
            Entity::Spline { .. } => "Spline",
            Entity::Hatch { .. } => "Hatch",
            Entity::Dimension { .. } => "Dimension",
            Entity::Insert { .. } => "Insert",
            Entity::ConstructionLine { .. } => "ConstructionLine",
            Entity::Ray { .. } => "Ray",
            Entity::Solid { .. } => "Solid",
            Entity::Leader { .. } => "Leader",
        }
    }

    fn sanitize_dxf_text(value: &str) -> String {
        value
            .chars()
            .map(|ch| match ch {
                '\r' | '\n' | '\t' => ' ',
                other if other.is_control() => ' ',
                other => other,
            })
            .collect::<String>()
            .trim()
            .to_string()
    }

    fn normalize_angle(angle: f64) -> f64 {
        let two_pi = std::f64::consts::TAU;
        let mut normalized = angle % two_pi;
        if normalized < 0.0 {
            normalized += two_pi;
        }
        normalized
    }

    fn points_are_same(left: Point2D, right: Point2D) -> bool {
        (left.x - right.x).abs() < 1e-9 && (left.y - right.y).abs() < 1e-9
    }

    fn append_unique_points(target: &mut Vec<Point2D>, points: &[Point2D]) {
        for point in points {
            if target
                .last()
                .map(|last| Self::points_are_same(*last, *point))
                .unwrap_or(false)
            {
                continue;
            }
            target.push(*point);
        }
    }

    fn sample_arc_points(
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        ccw: bool,
        requested_segments: usize,
    ) -> Vec<Point2D> {
        if !radius.is_finite() || radius <= 1e-9 {
            return Vec::new();
        }

        let sa = Self::normalize_angle(start_angle);
        let ea = Self::normalize_angle(end_angle);
        let mut sweep = if ccw {
            if ea >= sa {
                ea - sa
            } else {
                (std::f64::consts::TAU - sa) + ea
            }
        } else if sa >= ea {
            sa - ea
        } else {
            (std::f64::consts::TAU - ea) + sa
        };

        if (end_angle - start_angle).abs() >= std::f64::consts::TAU - 1e-6 {
            sweep = std::f64::consts::TAU;
        }

        if sweep <= 1e-9 {
            return vec![
                Point2D::new(center.x + radius * sa.cos(), center.y + radius * sa.sin()),
                Point2D::new(center.x + radius * ea.cos(), center.y + radius * ea.sin()),
            ];
        }

        let segments = (((sweep / std::f64::consts::TAU) * requested_segments.max(8) as f64).ceil()
            as usize)
            .clamp(4, requested_segments.max(8));

        let mut points = Vec::with_capacity(segments + 1);
        for i in 0..=segments {
            let t = i as f64 / segments as f64;
            let angle = if ccw { sa + sweep * t } else { sa - sweep * t };
            points.push(Point2D::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            ));
        }
        points
    }

    fn sample_ellipse_arc_points(
        center: Point2D,
        major_axis: Point2D,
        minor_ratio: f64,
        start_param: f64,
        end_param: f64,
        requested_segments: usize,
    ) -> Vec<Point2D> {
        let major_length = (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt();
        if major_length <= 1e-9 {
            return Vec::new();
        }

        let mut end = end_param;
        while end < start_param {
            end += std::f64::consts::TAU;
        }

        let mut span = end - start_param;
        if span <= 1e-9 {
            span = std::f64::consts::TAU;
        }

        let segments = (((span / std::f64::consts::TAU) * requested_segments.max(8) as f64).ceil()
            as usize)
            .clamp(6, requested_segments.max(8));
        let mut points = Vec::with_capacity(segments + 1);
        for i in 0..=segments {
            let t = start_param + span * (i as f64 / segments as f64);
            points.push(Self::ellipse_point_at(
                center,
                major_axis,
                minor_ratio,
                t,
                major_length,
            ));
        }
        points
    }

    fn ellipse_point_at(
        center: Point2D,
        major_axis: Point2D,
        minor_ratio: f64,
        parameter: f64,
        major_length: f64,
    ) -> Point2D {
        let minor_length = (major_length * minor_ratio.abs()).max(1e-9);
        let axis_rotation = major_axis.y.atan2(major_axis.x);
        let local_x = major_length * parameter.cos();
        let local_y = minor_length * parameter.sin();

        let cos_r = axis_rotation.cos();
        let sin_r = axis_rotation.sin();
        Point2D::new(
            center.x + local_x * cos_r - local_y * sin_r,
            center.y + local_x * sin_r + local_y * cos_r,
        )
    }

    fn sample_bulge_segment(
        start: Point2D,
        end: Point2D,
        bulge: f64,
        requested_segments: usize,
    ) -> Vec<Point2D> {
        if bulge.abs() < 1e-10 {
            return vec![start, end];
        }

        let chord_x = end.x - start.x;
        let chord_y = end.y - start.y;
        let chord_len = (chord_x * chord_x + chord_y * chord_y).sqrt();
        if chord_len <= 1e-9 {
            return vec![start, end];
        }

        let theta = 4.0 * bulge.atan();
        let half_theta = theta / 2.0;
        let sin_half = half_theta.sin();
        if sin_half.abs() <= 1e-10 {
            return vec![start, end];
        }

        let radius = chord_len / (2.0 * sin_half.abs());
        let sagitta = radius * (1.0 - half_theta.cos());

        let mid = Point2D::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);
        let dir_x = chord_x / chord_len;
        let dir_y = chord_y / chord_len;
        let (perp_x, perp_y) = if bulge > 0.0 {
            (-dir_y, dir_x)
        } else {
            (dir_y, -dir_x)
        };

        let center = Point2D::new(
            mid.x + perp_x * (radius - sagitta),
            mid.y + perp_y * (radius - sagitta),
        );
        let start_angle = (start.y - center.y).atan2(start.x - center.x);
        let end_angle = (end.y - center.y).atan2(end.x - center.x);
        Self::sample_arc_points(
            center,
            radius,
            start_angle,
            end_angle,
            bulge > 0.0,
            requested_segments.max(8),
        )
    }

    fn sample_polyline_with_bulges(
        vertices: &[Point2D],
        bulges: &[f64],
        closed: bool,
        requested_segments: usize,
    ) -> Vec<Point2D> {
        if vertices.len() < 2 {
            return vertices.to_vec();
        }

        let segment_count = if closed {
            vertices.len()
        } else {
            vertices.len() - 1
        };

        let mut sampled = Vec::new();
        for index in 0..segment_count {
            let start = vertices[index];
            let end = if index + 1 < vertices.len() {
                vertices[index + 1]
            } else {
                vertices[0]
            };
            let bulge = bulges.get(index).copied().unwrap_or(0.0);
            let segment_points = if bulge.abs() > 1e-10 {
                Self::sample_bulge_segment(start, end, bulge, requested_segments.max(8))
            } else {
                vec![start, end]
            };
            Self::append_unique_points(&mut sampled, &segment_points);
        }

        if closed {
            if let Some(first) = sampled.first().copied() {
                if sampled
                    .last()
                    .map(|last| !Self::points_are_same(*last, first))
                    .unwrap_or(false)
                {
                    sampled.push(first);
                }
            }
        } else if let Some(last_vertex) = vertices.last().copied() {
            if sampled
                .last()
                .map(|last| !Self::points_are_same(*last, last_vertex))
                .unwrap_or(true)
            {
                sampled.push(last_vertex);
            }
        }

        sampled
    }

    fn sample_hatch_edge(edge: &HatchEdge, requested_segments: usize) -> Vec<Point2D> {
        match edge {
            HatchEdge::Line { start, end } => vec![*start, *end],
            HatchEdge::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                ccw,
            } => Self::sample_arc_points(
                *center,
                *radius,
                *start_angle,
                *end_angle,
                *ccw,
                requested_segments,
            ),
            HatchEdge::EllipticArc {
                center,
                major_axis,
                minor_ratio,
                start_param,
                end_param,
            } => Self::sample_ellipse_arc_points(
                *center,
                *major_axis,
                *minor_ratio,
                *start_param,
                *end_param,
                requested_segments,
            ),
            HatchEdge::Spline {
                degree,
                control_points,
                knots,
                weights,
            } => Self::sample_spline_points(
                control_points,
                knots,
                weights,
                *degree,
                requested_segments,
            ),
        }
    }

    fn hatch_path_to_polylines(
        path: &HatchBoundaryPath,
        requested_segments: usize,
    ) -> Vec<Vec<Point2D>> {
        match path {
            HatchBoundaryPath::Polyline {
                vertices,
                bulges,
                closed,
            } => {
                let points = Self::sample_polyline_with_bulges(
                    vertices,
                    bulges,
                    *closed,
                    requested_segments.max(8),
                );
                if points.len() >= 2 {
                    vec![points]
                } else {
                    Vec::new()
                }
            }
            HatchBoundaryPath::Edges(edges) => {
                if edges.is_empty() {
                    return Vec::new();
                }

                let mut points = Vec::new();
                for edge in edges {
                    let sampled = Self::sample_hatch_edge(edge, requested_segments.max(8));
                    Self::append_unique_points(&mut points, &sampled);
                }

                if let Some(first) = points.first().copied() {
                    if points
                        .last()
                        .map(|last| !Self::points_are_same(*last, first))
                        .unwrap_or(false)
                    {
                        points.push(first);
                    }
                }

                if points.len() >= 2 {
                    vec![points]
                } else {
                    Vec::new()
                }
            }
        }
    }

    fn normalize_knot_vector(control_point_count: usize, degree: i32, knots: &[f64]) -> Vec<f64> {
        if control_point_count == 0 {
            return vec![0.0, 1.0];
        }

        let d = (degree.max(1) as usize).min(control_point_count.saturating_sub(1).max(1));
        let expected = control_point_count + d + 1;

        let mut knot_vector = if knots.len() >= expected {
            knots.iter().take(expected).copied().collect::<Vec<_>>()
        } else {
            let mut generated = Vec::with_capacity(expected);
            for _ in 0..=d {
                generated.push(0.0);
            }
            let inner = control_point_count.saturating_sub(d);
            if inner > 1 {
                for index in 1..inner {
                    generated.push(index as f64 / inner as f64);
                }
            }
            for _ in 0..=d {
                generated.push(1.0);
            }
            generated
        };

        for index in 1..knot_vector.len() {
            if knot_vector[index] < knot_vector[index - 1] {
                knot_vector[index] = knot_vector[index - 1];
            }
        }

        let min = *knot_vector.first().unwrap_or(&0.0);
        let max = *knot_vector.last().unwrap_or(&1.0);
        if (max - min).abs() <= 1e-12 {
            let denom = (knot_vector.len().saturating_sub(1)).max(1) as f64;
            return (0..knot_vector.len())
                .map(|index| index as f64 / denom)
                .collect();
        }

        knot_vector
            .iter_mut()
            .for_each(|value| *value = (*value - min) / (max - min));
        knot_vector
    }

    fn bspline_basis(i: usize, p: usize, t: f64, knots: &[f64]) -> f64 {
        if knots.len() < i + p + 2 {
            return 0.0;
        }

        if p == 0 {
            let last_knot = *knots.last().unwrap_or(&1.0);
            if (knots[i] <= t && t < knots[i + 1])
                || ((t - last_knot).abs() <= 1e-10 && (i + 1 == knots.len() - 1))
            {
                1.0
            } else {
                0.0
            }
        } else {
            let mut value = 0.0;
            let left_denom = knots[i + p] - knots[i];
            if left_denom.abs() > 1e-10 {
                value += (t - knots[i]) / left_denom * Self::bspline_basis(i, p - 1, t, knots);
            }
            let right_denom = knots[i + p + 1] - knots[i + 1];
            if right_denom.abs() > 1e-10 {
                value += (knots[i + p + 1] - t) / right_denom
                    * Self::bspline_basis(i + 1, p - 1, t, knots);
            }
            value
        }
    }

    fn sample_spline_points(
        control_points: &[Point2D],
        knots: &[f64],
        weights: &[f64],
        degree: i32,
        requested_segments: usize,
    ) -> Vec<Point2D> {
        if control_points.len() < 2 {
            return control_points.to_vec();
        }

        let n = control_points.len();
        let d = (degree.max(1) as usize).min(n - 1);
        let knot_vector = Self::normalize_knot_vector(n, degree, knots);
        let is_rational = weights.len() == n;
        let t_min = knot_vector[d];
        let t_max = knot_vector[n];
        let segments = requested_segments.max(8);

        let mut points = Vec::with_capacity(segments + 1);
        for index in 0..=segments {
            let mut t = t_min + (t_max - t_min) * (index as f64 / segments as f64);
            if index == segments {
                t = t_max - 1e-10;
            }

            let mut x = 0.0;
            let mut y = 0.0;
            let mut weight_sum = 0.0;

            for j in 0..n {
                let basis = Self::bspline_basis(j, d, t, &knot_vector);
                let w = if is_rational { weights[j] } else { 1.0 };
                let weighted_basis = basis * w;
                x += control_points[j].x * weighted_basis;
                y += control_points[j].y * weighted_basis;
                weight_sum += weighted_basis;
            }

            if weight_sum.abs() > 1e-10 {
                points.push(Point2D::new(x / weight_sum, y / weight_sum));
            }
        }

        if !points.is_empty() {
            points[0] = control_points[0];
            let last_index = points.len() - 1;
            points[last_index] = control_points[n - 1];
        }

        points
    }

    fn entity_stroke_polylines(
        entity: &Entity,
        bounds: &BoundingBox,
        curve_segments: usize,
    ) -> Result<Vec<Vec<Point2D>>, &'static str> {
        let mut polylines = Vec::new();

        match entity {
            Entity::Line { start, end, .. } => polylines.push(vec![*start, *end]),
            Entity::Circle { center, radius, .. } => {
                polylines.push(Self::sample_arc_points(
                    *center,
                    *radius,
                    0.0,
                    std::f64::consts::TAU,
                    true,
                    curve_segments.max(48),
                ));
            }
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                ..
            } => {
                polylines.push(Self::sample_arc_points(
                    *center,
                    *radius,
                    *start_angle,
                    *end_angle,
                    true,
                    curve_segments,
                ));
            }
            Entity::Polyline {
                points,
                bulges,
                closed,
                ..
            } => {
                let sampled = Self::sample_polyline_with_bulges(
                    points,
                    bulges,
                    *closed,
                    curve_segments.max(8),
                );
                if sampled.len() >= 2 {
                    polylines.push(sampled);
                }
            }
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                ..
            } => {
                polylines.push(Self::sample_ellipse_arc_points(
                    *center,
                    *major_axis,
                    *minor_axis_ratio,
                    *start_angle,
                    *end_angle,
                    curve_segments.max(24),
                ));
            }
            Entity::Text { .. } => {}
            Entity::Point { position, .. } => {
                let marker = (bounds.width().abs().max(bounds.height().abs()).max(1.0)) * 0.01;
                polylines.push(vec![
                    Point2D::new(position.x - marker, position.y),
                    Point2D::new(position.x + marker, position.y),
                ]);
                polylines.push(vec![
                    Point2D::new(position.x, position.y - marker),
                    Point2D::new(position.x, position.y + marker),
                ]);
            }
            Entity::Spline {
                control_points,
                degree,
                knots,
                weights,
                ..
            } => {
                if control_points.len() < 2 {
                    return Err("invalid_spline_control_points");
                }
                let sampled = Self::sample_spline_points(
                    control_points,
                    knots,
                    weights,
                    *degree,
                    curve_segments,
                );
                if sampled.len() < 2 {
                    return Err("invalid_spline_tessellation");
                }
                polylines.push(sampled);
            }
            Entity::Hatch { boundary_paths, .. } => {
                for path in boundary_paths {
                    polylines.extend(Self::hatch_path_to_polylines(path, curve_segments.max(16)));
                }
            }
            Entity::Dimension {
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                definition_point_3,
                ..
            } => {
                polylines.push(vec![*definition_point, *text_midpoint]);
                if let (Some(p1), Some(p2)) = (definition_point_1, definition_point_2) {
                    polylines.push(vec![*p1, *p2]);
                }
                if let Some(p3) = definition_point_3 {
                    polylines.push(vec![*p3, *text_midpoint]);
                }
            }
            Entity::Insert {
                position, scale, ..
            } => {
                let marker = (scale.x.abs().max(scale.y.abs()) * 4.0).max(3.0);
                polylines.push(vec![
                    Point2D::new(position.x - marker, position.y),
                    Point2D::new(position.x + marker, position.y),
                ]);
                polylines.push(vec![
                    Point2D::new(position.x, position.y - marker),
                    Point2D::new(position.x, position.y + marker),
                ]);
            }
            Entity::ConstructionLine {
                position,
                direction,
                ..
            } => {
                let length = bounds.width().abs().max(bounds.height().abs()).max(1.0) * 2.0;
                let dir_len = (direction.x * direction.x + direction.y * direction.y).sqrt();
                if dir_len <= 1e-9 {
                    return Err("invalid_direction");
                }
                let dx = direction.x / dir_len;
                let dy = direction.y / dir_len;
                polylines.push(vec![
                    Point2D::new(position.x - dx * length, position.y - dy * length),
                    Point2D::new(position.x + dx * length, position.y + dy * length),
                ]);
            }
            Entity::Ray {
                start, direction, ..
            } => {
                let length = bounds.width().abs().max(bounds.height().abs()).max(1.0) * 2.0;
                let dir_len = (direction.x * direction.x + direction.y * direction.y).sqrt();
                if dir_len <= 1e-9 {
                    return Err("invalid_direction");
                }
                let dx = direction.x / dir_len;
                let dy = direction.y / dir_len;
                polylines.push(vec![
                    *start,
                    Point2D::new(start.x + dx * length, start.y + dy * length),
                ]);
            }
            Entity::Solid {
                point1,
                point2,
                point3,
                point4,
                ..
            } => {
                polylines.push(vec![*point1, *point2, *point3, *point4, *point1]);
            }
            Entity::Leader {
                vertices,
                arrow_size,
                ..
            } => {
                if vertices.len() < 2 {
                    return Err("insufficient_vertices");
                }
                polylines.push(vertices.clone());

                let start = vertices[0];
                let next = vertices[1];
                let dir_x = next.x - start.x;
                let dir_y = next.y - start.y;
                let dir_len = (dir_x * dir_x + dir_y * dir_y).sqrt();
                if dir_len > 1e-9 {
                    let ux = dir_x / dir_len;
                    let uy = dir_y / dir_len;
                    let px = -uy;
                    let py = ux;
                    let wing = (*arrow_size).max(2.0);
                    polylines.push(vec![
                        Point2D::new(
                            start.x - ux * wing + px * wing * 0.5,
                            start.y - uy * wing + py * wing * 0.5,
                        ),
                        start,
                        Point2D::new(
                            start.x - ux * wing - px * wing * 0.5,
                            start.y - uy * wing - py * wing * 0.5,
                        ),
                    ]);
                }
            }
        }

        Ok(polylines)
    }

    fn entity_fill_polygons(entity: &Entity, curve_segments: usize) -> Vec<Vec<Point2D>> {
        match entity {
            Entity::Hatch { boundary_paths, .. } => boundary_paths
                .iter()
                .flat_map(|path| Self::hatch_path_to_polylines(path, curve_segments.max(16)))
                .filter(|polygon| polygon.len() >= 3)
                .collect(),
            Entity::Solid {
                point1,
                point2,
                point3,
                point4,
                ..
            } => vec![vec![*point1, *point2, *point3, *point4]],
            _ => Vec::new(),
        }
    }

    fn entity_text_labels(entity: &Entity) -> Vec<(Point2D, String, f64)> {
        match entity {
            Entity::Text {
                position,
                content,
                height,
                ..
            } => vec![(*position, content.clone(), (*height).max(1.0))],
            Entity::Dimension {
                text,
                measurement,
                text_midpoint,
                ..
            } => {
                let content = if text.trim().is_empty() || text.trim() == "<>" {
                    format!("{:.3}", measurement)
                } else {
                    text.clone()
                };
                vec![(*text_midpoint, content, 10.0)]
            }
            Entity::Insert {
                position,
                attributes,
                ..
            } => attributes
                .iter()
                .enumerate()
                .map(|(index, attribute)| {
                    (
                        Point2D::new(position.x, position.y - (index as f64 + 1.0) * 3.0),
                        format!("{}={}", attribute.tag, attribute.value),
                        9.0,
                    )
                })
                .collect(),
            Entity::Leader {
                vertices,
                annotation_text,
                annotation_position,
                ..
            } => {
                if let Some(text) = annotation_text {
                    let position = annotation_position
                        .as_ref()
                        .copied()
                        .or_else(|| vertices.last().copied())
                        .unwrap_or(Point2D::origin());
                    vec![(position, text.clone(), 9.0)]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    fn compute_canvas_transform(
        bounds: &BoundingBox,
        target_width: f64,
        target_height: f64,
        scale_factor: f64,
    ) -> f64 {
        let geometry_width = bounds.width().abs().max(1e-6);
        let geometry_height = bounds.height().abs().max(1e-6);
        let scale = (target_width.max(1.0) / geometry_width)
            .min(target_height.max(1.0) / geometry_height)
            * scale_factor.max(1e-6);
        if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        }
    }

    fn map_point_to_canvas(
        point: Point2D,
        bounds: &BoundingBox,
        transform: &f64,
        margin: f64,
        canvas_max_y: f64,
        invert_y: bool,
    ) -> (f64, f64) {
        let x = margin + (point.x - bounds.min.x) * *transform;
        let mapped_y = margin + (point.y - bounds.min.y) * *transform;
        let y = if invert_y {
            canvas_max_y - mapped_y
        } else {
            mapped_y
        };
        (x, y)
    }

    fn blend_pixel(rgba: &mut [u8], width: usize, height: usize, x: i32, y: i32, color: [u8; 4]) {
        if x < 0 || y < 0 {
            return;
        }
        let x = x as usize;
        let y = y as usize;
        if x >= width || y >= height {
            return;
        }

        let index = (y * width + x) * 4;
        let src_alpha = color[3] as f32 / 255.0;
        if src_alpha <= 0.0 {
            return;
        }

        let dst_alpha = rgba[index + 3] as f32 / 255.0;
        let out_alpha = src_alpha + dst_alpha * (1.0 - src_alpha);

        for channel in 0..3 {
            let src = color[channel] as f32 / 255.0;
            let dst = rgba[index + channel] as f32 / 255.0;
            let out = if out_alpha > 1e-6 {
                (src * src_alpha + dst * dst_alpha * (1.0 - src_alpha)) / out_alpha
            } else {
                0.0
            };
            rgba[index + channel] = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        rgba[index + 3] = (out_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    fn draw_line(
        rgba: &mut [u8],
        width: usize,
        height: usize,
        mut x0: i32,
        mut y0: i32,
        x1: i32,
        y1: i32,
        color: [u8; 4],
    ) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            Self::blend_pixel(rgba, width, height, x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    fn draw_filled_polygon(
        rgba: &mut [u8],
        width: usize,
        height: usize,
        points: &[(f64, f64)],
        color: [u8; 4],
    ) {
        if points.len() < 3 {
            return;
        }

        let min_y = points
            .iter()
            .map(|(_, y)| *y)
            .fold(f64::INFINITY, f64::min)
            .floor() as i32;
        let max_y = points
            .iter()
            .map(|(_, y)| *y)
            .fold(f64::NEG_INFINITY, f64::max)
            .ceil() as i32;

        for y in min_y..=max_y {
            let scan_y = y as f64 + 0.5;
            let mut intersections = Vec::new();

            for index in 0..points.len() {
                let (x1, y1) = points[index];
                let (x2, y2) = points[(index + 1) % points.len()];

                if (y1 <= scan_y && y2 > scan_y) || (y2 <= scan_y && y1 > scan_y) {
                    let t = (scan_y - y1) / (y2 - y1);
                    intersections.push(x1 + t * (x2 - x1));
                }
            }

            intersections.sort_by(|left, right| left.total_cmp(right));
            for pair in intersections.chunks(2) {
                if pair.len() < 2 {
                    continue;
                }
                let start_x = pair[0].floor() as i32;
                let end_x = pair[1].ceil() as i32;
                for x in start_x..=end_x {
                    Self::blend_pixel(rgba, width, height, x, y, color);
                }
            }
        }

        for index in 0..points.len() {
            let (x0, y0) = points[index];
            let (x1, y1) = points[(index + 1) % points.len()];
            Self::draw_line(
                rgba,
                width,
                height,
                x0.round() as i32,
                y0.round() as i32,
                x1.round() as i32,
                y1.round() as i32,
                [color[0], color[1], color[2], 220],
            );
        }
    }

    fn draw_text_blocks(
        rgba: &mut [u8],
        width: usize,
        height: usize,
        origin_x: i32,
        origin_y: i32,
        text: &str,
        font_size: f64,
        color: [u8; 4],
    ) {
        let glyph_height = font_size.round().clamp(6.0, 32.0) as i32;
        let glyph_width = ((glyph_height as f64) * 0.6).round().max(4.0) as i32;
        let spacing = (glyph_width / 4).max(1);

        let mut cursor_x = origin_x;
        let mut cursor_y = origin_y - glyph_height;

        for ch in text.chars() {
            match ch {
                '\n' => {
                    cursor_x = origin_x;
                    cursor_y += glyph_height + 2;
                    continue;
                }
                ' ' => {
                    cursor_x += glyph_width;
                    continue;
                }
                _ => {}
            }

            for dy in 0..glyph_height {
                for dx in 0..glyph_width {
                    let is_border = dx == 0
                        || dx == glyph_width - 1
                        || dy == 0
                        || dy == glyph_height - 1
                        || (dx + dy) % 5 == 0;
                    if is_border {
                        Self::blend_pixel(rgba, width, height, cursor_x + dx, cursor_y + dy, color);
                    }
                }
            }

            cursor_x += glyph_width + spacing;
        }
    }

    fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, JsValue> {
        let expected_len = width as usize * height as usize * 4;
        if rgba.len() != expected_len {
            return Err(JsValue::from_str(
                "PNG buffer size does not match dimensions",
            ));
        }

        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|error| JsValue::from_str(&format!("PNG header error: {}", error)))?;
        writer
            .write_image_data(rgba)
            .map_err(|error| JsValue::from_str(&format!("PNG encoding error: {}", error)))?;
        drop(writer);
        Ok(bytes)
    }

    fn escape_pdf_text(value: &str) -> String {
        value
            .replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)")
            .replace('\r', " ")
            .replace('\n', " ")
    }

    fn build_pdf_document(page_width: f64, page_height: f64, stream: &str) -> Vec<u8> {
        let stream_bytes_len = stream.as_bytes().len();
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_string(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
                page_width, page_height
            ),
            format!(
                "<< /Length {} >>\nstream\n{}\nendstream",
                stream_bytes_len, stream
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ];

        let mut pdf = String::from("%PDF-1.4\n");
        let mut offsets = Vec::with_capacity(objects.len());
        for (index, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            let object_id = index + 1;
            pdf.push_str(&format!("{} 0 obj\n{}\nendobj\n", object_id, object));
        }

        let xref_offset = pdf.len();
        pdf.push_str(&format!("xref\n0 {}\n", objects.len() + 1));
        pdf.push_str("0000000000 65535 f \n");
        for offset in offsets {
            pdf.push_str(&format!("{:010} 00000 n \n", offset));
        }
        pdf.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objects.len() + 1,
            xref_offset
        ));

        pdf.into_bytes()
    }

    fn report_progress(&self, progress: f64) {
        if let Some(callback) = &self.progress_callback {
            let _ = callback.call1(&JsValue::NULL, &progress.into());
        }
    }

    /// Set progress callback for export operations
    pub fn set_progress_callback(&mut self, callback: js_sys::Function) {
        self.progress_callback = Some(callback);
    }

    /// Get list of supported export formats
    pub fn get_supported_formats(&self) -> Vec<&ExportFormat> {
        self.get_supported_format_keys()
            .iter()
            .filter_map(|format| self.supported_formats.get(format))
            .collect()
    }

    /// Get stable format keys ordered by UX preference.
    pub fn get_supported_format_keys(&self) -> Vec<String> {
        let mut formats: Vec<String> = self.supported_formats.keys().cloned().collect();
        formats.sort_by(|left, right| {
            let left_idx = Self::format_priority_index(left);
            let right_idx = Self::format_priority_index(right);
            left_idx.cmp(&right_idx).then_with(|| left.cmp(right))
        });
        formats
    }

    fn format_priority_index(format: &str) -> usize {
        EXPORT_FORMAT_PRIORITY
            .iter()
            .position(|known| known.eq_ignore_ascii_case(format))
            .unwrap_or(EXPORT_FORMAT_PRIORITY.len())
    }

    /// Check if a format is supported
    pub fn is_format_supported(&self, format: &str) -> bool {
        self.supported_formats.contains_key(format)
    }

    /// Enable or disable compression
    pub fn set_compression_enabled(&mut self, enabled: bool) {
        self.compression_enabled = enabled;
    }

    /// Export with batch processing for large files
    pub async fn export_batch(
        &self,
        geometries: Vec<&GeometryData>,
        options: Vec<ExportOptions>,
    ) -> Result<Vec<String>, JsValue> {
        if geometries.len() != options.len() {
            return Err(JsValue::from_str(
                "Geometries and options arrays must have the same length",
            ));
        }

        let mut results = Vec::new();

        for (i, (geometry, option)) in geometries.iter().zip(options.iter()).enumerate() {
            let progress = (i as f64 / geometries.len() as f64) * 100.0;
            self.report_progress(progress);

            match self.export_geometry(geometry, option.clone()).await {
                Ok(()) => results.push(format!("Export {} completed successfully", i + 1)),
                Err(e) => results.push(format!("Export {} failed: {:?}", i + 1, e)),
            }
        }

        self.report_progress(100.0);
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::{ExportEntityFailure, ExportManager, ExportOptions};
    use futures::executor::block_on;
    use hycad_core_types::{
        ArrowType, BlockAttributeInstance, DimensionType, Entity, GeometryData, HatchBoundaryPath,
        HatchFillRule, HatchPathSemantic, HatchPatternType, LineStyle, Point2D,
    };

    fn sample_geometry() -> GeometryData {
        let mut geometry = GeometryData::new();
        let style = LineStyle::default();

        geometry.add_entity(Entity::Line {
            id: hycad_core_types::EntityId::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(100.0, 0.0),
            style: style.clone(),
            layer: "0".to_string(),
        });

        geometry.add_entity(Entity::Circle {
            id: hycad_core_types::EntityId::new_v4(),
            center: Point2D::new(30.0, 30.0),
            radius: 12.0,
            style: style.clone(),
            layer: "0".to_string(),
        });

        geometry.add_entity(Entity::Text {
            id: hycad_core_types::EntityId::new_v4(),
            position: Point2D::new(15.0, 18.0),
            content: "Export Sample".to_string(),
            height: 4.0,
            rotation: 0.0,
            style: style.clone(),
            layer: "0".to_string(),
            text_style: None,
        });

        geometry.add_entity(Entity::Spline {
            id: hycad_core_types::EntityId::new_v4(),
            control_points: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(30.0, 40.0),
                Point2D::new(60.0, 5.0),
            ],
            degree: 2,
            closed: false,
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            weights: Vec::new(),
            style: style.clone(),
            layer: "0".to_string(),
        });

        geometry.add_entity(Entity::Dimension {
            id: hycad_core_types::EntityId::new_v4(),
            dimension_type: DimensionType::Linear,
            geometry_block: None,
            definition_point: Point2D::new(0.0, 0.0),
            text_midpoint: Point2D::new(25.0, 6.0),
            definition_point_1: Some(Point2D::new(0.0, 0.0)),
            definition_point_2: Some(Point2D::new(50.0, 0.0)),
            definition_point_3: None,
            text: "<>".to_string(),
            text_rotation: 0.0,
            dimension_style: "STANDARD".to_string(),
            measurement: 50.0,
            style: style.clone(),
            layer: "0".to_string(),
        });

        geometry.add_entity(Entity::Insert {
            id: hycad_core_types::EntityId::new_v4(),
            block_name: "BLOCK_A".to_string(),
            position: Point2D::new(80.0, 35.0),
            scale: Point2D::new(1.0, 1.0),
            rotation: 0.1,
            style: style.clone(),
            layer: "0".to_string(),
            attributes: vec![BlockAttributeInstance {
                tag: "TAG".to_string(),
                value: "VALUE".to_string(),
            }],
        });

        geometry.add_entity(Entity::Leader {
            id: hycad_core_types::EntityId::new_v4(),
            vertices: vec![
                Point2D::new(55.0, 55.0),
                Point2D::new(65.0, 68.0),
                Point2D::new(78.0, 68.0),
            ],
            arrow_type: ArrowType::ClosedFilled,
            arrow_size: 2.0,
            annotation_text: Some("Leader note".to_string()),
            annotation_position: Some(Point2D::new(80.0, 68.0)),
            style: style.clone(),
            layer: "0".to_string(),
        });

        geometry.add_entity(Entity::Hatch {
            id: hycad_core_types::EntityId::new_v4(),
            boundary_paths: vec![HatchBoundaryPath::Polyline {
                vertices: vec![
                    Point2D::new(10.0, 10.0),
                    Point2D::new(20.0, 10.0),
                    Point2D::new(20.0, 20.0),
                    Point2D::new(10.0, 20.0),
                ],
                bulges: vec![0.0, 0.0, 0.0, 0.0],
                closed: true,
            }],
            boundary_semantics: vec![HatchPathSemantic {
                path_flags: 16,
                is_outer: true,
                is_island: false,
            }],
            fill_rule: HatchFillRule::EvenOdd,
            pattern_name: "SOLID".to_string(),
            solid_fill: true,
            associative: false,
            pattern_type: HatchPatternType::Predefined,
            pattern_angle: 0.0,
            pattern_scale: 1.0,
            pattern_double: false,
            style,
            layer: "0".to_string(),
        });

        geometry.update_bounds();
        geometry
    }

    #[test]
    fn dxf_export_includes_extended_entities() {
        let manager = ExportManager::new();
        let options = ExportOptions::default();
        let geometry = sample_geometry();

        let dxf = block_on(manager.export_to_dxf(&geometry, &options)).expect("DXF export failed");
        let text = String::from_utf8(dxf).expect("DXF must be valid UTF-8 text");

        assert!(text.contains("SPLINE"));
        assert!(text.contains("DIMENSION"));
        assert!(text.contains("INSERT"));
        assert!(text.contains("LEADER"));
        assert!(text.contains("LWPOLYLINE"));
    }

    #[test]
    fn svg_export_includes_text_and_layer_groups() {
        let manager = ExportManager::new();
        let options = ExportOptions::default();
        let geometry = sample_geometry();

        let svg = block_on(manager.export_to_svg(&geometry, &options)).expect("SVG export failed");
        let text = String::from_utf8(svg).expect("SVG must be valid UTF-8 text");

        assert!(text.starts_with("<?xml"));
        assert!(text.contains("<svg"));
        assert!(text.contains("layer-0"));
        assert!(text.contains("<text"));
        assert!(text.contains("<polyline"));
        assert!(text.contains("<polygon"));
    }

    #[test]
    fn export_error_is_structured_for_invalid_spline() {
        let manager = ExportManager::new();
        let mut geometry = GeometryData::new();
        geometry.add_entity(Entity::Spline {
            id: hycad_core_types::EntityId::new_v4(),
            control_points: vec![Point2D::new(1.0, 1.0)],
            degree: 3,
            closed: false,
            knots: vec![],
            weights: vec![],
            style: LineStyle::default(),
            layer: "0".to_string(),
        });
        geometry.update_bounds();

        let result = block_on(manager.export_to_dxf(&geometry, &ExportOptions::default()));
        assert!(
            result.is_err(),
            "invalid spline should return structured export error"
        );

        let payload = ExportManager::structured_export_error_payload(
            "dxf",
            &[ExportEntityFailure {
                entity_id: "1234".to_string(),
                entity_type: "Spline",
                reason: "invalid_spline_control_points".to_string(),
            }],
        );
        let parsed: serde_json::Value =
            serde_json::from_str(&payload).expect("error payload should be valid json");

        assert_eq!(parsed["error"], "export_failed");
        assert_eq!(parsed["format"], "dxf");
        let failures = parsed["failed_entities"]
            .as_array()
            .expect("failed_entities must be array");
        assert!(!failures.is_empty());
        assert!(
            failures
                .iter()
                .any(|entry| entry["entity_type"] == "Spline")
        );
    }

    #[test]
    fn pdf_and_png_exports_have_valid_file_signatures() {
        let manager = ExportManager::new();
        let options = ExportOptions::default();
        let geometry = sample_geometry();

        let pdf = block_on(manager.export_to_pdf(&geometry, &options)).expect("PDF export failed");
        let pdf_text = String::from_utf8(pdf).expect("PDF fixture should be UTF-8 for assertions");
        assert!(pdf_text.starts_with("%PDF-1.4"));
        assert!(pdf_text.contains("stream"));
        assert!(pdf_text.contains("xref"));

        let png = block_on(manager.export_to_png(&geometry, &options)).expect("PNG export failed");
        assert!(png.len() > 64);
        assert_eq!(&png[..8], &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);

        let decoder = png::Decoder::new(std::io::Cursor::new(png));
        let mut reader = decoder.read_info().expect("PNG header should decode");
        let mut buffer = vec![
            0;
            reader
                .output_buffer_size()
                .expect("decoder should provide output buffer size")
        ];
        let info = reader
            .next_frame(&mut buffer)
            .expect("PNG image data should decode");
        assert!(info.width > 0);
        assert!(info.height > 0);
    }

    #[test]
    fn supported_format_keys_are_stable_and_machine_readable() {
        let manager = ExportManager::new();
        let formats = manager.get_supported_format_keys();

        assert_eq!(formats[0], "dxf");
        assert!(formats.contains(&"svg".to_string()));
        assert!(formats.contains(&"json".to_string()));
        assert!(
            formats
                .iter()
                .all(|name| name.chars().all(|ch| ch.is_ascii_lowercase()))
        );
    }
}
