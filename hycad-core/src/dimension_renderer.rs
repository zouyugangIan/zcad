//! Semantic dimension display-picture generation.
//!
//! A dimension remains one `Entity::Dimension`. The lines, arrowheads and text
//! generated here are an internal display picture, equivalent to AutoCAD's
//! anonymous `*D` block, and therefore never become independently selectable
//! model entities.

use hycad_core_types::{ArrowType, DimensionStyle, DimensionStyleTable, DimensionType, Point2D};
use std::f64::consts::{PI, TAU};

const EPSILON: f64 = 1.0e-9;

/// Generated display geometry owned by one semantic dimension.
#[derive(Debug, Clone)]
pub struct DimensionGeometry {
    pub extension_lines: Vec<(Point2D, Point2D)>,
    /// Logical, unsplit dimension line retained for compatibility and bounds.
    pub dimension_line: Option<(Point2D, Point2D)>,
    /// Renderable dimension-line/arc segments, including a text gap.
    pub dimension_line_segments: Vec<(Point2D, Point2D)>,
    pub leader_lines: Vec<(Point2D, Point2D)>,
    pub arrows: Vec<ArrowGeometry>,
    pub text_position: Point2D,
    pub text_content: String,
    pub text_height: f64,
    pub text_rotation: f64,
}

impl DimensionGeometry {
    fn empty(text_position: Point2D, text_content: String, text_height: f64) -> Self {
        Self {
            extension_lines: Vec::new(),
            dimension_line: None,
            dimension_line_segments: Vec::new(),
            leader_lines: Vec::new(),
            arrows: Vec::new(),
            text_position,
            text_content,
            text_height,
            text_rotation: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ArrowGeometry {
    pub tip: Point2D,
    /// Unit vector from the tip toward the arrow base.
    pub direction: Point2D,
    pub size: f64,
    pub arrow_type: ArrowType,
}

impl ArrowGeometry {
    pub fn to_lines(&self) -> Vec<(Point2D, Point2D)> {
        let size = self.size;
        let dir = self.direction;
        let tip = self.tip;
        let perp = Point2D::new(-dir.y, dir.x);

        match self.arrow_type {
            ArrowType::ClosedFilled | ArrowType::ClosedBlank => {
                let base = DimensionRenderer::add(tip, DimensionRenderer::scale(dir, size));
                let left = DimensionRenderer::add(base, DimensionRenderer::scale(perp, size * 0.3));
                let right =
                    DimensionRenderer::sub(base, DimensionRenderer::scale(perp, size * 0.3));
                vec![(tip, left), (tip, right), (left, right)]
            }
            ArrowType::Open => {
                let base = DimensionRenderer::add(tip, DimensionRenderer::scale(dir, size));
                let left = DimensionRenderer::add(base, DimensionRenderer::scale(perp, size * 0.3));
                let right =
                    DimensionRenderer::sub(base, DimensionRenderer::scale(perp, size * 0.3));
                vec![(tip, left), (tip, right)]
            }
            ArrowType::Dot => {
                let segments = 12;
                let radius = size * 0.3;
                (0..segments)
                    .map(|i| {
                        let a = i as f64 * TAU / segments as f64;
                        let b = (i + 1) as f64 * TAU / segments as f64;
                        (
                            Point2D::new(tip.x + radius * a.cos(), tip.y + radius * a.sin()),
                            Point2D::new(tip.x + radius * b.cos(), tip.y + radius * b.sin()),
                        )
                    })
                    .collect()
            }
            ArrowType::ArchitecturalTick | ArrowType::Oblique => {
                let diagonal = Self::normalized(Point2D::new(dir.x + perp.x, dir.y + perp.y));
                let half = DimensionRenderer::scale(diagonal, size * 0.5);
                vec![(
                    DimensionRenderer::sub(tip, half),
                    DimensionRenderer::add(tip, half),
                )]
            }
            ArrowType::None => Vec::new(),
        }
    }

    fn normalized(value: Point2D) -> Point2D {
        let length = value.x.hypot(value.y);
        if length > EPSILON {
            Point2D::new(value.x / length, value.y / length)
        } else {
            Point2D::new(1.0, 0.0)
        }
    }
}

#[derive(Debug, Clone)]
pub struct DimensionRenderer {
    styles: DimensionStyleTable,
}

impl Default for DimensionRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl DimensionRenderer {
    pub fn new() -> Self {
        Self {
            styles: DimensionStyleTable::with_standard_style(),
        }
    }

    pub fn with_styles(styles: DimensionStyleTable) -> Self {
        Self { styles }
    }

    pub fn add_style(&mut self, style: DimensionStyle) {
        self.styles.add(style);
    }

    pub fn get_style(&self, name: &str) -> DimensionStyle {
        self.styles.get_or_standard(name)
    }

    /// Render horizontal, vertical or rotated linear geometry. Group 10 is a
    /// point on the dimension line; groups 13/14 are the measured points.
    pub fn render_linear_dimension(
        &self,
        definition_point: Point2D,
        text_midpoint: Point2D,
        definition_point_1: Option<Point2D>,
        definition_point_2: Option<Point2D>,
        text: &str,
        dimension_line_rotation: f64,
        measurement: f64,
        style_name: &str,
    ) -> DimensionGeometry {
        self.render_projected_linear(
            definition_point,
            text_midpoint,
            definition_point_1,
            definition_point_2,
            text,
            dimension_line_rotation,
            measurement,
            style_name,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_projected_linear(
        &self,
        definition_point: Point2D,
        text_midpoint: Point2D,
        definition_point_1: Option<Point2D>,
        definition_point_2: Option<Point2D>,
        text: &str,
        rotation: f64,
        measurement: f64,
        style_name: &str,
    ) -> DimensionGeometry {
        let style = self.get_style(style_name);
        let first_origin = definition_point_1.unwrap_or(definition_point);
        let second_origin = definition_point_2.unwrap_or(text_midpoint);
        let fallback_vector = Self::sub(second_origin, first_origin);
        let mut unit = if rotation.is_finite() {
            Point2D::new(rotation.cos(), rotation.sin())
        } else {
            Self::normalize(fallback_vector)
        };
        if Self::length(unit) <= EPSILON {
            unit = Self::normalize(fallback_vector);
        }
        let perpendicular = Point2D::new(-unit.y, unit.x);

        let first_projection = Self::project_to_line(first_origin, definition_point, unit);
        let second_projection = Self::project_to_line(second_origin, definition_point, unit);
        let (dim_start, dim_end, first_origin, second_origin) =
            if Self::dot(Self::sub(second_projection, first_projection), unit) >= 0.0 {
                (
                    first_projection,
                    second_projection,
                    first_origin,
                    second_origin,
                )
            } else {
                (
                    second_projection,
                    first_projection,
                    second_origin,
                    first_origin,
                )
            };
        let span = Self::distance(dim_start, dim_end);

        let extension_lines = vec![
            Self::extension_segment(first_origin, dim_start, perpendicular, &style),
            Self::extension_segment(second_origin, dim_end, perpendicular, &style),
        ];

        let line_extension = style.dimension_line_gap.max(0.0);
        let logical_start = Self::sub(dim_start, Self::scale(unit, line_extension));
        let logical_end = Self::add(dim_end, Self::scale(unit, line_extension));
        let text_content = self.format_text(text, measurement, &style);
        let text_height = style.effective_text_height(measurement);
        let arrow_size = style.effective_arrow_size(measurement);
        let text_width = Self::estimate_text_width(&text_content, text_height);
        let default_text = Self::add(
            Self::midpoint(dim_start, dim_end),
            Self::scale(perpendicular, text_height * 0.5 + style.text_gap.abs()),
        );
        let text_position = if Self::is_finite(text_midpoint) {
            text_midpoint
        } else {
            default_text
        };

        let text_projection = Self::project_to_line(text_position, definition_point, unit);
        let projection_from_start = Self::dot(Self::sub(text_projection, logical_start), unit);
        let logical_length = Self::distance(logical_start, logical_end);
        let normal_distance = Self::distance(text_position, text_projection);
        let close_to_line = normal_distance <= text_height * 1.75 + style.text_gap.abs();
        let projection_inside =
            projection_from_start > 0.0 && projection_from_start < logical_length;
        let half_gap = text_width * 0.5 + style.text_gap.abs();

        let mut line_segments = Vec::new();
        if close_to_line && projection_inside && half_gap * 2.0 < logical_length {
            let gap_start = Self::sub(text_projection, Self::scale(unit, half_gap));
            let gap_end = Self::add(text_projection, Self::scale(unit, half_gap));
            if Self::dot(Self::sub(gap_start, logical_start), unit) > EPSILON {
                line_segments.push((logical_start, gap_start));
            }
            if Self::dot(Self::sub(logical_end, gap_end), unit) > EPSILON {
                line_segments.push((gap_end, logical_end));
            }
        } else {
            line_segments.push((logical_start, logical_end));
        }

        let fits_inside = span >= text_width + style.text_gap.abs() * 2.0 + arrow_size * 2.0;
        let (first_arrow_direction, second_arrow_direction) = if fits_inside {
            (unit, Self::scale(unit, -1.0))
        } else {
            // Short dimensions place arrowheads outside the extension lines.
            let outside_start = Self::sub(logical_start, Self::scale(unit, arrow_size));
            let outside_end = Self::add(logical_end, Self::scale(unit, arrow_size));
            line_segments.push((outside_start, logical_start));
            line_segments.push((logical_end, outside_end));
            (Self::scale(unit, -1.0), unit)
        };

        let mut leader_lines = Vec::new();
        if !projection_inside || normal_distance > text_height * 2.5 + style.text_gap.abs() {
            let attachment = if projection_from_start <= logical_length * 0.5 {
                logical_start
            } else {
                logical_end
            };
            if Self::distance(attachment, text_position) > EPSILON {
                leader_lines.push((attachment, text_position));
            }
        }

        DimensionGeometry {
            extension_lines,
            dimension_line: Some((logical_start, logical_end)),
            dimension_line_segments: line_segments,
            leader_lines,
            arrows: vec![
                ArrowGeometry {
                    tip: dim_start,
                    direction: first_arrow_direction,
                    size: arrow_size,
                    arrow_type: style.arrow_type_1,
                },
                ArrowGeometry {
                    tip: dim_end,
                    direction: second_arrow_direction,
                    size: arrow_size,
                    arrow_type: style.arrow_type_2,
                },
            ],
            text_position,
            text_content,
            text_height,
            text_rotation: Self::readable_rotation(unit.y.atan2(unit.x)),
        }
    }

    pub fn render_radial_dimension(
        &self,
        center: Point2D,
        definition_point: Option<Point2D>,
        text_midpoint: Point2D,
        text: &str,
        text_rotation: f64,
        measurement: f64,
        style_name: &str,
        is_diameter: bool,
    ) -> DimensionGeometry {
        let style = self.get_style(style_name);
        let point_on_circle = definition_point.unwrap_or(text_midpoint);
        let radial = Self::sub(point_on_circle, center);
        let radius = Self::length(radial);
        let text_content = self.format_radial_text(text, measurement, &style, is_diameter);
        let text_height = style.effective_text_height(measurement);
        if radius <= EPSILON {
            return DimensionGeometry::empty(text_midpoint, text_content, text_height);
        }

        let unit = Self::scale(radial, 1.0 / radius);
        let opposite = Self::sub(center, Self::scale(unit, radius));
        let logical_start = if is_diameter { opposite } else { center };
        let mut logical_end = point_on_circle;
        let text_position = if Self::is_finite(text_midpoint) {
            text_midpoint
        } else {
            Self::midpoint(logical_start, point_on_circle)
        };
        let text_axis_distance = Self::dot(Self::sub(text_position, center), unit);
        if text_axis_distance > radius && Self::distance(text_position, point_on_circle) > EPSILON {
            logical_end = text_position;
        }

        let mut arrows = vec![ArrowGeometry {
            tip: point_on_circle,
            direction: Self::scale(unit, -1.0),
            size: style.effective_arrow_size(measurement),
            arrow_type: style.arrow_type_1,
        }];
        if is_diameter {
            arrows.push(ArrowGeometry {
                tip: opposite,
                direction: unit,
                size: style.effective_arrow_size(measurement),
                arrow_type: style.arrow_type_2,
            });
        }

        DimensionGeometry {
            extension_lines: Vec::new(),
            dimension_line: Some((logical_start, logical_end)),
            dimension_line_segments: vec![(logical_start, logical_end)],
            leader_lines: Vec::new(),
            arrows,
            text_position,
            text_content,
            text_height,
            text_rotation: if text_rotation.is_finite() {
                Self::readable_rotation(text_rotation)
            } else {
                0.0
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_angular_dimension(
        &self,
        center: Point2D,
        text_midpoint: Point2D,
        first_point: Option<Point2D>,
        second_point: Option<Point2D>,
        arc_point: Option<Point2D>,
        text: &str,
        measurement: f64,
        style_name: &str,
        is_arc_length: bool,
    ) -> DimensionGeometry {
        let style = self.get_style(style_name);
        let first_point = first_point.unwrap_or(center);
        let second_point = second_point.unwrap_or(center);
        let first_vector = Self::sub(first_point, center);
        let second_vector = Self::sub(second_point, center);
        if Self::length(first_vector) <= EPSILON || Self::length(second_vector) <= EPSILON {
            return DimensionGeometry::empty(
                text_midpoint,
                if is_arc_length {
                    self.format_arc_length_text(text, measurement, &style)
                } else {
                    self.format_angular_text(text, measurement, &style)
                },
                style.effective_text_height(measurement),
            );
        }

        let mut start_angle = first_vector.y.atan2(first_vector.x);
        let mut end_angle = second_vector.y.atan2(second_vector.x);
        let mut sweep = Self::positive_angle(end_angle - start_angle);
        let mut first_origin = first_point;
        let mut second_origin = second_point;
        if sweep > PI {
            std::mem::swap(&mut start_angle, &mut end_angle);
            std::mem::swap(&mut first_origin, &mut second_origin);
            sweep = TAU - sweep;
        }

        let radius_source = arc_point.unwrap_or(text_midpoint);
        let mut radius = Self::distance(center, radius_source);
        if radius <= EPSILON {
            radius = (Self::length(first_vector) + Self::length(second_vector)) * 0.5;
        }
        let arc_start = Self::polar(center, radius, start_angle);
        let arc_end = Self::polar(center, radius, start_angle + sweep);
        let extension_lines = vec![
            Self::extension_segment(
                first_origin,
                arc_start,
                Self::normalize(first_vector),
                &style,
            ),
            Self::extension_segment(
                second_origin,
                arc_end,
                Self::normalize(second_vector),
                &style,
            ),
        ];
        let text_content = if is_arc_length {
            self.format_arc_length_text(text, measurement, &style)
        } else {
            self.format_angular_text(text, measurement, &style)
        };
        let text_height = style.effective_text_height(measurement);
        let mid_angle = start_angle + sweep * 0.5;
        let default_text = Self::polar(
            center,
            radius + text_height * 0.5 + style.text_gap.abs(),
            mid_angle,
        );
        let text_position = if Self::is_finite(text_midpoint) {
            text_midpoint
        } else {
            default_text
        };
        let text_width = Self::estimate_text_width(&text_content, text_height);
        let text_angle = Self::positive_angle(
            Self::sub(text_position, center)
                .y
                .atan2(Self::sub(text_position, center).x)
                - start_angle,
        );
        let close_to_arc = (Self::distance(center, text_position) - radius).abs()
            <= text_height * 2.0 + style.text_gap.abs();
        let half_gap_angle = ((text_width * 0.5 + style.text_gap.abs()) / radius).min(sweep * 0.45);
        let dimension_line_segments =
            if close_to_arc && text_angle > half_gap_angle && text_angle + half_gap_angle < sweep {
                let mut segments =
                    Self::arc_segments(center, radius, start_angle, text_angle - half_gap_angle);
                segments.extend(Self::arc_segments(
                    center,
                    radius,
                    start_angle + text_angle + half_gap_angle,
                    sweep - text_angle - half_gap_angle,
                ));
                segments
            } else {
                Self::arc_segments(center, radius, start_angle, sweep)
            };
        let start_tangent = Point2D::new(-start_angle.sin(), start_angle.cos());
        let end_tangent = Point2D::new(-(start_angle + sweep).sin(), (start_angle + sweep).cos());

        DimensionGeometry {
            extension_lines,
            dimension_line: Some((arc_start, arc_end)),
            dimension_line_segments,
            leader_lines: Vec::new(),
            arrows: vec![
                ArrowGeometry {
                    tip: arc_start,
                    direction: start_tangent,
                    size: style.effective_arrow_size(measurement),
                    arrow_type: style.arrow_type_1,
                },
                ArrowGeometry {
                    tip: arc_end,
                    direction: Self::scale(end_tangent, -1.0),
                    size: style.effective_arrow_size(measurement),
                    arrow_type: style.arrow_type_2,
                },
            ],
            text_position,
            text_content,
            text_height,
            text_rotation: Self::readable_rotation(mid_angle + PI * 0.5),
        }
    }

    fn render_ordinate_dimension(
        &self,
        feature: Point2D,
        leader_endpoint: Point2D,
        datum: Option<Point2D>,
        text: &str,
        measurement: f64,
        style_name: &str,
    ) -> DimensionGeometry {
        let style = self.get_style(style_name);
        let is_x = datum
            .map(|datum| {
                let dx = (feature.x - datum.x).abs();
                let dy = (feature.y - datum.y).abs();
                (dx - measurement.abs()).abs() <= (dy - measurement.abs()).abs()
            })
            .unwrap_or_else(|| {
                (leader_endpoint.x - feature.x).abs() >= (leader_endpoint.y - feature.y).abs()
            });
        let elbow = if is_x {
            Point2D::new(feature.x, leader_endpoint.y)
        } else {
            Point2D::new(leader_endpoint.x, feature.y)
        };
        let mut segments = Vec::new();
        if Self::distance(feature, elbow) > EPSILON {
            segments.push((feature, elbow));
        }
        if Self::distance(elbow, leader_endpoint) > EPSILON {
            segments.push((elbow, leader_endpoint));
        }
        DimensionGeometry {
            extension_lines: Vec::new(),
            dimension_line: Some((feature, leader_endpoint)),
            dimension_line_segments: segments,
            leader_lines: Vec::new(),
            arrows: Vec::new(),
            text_position: leader_endpoint,
            text_content: self.format_text(text, measurement, &style),
            text_height: style.effective_text_height(measurement),
            text_rotation: 0.0,
        }
    }

    fn format_text(&self, override_text: &str, measurement: f64, style: &DimensionStyle) -> String {
        if override_text.is_empty() || override_text == "<>" {
            style.format_measurement(measurement)
        } else if override_text.contains("<>") {
            override_text.replace("<>", &style.format_measurement(measurement))
        } else {
            override_text.to_string()
        }
    }

    fn format_radial_text(
        &self,
        override_text: &str,
        measurement: f64,
        style: &DimensionStyle,
        diameter: bool,
    ) -> String {
        let marker = if diameter { "Ø" } else { "R" };
        if override_text.is_empty() || override_text == "<>" {
            format!("{}{}", marker, style.format_measurement(measurement))
        } else if override_text.contains("<>") {
            override_text.replace("<>", &style.format_measurement(measurement))
        } else {
            override_text.to_string()
        }
    }

    fn format_angular_text(
        &self,
        override_text: &str,
        measurement: f64,
        style: &DimensionStyle,
    ) -> String {
        if override_text.is_empty() || override_text == "<>" {
            format!("{}°", style.format_measurement(measurement))
        } else if override_text.contains("<>") {
            override_text.replace("<>", &style.format_measurement(measurement))
        } else {
            override_text.to_string()
        }
    }

    fn format_arc_length_text(
        &self,
        override_text: &str,
        measurement: f64,
        style: &DimensionStyle,
    ) -> String {
        if override_text.is_empty() || override_text == "<>" {
            format!("⌒{}", style.format_measurement(measurement))
        } else if override_text.contains("<>") {
            override_text.replace("<>", &style.format_measurement(measurement))
        } else {
            override_text.to_string()
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_dimension(
        &self,
        dimension_type: DimensionType,
        definition_point: Point2D,
        text_midpoint: Point2D,
        definition_point_1: Option<Point2D>,
        definition_point_2: Option<Point2D>,
        definition_point_3: Option<Point2D>,
        text: &str,
        text_rotation: f64,
        measurement: f64,
        style_name: &str,
    ) -> DimensionGeometry {
        match dimension_type {
            DimensionType::Linear => self.render_linear_dimension(
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                text,
                text_rotation,
                measurement,
                style_name,
            ),
            DimensionType::Aligned => {
                let angle = match (definition_point_1, definition_point_2) {
                    (Some(first), Some(second)) => {
                        let delta = Self::sub(second, first);
                        delta.y.atan2(delta.x)
                    }
                    _ => text_rotation,
                };
                self.render_projected_linear(
                    definition_point,
                    text_midpoint,
                    definition_point_1,
                    definition_point_2,
                    text,
                    angle,
                    measurement,
                    style_name,
                )
            }
            DimensionType::Radial => self.render_radial_dimension(
                definition_point,
                definition_point_1,
                text_midpoint,
                text,
                text_rotation,
                measurement,
                style_name,
                false,
            ),
            DimensionType::Diameter => self.render_radial_dimension(
                definition_point,
                definition_point_1,
                text_midpoint,
                text,
                text_rotation,
                measurement,
                style_name,
                true,
            ),
            DimensionType::Angular => self.render_angular_dimension(
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                definition_point_3,
                text,
                measurement,
                style_name,
                false,
            ),
            DimensionType::ArcLength => self.render_angular_dimension(
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                definition_point_3,
                text,
                measurement,
                style_name,
                true,
            ),
            DimensionType::Ordinate => self.render_ordinate_dimension(
                definition_point,
                text_midpoint,
                definition_point_1,
                text,
                measurement,
                style_name,
            ),
        }
    }

    fn add(a: Point2D, b: Point2D) -> Point2D {
        Point2D::new(a.x + b.x, a.y + b.y)
    }

    fn sub(a: Point2D, b: Point2D) -> Point2D {
        Point2D::new(a.x - b.x, a.y - b.y)
    }

    fn scale(value: Point2D, factor: f64) -> Point2D {
        Point2D::new(value.x * factor, value.y * factor)
    }

    fn dot(a: Point2D, b: Point2D) -> f64 {
        a.x * b.x + a.y * b.y
    }

    fn length(value: Point2D) -> f64 {
        value.x.hypot(value.y)
    }

    fn distance(a: Point2D, b: Point2D) -> f64 {
        Self::length(Self::sub(a, b))
    }

    fn normalize(value: Point2D) -> Point2D {
        let length = Self::length(value);
        if length > EPSILON {
            Self::scale(value, 1.0 / length)
        } else {
            Point2D::new(1.0, 0.0)
        }
    }

    fn midpoint(a: Point2D, b: Point2D) -> Point2D {
        Point2D::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
    }

    fn project_to_line(point: Point2D, anchor: Point2D, unit: Point2D) -> Point2D {
        Self::add(
            anchor,
            Self::scale(unit, Self::dot(Self::sub(point, anchor), unit)),
        )
    }

    fn extension_segment(
        origin: Point2D,
        target: Point2D,
        fallback_direction: Point2D,
        style: &DimensionStyle,
    ) -> (Point2D, Point2D) {
        let delta = Self::sub(target, origin);
        let direction = if Self::length(delta) > EPSILON {
            Self::normalize(delta)
        } else {
            Self::normalize(fallback_direction)
        };
        (
            Self::add(
                origin,
                Self::scale(direction, style.extension_line_offset.max(0.0)),
            ),
            Self::add(
                target,
                Self::scale(direction, style.extension_line_extend.max(0.0)),
            ),
        )
    }

    fn estimate_text_width(text: &str, height: f64) -> f64 {
        text.chars()
            .map(|ch| {
                if ch.is_whitespace() {
                    0.35
                } else if ch.is_ascii() {
                    0.62
                } else if matches!(ch, '¹' | '²' | '³' | '⁰' | '⁴'..='⁹') {
                    0.45
                } else {
                    1.0
                }
            })
            .sum::<f64>()
            * height
    }

    fn readable_rotation(rotation: f64) -> f64 {
        let mut normalized = (rotation + PI).rem_euclid(TAU) - PI;
        if normalized > PI * 0.5 {
            normalized -= PI;
        } else if normalized < -PI * 0.5 {
            normalized += PI;
        }
        normalized
    }

    fn positive_angle(angle: f64) -> f64 {
        angle.rem_euclid(TAU)
    }

    fn polar(center: Point2D, radius: f64, angle: f64) -> Point2D {
        Point2D::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        )
    }

    fn arc_segments(
        center: Point2D,
        radius: f64,
        start_angle: f64,
        sweep: f64,
    ) -> Vec<(Point2D, Point2D)> {
        if radius <= EPSILON || sweep <= EPSILON {
            return Vec::new();
        }
        let count = ((sweep.abs() * radius.sqrt()).ceil() as usize).clamp(8, 96);
        let mut segments = Vec::with_capacity(count);
        let mut previous = Self::polar(center, radius, start_angle);
        for index in 1..=count {
            let angle = start_angle + sweep * index as f64 / count as f64;
            let point = Self::polar(center, radius, angle);
            segments.push((previous, point));
            previous = point;
        }
        segments
    }

    fn is_finite(point: Point2D) -> bool {
        point.x.is_finite() && point.y.is_finite()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_dimension_uses_group_10_line_and_splits_around_text() {
        let renderer = DimensionRenderer::new();
        let geometry = renderer.render_linear_dimension(
            Point2D::new(0.0, 10.0),
            Point2D::new(50.0, 10.0),
            Some(Point2D::new(0.0, 0.0)),
            Some(Point2D::new(100.0, 0.0)),
            "<>",
            0.0,
            100.0,
            "STANDARD",
        );
        assert_eq!(geometry.extension_lines.len(), 2);
        assert_eq!(geometry.arrows.len(), 2);
        assert_eq!(geometry.dimension_line_segments.len(), 2);
        assert_eq!(geometry.text_position, Point2D::new(50.0, 10.0));
        assert!(geometry.text_content.contains("100"));
    }

    #[test]
    fn aligned_dimension_uses_measured_axis_not_world_x() {
        let renderer = DimensionRenderer::new();
        let geometry = renderer.render_dimension(
            DimensionType::Aligned,
            Point2D::new(-5.0, 5.0),
            Point2D::new(0.0, 10.0),
            Some(Point2D::new(0.0, 0.0)),
            Some(Point2D::new(10.0, 10.0)),
            None,
            "<>",
            0.0,
            10.0_f64.sqrt() * 10.0,
            "STANDARD",
        );
        let (start, end) = geometry.dimension_line.expect("dimension line");
        assert!(((end.y - start.y) - (end.x - start.x)).abs() < 1.0e-8);
        assert!((geometry.text_rotation - PI / 4.0).abs() < 1.0e-8);
    }

    #[test]
    fn short_dimension_places_arrows_outside() {
        let renderer = DimensionRenderer::new();
        let geometry = renderer.render_linear_dimension(
            Point2D::new(0.0, 5.0),
            Point2D::new(1.0, 5.0),
            Some(Point2D::new(0.0, 0.0)),
            Some(Point2D::new(2.0, 0.0)),
            "12345",
            0.0,
            2.0,
            "STANDARD",
        );
        assert!(geometry.arrows[0].direction.x < 0.0);
        assert!(geometry.arrows[1].direction.x > 0.0);
    }

    #[test]
    fn angular_dimension_generates_arc_instead_of_linear_proxy() {
        let renderer = DimensionRenderer::new();
        let geometry = renderer.render_dimension(
            DimensionType::Angular,
            Point2D::origin(),
            Point2D::new(7.0, 7.0),
            Some(Point2D::new(10.0, 0.0)),
            Some(Point2D::new(0.0, 10.0)),
            Some(Point2D::new(7.0, 7.0)),
            "<>",
            0.0,
            90.0,
            "STANDARD",
        );
        assert!(geometry.dimension_line_segments.len() >= 8);
        assert_eq!(geometry.arrows.len(), 2);
        assert_eq!(geometry.text_content, "90.00°");
    }

    #[test]
    fn arc_length_dimension_uses_arc_geometry_and_length_symbol() {
        let renderer = DimensionRenderer::new();
        let geometry = renderer.render_dimension(
            DimensionType::ArcLength,
            Point2D::origin(),
            Point2D::new(7.0, 7.0),
            Some(Point2D::new(10.0, 0.0)),
            Some(Point2D::new(0.0, 10.0)),
            Some(Point2D::new(7.0, 7.0)),
            "<>",
            0.0,
            PI * 5.0,
            "STANDARD",
        );
        assert!(geometry.dimension_line_segments.len() >= 8);
        assert_eq!(geometry.text_content, "⌒15.71");
    }

    #[test]
    fn radial_and_diameter_have_expected_arrow_counts_and_prefixes() {
        let renderer = DimensionRenderer::new();
        let radial = renderer.render_radial_dimension(
            Point2D::origin(),
            Some(Point2D::new(10.0, 0.0)),
            Point2D::new(5.0, 0.0),
            "<>",
            0.0,
            10.0,
            "STANDARD",
            false,
        );
        assert_eq!(radial.arrows.len(), 1);
        assert!(radial.text_content.starts_with('R'));

        let diameter = renderer.render_radial_dimension(
            Point2D::origin(),
            Some(Point2D::new(10.0, 0.0)),
            Point2D::origin(),
            "<>",
            0.0,
            20.0,
            "STANDARD",
            true,
        );
        assert_eq!(diameter.arrows.len(), 2);
        assert!(diameter.text_content.starts_with('Ø'));
    }

    #[test]
    fn override_placeholder_is_replaced() {
        let renderer = DimensionRenderer::new();
        let style = renderer.get_style("STANDARD");
        assert_eq!(renderer.format_text("L=<>", 12.0, &style), "L=12.00");
        assert_eq!(renderer.format_text("CUSTOM", 12.0, &style), "CUSTOM");
    }

    #[test]
    fn arrow_geometry_to_lines_preserves_arrow_types() {
        let arrow = ArrowGeometry {
            tip: Point2D::origin(),
            direction: Point2D::new(1.0, 0.0),
            size: 2.5,
            arrow_type: ArrowType::ClosedFilled,
        };
        assert_eq!(arrow.to_lines().len(), 3);
        let none = ArrowGeometry {
            arrow_type: ArrowType::None,
            ..arrow
        };
        assert!(none.to_lines().is_empty());
    }
}
