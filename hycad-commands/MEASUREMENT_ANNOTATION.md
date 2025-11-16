# Measurement and Annotation Commands

This document describes the measurement and annotation commands implemented for the Hy-CAD system.

## Overview

The measurement and annotation system provides AutoCAD-style dimensioning, text annotation, and measurement tools for 2D CAD drawings.

## Dimension Commands

### Linear Dimension Command
Creates horizontal, vertical, or aligned dimensions between two points.

**Types:**
- `Horizontal`: Measures horizontal distance
- `Vertical`: Measures vertical distance
- `Aligned`: Measures direct distance along the line

**Usage:**
```rust
let cmd = LinearDimensionCommand::new(
    Point2D::new(0.0, 0.0),      // start point
    Point2D::new(100.0, 0.0),    // end point
    Point2D::new(50.0, 20.0),    // dimension line position
    LinearDimensionType::Horizontal,
    LineStyle::default(),
    "DIMENSIONS".to_string()
);
```

### Angular Dimension Command
Measures the angle between two lines defined by three points.

**Usage:**
```rust
let cmd = AngularDimensionCommand::new(
    Point2D::new(50.0, 50.0),    // vertex
    Point2D::new(100.0, 50.0),   // first point
    Point2D::new(50.0, 100.0),   // second point
    Point2D::new(70.0, 70.0),    // arc point for text
    LineStyle::default(),
    "DIMENSIONS".to_string()
);
```

### Radial Dimension Command
Creates radius or diameter dimensions for circles and arcs.

**Usage:**
```rust
let cmd = RadialDimensionCommand::new(
    Point2D::new(50.0, 50.0),    // center
    Point2D::new(75.0, 50.0),    // point on circle
    Point2D::new(80.0, 50.0),    // text position
    false,                        // false = radius, true = diameter
    LineStyle::default(),
    "DIMENSIONS".to_string()
);
```

### Arc Length Dimension Command
Measures the length of an arc segment.

**Usage:**
```rust
let cmd = ArcLengthDimensionCommand::new(
    Point2D::new(50.0, 50.0),    // center
    Point2D::new(75.0, 50.0),    // start point
    Point2D::new(50.0, 75.0),    // end point
    Point2D::new(70.0, 70.0),    // text position
    LineStyle::default(),
    "DIMENSIONS".to_string()
);
```

### Ordinate Dimension Command
Creates ordinate dimensions relative to a datum point.

**Usage:**
```rust
let cmd = OrdinateDimensionCommand::new(
    Point2D::new(100.0, 50.0),   // feature point
    Point2D::new(120.0, 50.0),   // leader endpoint
    true,                         // true = X ordinate, false = Y ordinate
    Point2D::new(0.0, 0.0),      // datum point
    LineStyle::default(),
    "DIMENSIONS".to_string()
);
```

## Text and Annotation Commands

### Single Line Text Command
Creates single-line text entities (similar to AutoCAD DTEXT).

**Usage:**
```rust
let cmd = SingleLineTextCommand::new(
    Point2D::new(10.0, 10.0),    // position
    "Hello CAD".to_string(),      // content
    5.0,                          // height
    0.0,                          // rotation (radians)
    Some(TextStyle::default()),   // text style
    LineStyle::default(),
    "TEXT".to_string()
);
```

### Multi-Line Text Command
Creates multi-line text with automatic line spacing (similar to AutoCAD MTEXT).

**Usage:**
```rust
let cmd = MultiLineTextCommand::new(
    Point2D::new(10.0, 10.0),    // position
    "Line 1\nLine 2\nLine 3".to_string(),  // content with newlines
    100.0,                        // width
    5.0,                          // height
    0.0,                          // rotation
    Some(TextStyle::default()),
    LineStyle::default(),
    "TEXT".to_string()
);
```

### Leader Command
Creates a leader line with optional arrow and text annotation.

**Usage:**
```rust
let vertices = vec![
    Point2D::new(50.0, 50.0),    // arrow point
    Point2D::new(70.0, 60.0),    // bend point
    Point2D::new(100.0, 60.0),   // text point
];

let cmd = LeaderCommand::new(
    vertices,
    "Note: Important detail".to_string(),
    3.0,                          // text height
    true,                         // has arrow
    Some(TextStyle::default()),
    LineStyle::default(),
    "ANNOTATIONS".to_string()
);
```

### Multi-Leader Command
Creates multiple leader lines pointing to a single text annotation.

**Usage:**
```rust
let leader_lines = vec![
    vec![Point2D::new(10.0, 10.0), Point2D::new(50.0, 50.0)],
    vec![Point2D::new(20.0, 10.0), Point2D::new(50.0, 50.0)],
    vec![Point2D::new(30.0, 10.0), Point2D::new(50.0, 50.0)],
];

let cmd = MultiLeaderCommand::new(
    leader_lines,
    "Common annotation".to_string(),
    Point2D::new(55.0, 50.0),    // text position
    3.0,                          // text height
    Some(TextStyle::default()),
    LineStyle::default(),
    "ANNOTATIONS".to_string()
);
```

## Measurement Commands

### Measure Distance Command
Measures the distance between two points and provides additional information.

**Usage:**
```rust
let cmd = MeasureDistanceCommand::new(
    Point2D::new(0.0, 0.0),
    Point2D::new(100.0, 50.0)
);

// After execution, get results:
if let Some(result) = cmd.get_result() {
    println!("Distance: {}", result.value);
    // Additional info includes: Delta X, Delta Y, Angle
}
```

### Measure Area Command
Calculates the area and perimeter of a closed polygon.

**Usage:**
```rust
let boundary = vec![
    Point2D::new(0.0, 0.0),
    Point2D::new(100.0, 0.0),
    Point2D::new(100.0, 50.0),
    Point2D::new(0.0, 50.0),
];

let cmd = MeasureAreaCommand::new(boundary);

// After execution, get results:
if let Some(result) = cmd.get_result() {
    println!("Area: {}", result.value);
    // Additional info includes: Perimeter, Vertices count
}
```

### Measure Angle Command
Measures the angle formed by three points.

**Usage:**
```rust
let cmd = MeasureAngleCommand::new(
    Point2D::new(0.0, 0.0),      // first point
    Point2D::new(50.0, 0.0),     // vertex
    Point2D::new(50.0, 50.0)     // second point
);

// After execution, get results:
if let Some(result) = cmd.get_result() {
    println!("Angle: {}°", result.value);
    // Additional info includes: Radians, Complementary, Supplementary
}
```

### List Properties Command
Lists detailed properties of a specific entity.

**Usage:**
```rust
let cmd = ListPropertiesCommand::new(entity_id);

// After execution, get properties:
if let Some(props) = cmd.get_properties() {
    println!("Entity Type: {}", props.entity_type);
    println!("Layer: {}", props.layer);
    println!("Color: {}", props.color);
    // Specific properties vary by entity type
}
```

## Dimension Style

The `DimensionStyle` struct allows customization of dimension appearance:

```rust
let style = DimensionStyle {
    name: "Architectural".to_string(),
    text_height: 3.0,
    arrow_size: 3.0,
    extension_line_offset: 1.0,
    extension_line_extension: 2.0,
    dimension_line_gap: 1.0,
    text_style: Some(TextStyle::default()),
};
```

## Integration

All commands implement the `Command` trait and can be:
- Executed to create geometry changes
- Undone to reverse changes
- Serialized for persistence
- Validated before execution

Example integration:
```rust
let mut cmd = LinearDimensionCommand::new(/* ... */);
let delta = cmd.execute()?;
geometry_data.apply_delta(&delta);

// Later, to undo:
let undo_delta = cmd.undo()?;
geometry_data.apply_delta(&undo_delta);
```

## Requirements Satisfied

This implementation satisfies the following requirements from the specification:

- **Requirement 3.1**: Drawing tools for creating CAD entities (dimensions, text, leaders)
- **Requirement 3.2**: Entity selection and property display (list properties command)
- **Requirement 3.5**: Real-time command execution with undo/redo support

All commands follow AutoCAD conventions and provide professional-grade CAD functionality.
