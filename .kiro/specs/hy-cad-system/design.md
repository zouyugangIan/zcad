# Hy-CAD System Design Document

## Overview

Hy-CAD is a hybrid-architecture CAD solution built with Rust, featuring both cloud-based and desktop applications. The system employs a modular Cargo workspace architecture with WGPU-based rendering, enabling high-performance CAD operations across platforms. The design prioritizes cloud-first development while maintaining extensibility for desktop features and plugin systems.

## Architecture

### High-Level Architecture

```mermaid
graph TB
    subgraph "Hy-CAD Workspace"
        subgraph "Applications"
            CloudApp[hycad-app-cloud<br/>WebAssembly]
            DesktopApp[hycad-app-desktop<br/>Native Binary]
        end
        
        subgraph "Core Libraries"
            CoreTypes[hycad-core-types<br/>Data Structures]
            Renderer[hycad-core<br/>WGPU Renderer]
            UI[hycad-ui-egui<br/>UI Components]
            Parser[hycad-parser<br/>DXF/DWG Parser]
            Commands[hycad-commands<br/>CAD Operations]
        end
        
        subgraph "Plugin System"
            PluginAPI[hycad-plugin-api<br/>Plugin Interface]
            Designer[hycad-plugin-designer<br/>Parametric Design]
        end
    end
    
    CloudApp --> Renderer
    CloudApp --> UI
    DesktopApp --> Renderer
    DesktopApp --> UI
    DesktopApp --> PluginAPI
    
    Renderer --> CoreTypes
    UI --> CoreTypes
    Parser --> CoreTypes
    Commands --> CoreTypes
    
    PluginAPI --> CoreTypes
    Designer --> PluginAPI
```

### Cargo Workspace Structure

```
hy-cad/
├── Cargo.toml                    # Workspace configuration
├── hycad-core-types/            # Shared data structures
│   └── src/lib.rs
├── hycad-core/                  # Rendering engine
│   ├── src/lib.rs
│   └── src/main.rs              # Standalone renderer
├── hycad-ui-egui/              # UI components
│   └── src/lib.rs
├── hycad-parser/               # File format parsers
│   ├── src/lib.rs
│   └── src/main.rs             # Standalone parser
├── hycad-commands/             # CAD command system
│   └── src/lib.rs
├── hycad-plugin-api/           # Plugin interface
│   └── src/lib.rs
├── hycad-plugin-designer/      # Parametric design plugin
│   ├── src/lib.rs
│   └── src/main.rs             # Standalone designer
├── hycad-app-cloud/            # Web application
│   └── src/lib.rs
└── hycad-app-desktop/          # Desktop application
    └── src/main.rs
```

## Components and Interfaces

### Core Data Types (hycad-core-types)

**Purpose**: Defines shared data structures used across all modules.

**Key Types**:
```rust
pub struct GeometryData {
    pub entities: Vec<Entity>,
    pub layers: HashMap<String, Layer>,
    pub bounds: BoundingBox,
}

pub enum Entity {
    Line { start: Point2D, end: Point2D, style: LineStyle },
    Circle { center: Point2D, radius: f64, style: LineStyle },
    Arc { center: Point2D, radius: f64, start_angle: f64, end_angle: f64, style: LineStyle },
}

pub struct GeometryDelta {
    pub added: Vec<Entity>,
    pub modified: Vec<(EntityId, Entity)>,
    pub removed: Vec<EntityId>,
}
```

### Rendering Core (hycad-core)

**Purpose**: High-performance WGPU-based rendering engine for CAD geometry.

**Key Components**:
- **Renderer**: Main rendering pipeline using WGPU
- **Scene Manager**: Manages geometry data and view state
- **Performance Optimizations**: Batching, culling, and LOD systems

**Interface**:
```rust
pub struct CadRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    scene: Scene,
}

impl CadRenderer {
    pub fn new(surface: &wgpu::Surface) -> Self;
    pub fn update_geometry(&mut self, delta: GeometryDelta);
    pub fn render(&mut self, view: &ViewTransform) -> Result<(), RenderError>;
    pub fn set_viewport(&mut self, width: u32, height: u32);
}
```

### UI Layer (hycad-ui-egui)

**Purpose**: Provides CAD-specific UI components using egui framework.

**Key Components**:
- **Toolbar**: Drawing and editing tools
- **Layer Panel**: Layer visibility and management
- **Property Panel**: Entity properties and editing
- **File Operations**: Open, save, export dialogs

**Interface**:
```rust
pub struct CadUI {
    pub toolbar: Toolbar,
    pub layer_panel: LayerPanel,
    pub property_panel: PropertyPanel,
}

impl CadUI {
    pub fn show(&mut self, ctx: &egui::Context, app_state: &mut AppState);
    pub fn handle_events(&mut self, events: &[UIEvent]) -> Vec<Command>;
}
```

### File Parser (hycad-parser)

**Purpose**: Handles parsing of CAD file formats, primarily DXF.

**Key Features**:
- Streaming parser for large files
- Error recovery and validation
- Incremental loading for performance

**Interface**:
```rust
pub trait FileParser {
    fn parse_file(&self, path: &Path) -> Result<GeometryData, ParseError>;
    fn parse_stream(&self, reader: impl Read) -> Result<GeometryData, ParseError>;
    fn supported_formats(&self) -> Vec<FileFormat>;
}

pub struct DxfParser;
impl FileParser for DxfParser { /* ... */ }
```

### Command System (hycad-commands)

**Purpose**: Implements CAD operations with undo/redo support.

**Key Components**:
- **Command Pattern**: All operations as reversible commands
- **Command History**: Undo/redo stack management
- **Command Execution**: Async command processing

**Interface**:
```rust
pub trait Command: Send + Sync {
    fn execute(&self, scene: &mut Scene) -> Result<GeometryDelta, CommandError>;
    fn undo(&self, scene: &mut Scene) -> Result<GeometryDelta, CommandError>;
    fn description(&self) -> String;
}

pub struct CommandManager {
    history: Vec<Box<dyn Command>>,
    current_index: usize,
}
```

### Plugin System (hycad-plugin-api)

**Purpose**: Defines the interface for extending CAD functionality through plugins.

**Key Components**:
- **Plugin Trait**: Standard interface for all plugins
- **Communication Channel**: Message passing between plugin and host
- **Plugin Lifecycle**: Loading, initialization, and cleanup

**Interface**:
```rust
pub type AppHandle = std::sync::mpsc::Sender<GeometryDelta>;

pub trait Plugin: Send + Sync {
    fn name(&self) -> &'static str;
    fn initialize(&mut self, app_handle: AppHandle);
    fn show_ui(&self);
    fn shutdown(&self);
}

pub struct PluginManager {
    plugins: HashMap<String, Box<dyn Plugin>>,
    app_handle: AppHandle,
}
```

### Parametric Designer Plugin (hycad-plugin-designer)

**Purpose**: Generates building designs from architectural parameters.

**Key Features**:
- Independent UI using Iced framework
- Parametric building generation algorithms
- Integration with main CAD application via plugin API

**Interface**:
```rust
pub struct DesignerPlugin {
    app_handle: Option<AppHandle>,
    ui_handle: Option<iced::Application>,
}

pub struct HouseParams {
    pub width: f64,
    pub length: f64,
    pub height: f64,
    pub room_count: u32,
    pub style: ArchitecturalStyle,
}
```

## Data Models

### Geometry Representation

The system uses a hierarchical geometry model optimized for CAD operations:

```rust
pub struct Scene {
    pub entities: EntityCollection,
    pub layers: LayerManager,
    pub view: ViewState,
    pub selection: SelectionSet,
}

pub struct EntityCollection {
    entities: Vec<Entity>,
    spatial_index: RTree<EntityId>,
    entity_map: HashMap<EntityId, usize>,
}
```

### Performance Optimizations

1. **Spatial Indexing**: R-tree for efficient spatial queries
2. **Geometry Batching**: Group similar entities for GPU rendering
3. **Level of Detail**: Simplify geometry based on zoom level
4. **Incremental Updates**: Only re-render changed regions

## Error Handling

### Error Types

```rust
#[derive(Debug, thiserror::Error)]
pub enum CadError {
    #[error("Rendering error: {0}")]
    Render(#[from] RenderError),
    
    #[error("Parse error: {0}")]
    Parse(#[from] ParseError),
    
    #[error("Command error: {0}")]
    Command(#[from] CommandError),
    
    #[error("Plugin error: {0}")]
    Plugin(#[from] PluginError),
}
```

### Error Recovery Strategy

1. **Graceful Degradation**: Continue operation with reduced functionality
2. **User Notification**: Clear error messages with suggested actions
3. **Logging**: Comprehensive error logging for debugging
4. **Fallback Rendering**: Software rendering if GPU fails

## Testing Strategy

### Unit Testing

- **Core Types**: Data structure validation and serialization
- **Renderer**: Mock GPU testing with validation layers
- **Parser**: Test files with known geometry
- **Commands**: Command execution and undo/redo verification

### Integration Testing

- **End-to-End Workflows**: File load → render → edit → save
- **Plugin Integration**: Plugin loading and communication
- **Cross-Platform**: Web and desktop application testing

### Performance Testing

- **Large File Handling**: Test with files up to 100MB
- **Rendering Performance**: 60 FPS target with complex scenes
- **Memory Usage**: Monitor memory consumption during operations

### Testing Infrastructure

```rust
// Example test structure
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_dxf_parsing() {
        let parser = DxfParser::new();
        let geometry = parser.parse_file("test_files/sample.dxf").unwrap();
        assert_eq!(geometry.entities.len(), 1000);
    }
    
    #[tokio::test]
    async fn test_rendering_pipeline() {
        let mut renderer = create_test_renderer().await;
        let geometry = create_test_geometry();
        renderer.update_geometry(geometry);
        let result = renderer.render(&ViewTransform::identity());
        assert!(result.is_ok());
    }
}
```

## Deployment Architecture

### Cloud Deployment (WebAssembly)

1. **Build Process**: `wasm-pack` for WebAssembly compilation
2. **Bundle Size**: Optimize for <5MB initial load
3. **Progressive Loading**: Stream additional features as needed
4. **Browser Compatibility**: Support Chrome, Firefox, Safari, Edge

### Desktop Deployment

1. **Native Compilation**: Platform-specific binaries
2. **Plugin Loading**: Dynamic library loading for plugins
3. **Auto-Updates**: Integrated update mechanism
4. **System Integration**: File associations and context menus

## Security Considerations

1. **File Parsing**: Sandboxed parsing to prevent malicious files
2. **Plugin Security**: Plugin isolation and permission system
3. **Web Security**: CSP headers and WASM security best practices
4. **Data Protection**: Secure handling of user CAD files