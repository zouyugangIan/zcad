//! HyCAD Document Model
//!
//! This crate provides the unified document model for HyCAD,
//! serving as the single source of truth for all CAD data.

mod document;
mod error;
mod event;

pub use document::Document;
pub use error::DocumentError;
pub use event::{DocumentEvent, DocumentListener};
