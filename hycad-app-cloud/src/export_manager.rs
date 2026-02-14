use hycad_core_types::{Entity, GeometryData, HatchBoundaryPath};
use js_sys::{Array, Uint8Array};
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
                        if let HatchBoundaryPath::Polyline {
                            vertices,
                            bulges,
                            closed,
                        } = path
                        {
                            if vertices.len() < 3 {
                                continue;
                            }

                            dxf_content.push_str(&format!(
                                "0\nLWPOLYLINE\n8\n{}\n90\n{}\n70\n{}\n",
                                entity.layer(),
                                vertices.len(),
                                if *closed { 1 } else { 0 }
                            ));

                            for (index, point) in vertices.iter().enumerate() {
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
                    }
                }
                Entity::Spline { .. }
                | Entity::Dimension { .. }
                | Entity::Insert { .. }
                | Entity::ConstructionLine { .. }
                | Entity::Ray { .. }
                | Entity::Solid { .. }
                | Entity::Leader { .. } => {
                    // TODO: Implement export for these entity types
                }
            }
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
                            if let HatchBoundaryPath::Polyline { vertices, .. } = path {
                                if vertices.len() < 3 {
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
                                    r#"<polygon points="{}" stroke="black" stroke-width="1" fill="{}" fill-rule="evenodd"/>"#,
                                    points_attr,
                                    hatch_fill
                                ));
                            }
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
                    Entity::Spline { .. }
                    | Entity::Dimension { .. }
                    | Entity::Insert { .. }
                    | Entity::ConstructionLine { .. }
                    | Entity::Ray { .. }
                    | Entity::Leader { .. } => {
                        // TODO: Implement SVG export for these entity types
                    }
                }
            }

            svg_content.push_str("</g>\n");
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

        let summary = format!(
            "HyCAD PDF Export | entities={} layers={} scale={:.3}",
            geometry.entities.len(),
            geometry.layers.len(),
            options.scale_factor
        );

        let pdf = Self::build_minimal_pdf(&summary);
        self.report_progress(90.0);
        Ok(pdf)
    }

    async fn export_to_png(
        &self,
        geometry: &GeometryData,
        _options: &ExportOptions,
    ) -> Result<Vec<u8>, JsValue> {
        self.report_progress(20.0);

        let has_geometry = !geometry.entities.is_empty();
        let png = Self::build_minimal_png(has_geometry);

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

    fn build_minimal_png(_with_marker: bool) -> Vec<u8> {
        let png: Vec<u8> = vec![
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        png
    }

    fn build_minimal_pdf(summary: &str) -> Vec<u8> {
        let safe_summary = summary
            .replace('(', "[")
            .replace(')', "]")
            .replace('\\', "/");

        let stream = format!(
            "BT /F1 12 Tf 36 780 Td (HyCAD Export) Tj T* ({} ) Tj ET",
            safe_summary
        );

        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
            format!("<< /Length {} >>\nstream\n{}\nendstream", stream.len(), stream),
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
    use super::ExportManager;

    #[test]
    fn minimal_png_has_png_signature() {
        let png = ExportManager::build_minimal_png(true);
        assert!(png.len() > 32);
        assert_eq!(&png[..8], &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);
    }

    #[test]
    fn minimal_pdf_has_valid_markers() {
        let pdf = ExportManager::build_minimal_pdf("entities=5");
        let text = String::from_utf8(pdf).expect("pdf bytes should be utf8 in test fixture");
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("xref"));
        assert!(text.contains("trailer"));
        assert!(text.ends_with("%%EOF\n"));
    }

    #[test]
    fn supported_format_keys_are_stable_and_machine_readable() {
        let manager = ExportManager::new();
        let formats = manager.get_supported_format_keys();

        assert_eq!(formats[0], "dxf");
        assert!(formats.contains(&"svg".to_string()));
        assert!(formats.contains(&"json".to_string()));
        assert!(formats
            .iter()
            .all(|name| name.chars().all(|ch| ch.is_ascii_lowercase())));
    }
}
