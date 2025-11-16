# Geometry Editing Commands

This document describes the geometry editing commands implemented in the `geometry_editing_commands.rs` module.

## Overview

The geometry editing commands provide advanced CAD editing capabilities similar to AutoCAD, including trimming, extending, filleting, chamfering, offsetting, breaking, and joining entities.

## Implemented Commands

### 1. TrimCommand

Trims entities to boundaries by cutting them at specified points.

**Features:**
- Trims lines at specified trim points
- Supports multiple entities
- Maintains original entity properties (style, layer)

**Usage:**
```rust
let cmd = TrimCommand::new(
    vec![entity_id],
    vec![cutting_edge_id],
    vec![trim_point]
).with_original_entities(entities);
```

### 2. ExtendCommand

Extends entities to reach boundary edges.

**Features:**
- Extends lines by a calculated factor
- Supports multiple entities
- Preserves entity properties

**Usage:**
```rust
let cmd = ExtendCommand::new(
    vec![entity_id],
    vec![boundary_edge_id],
    vec![extend_point]
).with_original_entities(entities);
```

### 3. FilletCommand

Creates rounded corners (fillets) between two entities with a specified radius.

**Features:**
- Calculates fillet arc between two lines
- Modifies both lines to meet at tangent points
- Creates arc entity for the fillet
- Supports custom radius

**Usage:**
```rust
let cmd = FilletCommand::new(entity1_id, entity2_id, radius)
    .with_original_entities(entities);
```

### 4. ChamferCommand

Creates beveled corners (chamfers) between two entities with specified distances.

**Features:**
- Calculates chamfer line between two lines
- Modifies both lines to meet at chamfer points
- Creates line entity for the chamfer
- Supports different distances for each side

**Usage:**
```rust
let cmd = ChamferCommand::new(entity1_id, entity2_id, distance1, distance2)
    .with_original_entities(entities);
```

### 5. OffsetCommand

Creates parallel copies of entities at a specified distance.

**Features:**
- Offsets lines, circles, arcs, and polylines
- Determines offset direction based on side point
- Creates new entities (doesn't modify originals)
- Supports multiple entities

**Usage:**
```rust
let cmd = OffsetCommand::new(vec![entity_id], distance, side_point)
    .with_original_entities(entities);
```

### 6. BreakCommand

Breaks entities at specified points, creating separate segments.

**Features:**
- Breaks lines at one or two points
- Converts circles to arcs when breaking
- Removes original entity and creates new segments
- Supports single or double break points

**Usage:**
```rust
let cmd = BreakCommand::new(entity_id, break_point1, Some(break_point2))
    .with_original_entity(entity);
```

### 7. JoinCommand

Joins collinear or continuous entities into a single entity.

**Features:**
- Joins collinear lines into a single line
- Joins multiple polylines
- Validates connectivity and collinearity
- Removes original entities and creates joined entity

**Usage:**
```rust
let cmd = JoinCommand::new(vec![entity1_id, entity2_id])
    .with_original_entities(entities);
```

## Command Pattern Implementation

All commands implement the `Command` trait with the following methods:

- `execute()` - Performs the command operation
- `undo()` - Reverses the command operation
- `validate()` - Validates command parameters
- `serialize()` - Serializes command for persistence
- `description()` - Returns human-readable description
- `command_type()` - Returns command type identifier

## Factory

The `GeometryEditingCommandFactory` provides deserialization support for all geometry editing commands:

```rust
let factory = GeometryEditingCommandFactory;
let command = factory.create_command(&serializable)?;
```

## Testing

Comprehensive unit tests are provided for all commands, covering:
- Basic functionality
- Edge cases
- Validation
- Undo operations

Run tests with:
```bash
cargo test --package hycad-commands geometry_editing_commands
```

## Future Enhancements

Potential improvements for future versions:

1. **Trim/Extend**: Add support for more entity types (arcs, circles, splines)
2. **Fillet/Chamfer**: Support for non-perpendicular intersections
3. **Offset**: Improve polyline offset with proper corner handling
4. **Break**: Add support for breaking arcs and splines
5. **Join**: Add support for joining arcs and splines with tangent continuity

## Requirements Satisfied

This implementation satisfies the following requirements from the specification:
- Requirement 3.3: Support for editing operations on selected entities
- Requirement 3.5: Real-time command execution with undo/redo support
