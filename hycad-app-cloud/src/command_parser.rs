use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct CommandParser;

impl CommandParser {
    pub fn new() -> Self {
        Self
    }

    pub fn is_command_in_progress(&self) -> bool {
        false
    }

    pub fn set_last_point(&self, _point: hycad_core_types::Point2D) {}

    pub fn get_prompt(&self) -> String {
        String::new()
    }

    pub fn current_layer(&self) -> String {
        "0".to_string()
    }

    pub fn set_current_layer(&self, _layer: String) {}

    pub fn cancel(&self) {}

    pub fn parse(&self, _input: &str) -> ParsedCommand {
        ParsedCommand::Unknown("Stub".to_string())
    }
}

pub enum ParsedCommand {
    Line {
        start: hycad_core_types::Point2D,
        end: hycad_core_types::Point2D,
        layer: Option<String>,
    },
    Circle {
        center: hycad_core_types::Point2D,
        radius: f64,
        layer: Option<String>,
    },
    Arc {
        center: hycad_core_types::Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        layer: Option<String>,
    },
    Rectangle {
        corner1: hycad_core_types::Point2D,
        corner2: hycad_core_types::Point2D,
        layer: Option<String>,
    },
    Polyline {
        points: Vec<hycad_core_types::Point2D>,
        closed: bool,
        layer: Option<String>,
    },
    Distance {
        start: hycad_core_types::Point2D,
        end: hycad_core_types::Point2D,
    },
    Select {
        point: hycad_core_types::Point2D,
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
