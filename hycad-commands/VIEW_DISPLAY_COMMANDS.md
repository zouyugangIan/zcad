# View Management and Display Control Commands

This document describes the view management and display control commands implemented in the Hy-CAD system, providing AutoCAD-style viewport navigation and display settings.

## Overview

The view management system provides comprehensive control over the viewport and display settings, including:
- **View Commands**: Zoom, pan, and view navigation
- **Display Settings**: Visibility control, display order, and rendering options

## View Commands

### Zoom Extents

Fits all geometry in the viewport with a 10% margin.

```rust
let bounds = geometry_data.get_bounds();
let command = ZoomExtentsCommand::new(bounds, viewport_width, viewport_height)
    .with_previous_transform(current_transform);
command_manager.execute_command(Box::new(command))?;
```

**Features:**
- Automatically calculates optimal scale to fit all content
- Maintains aspect ratio
- Adds 10% margin around content
- Supports undo/redo

### Zoom Window

Zooms to a user-defined rectangular region.

```rust
let command = ZoomWindowCommand::new(corner1, corner2, viewport_width, viewport_height)
    .with_previous_transform(current_transform);
command_manager.execute_command(Box::new(command))?;
```

**Features:**
- Interactive rectangle selection
- Fits selected region to viewport
- Preserves aspect ratio
- Undoable operation

### Zoom (Factor-based)

Zooms by a specific factor at a point (typically cursor position).

```rust
let command = ZoomCommand::new(1.2, cursor_position)  // 20% zoom in
    .with_previous_transform(current_transform);
command_manager.execute_command(Box::new(command))?;
```

**Features:**
- Cursor-centered zooming
- Smooth zoom operations
- Configurable zoom factor
- Undo support

### Pan

Translates the view by a specified offset.

```rust
let command = PanCommand::new(dx, dy)
    .with_previous_transform(current_transform);
command_manager.execute_command(Box::new(command))?;
```

**Features:**
- Smooth panning
- Supports mouse drag operations
- Undoable
- Can be combined with other view operations

### Pan Realtime

Interactive panning with continuous updates during mouse drag.

```rust
let mut command = PanRealtimeCommand::new(start_transform);

// During mouse drag
command.update_offset(dx, dy);
let delta = command.execute()?;
// Apply delta to update view

// On mouse release
command_manager.execute_command(Box::new(command))?;
```

**Features:**
- Real-time visual feedback
- Smooth interaction
- Efficient rendering updates
- Single undo entry for entire operation

### Zoom Realtime

Interactive zooming with continuous updates.

```rust
let mut command = ZoomRealtimeCommand::new(start_transform, center_point);

// During mouse drag
command.update_factor(factor);
let delta = command.execute()?;
// Apply delta to update view

// On mouse release
command_manager.execute_command(Box::new(command))?;
```

**Features:**
- Real-time zoom preview
- Center-point based zooming
- Smooth interaction
- Single undo entry

### View History (Previous/Next)

Navigate through view history like a web browser.

```rust
// Create view history manager
let mut view_history = ViewHistory::new();

// Add views as they change
view_history.push(new_transform);

// Navigate backward
if view_history.can_go_previous() {
    let command = ZoomPreviousCommand::new(view_history.clone());
    command_manager.execute_command(Box::new(command))?;
}

// Navigate forward
if view_history.can_go_next() {
    let command = ZoomNextCommand::new(view_history.clone());
    command_manager.execute_command(Box::new(command))?;
}
```

**Features:**
- Maintains history of up to 20 views (configurable)
- Bidirectional navigation
- Automatic history management
- Clears forward history on new view

### Named Views (Save/Restore)

Save and restore named viewport configurations.

```rust
// Save current view
let command = SaveViewCommand::new("Detail View".to_string(), current_transform)
    .with_description("Close-up of mechanical assembly".to_string());
command_manager.execute_command(Box::new(command))?;

// Restore saved view
let named_view = NamedView::new("Detail View".to_string(), saved_transform);
let command = RestoreViewCommand::new(named_view)
    .with_previous_transform(current_transform);
command_manager.execute_command(Box::new(command))?;
```

**Features:**
- Named view storage
- Optional descriptions
- Quick view switching
- Undo support

## Display Settings Commands

### Regen (Regenerate Display)

Recomputes all geometry and refreshes the display.

```rust
let command = RegenCommand::new();
command_manager.execute_command(Box::new(command))?;
```

**Use Cases:**
- After importing complex geometry
- When display artifacts appear
- After changing precision settings
- Performance optimization trigger

### Redraw (Refresh Screen)

Refreshes the screen without recomputing geometry.

```rust
let command = RedrawCommand::new();
command_manager.execute_command(Box::new(command))?;
```

**Use Cases:**
- Clear temporary graphics
- Refresh after UI changes
- Quick screen update
- Lighter than Regen

### Display Order Control

Control the drawing order of entities (which appears on top).

```rust
// Bring to front
let command = SetDisplayOrderCommand::new(
    entity_ids.clone(),
    DisplayOrder::Front
);
command_manager.execute_command(Box::new(command))?;

// Send to back
let command = SetDisplayOrderCommand::new(
    entity_ids.clone(),
    DisplayOrder::Back
);
command_manager.execute_command(Box::new(command))?;

// Move forward/backward one level
let command = SetDisplayOrderCommand::new(
    entity_ids.clone(),
    DisplayOrder::Forward  // or DisplayOrder::Backward
);
command_manager.execute_command(Box::new(command))?;
```

**Display Order Options:**
- `DisplayOrder::Front` - Bring to front (draw last)
- `DisplayOrder::Back` - Send to back (draw first)
- `DisplayOrder::Forward` - Move forward one level
- `DisplayOrder::Backward` - Move backward one level

### Isolate Objects

Hide all objects except selected ones.

```rust
let command = IsolateObjectsCommand::new(selected_entity_ids);
command_manager.execute_command(Box::new(command))?;
```

**Features:**
- Focus on specific entities
- Temporary visibility control
- Undoable operation
- Restores previous visibility state

### Hide/Unhide Objects

Control entity visibility.

```rust
// Hide selected objects
let command = HideObjectsCommand::new(entity_ids);
command_manager.execute_command(Box::new(command))?;

// Unhide all objects
let command = UnhideObjectsCommand::new();
command_manager.execute_command(Box::new(command))?;
```

**Features:**
- Selective visibility control
- Undo support
- Batch operations
- Preserves layer visibility

### Transparency Display

Control transparency rendering mode.

```rust
// Enable transparency
let command = SetTransparencyDisplayCommand::new(TransparencyMode::On)
    .with_previous_mode(current_mode);
command_manager.execute_command(Box::new(command))?;

// Disable transparency
let command = SetTransparencyDisplayCommand::new(TransparencyMode::Off);
command_manager.execute_command(Box::new(command))?;

// Show all as transparent
let command = SetTransparencyDisplayCommand::new(TransparencyMode::All);
command_manager.execute_command(Box::new(command))?;
```

**Transparency Modes:**
- `TransparencyMode::Off` - No transparency rendering
- `TransparencyMode::On` - Show transparency as defined in entity properties
- `TransparencyMode::All` - Show all entities as semi-transparent

## Display Settings Manager

The `DisplaySettings` struct manages all display-related state.

```rust
let mut settings = DisplaySettings::new();

// Visibility control
settings.hide_entity(entity_id);
settings.show_entity(entity_id);
settings.show_all();
settings.isolate_entities(&visible_ids, &all_ids);

// Display order
settings.bring_to_front(&entity_ids);
settings.send_to_back(&entity_ids);
settings.bring_forward(&entity_ids);
settings.send_backward(&entity_ids);

// Query state
let is_visible = settings.is_visible(entity_id);
let order = settings.get_display_order(entity_id);

// Display options
settings.transparency_mode = TransparencyMode::On;
settings.show_grid = true;
settings.show_snap_markers = true;
settings.show_coordinate_system = true;
```

## Integration with Command System

All view and display commands integrate seamlessly with the command system:

```rust
// Execute with undo support
command_manager.execute_command(Box::new(command))?;

// Undo
command_manager.undo()?;

// Redo
command_manager.redo()?;

// Check undo/redo availability
if command_manager.can_undo() {
    // Show undo option
}
```

## Performance Considerations

### View Commands
- **Zoom Extents**: O(n) to calculate bounds, O(1) to apply transform
- **Zoom Window**: O(1) operation
- **Pan/Zoom**: O(1) operation
- **View History**: O(1) navigation, O(n) storage (limited to 20 views)

### Display Commands
- **Regen**: O(n) - reprocesses all geometry
- **Redraw**: O(1) - simple screen refresh
- **Display Order**: O(n log n) for sorting, O(1) for individual updates
- **Visibility**: O(1) for individual entities, O(n) for batch operations

## Best Practices

1. **Use View History**: Provide Previous/Next buttons for easy navigation
2. **Batch Operations**: Group multiple display order changes together
3. **Isolate for Focus**: Use isolate when working on specific details
4. **Named Views**: Save important views for quick access
5. **Regen Sparingly**: Use Redraw for simple refreshes, Regen only when needed
6. **Transparency Performance**: Be aware that transparency can impact rendering performance

## Comparison with AutoCAD

| Feature | AutoCAD | Hy-CAD | Notes |
|---------|---------|--------|-------|
| Zoom Extents | ✓ | ✓ | Identical behavior |
| Zoom Window | ✓ | ✓ | Identical behavior |
| Zoom Previous/Next | ✓ | ✓ | 20 view history |
| Named Views | ✓ | ✓ | With descriptions |
| Pan Realtime | ✓ | ✓ | Smooth interaction |
| Zoom Realtime | ✓ | ✓ | Smooth interaction |
| Regen | ✓ | ✓ | Full recompute |
| Redraw | ✓ | ✓ | Quick refresh |
| Display Order | ✓ | ✓ | Front/Back/Forward/Backward |
| Isolate Objects | ✓ | ✓ | Focus mode |
| Hide Objects | ✓ | ✓ | Selective visibility |
| Transparency | ✓ | ✓ | Multiple modes |

## Future Enhancements

1. **3D View Commands**: Orbit, rotate, perspective views
2. **View Presets**: Top, front, side, isometric views
3. **View Animations**: Smooth transitions between views
4. **View Synchronization**: Link multiple viewports
5. **View Layouts**: Save complete viewport configurations
6. **Display Profiles**: Save and load display setting presets
7. **Performance Modes**: Quality vs. speed trade-offs
8. **View Clipping**: Define clipping planes for section views

## Requirements Satisfied

This implementation satisfies the following requirements from the specification:

- **Requirement 1.2**: Smooth pan and zoom operations at 60 FPS
- **Requirement 1.4**: Layer visibility controls and viewport management
- **Requirement 5.2**: High-performance rendering with display optimizations

## Related Documentation

- [Command System](./README.md) - Core command infrastructure
- [Selection System](./SELECTION_SYSTEM.md) - Entity selection
- [Layer Management](./layer_commands.rs) - Layer visibility and properties
