//! HyCAD Application Controller
//!
//! This crate provides the central application controller that handles
//! user actions, manages selection state, and coordinates commands.

mod app_controller;
mod document_command;
mod editing_commands;
mod error;
mod selection;
mod selection_geometry;
pub mod test_utils;

pub use app_controller::{AppController, UserAction};
pub use document_command::{
    DocumentCommand, DocumentCommandError, DocumentCommandManager, SerializableDocumentCommand,
};
pub use editing_commands::{CopyCommand, DeleteCommand, MoveCommand};
pub use error::ControllerError;
pub use selection::{SelectionMode, SelectionState};
pub use selection_geometry::{
    SelectionModifier, select_at_point, select_in_box, update_selection_at_point,
    update_selection_in_box,
};
