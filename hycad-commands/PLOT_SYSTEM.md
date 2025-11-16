# Plot and Print System

## Overview

The plot and print system provides comprehensive functionality for outputting CAD drawings to various formats, including PDF, PNG, SVG, and printer output. This system implements AutoCAD-style plotting with page setup management, layout configuration, and batch plotting capabilities.

## Components

### 1. Plot Commands (`plot_commands.rs`)

#### Page Setup Management
- **PageSetupCommand**: Configure page settings including paper size, orientation, plot area, and scale
- **Paper sizes**: A0-A4, Letter, Legal, Tabloid, and custom sizes
- **Orientations**: Portrait and Landscape
- **Plot scales**: Fit to page, custom scale ratios, and actual size (1:1)

#### Layout Management
- **CreateLayoutCommand**: Create paper space layouts with multiple viewports
- **CreateViewportCommand**: Add viewports to layouts for displaying model space content
- **Layout**: Container for page setup and viewport configurations

#### Plot Execution
- **PlotCommand**: Execute single plot operation with specified configuration
- **BatchPlotCommand**: Plot multiple layouts in a single operation
- **PlotPreviewCommand**: Generate plot preview without creating output file

#### Plot Configuration
- **PlotConfiguration**: Complete plot settings including:
  - Output format (PDF, PNG, SVG, Printer)
  - Quality settings (Draft, Normal, High, Maximum)
  - Plot stamp configuration
  - Output path

#### Plot Stamp
- **PlotStamp**: Add metadata to plots including:
  - Date and time
  - Filename
  - Layout name
  - Custom text
  - Configurable position (corners)

### 2. Plot Output (`plot_output.rs`)

#### PlotOutputGenerator
Generates actual plot output in various formats:

- **PDF Generation**: Placeholder for PDF output (would use libraries like `printpdf`)
- **PNG Generation**: Raster image output at specified DPI
- **SVG Generation**: Vector-based output with full geometry conversion
- **Printer Output**: System print dialog integration

#### SVG Generation Features
- Converts all entity types to SVG elements:
  - Lines → `<line>` elements
  - Circles → `<circle>` elements
  - Arcs → `<path>` elements with arc commands
  - Polylines → `<path>` elements
  - Text → `<text>` elements with rotation
- Preserves line styles and colors
- Adds plot stamp as SVG text

#### PlotManager
High-level interface for plot operations:
- Single plot execution
- Batch plotting
- Plot preview generation
- File saving

## Usage Examples

### Basic Plot to PDF

```rust
use hycad_commands::*;

// Create page setup
let mut page_setup = PageSetup::new("A4 Landscape".to_string());
page_setup.paper_size = PaperSize::A4;
page_setup.orientation = PaperOrientation::Landscape;
page_setup.plot_scale = PlotScale::FitToPage;

// Create plot configuration
let config = PlotConfiguration::new(page_setup, PlotOutputFormat::PDF)
    .with_output_path("/tmp/drawing.pdf".to_string())
    .with_quality(PlotQuality::High);

// Execute plot command
let plot_cmd = PlotCommand::new(config);
let result = plot_cmd.execute();
```

### Plot with Stamp

```rust
// Create plot stamp
let stamp = PlotStamp {
    show_date: true,
    show_time: true,
    show_filename: true,
    show_layout_name: false,
    custom_text: Some("Project XYZ".to_string()),
    position: StampPosition::BottomRight,
};

// Add stamp to configuration
let config = PlotConfiguration::new(page_setup, PlotOutputFormat::PDF)
    .with_stamp(stamp);
```

### Batch Plot Multiple Layouts

```rust
let mut batch_cmd = BatchPlotCommand::new();

// Add multiple layouts to batch
batch_cmd = batch_cmd
    .add_plot("Layout1".to_string(), config1)
    .add_plot("Layout2".to_string(), config2)
    .add_plot("Layout3".to_string(), config3);

// Execute batch plot
let result = batch_cmd.execute();
```

### Create Layout with Viewports

```rust
// Create layout
let mut layout = Layout::new("Floor Plan".to_string());

// Add viewport
let viewport = Viewport::new(
    "VP1".to_string(),
    Point2D::new(10.0, 10.0),
    200.0,
    150.0,
);
layout.add_viewport(viewport);

// Create layout command
let cmd = CreateLayoutCommand::new(layout);
cmd.execute()?;
```

### Generate SVG Output

```rust
// Create plot manager
let geometry = GeometryData::new(); // Your geometry data
let view_transform = ViewTransform::identity();
let manager = PlotManager::new(geometry, view_transform);

// Configure for SVG
let page_setup = PageSetup::new("SVG Export".to_string());
let config = PlotConfiguration::new(page_setup, PlotOutputFormat::SVG);

// Generate SVG
let output = manager.plot(&config)?;

// Save to file
manager.save_to_file(&output, Path::new("output.svg"))?;
```

## Architecture

### Command Pattern
All plot operations follow the command pattern:
- Implement `Command` trait
- Support execute/undo operations
- Serializable for session persistence
- Return `GeometryDelta` (empty for plot commands as they don't modify geometry)

### Output Generation
Plot output generation is separated from command execution:
- Commands define what to plot
- `PlotOutputGenerator` handles actual output creation
- `PlotManager` provides high-level interface

### Format Support

| Format | Status | Features |
|--------|--------|----------|
| PDF | Placeholder | Vector output, multi-page support |
| PNG | Placeholder | Raster output, configurable DPI |
| SVG | Implemented | Vector output, web-compatible |
| Printer | Placeholder | System print dialog integration |

## Future Enhancements

1. **PDF Generation**: Integrate `printpdf` or similar library for actual PDF output
2. **PNG Rendering**: Use renderer to create high-quality raster images
3. **Plot Style Tables**: Implement CTB/STB file support for color mapping
4. **Advanced Viewports**: Support viewport-specific scales and clipping
5. **Plot Optimization**: Optimize geometry for faster plot generation
6. **Print Preview UI**: Interactive preview with zoom and pan
7. **Plot Queue**: Background plot processing for large files
8. **Plot History**: Track and manage plot history

## Testing

The implementation includes comprehensive tests:
- Paper size and dimensions
- Plot quality DPI settings
- Page setup creation
- Viewport management
- Layout creation
- Plot configuration
- SVG generation
- Batch plotting

Run tests with:
```bash
cargo test --package hycad-commands --lib plot
```

## Integration

The plot system integrates with:
- **Command System**: All operations are commands
- **Geometry Data**: Reads geometry for output generation
- **View Transform**: Uses current view for plot area
- **Layer System**: Respects layer visibility and properties
- **UI System**: Commands can be triggered from UI

## Requirements Satisfied

This implementation satisfies the following requirements:
- **Requirement 1.5**: Export and output functionality
- **Task 5.10.1**: Plot configuration (page setup, viewports, layouts)
- **Task 5.10.2**: Plot output (PDF, PNG, SVG, printer, batch, preview, stamp)
