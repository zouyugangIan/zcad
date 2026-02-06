/// Example demonstrating the plugin system
///
/// This example shows how to:
/// - Create a custom plugin
/// - Register plugins with the PluginManager
/// - Handle plugin lifecycle (start, stop, reload)
/// - Process messages from plugins
/// - Handle plugin errors and recovery
use hycad_plugin_api::*;
use std::sync::mpsc::Receiver;

/// Example custom plugin
struct ExamplePlugin {
    name: String,
    app_handle: Option<AppHandle>,
    state: PluginState,
    counter: u32,
}

impl ExamplePlugin {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            app_handle: None,
            state: PluginState::Uninitialized,
            counter: 0,
        }
    }
}

impl Plugin for ExamplePlugin {
    fn name(&self) -> &'static str {
        // Note: In a real plugin, this should return a static string
        // For this demo, we'll use a workaround
        Box::leak(self.name.clone().into_boxed_str())
    }

    fn version(&self) -> &'static str {
        "1.0.0"
    }

    fn description(&self) -> &'static str {
        "A simple example plugin demonstrating the plugin API"
    }

    fn initialize(&mut self, app_handle: AppHandle) -> Result<(), PluginError> {
        println!("[{}] Initializing...", self.name());
        self.app_handle = Some(app_handle);
        self.state = PluginState::Ready;

        // Send a log message
        if let Some(handle) = &self.app_handle {
            let _ = handle.send(PluginMessage::Log {
                level: LogLevel::Info,
                message: format!("{} initialized successfully", self.name()),
            });
        }

        Ok(())
    }

    fn start(&mut self) -> Result<(), PluginError> {
        println!("[{}] Starting...", self.name());
        self.state = PluginState::Running;
        self.counter = 0;

        // Send a notification
        if let Some(handle) = &self.app_handle {
            let _ = handle.send(PluginMessage::Notification {
                title: self.name().to_string(),
                message: "Plugin started successfully".to_string(),
            });
        }

        Ok(())
    }

    fn stop(&mut self) -> Result<(), PluginError> {
        println!(
            "[{}] Stopping... (processed {} operations)",
            self.name(),
            self.counter
        );
        self.state = PluginState::Ready;
        Ok(())
    }

    fn pause(&mut self) -> Result<(), PluginError> {
        println!("[{}] Pausing...", self.name());
        self.state = PluginState::Paused;
        Ok(())
    }

    fn resume(&mut self) -> Result<(), PluginError> {
        println!("[{}] Resuming...", self.name());
        self.state = PluginState::Running;
        Ok(())
    }

    fn show_ui(&mut self) -> Result<(), PluginError> {
        println!(
            "[{}] Showing UI (not implemented in this example)",
            self.name()
        );
        Ok(())
    }

    fn shutdown(&mut self) -> Result<(), PluginError> {
        println!("[{}] Shutting down...", self.name());
        self.state = PluginState::ShuttingDown;
        self.app_handle = None;
        Ok(())
    }

    fn state(&self) -> PluginState {
        self.state
    }

    fn handle_message(&mut self, message: AppMessage) -> Result<(), PluginError> {
        self.counter += 1;

        match message {
            AppMessage::SceneUpdate(geometry) => {
                println!(
                    "[{}] Received scene update with {} entities",
                    self.name(),
                    geometry.entities.len()
                );
            }
            AppMessage::ViewTransformChanged(transform) => {
                println!(
                    "[{}] View transform changed: scale={:.2}",
                    self.name(),
                    transform.scale
                );
            }
            AppMessage::SelectionChanged(selection) => {
                println!(
                    "[{}] Selection changed: {} entities selected",
                    self.name(),
                    selection.len()
                );
            }
            AppMessage::Reload => {
                println!("[{}] Reload requested", self.name());
                self.stop()?;
                self.start()?;
            }
            AppMessage::Custom(msg) => {
                println!("[{}] Custom message: {}", self.name(), msg);
            }
        }

        Ok(())
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: self.name().to_string(),
            version: self.version().to_string(),
            description: self.description().to_string(),
            author: "Example Author".to_string(),
            license: "MIT".to_string(),
            dependencies: vec![],
        }
    }
}

/// Process messages from plugins
fn process_plugin_messages(receiver: &Receiver<PluginMessage>) {
    while let Ok(message) = receiver.try_recv() {
        match message {
            PluginMessage::GeometryUpdate(delta) => {
                println!(
                    "[App] Received geometry update: {} added, {} modified, {} removed",
                    delta.added.len(),
                    delta.modified.len(),
                    delta.removed.len()
                );
            }
            PluginMessage::Log { level, message } => {
                println!("[App] Plugin log [{:?}]: {}", level, message);
            }
            PluginMessage::Notification { title, message } => {
                println!("[App] Plugin notification - {}: {}", title, message);
            }
            PluginMessage::RequestScene => {
                println!("[App] Plugin requested scene data");
            }
            PluginMessage::OpenFileDialog { filters } => {
                println!(
                    "[App] Plugin requested file dialog with filters: {:?}",
                    filters
                );
            }
        }
    }
}

fn main() -> Result<(), PluginError> {
    println!("=== Plugin System Demo ===\n");

    // Create plugin manager
    let (mut manager, receiver) = PluginManager::new();
    println!("✓ Plugin manager created\n");

    // Register plugins
    println!("Registering plugins...");
    let plugin1 = Box::new(ExamplePlugin::new("Example Plugin 1"));
    manager.register_plugin(plugin1)?;
    println!("✓ Plugin 1 registered\n");

    let plugin2 = Box::new(ExamplePlugin::new("Example Plugin 2"));
    manager.register_plugin(plugin2)?;
    println!("✓ Plugin 2 registered\n");

    // List plugins
    println!("Loaded plugins:");
    for metadata in manager.list_plugins() {
        println!(
            "  - {} v{}: {}",
            metadata.name, metadata.version, metadata.description
        );
        println!(
            "    Author: {}, License: {}",
            metadata.author, metadata.license
        );
    }
    println!();

    // Process any initialization messages
    process_plugin_messages(&receiver);
    println!();

    // Start plugins
    println!("Starting plugins...");
    manager.start_plugin("Example Plugin 1")?;
    process_plugin_messages(&receiver);
    println!();

    // Check plugin state
    if let Some(state) = manager.get_plugin_state("Example Plugin 1") {
        println!("Plugin state: {:?}\n", state);
    }

    // Send messages to plugins
    println!("Broadcasting messages to plugins...");
    use hycad_core_types::*;

    let geometry = GeometryData {
        entities: vec![],
        layers: std::collections::HashMap::new(),
        blocks: std::collections::HashMap::new(),
        bounds: BoundingBox {
            min: Point2D::new(0.0, 0.0),
            max: Point2D::new(100.0, 100.0),
        },
        linetypes: LinetypeTable::with_standard_linetypes(),
    };

    manager.broadcast_message(AppMessage::SceneUpdate(geometry));

    let transform = ViewTransform {
        translation: Point2D::new(0.0, 0.0),
        scale: 1.5,
        rotation: 0.0,
    };
    manager.broadcast_message(AppMessage::ViewTransformChanged(transform));

    manager.broadcast_message(AppMessage::SelectionChanged(vec![]));
    println!();

    // Pause and resume
    println!("Testing pause/resume...");
    manager.pause_plugin("Example Plugin 1")?;
    manager.resume_plugin("Example Plugin 1")?;
    println!();

    // Reload plugin
    println!("Testing reload...");
    manager.reload_plugin("Example Plugin 1")?;
    process_plugin_messages(&receiver);
    println!();

    // Get statistics
    let stats = manager.get_statistics();
    println!("Plugin statistics:");
    println!("  Total plugins: {}", stats.total_plugins);
    println!("  Total errors: {}", stats.total_errors);
    println!("  Plugins by state:");
    for (state, count) in stats.plugins_by_state {
        println!("    {:?}: {}", state, count);
    }
    println!();

    // Check plugin health
    if manager.is_plugin_healthy("Example Plugin 1") {
        println!("✓ Plugin 1 is healthy");
    }
    if manager.is_plugin_healthy("Example Plugin 2") {
        println!("✓ Plugin 2 is healthy");
    }
    println!();

    // Shutdown plugins
    println!("Shutting down plugins...");
    manager.shutdown_all()?;
    process_plugin_messages(&receiver);
    println!();

    println!("=== Demo Complete ===");

    Ok(())
}
