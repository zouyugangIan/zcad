# Precision Input and Snap Systems

This document describes the precision input and snap systems implemented for the Hy-CAD system, providing AutoCAD-like precision drawing capabilities.

## Overview

The precision input and snap systems enable users to:
- Snap to specific points on entities (endpoints, midpoints, centers, etc.)
- Input coordinates in multiple formats (absolute, relative, polar)
- Constrain drawing to orthogonal or polar angles
- Display and snap to a grid system

## Components

### 1. Object Snap (OSNAP) System

**File**: `snap_system.rs`

The OSNAP system provides intelligent snapping to geometric features on entities.

#### Supported Snap Modes

- **Endpoint**: Snap to endpoints of lines, arcs, polylines, splines, and rays
- **Midpoint**: Snap to midpoint of lines, arcs, and polyline segments
- **Center**: Snap to center of circles, arcs, and ellipses
- **Intersection**: Find intersection points between entities (line-line, line-circle, circle-circle)
- **Perpendicular**: Snap to perpendicular point on lines and circles
- **Tangent**: Snap to tangent points on circles and arcs
- **Nearest**: Snap to nearest point on any entity
- **Node**: Snap to point entities

#### Key Features

- **Aperture-based snapping**: Configurable snap tolerance
- **Priority-based selection**: Closest snap point wins
- **Multi-entity intersection**: Finds intersection points between two entities
- **Geometric algorithms**: Precise mathematical calculations for all snap types

#### Usage Example

```rust
use hycad_commands::{OSnapSystem, OSnapMode, Point2D};

let mut osnap = OSnapSystem::new();
osnap.set_active_modes(vec![
    OSnapMode::Endpoint,
    OSnapMode::Midpoint,
    OSnapMode::Center,
]);

// Find snap point near cursor
let cursor = Point2D::new(10.5, 20.3);
if let Some(snap) = osnap.find_snap_point(cursor, &entities, scale) {
    println!("Snapped to {:?} at ({}, {})", snap.mode, snap.point.x, snap.point.y);
}
```

### 2. Coordinate Input System

**File**: `coordinate_input.rs`

The coordinate input system provides multiple ways to specify points precisely.

#### Input Formats

1. **Absolute Coordinates** (`X,Y`)
   - Direct world coordinates
   - Example: `10.5,20.3`

2. **Relative Coordinates** (`@X,Y`)
   - Offset from last point
   - Example: `@5,10` (5 units right, 10 units up from last point)

3. **Polar Coordinates** (`distance<angle`)
   - Distance and angle from last point
   - Example: `10<45` (10 units at 45 degrees)

#### Ortho Mode

Constrains cursor movement to horizontal or vertical directions:
- Automatically snaps to nearest axis (X or Y)
- Toggle with `F8` key (typical CAD convention)
- Useful for drawing perpendicular lines

#### Polar Tracking

Snaps cursor to predefined angles:
- Default angles: 0°, 45°, 90°, 135°, 180°, 225°, 270°, 315°
- Configurable angle increments
- Adjustable snap tolerance
- Visual feedback when near tracking angle

#### Dynamic Input

On-screen coordinate display showing:
- Current cursor position
- Relative offset from base point
- Polar distance and angle
- Real-time updates as cursor moves

#### Usage Example

```rust
use hycad_commands::{CoordinateInput, Point2D};

let mut coord_input = CoordinateInput::new();

// Parse absolute coordinate
let point = coord_input.parse("10,20", None).unwrap();

// Parse relative coordinate
let base = Point2D::new(5.0, 10.0);
let point = coord_input.parse("@3,4", Some(base)).unwrap();
// Result: (8, 14)

// Parse polar coordinate
let point = coord_input.parse("10<45", Some(base)).unwrap();
// Result: 10 units at 45° from base

// Enable ortho mode
coord_input.set_ortho(true);
let constrained = coord_input.apply_ortho(cursor, base);

// Apply polar tracking
let tracked = coord_input.apply_polar_tracking(cursor, base);
```

### 3. Grid System

**File**: `grid_system.rs`

The grid system provides visual reference and snap-to-grid functionality.

#### Grid Display

- **Rectangular Grid**: Standard orthogonal grid
- **Isometric Grid**: 30°-90°-150° grid for isometric drawings
- **Adaptive Spacing**: Automatically adjusts grid density based on zoom level
- **Major/Minor Lines**: Visual hierarchy with different line weights
- **Customizable Colors**: Separate colors for major and minor grid lines

#### Grid Snap

- **Snap to Grid**: Automatically snap points to grid intersections
- **Independent X/Y Spacing**: Different spacing in each direction
- **Toggle On/Off**: Enable/disable without changing settings
- **Tolerance-based**: Check if point is near grid intersection

#### Adaptive Grid

The grid automatically adjusts its spacing based on zoom level:
- At high zoom (zoomed in), grid spacing increases to avoid clutter
- At low zoom (zoomed out), grid spacing decreases to maintain visibility
- Target: ~50 pixels between grid lines for optimal visibility
- Multipliers: 1, 2, 5, 10, 20, 50, 100, etc.

#### Usage Example

```rust
use hycad_commands::{GridSystem, GridMode, Point2D};

let mut grid = GridSystem::new(1.0); // 1 unit spacing

// Enable grid snap
grid.snap.enabled = true;

// Snap a point to grid
let point = Point2D::new(1.3, 2.7);
let snapped = grid.snap_point(point);
// Result: (1.0, 3.0)

// Set isometric mode
grid.set_mode(GridMode::Isometric);

// Get grid lines for rendering
let lines = grid.get_grid_lines(-10.0, 10.0, -10.0, 10.0, 1.0);
for line in lines {
    // Render line from line.start to line.end
    // Use different color if line.is_major
}

// Toggle grid visibility
grid.toggle_display();

// Toggle grid snap
grid.toggle_snap();
```

## Integration

These systems are designed to work together:

1. **OSNAP + Coordinate Input**: When OSNAP finds a snap point, it can be used as input for commands
2. **Grid Snap + OSNAP**: Grid snap has lower priority than OSNAP
3. **Ortho + Polar Tracking**: Ortho mode takes precedence when both are enabled
4. **Dynamic Input + All Systems**: Shows real-time feedback for all constraint modes

## Typical Workflow

1. User starts a drawing command (e.g., LINE)
2. System prompts for first point
3. User moves cursor near entity endpoint
4. OSNAP highlights the endpoint (visual feedback)
5. User clicks, point is snapped to exact endpoint
6. System prompts for second point
7. User enables ortho mode (F8)
8. Cursor is constrained to horizontal/vertical
9. User types "10" and presses Enter
10. Line is drawn 10 units in constrained direction

## Performance Considerations

- **OSNAP**: O(n) where n is number of visible entities
  - Optimized with spatial indexing in full implementation
  - Aperture limits search area
  
- **Grid Generation**: O(w*h) where w,h are viewport dimensions
  - Adaptive spacing reduces line count at extreme zooms
  - Lines generated only for visible area
  
- **Coordinate Parsing**: O(1) - simple string parsing

## Testing

All systems include comprehensive unit tests:
- `snap_system.rs`: 7 tests covering all snap modes
- `coordinate_input.rs`: 11 tests covering all input formats
- `grid_system.rs`: 9 tests covering grid display and snap

Run tests with:
```bash
cargo test -p hycad-commands
```

## Future Enhancements

Potential improvements for future versions:

1. **OSNAP**:
   - Quadrant snap for circles
   - Extension snap (project along line)
   - Parallel snap
   - Visual snap markers

2. **Coordinate Input**:
   - Calculator expressions (e.g., "10+5,20*2")
   - Unit conversion (e.g., "10mm,20cm")
   - Coordinate system transformations

3. **Grid**:
   - Custom grid patterns
   - Rotated grids
   - Multiple grid layers
   - Grid to background image alignment

## Requirements Satisfied

This implementation satisfies the following requirements from the spec:

- **Requirement 3.1**: Precision input for drawing tools
- **Requirement 3.2**: Entity selection and interaction
- **Requirement 1.2**: Smooth pan and zoom operations (grid adapts to zoom)

Task completion:
- ✅ 5.7.1 Add object snap (OSNAP) system
- ✅ 5.7.2 Add coordinate input and tracking
- ✅ 5.7.3 Add grid and snap settings
