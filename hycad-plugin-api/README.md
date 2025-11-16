# Hy-CAD Plugin API

A comprehensive plugin system for extending Hy-CAD functionality with custom tools and features.

## Overview

The Hy-CAD Plugin API provides a robust framework for creating, managing, and integrating plugins into the CAD system. It features:

- **Lifecycle Management**: Full control over plugin initialization, start, stop, pause, resume, and shutdown
- **Message Passing**: Bidirectional communication between plugins and the main application
- **Error Isolation**: Automatic error handling and recovery for plugin failures
- **State Tracking**: Monitor plugin health and state transitions
- **Plugin Discovery**: Automatic discovery of plugins from directories

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│                    Main Application                      │
│  ┌───────────────────────────────────────────────────┐  │
│  │            Plugin Manager                         │  │
│  │  - Lifecycle Management                           │  │
│  │  - Message Routing                                │  │
│  │  - Error Isolation                                │  │
│  │  - State Tracking                                 │  │
│  └───────────────────────────────────────────────────┘  │
│         │                    │                    │      │
│         ▼                    ▼                    ▼      │
│  ┌──────────┐        ┌──────────┐        ┌──────────┐  │
│  │ Plugin 1 │        │ Plugin 2 │        │ Plugin N │  │
│  └──────────┘        └──────────┘        └──────────┘  │
└─────────────────────────────────────────────────────────┘
```

## Creating a Plugin

### 1. Implement the Plugin Trait

```rust
use hycad_plugin_api::*;

struct MyPlugin {
    app_handle: Option<AppHandle>,
    state: PluginState,
}

impl Plugin for MyPlugin {
    fn name(&self) -> &'static str {
        "My Plugin"
    }
    
    fn version(&self) -> &'static str {
        "1.0.0"
    }
    
    fn description(&self) -> &'static str {
        "A custom plugin for Hy-CAD"
    }
    
    fn initialize(&mut self, app_handle: AppHandle) -> Result<(), PluginError> {
        self.app_handle = Some(app_handle);
        self.state = PluginState::Ready;
        Ok(())
    }
    
    fn start(&mut self) -> Result<(), PluginError> {
        self.state = PluginState::Running;
        // Start plugin operations
        Ok(())
    }
    
    fn stop(&mut self) -> Result<(), PluginError> {
        self.state = PluginState::Ready;
        // Stop plugin operations
        Ok(())
    }
    
    fn show_ui(&mut self) -> Result<(), PluginError> {
        // Show plugin UI
        Ok(())
    }
    
    fn shutdown(&mut self) -> Result<(), PluginError> {
        self.app_handle = None;
        Ok(())
    }
    
    fn state(&self) -> PluginState {
        self.state
    }
    
    fn handle_message(&mut self, message: AppMessage) -> Result<(), PluginError> {
        // Handle messages from the main application
        Ok(())
    }
}
```

### 2. Register the Plugin

```rust
let (mut manager, receiver) = PluginManager::new();
let plugin = Box::new(MyPlugin::new());
manager.register_plugin(plugin)?;
```

### 3. Manage Plugin Lifecycle

```rust
// Start the plugin
manager.start_plugin("My Plugin")?;

// Pause the plugin
manager.pause_plugin("My Plugin")?;

// Resume the plugin
manager.resume_plugin("My Plugin")?;

// Reload the plugin
manager.reload_plugin("My Plugin")?;

// Stop the plugin
manager.stop_plugin("My Plugin")?;

// Unregister the plugin
manager.unregister_plugin("My Plugin")?;
```

## Communication

### Plugin to Application Messages

Plugins can send messages to the main application:

```rust
// Send geometry updates
let delta = GeometryDelta {
    added: vec![/* new entities */],
    modified: vec![],
    removed: vec![],
};
app_handle.send(PluginMessage::GeometryUpdate(delta))?;

// Send log messages
app_handle.send(PluginMessage::Log {
    level: LogLevel::Info,
    message: "Operation completed".to_string(),
})?;

// Show notifications
app_handle.send(PluginMessage::Notification {
    title: "Plugin Name".to_string(),
    message: "Task completed successfully".to_string(),
})?;

// Request scene data
app_handle.send(PluginMessage::RequestScene)?;
```

### Application to Plugin Messages

The main application can send messages to plugins:

```rust
// Send scene updates
manager.broadcast_message(AppMessage::SceneUpdate(geometry));

// Notify view changes
manager.broadcast_message(AppMessage::ViewTransformChanged(transform));

// Notify selection changes
manager.broadcast_message(AppMessage::SelectionChanged(selection));

// Request plugin reload
manager.send_message_to_plugin("My Plugin", AppMessage::Reload)?;
```

## Plugin States

Plugins can be in one of the following states:

- **Uninitialized**: Plugin has not been initialized
- **Ready**: Plugin is initialized and ready to start
- **Running**: Plugin is actively running
- **Paused**: Plugin is temporarily paused
- **Error**: Plugin encountered an error
- **ShuttingDown**: Plugin is shutting down

## Error Handling

The plugin system provides automatic error isolation and recovery:

```rust
// Check plugin health
if manager.is_plugin_healthy("My Plugin") {
    println!("Plugin is healthy");
}

// Get error information
if let Some((error_count, last_error)) = manager.get_plugin_error("My Plugin") {
    println!("Plugin has {} errors. Last error: {:?}", error_count, last_error);
}

// Recover from error state
manager.recover_plugin("My Plugin")?;
```

## Plugin Discovery

Automatically discover plugins from directories:

```rust
use hycad_plugin_api::PluginDiscovery;

let mut discovery = PluginDiscovery::new();
discovery.add_search_path(PathBuf::from("./plugins"));

let manifests = discovery.discover_plugins()?;
for manifest in manifests {
    println!("Found plugin: {} v{}", manifest.name, manifest.version);
}
```

## Plugin Manifest

Create a `plugin.toml` file in your plugin directory:

```toml
[plugin]
name = "My Plugin"
version = "1.0.0"
description = "A custom plugin for Hy-CAD"
author = "Your Name"
license = "MIT"
entry_point = "libmy_plugin.so"

[dependencies]
# List other plugins this plugin depends on
required = []
```

## Statistics and Monitoring

Get statistics about loaded plugins:

```rust
let stats = manager.get_statistics();
println!("Total plugins: {}", stats.total_plugins);
println!("Total errors: {}", stats.total_errors);

for (state, count) in stats.plugins_by_state {
    println!("{:?}: {}", state, count);
}
```

## Best Practices

1. **Error Handling**: Always handle errors gracefully and provide meaningful error messages
2. **State Management**: Keep track of plugin state and handle state transitions properly
3. **Resource Cleanup**: Clean up resources in the `shutdown` method
4. **Message Processing**: Process messages efficiently to avoid blocking the main application
5. **Testing**: Test plugin lifecycle transitions and error scenarios
6. **Documentation**: Document plugin functionality and requirements

## Examples

See the `examples/` directory for complete working examples:

- `plugin_system_demo.rs`: Comprehensive demonstration of the plugin system

Run examples with:

```bash
cargo run --example plugin_system_demo
```

## Requirements

The plugin system requires the following from the main application:

- **Requirement 2.4**: Plugin system allows plugins to be developed without dependencies on the main application
- **Requirement 4.3**: Plugin integration with the main application through message channels
- **Requirement 4.4**: Plugin lifecycle management (start/stop/reload)

## License

This plugin API is part of the Hy-CAD project and follows the same license.
