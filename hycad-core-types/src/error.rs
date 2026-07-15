use thiserror::Error;

/// Main error type for the Hy-CAD system
#[derive(Debug, Error)]
pub enum CadError {
    #[error("Rendering error: {0}")]
    Render(#[from] RenderError),

    #[error("Parse error: {0}")]
    Parse(#[from] ParseError),

    #[error("Command error: {0}")]
    Command(#[from] CommandError),

    #[error("Plugin error: {0}")]
    Plugin(#[from] PluginError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

/// Rendering-specific errors
#[derive(Debug, Error)]
pub enum RenderError {
    #[error("Failed to initialize WGPU device")]
    DeviceInitialization,

    #[error("Failed to create render pipeline: {0}")]
    PipelineCreation(String),

    #[error("Buffer creation failed: {0}")]
    BufferCreation(String),

    #[error("Shader compilation failed: {0}")]
    ShaderCompilation(String),

    #[error("Surface configuration failed")]
    SurfaceConfiguration,

    #[error("Render pass failed: {0}")]
    RenderPass(String),
}

/// File parsing errors
#[derive(Debug, Error)]
pub enum ParseError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("DXF parsing error: {0}")]
    DxfError(String),

    #[error("Unsupported file format: {0}")]
    UnsupportedFormat(String),

    #[error("Invalid file structure: {0}")]
    InvalidStructure(String),

    #[error("Missing required data: {0}")]
    MissingData(String),

    #[error("Invalid geometry data: {0}")]
    InvalidGeometry(String),

    #[error("Invalid entity data: {0}")]
    InvalidEntity(String),

    #[error("Layer parsing error: {0}")]
    LayerError(String),

    #[error("File too large: {size} bytes (max: {max} bytes)")]
    FileTooLarge { size: u64, max: u64 },

    #[error("Corrupted file data at position {position}")]
    CorruptedData { position: u64 },

    #[error("Malformed file: {reason}")]
    MalformedFile { reason: String },
}

impl Clone for ParseError {
    fn clone(&self) -> Self {
        match self {
            Self::Io(error) => Self::Io(std::io::Error::new(error.kind(), error.to_string())),
            Self::DxfError(message) => Self::DxfError(message.clone()),
            Self::UnsupportedFormat(format) => Self::UnsupportedFormat(format.clone()),
            Self::InvalidStructure(message) => Self::InvalidStructure(message.clone()),
            Self::MissingData(message) => Self::MissingData(message.clone()),
            Self::InvalidGeometry(message) => Self::InvalidGeometry(message.clone()),
            Self::InvalidEntity(message) => Self::InvalidEntity(message.clone()),
            Self::LayerError(message) => Self::LayerError(message.clone()),
            Self::FileTooLarge { size, max } => Self::FileTooLarge {
                size: *size,
                max: *max,
            },
            Self::CorruptedData { position } => Self::CorruptedData {
                position: *position,
            },
            Self::MalformedFile { reason } => Self::MalformedFile {
                reason: reason.clone(),
            },
        }
    }
}

/// Command execution errors
#[derive(Debug, Error)]
pub enum CommandError {
    #[error("Invalid command parameters: {0}")]
    InvalidParameters(String),

    #[error("Command execution failed: {0}")]
    ExecutionFailed(String),

    #[error("Undo operation failed: {0}")]
    UndoFailed(String),

    #[error("Command not found: {0}")]
    CommandNotFound(String),

    #[error("Command history is empty")]
    EmptyHistory,

    #[error("Cannot undo: at beginning of history")]
    CannotUndo,

    #[error("Cannot redo: at end of history")]
    CannotRedo,
}

/// Plugin system errors
#[derive(Debug, Error)]
pub enum PluginError {
    #[error("Plugin not found: {0}")]
    PluginNotFound(String),

    #[error("Plugin initialization failed: {0}")]
    InitializationFailed(String),

    #[error("Plugin communication error: {0}")]
    CommunicationError(String),

    #[error("Plugin API version mismatch: expected {expected}, got {actual}")]
    VersionMismatch { expected: String, actual: String },

    #[error("Plugin loading failed: {0}")]
    LoadingFailed(String),

    #[error("Plugin already loaded: {0}")]
    AlreadyLoaded(String),
}

/// Result type alias for CAD operations
pub type CadResult<T> = Result<T, CadError>;

/// Result type alias for rendering operations
pub type RenderResult<T> = Result<T, RenderError>;

/// Result type alias for parsing operations
pub type ParseResult<T> = Result<T, ParseError>;

/// Result type alias for command operations
pub type CommandResult<T> = Result<T, CommandError>;

/// Result type alias for plugin operations
pub type PluginResult<T> = Result<T, PluginError>;
