pub use hycad_core_types::*;

use thiserror::Error;

mod advanced_editing_commands;
mod block_commands;
mod block_manager;
mod boolean_operations;
mod command_manager;
mod command_trait;
mod coordinate_input;
mod dimension_commands;
mod display_commands;
mod drawing_commands;
mod editing_commands;
mod geometry_editing_commands;
mod grid_system;
mod layer_commands;
mod measurement_commands;
mod modification_commands;
mod plot_commands;
mod plot_output;
mod selection_commands;
mod selection_operations;
mod selection_system;
mod snap_system;
#[cfg(feature = "native-storage")]
pub mod storage_engine;
mod text_commands;
pub mod version_control;
mod view_commands;

pub use advanced_editing_commands::*;
pub use block_commands::*;
pub use block_manager::*;
pub use boolean_operations::*;
pub use command_manager::*;
pub use command_trait::*;
pub use coordinate_input::*;
pub use dimension_commands::*;
pub use display_commands::*;
pub use drawing_commands::*;
pub use editing_commands::*;
pub use geometry_editing_commands::*;
pub use grid_system::*;
pub use layer_commands::*;
pub use measurement_commands::*;
pub use modification_commands::*;
pub use plot_commands::*;
pub use plot_output::*;
pub use selection_commands::*;
pub use selection_operations::*;
pub use selection_system::*;
pub use snap_system::*;
pub use text_commands::*;
pub use view_commands::*;

#[derive(Debug, Error)]
pub enum CommandError {
    #[error("Command execution failed: {0}")]
    ExecutionFailed(String),

    #[error("Command undo failed: {0}")]
    UndoFailed(String),

    #[error("Invalid command parameters: {0}")]
    InvalidParameters(String),

    #[error("Command validation failed: {0}")]
    ValidationFailed(String),

    #[error("Undo not available for this command")]
    UndoNotAvailable,

    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
}

/// High-level command enum for WebAssembly interface
#[derive(Debug, Clone)]
pub enum WebCommand {
    DrawLine {
        start: Point2D,
        end: Point2D,
        style: LineStyle,
        layer: String,
    },
    DrawCircle {
        center: Point2D,
        radius: f64,
        style: LineStyle,
        layer: String,
    },
    DrawRectangle {
        corner1: Point2D,
        corner2: Point2D,
        style: LineStyle,
        layer: String,
    },
    DrawPolygon {
        center: Point2D,
        radius: f64,
        sides: u32,
        rotation: f64,
        style: LineStyle,
        layer: String,
    },
    DrawArc {
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        style: LineStyle,
        layer: String,
    },
    DrawEllipse {
        center: Point2D,
        major_axis: Point2D,
        minor_axis_ratio: f64,
        style: LineStyle,
        layer: String,
    },
    DrawSpline {
        control_points: Vec<Point2D>,
        degree: i32,
        closed: bool,
        style: LineStyle,
        layer: String,
    },
    DrawPoint {
        position: Point2D,
        style: LineStyle,
        layer: String,
    },
    DrawMultiplePoints {
        positions: Vec<Point2D>,
        style: LineStyle,
        layer: String,
    },
    DrawConstructionLine {
        position: Point2D,
        direction: Point2D,
        style: LineStyle,
        layer: String,
    },
    DrawRay {
        start: Point2D,
        direction: Point2D,
        style: LineStyle,
        layer: String,
    },
    DrawHatch {
        boundary_paths: Vec<Vec<Point2D>>,
        pattern_name: String,
        solid: bool,
        style: LineStyle,
        layer: String,
    },
    Move {
        entity_ids: Vec<EntityId>,
        offset: Point2D,
    },
    Delete {
        entity_ids: Vec<EntityId>,
    },
    Zoom {
        factor: f64,
        center_x: f64,
        center_y: f64,
    },
    Pan {
        dx: f64,
        dy: f64,
    },
}

impl WebCommand {
    /// Convert to a boxed command trait object
    pub fn to_command_trait(&self) -> Box<dyn Command> {
        match self {
            WebCommand::DrawLine {
                start,
                end,
                style,
                layer,
            } => Box::new(DrawLineCommand::new(
                *start,
                *end,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawCircle {
                center,
                radius,
                style,
                layer,
            } => Box::new(DrawCircleCommand::new(
                *center,
                *radius,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawRectangle {
                corner1,
                corner2,
                style,
                layer,
            } => Box::new(DrawRectangleCommand::new(
                *corner1,
                *corner2,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawPolygon {
                center,
                radius,
                sides,
                rotation,
                style,
                layer,
            } => Box::new(DrawPolygonCommand::new(
                *center,
                *radius,
                *sides,
                *rotation,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawArc {
                center,
                radius,
                start_angle,
                end_angle,
                style,
                layer,
            } => Box::new(DrawArcCommand::new(
                *center,
                *radius,
                *start_angle,
                *end_angle,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawEllipse {
                center,
                major_axis,
                minor_axis_ratio,
                style,
                layer,
            } => Box::new(DrawEllipseCommand::new(
                *center,
                *major_axis,
                *minor_axis_ratio,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawSpline {
                control_points,
                degree,
                closed,
                style,
                layer,
            } => Box::new(DrawSplineCommand::new(
                control_points.clone(),
                *degree,
                *closed,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawPoint {
                position,
                style,
                layer,
            } => Box::new(DrawPointCommand::new(
                *position,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawMultiplePoints {
                positions,
                style,
                layer,
            } => Box::new(DrawMultiplePointsCommand::new(
                positions.clone(),
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawConstructionLine {
                position,
                direction,
                style,
                layer,
            } => Box::new(DrawConstructionLineCommand::new(
                *position,
                *direction,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawRay {
                start,
                direction,
                style,
                layer,
            } => Box::new(DrawRayCommand::new(
                *start,
                *direction,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::DrawHatch {
                boundary_paths,
                pattern_name,
                solid,
                style,
                layer,
            } => Box::new(DrawHatchCommand::new(
                boundary_paths.clone(),
                pattern_name.clone(),
                *solid,
                style.clone(),
                layer.clone(),
            )),
            WebCommand::Move { entity_ids, offset } => {
                Box::new(MoveCommand::new(entity_ids.clone(), *offset))
            }
            WebCommand::Delete { entity_ids } => Box::new(DeleteCommand::new(entity_ids.clone())),
            _ => {
                // For view commands, we'll need to handle them differently
                // For now, return a no-op command
                Box::new(DrawLineCommand::new(
                    Point2D::origin(),
                    Point2D::origin(),
                    LineStyle::default(),
                    "temp".to_string(),
                ))
            }
        }
    }
}
