pub use hycad_core_types::*;

use std::io::Read;
use std::path::Path;

pub mod dxf_exporter;
pub mod dxf_parser;
pub mod error_recovery;
pub mod hatch_parser;
pub mod layer_manager;
pub mod lazy_block;
pub mod optimized_loader;
pub mod progress;
pub mod streaming;

pub use dxf_exporter::*;
pub use dxf_parser::*;
pub use error_recovery::*;
pub use hatch_parser::*;
pub use layer_manager::*;
pub use lazy_block::*;
pub use optimized_loader::*;
pub use progress::*;
pub use streaming::*;

/// File format enumeration for supported CAD formats
#[derive(Debug, Clone, PartialEq)]
pub enum FileFormat {
    Dxf,
    Dwg, // Future support
}

/// Parse error types for file parsing operations
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("DXF parsing error: {0}")]
    DxfError(#[from] dxf::DxfError),

    #[error("Unsupported file format")]
    UnsupportedFormat,

    #[error("Invalid entity data: {0}")]
    InvalidEntity(String),

    #[error("Layer parsing error: {0}")]
    LayerError(String),

    #[error("File too large: {size} bytes exceeds limit")]
    FileTooLarge { size: u64 },

    #[error("Malformed file: {reason}")]
    MalformedFile { reason: String },
}

impl Clone for ParseError {
    fn clone(&self) -> Self {
        match self {
            ParseError::Io(e) => ParseError::Io(std::io::Error::new(e.kind(), e.to_string())),
            ParseError::DxfError(_) => ParseError::DxfError(dxf::DxfError::UnexpectedEnumValue(0)),
            ParseError::UnsupportedFormat => ParseError::UnsupportedFormat,
            ParseError::InvalidEntity(s) => ParseError::InvalidEntity(s.clone()),
            ParseError::LayerError(s) => ParseError::LayerError(s.clone()),
            ParseError::FileTooLarge { size } => ParseError::FileTooLarge { size: *size },
            ParseError::MalformedFile { reason } => ParseError::MalformedFile {
                reason: reason.clone(),
            },
        }
    }
}

/// Internal-disambiguated alias to avoid tooling confusion with re-exported core ParseError.
pub type ParserParseError = ParseError;

/// Result type for parsing operations
pub type ParseResult<T> = Result<T, ParseError>;

/// Trait defining the interface for file parsers
pub trait FileParser: Send + Sync {
    /// Parse a file from a path
    fn parse_file(&self, path: &Path) -> ParseResult<GeometryData>;

    /// Parse from a reader stream
    fn parse_stream(&self, reader: Box<dyn Read + Send>) -> ParseResult<GeometryData>;

    /// Get supported file formats
    fn supported_formats(&self) -> Vec<FileFormat>;

    /// Check if a file format is supported
    fn supports_format(&self, format: &FileFormat) -> bool {
        self.supported_formats().contains(format)
    }
}

/// Configuration for parsing operations
#[derive(Debug, Clone)]
pub struct ParseConfig {
    /// Maximum file size in bytes (default: 100MB)
    pub max_file_size: u64,

    /// Maximum number of entities to parse (default: 1M)
    pub max_entities: usize,

    /// Whether to enable progressive loading
    pub progressive_loading: bool,

    /// Buffer size for streaming operations
    pub buffer_size: usize,

    /// Whether to recover from parsing errors
    pub error_recovery: bool,

    /// Whether to filter white text background rectangles (default: false)
    /// When true, white closed rectangles (typically used as text backgrounds) will be skipped
    pub filter_text_backgrounds: bool,
}

impl Default for ParseConfig {
    fn default() -> Self {
        Self {
            max_file_size: 100 * 1024 * 1024, // 100MB
            max_entities: 1_000_000,
            progressive_loading: true,
            buffer_size: 8192,
            error_recovery: true,
            filter_text_backgrounds: false, // Don't filter - let renderer handle color inversion
        }
    }
}
