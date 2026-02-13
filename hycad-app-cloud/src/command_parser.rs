use hycad_core_types::Point2D;

#[derive(Debug, Clone)]
enum ActiveCommand {
    Line { start: Option<Point2D> },
    Circle { center: Option<Point2D> },
    Arc {
        center: Option<Point2D>,
        radius: Option<f64>,
        start_angle_rad: Option<f64>,
    },
    Rectangle { corner1: Option<Point2D> },
    Polyline { points: Vec<Point2D> },
}

impl ActiveCommand {
    fn name(&self) -> &'static str {
        match self {
            ActiveCommand::Line { .. } => "line",
            ActiveCommand::Circle { .. } => "circle",
            ActiveCommand::Arc { .. } => "arc",
            ActiveCommand::Rectangle { .. } => "rectangle",
            ActiveCommand::Polyline { .. } => "polyline",
        }
    }

    fn prompt(&self) -> String {
        match self {
            ActiveCommand::Line { start: None } => "LINE: Specify first point:".to_string(),
            ActiveCommand::Line { start: Some(_) } => {
                "LINE: Specify next point or [Undo]:".to_string()
            }
            ActiveCommand::Circle { center: None } => "CIRCLE: Specify center point:".to_string(),
            ActiveCommand::Circle { center: Some(_) } => {
                "CIRCLE: Specify radius or point on circle:".to_string()
            }
            ActiveCommand::Arc {
                center: None,
                radius: None,
                start_angle_rad: None,
            } => "ARC: Specify center point:".to_string(),
            ActiveCommand::Arc {
                center: Some(_),
                radius: None,
                start_angle_rad: None,
            } => "ARC: Specify radius or point on arc:".to_string(),
            ActiveCommand::Arc {
                center: Some(_),
                radius: Some(_),
                start_angle_rad: None,
            } => "ARC: Specify start angle (degrees) or start point:".to_string(),
            ActiveCommand::Arc {
                center: Some(_),
                radius: Some(_),
                start_angle_rad: Some(_),
            } => "ARC: Specify end angle (degrees) or end point:".to_string(),
            ActiveCommand::Arc { .. } => "ARC: Specify next input:".to_string(),
            ActiveCommand::Rectangle { corner1: None } => {
                "RECTANGLE: Specify first corner:".to_string()
            }
            ActiveCommand::Rectangle { corner1: Some(_) } => {
                "RECTANGLE: Specify opposite corner:".to_string()
            }
            ActiveCommand::Polyline { points } if points.is_empty() => {
                "POLYLINE: Specify first point:".to_string()
            }
            ActiveCommand::Polyline { .. } => {
                "POLYLINE: Specify next point or [Close/Done]:".to_string()
            }
        }
    }
}

pub struct CommandParser {
    active_command: Option<ActiveCommand>,
    last_point: Option<Point2D>,
    current_layer: String,
}

impl CommandParser {
    pub fn new() -> Self {
        Self {
            active_command: None,
            last_point: None,
            current_layer: "0".to_string(),
        }
    }

    pub fn is_command_in_progress(&self) -> bool {
        self.active_command.is_some()
    }

    pub fn set_last_point(&mut self, point: Point2D) {
        self.last_point = Some(point);
    }

    pub fn get_prompt(&self) -> String {
        self.active_command
            .as_ref()
            .map(ActiveCommand::prompt)
            .unwrap_or_else(|| "Command:".to_string())
    }

    pub fn current_layer(&self) -> String {
        self.current_layer.clone()
    }

    pub fn set_current_layer(&mut self, layer: String) {
        let trimmed = layer.trim();
        if !trimmed.is_empty() {
            self.current_layer = trimmed.to_string();
        }
    }

    pub fn cancel(&mut self) {
        self.active_command = None;
    }

    pub fn parse(&mut self, input: &str) -> ParsedCommand {
        let raw = input.trim();
        if raw.is_empty() {
            return ParsedCommand::Unknown("Empty command".to_string());
        }

        let lower = raw.to_lowercase();
        if lower == "esc" || lower == "escape" || lower == "cancel" {
            self.cancel();
            return ParsedCommand::Unknown("Command cancelled".to_string());
        }

        if let Some(result) = self.try_parse_active_command(raw) {
            return result;
        }

        self.parse_top_level(raw)
    }

    fn parse_top_level(&mut self, raw: &str) -> ParsedCommand {
        let lower = raw.to_lowercase();
        let mut parts = raw.split_whitespace();
        let command = parts.next().unwrap_or("").to_lowercase();
        let rest: Vec<&str> = parts.collect();

        match Self::resolve_alias(&command).as_str() {
            "line" => self.parse_or_start_line(&rest),
            "circle" => self.parse_or_start_circle(&rest),
            "arc" => self.parse_or_start_arc(&rest),
            "rectangle" => self.parse_or_start_rectangle(&rest),
            "polyline" => self.parse_or_start_polyline(&rest),
            "distance" => self.parse_distance(&rest),
            "select" => self.parse_select(&rest),
            "zoom" => self.parse_zoom(&rest),
            "pan" => self.parse_pan(&rest),
            "fit" | "zoomextents" => ParsedCommand::Fit,
            "regen" => ParsedCommand::Regen,
            "undo" => ParsedCommand::Undo,
            "redo" => ParsedCommand::Redo,
            "" => {
                if let Some(point) = self.parse_point(raw) {
                    ParsedCommand::Select { point }
                } else {
                    ParsedCommand::Unknown("Invalid command".to_string())
                }
            }
            _ => {
                if lower.contains(',') {
                    if let Some(point) = self.parse_point(raw) {
                        ParsedCommand::Select { point }
                    } else {
                        ParsedCommand::Unknown(format!("Unknown command: {}", raw))
                    }
                } else {
                    ParsedCommand::Unknown(format!("Unknown command: {}", raw))
                }
            }
        }
    }

    fn parse_or_start_line(&mut self, rest: &[&str]) -> ParsedCommand {
        if rest.len() >= 2 {
            let start = match self.parse_point(rest[0]) {
                Some(point) => point,
                None => {
                    return ParsedCommand::Unknown(
                        "LINE requires start point: x,y or @dx,dy".to_string(),
                    )
                }
            };
            let end = match self.parse_point(rest[1]) {
                Some(point) => point,
                None => {
                    return ParsedCommand::Unknown(
                        "LINE requires end point: x,y or @dx,dy".to_string(),
                    )
                }
            };
            self.last_point = Some(end);
            ParsedCommand::Line {
                start,
                end,
                layer: Some(self.current_layer()),
            }
        } else {
            self.active_command = Some(ActiveCommand::Line { start: None });
            ParsedCommand::NeedMoreInput {
                command: "line".to_string(),
                prompt: self.get_prompt(),
            }
        }
    }

    fn parse_or_start_circle(&mut self, rest: &[&str]) -> ParsedCommand {
        if rest.len() >= 2 {
            let center = match self.parse_point(rest[0]) {
                Some(point) => point,
                None => {
                    return ParsedCommand::Unknown(
                        "CIRCLE requires center point: x,y".to_string(),
                    )
                }
            };
            let radius = match self.parse_number(rest[1]) {
                Some(value) if value > 0.0 => value,
                _ => return ParsedCommand::Unknown("CIRCLE radius must be > 0".to_string()),
            };
            self.last_point = Some(center);
            ParsedCommand::Circle {
                center,
                radius,
                layer: Some(self.current_layer()),
            }
        } else {
            self.active_command = Some(ActiveCommand::Circle { center: None });
            ParsedCommand::NeedMoreInput {
                command: "circle".to_string(),
                prompt: self.get_prompt(),
            }
        }
    }

    fn parse_or_start_arc(&mut self, rest: &[&str]) -> ParsedCommand {
        if rest.len() >= 4 {
            let center = match self.parse_point(rest[0]) {
                Some(point) => point,
                None => return ParsedCommand::Unknown("ARC requires center point".to_string()),
            };
            let radius = match self.parse_number(rest[1]) {
                Some(value) if value > 0.0 => value,
                _ => return ParsedCommand::Unknown("ARC radius must be > 0".to_string()),
            };
            let start_angle = match self.parse_number(rest[2]) {
                Some(value) => value.to_radians(),
                None => {
                    return ParsedCommand::Unknown(
                        "ARC start angle must be numeric (degrees)".to_string(),
                    )
                }
            };
            let end_angle = match self.parse_number(rest[3]) {
                Some(value) => value.to_radians(),
                None => {
                    return ParsedCommand::Unknown(
                        "ARC end angle must be numeric (degrees)".to_string(),
                    )
                }
            };
            ParsedCommand::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                layer: Some(self.current_layer()),
            }
        } else {
            self.active_command = Some(ActiveCommand::Arc {
                center: None,
                radius: None,
                start_angle_rad: None,
            });
            ParsedCommand::NeedMoreInput {
                command: "arc".to_string(),
                prompt: self.get_prompt(),
            }
        }
    }

    fn parse_or_start_rectangle(&mut self, rest: &[&str]) -> ParsedCommand {
        if rest.len() >= 2 {
            let corner1 = match self.parse_point(rest[0]) {
                Some(point) => point,
                None => return ParsedCommand::Unknown("RECTANGLE requires first corner".to_string()),
            };
            let corner2 = match self.parse_point(rest[1]) {
                Some(point) => point,
                None => {
                    return ParsedCommand::Unknown("RECTANGLE requires opposite corner".to_string())
                }
            };
            ParsedCommand::Rectangle {
                corner1,
                corner2,
                layer: Some(self.current_layer()),
            }
        } else {
            self.active_command = Some(ActiveCommand::Rectangle { corner1: None });
            ParsedCommand::NeedMoreInput {
                command: "rectangle".to_string(),
                prompt: self.get_prompt(),
            }
        }
    }

    fn parse_or_start_polyline(&mut self, rest: &[&str]) -> ParsedCommand {
        if rest.len() >= 2 {
            let mut points = Vec::new();
            for token in rest {
                let normalized = token.trim().to_lowercase();
                if normalized == "close" || normalized == "c" || normalized == "done" {
                    break;
                }
                if let Some(point) = self.parse_point(token) {
                    points.push(point);
                } else {
                    return ParsedCommand::Unknown(format!("Invalid polyline point: {}", token));
                }
            }

            if points.len() < 2 {
                return ParsedCommand::Unknown("POLYLINE requires at least 2 points".to_string());
            }

            let closed = rest
                .iter()
                .any(|value| matches!(value.to_lowercase().as_str(), "close" | "c"));

            ParsedCommand::Polyline {
                points,
                closed,
                layer: Some(self.current_layer()),
            }
        } else {
            self.active_command = Some(ActiveCommand::Polyline { points: Vec::new() });
            ParsedCommand::NeedMoreInput {
                command: "polyline".to_string(),
                prompt: self.get_prompt(),
            }
        }
    }

    fn parse_distance(&self, rest: &[&str]) -> ParsedCommand {
        if rest.len() < 2 {
            return ParsedCommand::Unknown("DIST requires start and end points".to_string());
        }

        let start = match self.parse_point(rest[0]) {
            Some(point) => point,
            None => return ParsedCommand::Unknown("DIST invalid start point".to_string()),
        };
        let end = match self.parse_point(rest[1]) {
            Some(point) => point,
            None => return ParsedCommand::Unknown("DIST invalid end point".to_string()),
        };

        ParsedCommand::Distance { start, end }
    }

    fn parse_select(&self, rest: &[&str]) -> ParsedCommand {
        if rest.is_empty() {
            return ParsedCommand::Unknown("SELECT requires point x,y".to_string());
        }

        let point = match self.parse_point(rest[0]) {
            Some(point) => point,
            None => return ParsedCommand::Unknown("SELECT invalid point".to_string()),
        };

        ParsedCommand::Select { point }
    }

    fn parse_zoom(&self, rest: &[&str]) -> ParsedCommand {
        let factor = rest
            .first()
            .and_then(|value| self.parse_number(value))
            .unwrap_or(1.2)
            .clamp(0.01, 100.0);

        ParsedCommand::Zoom { factor }
    }

    fn parse_pan(&self, rest: &[&str]) -> ParsedCommand {
        if rest.is_empty() {
            return ParsedCommand::Pan { dx: 0.0, dy: 0.0 };
        }

        if rest.len() >= 2 {
            let dx = self.parse_number(rest[0]).unwrap_or(0.0);
            let dy = self.parse_number(rest[1]).unwrap_or(0.0);
            return ParsedCommand::Pan { dx, dy };
        }

        if let Some(point) = self.parse_point(rest[0]) {
            return ParsedCommand::Pan {
                dx: point.x,
                dy: point.y,
            };
        }

        ParsedCommand::Unknown("PAN requires dx,dy or dx dy".to_string())
    }

    fn try_parse_active_command(&mut self, raw: &str) -> Option<ParsedCommand> {
        let active = self.active_command.clone()?;
        let lower = raw.to_lowercase();

        let result = match active {
            ActiveCommand::Line { start } => {
                let point = self.parse_point(raw)?;
                if let Some(start_point) = start {
                    self.last_point = Some(point);
                    self.active_command = Some(ActiveCommand::Line { start: Some(point) });
                    ParsedCommand::Line {
                        start: start_point,
                        end: point,
                        layer: Some(self.current_layer()),
                    }
                } else {
                    self.last_point = Some(point);
                    self.active_command = Some(ActiveCommand::Line { start: Some(point) });
                    ParsedCommand::NeedMoreInput {
                        command: "line".to_string(),
                        prompt: self.get_prompt(),
                    }
                }
            }
            ActiveCommand::Circle { center } => {
                if let Some(center_point) = center {
                    if let Some(radius) = self.parse_number(raw).filter(|v| *v > 0.0) {
                        self.active_command = None;
                        ParsedCommand::Circle {
                            center: center_point,
                            radius,
                            layer: Some(self.current_layer()),
                        }
                    } else {
                        let perimeter = self.parse_point(raw)?;
                        let radius = center_point.distance_to(&perimeter);
                        if radius <= 0.0 {
                            return Some(ParsedCommand::Unknown(
                                "CIRCLE radius must be > 0".to_string(),
                            ));
                        }
                        self.active_command = None;
                        ParsedCommand::Circle {
                            center: center_point,
                            radius,
                            layer: Some(self.current_layer()),
                        }
                    }
                } else {
                    let center_point = self.parse_point(raw)?;
                    self.last_point = Some(center_point);
                    self.active_command = Some(ActiveCommand::Circle {
                        center: Some(center_point),
                    });
                    ParsedCommand::NeedMoreInput {
                        command: "circle".to_string(),
                        prompt: self.get_prompt(),
                    }
                }
            }
            ActiveCommand::Arc {
                center,
                radius,
                start_angle_rad,
            } => {
                if center.is_none() {
                    let center_point = self.parse_point(raw)?;
                    self.last_point = Some(center_point);
                    self.active_command = Some(ActiveCommand::Arc {
                        center: Some(center_point),
                        radius,
                        start_angle_rad,
                    });
                    ParsedCommand::NeedMoreInput {
                        command: "arc".to_string(),
                        prompt: self.get_prompt(),
                    }
                } else if radius.is_none() {
                    let center_point = center.unwrap_or(Point2D::origin());
                    let resolved_radius = if let Some(value) = self.parse_number(raw) {
                        value
                    } else {
                        let edge_point = self.parse_point(raw)?;
                        center_point.distance_to(&edge_point)
                    };
                    if resolved_radius <= 0.0 {
                        return Some(ParsedCommand::Unknown("ARC radius must be > 0".to_string()));
                    }
                    self.active_command = Some(ActiveCommand::Arc {
                        center,
                        radius: Some(resolved_radius),
                        start_angle_rad,
                    });
                    ParsedCommand::NeedMoreInput {
                        command: "arc".to_string(),
                        prompt: self.get_prompt(),
                    }
                } else if start_angle_rad.is_none() {
                    let center_point = center.unwrap_or(Point2D::origin());
                    let start_angle = if let Some(value) = self.parse_number(raw) {
                        value.to_radians()
                    } else {
                        let start_point = self.parse_point(raw)?;
                        (start_point.y - center_point.y).atan2(start_point.x - center_point.x)
                    };
                    self.active_command = Some(ActiveCommand::Arc {
                        center,
                        radius,
                        start_angle_rad: Some(start_angle),
                    });
                    ParsedCommand::NeedMoreInput {
                        command: "arc".to_string(),
                        prompt: self.get_prompt(),
                    }
                } else {
                    let center_point = center.unwrap_or(Point2D::origin());
                    let end_angle = if let Some(value) = self.parse_number(raw) {
                        value.to_radians()
                    } else {
                        let end_point = self.parse_point(raw)?;
                        (end_point.y - center_point.y).atan2(end_point.x - center_point.x)
                    };
                    self.active_command = None;
                    ParsedCommand::Arc {
                        center: center_point,
                        radius: radius.unwrap_or(1.0),
                        start_angle: start_angle_rad.unwrap_or(0.0),
                        end_angle,
                        layer: Some(self.current_layer()),
                    }
                }
            }
            ActiveCommand::Rectangle { corner1 } => {
                let point = self.parse_point(raw)?;
                if let Some(first_corner) = corner1 {
                    self.active_command = None;
                    ParsedCommand::Rectangle {
                        corner1: first_corner,
                        corner2: point,
                        layer: Some(self.current_layer()),
                    }
                } else {
                    self.last_point = Some(point);
                    self.active_command = Some(ActiveCommand::Rectangle {
                        corner1: Some(point),
                    });
                    ParsedCommand::NeedMoreInput {
                        command: "rectangle".to_string(),
                        prompt: self.get_prompt(),
                    }
                }
            }
            ActiveCommand::Polyline { mut points } => {
                if matches!(lower.as_str(), "close" | "c") {
                    if points.len() < 2 {
                        self.active_command = Some(ActiveCommand::Polyline { points });
                        return Some(ParsedCommand::Unknown(
                            "POLYLINE needs at least 2 points to close".to_string(),
                        ));
                    }
                    self.active_command = None;
                    ParsedCommand::Polyline {
                        points,
                        closed: true,
                        layer: Some(self.current_layer()),
                    }
                } else if matches!(lower.as_str(), "done" | "end") {
                    if points.len() < 2 {
                        self.active_command = Some(ActiveCommand::Polyline { points });
                        return Some(ParsedCommand::Unknown(
                            "POLYLINE needs at least 2 points".to_string(),
                        ));
                    }
                    self.active_command = None;
                    ParsedCommand::Polyline {
                        points,
                        closed: false,
                        layer: Some(self.current_layer()),
                    }
                } else {
                    let point = self.parse_point(raw)?;
                    self.last_point = Some(point);
                    points.push(point);

                    if points.len() >= 2 {
                        self.active_command = Some(ActiveCommand::Polyline { points: points.clone() });
                        ParsedCommand::NeedMoreInput {
                            command: "polyline".to_string(),
                            prompt: self.get_prompt(),
                        }
                    } else {
                        self.active_command = Some(ActiveCommand::Polyline { points });
                        ParsedCommand::NeedMoreInput {
                            command: "polyline".to_string(),
                            prompt: self.get_prompt(),
                        }
                    }
                }
            }
        };

        Some(result)
    }

    fn parse_point(&self, token: &str) -> Option<Point2D> {
        let value = token.trim();
        if value.is_empty() {
            return None;
        }

        if let Some(relative) = value.strip_prefix('@') {
            let (dx, dy) = self.parse_xy(relative)?;
            let base = self.last_point.unwrap_or(Point2D::origin());
            return Some(Point2D::new(base.x + dx, base.y + dy));
        }

        let (x, y) = self.parse_xy(value)?;
        Some(Point2D::new(x, y))
    }

    fn parse_xy(&self, token: &str) -> Option<(f64, f64)> {
        let mut parts = token.split(',').map(str::trim);
        let x = self.parse_number(parts.next()?)?;
        let y = self.parse_number(parts.next()?)?;
        Some((x, y))
    }

    fn parse_number(&self, token: &str) -> Option<f64> {
        token.trim().parse::<f64>().ok().filter(|value| value.is_finite())
    }

    fn resolve_alias(command: &str) -> String {
        match command {
            "l" => "line",
            "c" => "circle",
            "a" => "arc",
            "rec" | "rect" => "rectangle",
            "pl" => "polyline",
            "z" => "zoom",
            "ze" => "zoomextents",
            "u" => "undo",
            "r" => "redo",
            "d" | "dist" => "distance",
            "sel" => "select",
            other => other,
        }
        .to_string()
    }
}

#[derive(Debug, Clone)]
pub enum ParsedCommand {
    Line {
        start: Point2D,
        end: Point2D,
        layer: Option<String>,
    },
    Circle {
        center: Point2D,
        radius: f64,
        layer: Option<String>,
    },
    Arc {
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        layer: Option<String>,
    },
    Rectangle {
        corner1: Point2D,
        corner2: Point2D,
        layer: Option<String>,
    },
    Polyline {
        points: Vec<Point2D>,
        closed: bool,
        layer: Option<String>,
    },
    Distance {
        start: Point2D,
        end: Point2D,
    },
    Select {
        point: Point2D,
    },
    Zoom {
        factor: f64,
    },
    Pan {
        dx: f64,
        dy: f64,
    },
    Fit,
    Regen,
    Undo,
    Redo,
    NeedMoreInput {
        command: String,
        prompt: String,
    },
    Unknown(String),
}

#[cfg(test)]
mod tests {
    use super::{CommandParser, ParsedCommand};

    #[test]
    fn line_interactive_flow_returns_need_more_then_line() {
        let mut parser = CommandParser::new();

        let step1 = parser.parse("line");
        assert!(matches!(step1, ParsedCommand::NeedMoreInput { .. }));

        let step2 = parser.parse("0,0");
        assert!(matches!(step2, ParsedCommand::NeedMoreInput { .. }));

        let step3 = parser.parse("10,20");
        assert!(matches!(step3, ParsedCommand::Line { .. }));
    }

    #[test]
    fn parse_arc_direct_supports_degree_input() {
        let mut parser = CommandParser::new();
        let parsed = parser.parse("arc 0,0 10 0 180");

        match parsed {
            ParsedCommand::Arc {
                radius,
                start_angle,
                end_angle,
                ..
            } => {
                assert_eq!(radius, 10.0);
                assert!((start_angle - 0.0).abs() < 1e-9);
                assert!((end_angle - std::f64::consts::PI).abs() < 1e-9);
            }
            other => panic!("unexpected parsed command: {other:?}"),
        }
    }

    #[test]
    fn parse_relative_coordinate_uses_last_point() {
        let mut parser = CommandParser::new();
        let _ = parser.parse("line");
        let _ = parser.parse("1,2");

        let command = parser.parse("@3,4");
        match command {
            ParsedCommand::Line { end, .. } => {
                assert_eq!(end.x, 4.0);
                assert_eq!(end.y, 6.0);
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }
}
