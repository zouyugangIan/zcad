# Advanced Editing Commands

This document describes the advanced editing commands implemented in the Hy-CAD system. These commands provide sophisticated geometry manipulation capabilities similar to AutoCAD's advanced editing tools.

## Overview

The advanced editing commands extend the basic editing capabilities with more complex operations:

- **Stretch**: Selectively move vertices within a selection window
- **Lengthen**: Change the length of lines and arcs
- **Explode**: Break complex entities into simple components
- **Pedit**: Edit polyline vertices interactively
- **Splineedit**: Edit spline control points and properties

## Commands

### 1. Stretch Command

Moves vertices that fall within a selection window while keeping other vertices fixed. This is useful for modifying geometry while maintaining connections.

**Usage:**
```rust
let selection_window = (Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0));
let displacement = Point2D::new(5.0, 5.0);

let cmd = StretchCommand::new(entity_ids, selection_window, displacement)
    .with_original_entities(entities);
```

**Behavior:**
- Only vertices inside the selection window are moved
- Vertices outside the window remain fixed
- Works with lines, polylines, circles, arcs, ellipses, splines, and other entities
- Maintains entity connectivity

**Example:**
```
Original line: (0,0) to (20,0)
Selection window: (15,−5) to (25,5)
Displacement: (0,10)
Result: (0,0) to (20,10) - only the end point moves
```

### 2. Lengthen Command

Changes the length of lines and arcs using various modes.

**Length Modes:**
- `Total`: Set absolute length
- `Delta`: Add/subtract from current length
- `Percent`: Set length as percentage of current
- `Dynamic`: Extend to a specific point

**Usage:**
```rust
// Set absolute length to 20 units
let cmd = LengthenCommand::new(entity_id, LengthMode::Total, 20.0)
    .with_original_entity(entity);

// Add 5 units to current length
let cmd = LengthenCommand::new(entity_id, LengthMode::Delta, 5.0)
    .with_original_entity(entity);

// Set to 150% of current length
let cmd = LengthenCommand::new(entity_id, LengthMode::Percent, 150.0)
    .with_original_entity(entity);
```

**Supported Entities:**
- Lines: Extends from the end point
- Arcs: Extends the arc angle

**Validation:**
- Total and Dynamic modes require positive values
- Percent mode requires positive percentage
- Delta mode accepts negative values (shortening)

### 3. Explode Command

Breaks complex entities into their simple components.

**Usage:**
```rust
let cmd = ExplodeCommand::new(entity_ids)
    .with_original_entities(entities);
```

**Behavior:**
- **Polylines**: Exploded into individual line segments
- **Rectangles**: Exploded into 4 separate lines
- **Hatches**: Exploded into boundary polylines
- **Block Inserts**: Exploded into constituent entities (with placeholder)
- **Simple entities** (lines, circles, arcs): Cannot be exploded further

**Example:**
```
Polyline with 4 vertices → 3 line segments
Rectangle → 4 line segments
Hatch with 2 boundaries → 2 polylines
```

### 4. Pedit Command (Polyline Edit)

Provides interactive editing of polyline vertices.

**Operations:**
- `AddVertex`: Insert a new vertex at specified index
- `RemoveVertex`: Delete a vertex at specified index
- `MoveVertex`: Relocate a vertex to new position
- `ToggleClosed`: Open or close the polyline
- `Join`: Combine with another polyline
- `FitSpline`: Convert to spline curve
- `Decurve`: Straighten all segments

**Usage:**
```rust
// Add vertex at index 2
let operation = PolylineEditOperation::AddVertex {
    index: 2,
    point: Point2D::new(5.0, 5.0),
};
let cmd = PeditCommand::new(entity_id, operation)
    .with_original_entity(entity);

// Move vertex 1 to new position
let operation = PolylineEditOperation::MoveVertex {
    index: 1,
    new_position: Point2D::new(10.0, 10.0),
};

// Toggle closed state
let operation = PolylineEditOperation::ToggleClosed;
```

**Validation:**
- Minimum 2 vertices required for polylines
- Index must be within valid range
- Cannot remove vertices if it would leave fewer than 2

### 5. Splineedit Command

Provides comprehensive spline editing capabilities.

**Operations:**
- `AddControlPoint`: Insert control point at index
- `RemoveControlPoint`: Delete control point at index
- `MoveControlPoint`: Relocate control point
- `ChangeDegree`: Modify spline degree (1-10)
- `ToggleClosed`: Open or close the spline
- `Reverse`: Reverse spline direction
- `Refine`: Add intermediate control points

**Usage:**
```rust
// Add control point
let operation = SplineEditOperation::AddControlPoint {
    index: 2,
    point: Point2D::new(7.5, 5.0),
};
let cmd = SplineeditCommand::new(entity_id, operation)
    .with_original_entity(entity);

// Change degree
let operation = SplineEditOperation::ChangeDegree { new_degree: 2 };

// Refine with 2 intermediate points per segment
let operation = SplineEditOperation::Refine { segments: 2 };

// Reverse direction
let operation = SplineEditOperation::Reverse;
```

**Knot Vector Management:**
- Automatically recalculates knot vectors when control points change
- Uses clamped knot vectors for open splines
- Uses uniform knot vectors for closed splines
- Maintains proper knot vector size: n + p + 1 (n=control points, p=degree)

**Validation:**
- Degree must be between 1 and 10
- Degree cannot exceed (number of control points - 1)
- Minimum control points: 2 for open, 3 for closed splines
- Index must be within valid range

## Implementation Details

### Command Pattern

All advanced editing commands implement the `Command` trait:

```rust
pub trait Command {
    fn execute(&self) -> Result<GeometryDelta, CommandError>;
    fn undo(&self) -> Result<GeometryDelta, CommandError>;
    fn description(&self) -> String;
    fn command_type(&self) -> &'static str;
    fn serialize(&self) -> Result<String, CommandError>;
    fn validate(&self) -> Result<(), CommandError>;
    fn as_any(&self) -> &dyn Any;
}
```

### Geometry Delta

Commands return a `GeometryDelta` that describes changes:
- `added`: New entities created
- `modified`: Entities that were changed
- `removed`: Entities that were deleted

### Undo/Redo Support

All commands store original entity state for undo:
- `with_original_entities()`: Stores entities before modification
- `with_original_entity()`: Stores single entity before modification
- `undo()`: Restores original state

### Serialization

Commands can be serialized to JSON for:
- Session persistence
- Command history storage
- Network transmission
- Macro recording

## Testing

Comprehensive test coverage includes:
- Basic functionality tests for each command
- Validation tests for error conditions
- Edge case handling
- Undo/redo verification

Run tests:
```bash
cargo test --package hycad-commands advanced_editing_commands
```

## Future Enhancements

Potential improvements:
1. **Stretch**: Add angle constraints and base point options
2. **Lengthen**: Support for polylines and splines
3. **Explode**: Full block definition expansion
4. **Pedit**: Spline fitting with tolerance control
5. **Splineedit**: Weight editing for NURBS curves
6. **Performance**: Optimize for large polylines/splines
7. **UI Integration**: Interactive grip editing

## References

- AutoCAD Command Reference
- NURBS Curve Theory
- B-spline Mathematics
- CAD Geometry Algorithms
