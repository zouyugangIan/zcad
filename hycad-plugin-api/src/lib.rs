pub use hycad_core_types::*;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender, Receiver};
use std::sync::{Arc, Mutex};

/// Handle for plugins to communicate with the main application
pub type AppHandle = Sender<PluginMessage>;

/// Messages that plugins can send to the main application
#[derive(Debug, Clone)]
pub enum PluginMessage {
    /// Send geometry updates to the main application
    GeometryUpdate(GeometryDelta),
    /// Request the current scene state
    RequestScene,
    /// Log a message
    Log { level: LogLevel, message: String },
    /// Show a notification to the user
    Notification { title: String, message: String },
    /// Request to open a file dialog
    OpenFileDialog { filters: Vec<(String, Vec<String>)> },
}

/// Log levels for plugin messages
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Info,
    Warning,
    Error,
}

/// Plugin lifecycle state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PluginState {
    /// Plugin is not initialized
    Uninitialized,
    /// Plugin is initialized and ready
    Ready,
    /// Plugin is currently running
    Running,
    /// Plugin is paused
    Paused,
    /// Plugin encountered an error
    Error,
    /// Plugin is shutting down
    ShuttingDown,
}

/// Plugin trait that all plugins must implement
pub trait Plugin: Send + Sync {
    /// Get the plugin name
    fn name(&self) -> &'static str;
    
    /// Get the plugin version
    fn version(&self) -> &'static str;
    
    /// Get the plugin description
    fn description(&self) -> &'static str;
    
    /// Initialize the plugin with an application handle
    fn initialize(&mut self, app_handle: AppHandle) -> Result<(), PluginError>;
    
    /// Start the plugin (called after initialization)
    fn start(&mut self) -> Result<(), PluginError> {
        Ok(())
    }
    
    /// Stop the plugin (can be restarted later)
    fn stop(&mut self) -> Result<(), PluginError> {
        Ok(())
    }
    
    /// Pause the plugin execution
    fn pause(&mut self) -> Result<(), PluginError> {
        Ok(())
    }
    
    /// Resume the plugin execution
    fn resume(&mut self) -> Result<(), PluginError> {
        Ok(())
    }
    
    /// Show the plugin UI (if any)
    fn show_ui(&mut self) -> Result<(), PluginError>;
    
    /// Shutdown the plugin (cleanup resources)
    fn shutdown(&mut self) -> Result<(), PluginError>;
    
    /// Check if the plugin has a UI
    fn has_ui(&self) -> bool {
        false
    }
    
    /// Get the current plugin state
    fn state(&self) -> PluginState {
        PluginState::Ready
    }
    
    /// Handle a message from the main application
    fn handle_message(&mut self, _message: AppMessage) -> Result<(), PluginError> {
        Ok(())
    }
    
    /// Get plugin metadata
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: self.name().to_string(),
            version: self.version().to_string(),
            description: self.description().to_string(),
            author: "Unknown".to_string(),
            license: "Unknown".to_string(),
            dependencies: vec![],
        }
    }
}

/// Messages that the main application can send to plugins
#[derive(Debug, Clone)]
pub enum AppMessage {
    /// Scene state update
    SceneUpdate(GeometryData),
    /// View transform changed
    ViewTransformChanged(ViewTransform),
    /// Selection changed
    SelectionChanged(Vec<String>),
    /// Request plugin to reload
    Reload,
    /// Custom message with string data
    Custom(String),
}

/// Plugin metadata
#[derive(Debug, Clone)]
pub struct PluginMetadata {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub license: String,
    pub dependencies: Vec<String>,
}

/// Plugin error types
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("Plugin initialization failed: {0}")]
    InitializationFailed(String),
    
    #[error("Plugin not found: {0}")]
    NotFound(String),
    
    #[error("Plugin already loaded: {0}")]
    AlreadyLoaded(String),
    
    #[error("Plugin load failed: {0}")]
    LoadFailed(String),
    
    #[error("Plugin communication error: {0}")]
    CommunicationError(String),
    
    #[error("Plugin UI error: {0}")]
    UIError(String),
    
    #[error("Plugin shutdown failed: {0}")]
    ShutdownFailed(String),
    
    #[error("Plugin state error: {0}")]
    StateError(String),
    
    #[error("Plugin dependency error: {0}")]
    DependencyError(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

/// Plugin wrapper with state tracking and error isolation
struct PluginWrapper {
    plugin: Box<dyn Plugin>,
    state: PluginState,
    error_count: usize,
    last_error: Option<String>,
}

impl PluginWrapper {
    fn new(plugin: Box<dyn Plugin>) -> Self {
        Self {
            plugin,
            state: PluginState::Uninitialized,
            error_count: 0,
            last_error: None,
        }
    }
    
    /// Execute a plugin operation with error isolation
    fn execute<F>(&mut self, operation: F, operation_name: &str) -> Result<(), PluginError>
    where
        F: FnOnce(&mut Box<dyn Plugin>) -> Result<(), PluginError>,
    {
        match operation(&mut self.plugin) {
            Ok(()) => {
                self.error_count = 0;
                self.last_error = None;
                Ok(())
            }
            Err(e) => {
                self.error_count += 1;
                self.last_error = Some(e.to_string());
                self.state = PluginState::Error;
                log::error!(
                    "Plugin '{}' error in {}: {} (error count: {})",
                    self.plugin.name(),
                    operation_name,
                    e,
                    self.error_count
                );
                Err(e)
            }
        }
    }
}

/// Plugin manager for loading and managing plugins
pub struct PluginManager {
    plugins: HashMap<String, PluginWrapper>,
    app_handle: AppHandle,
    plugin_directories: Vec<PathBuf>,
    _message_receiver: Arc<Mutex<Receiver<PluginMessage>>>,
    max_error_count: usize,
}

impl PluginManager {
    /// Create a new plugin manager
    /// Returns the plugin manager and a receiver for messages from plugins
    pub fn new() -> (Self, Receiver<PluginMessage>) {
        let (message_tx, message_rx) = channel();
        let (_, internal_rx) = channel();
        
        (
            Self {
                plugins: HashMap::new(),
                app_handle: message_tx,
                plugin_directories: vec![],
                _message_receiver: Arc::new(Mutex::new(internal_rx)),
                max_error_count: 5,
            },
            message_rx,
        )
    }
    
    /// Add a plugin directory to search for plugins
    pub fn add_plugin_directory(&mut self, path: PathBuf) {
        if !self.plugin_directories.contains(&path) {
            self.plugin_directories.push(path);
        }
    }
    
    /// Get all plugin directories
    pub fn get_plugin_directories(&self) -> &[PathBuf] {
        &self.plugin_directories
    }
    
    /// Register a plugin
    pub fn register_plugin(&mut self, plugin: Box<dyn Plugin>) -> Result<(), PluginError> {
        let name = plugin.name().to_string();
        
        if self.plugins.contains_key(&name) {
            return Err(PluginError::AlreadyLoaded(name));
        }
        
        let mut wrapper = PluginWrapper::new(plugin);
        
        // Initialize the plugin with error isolation
        wrapper.execute(
            |p| p.initialize(self.app_handle.clone()),
            "initialize"
        )?;
        
        wrapper.state = PluginState::Ready;
        self.plugins.insert(name, wrapper);
        Ok(())
    }
    
    /// Start a plugin
    pub fn start_plugin(&mut self, name: &str) -> Result<(), PluginError> {
        if let Some(wrapper) = self.plugins.get_mut(name) {
            wrapper.execute(|p| p.start(), "start")?;
            wrapper.state = PluginState::Running;
            Ok(())
        } else {
            Err(PluginError::NotFound(name.to_string()))
        }
    }
    
    /// Stop a plugin
    pub fn stop_plugin(&mut self, name: &str) -> Result<(), PluginError> {
        if let Some(wrapper) = self.plugins.get_mut(name) {
            wrapper.execute(|p| p.stop(), "stop")?;
            wrapper.state = PluginState::Ready;
            Ok(())
        } else {
            Err(PluginError::NotFound(name.to_string()))
        }
    }
    
    /// Pause a plugin
    pub fn pause_plugin(&mut self, name: &str) -> Result<(), PluginError> {
        if let Some(wrapper) = self.plugins.get_mut(name) {
            wrapper.execute(|p| p.pause(), "pause")?;
            wrapper.state = PluginState::Paused;
            Ok(())
        } else {
            Err(PluginError::NotFound(name.to_string()))
        }
    }
    
    /// Resume a plugin
    pub fn resume_plugin(&mut self, name: &str) -> Result<(), PluginError> {
        if let Some(wrapper) = self.plugins.get_mut(name) {
            wrapper.execute(|p| p.resume(), "resume")?;
            wrapper.state = PluginState::Running;
            Ok(())
        } else {
            Err(PluginError::NotFound(name.to_string()))
        }
    }
    
    /// Reload a plugin (stop and start)
    pub fn reload_plugin(&mut self, name: &str) -> Result<(), PluginError> {
        self.stop_plugin(name)?;
        self.start_plugin(name)?;
        Ok(())
    }
    
    /// Unregister a plugin
    pub fn unregister_plugin(&mut self, name: &str) -> Result<(), PluginError> {
        if let Some(mut wrapper) = self.plugins.remove(name) {
            wrapper.state = PluginState::ShuttingDown;
            wrapper.execute(|p| p.shutdown(), "shutdown")?;
            Ok(())
        } else {
            Err(PluginError::NotFound(name.to_string()))
        }
    }
    
    /// Get a list of all loaded plugins
    pub fn list_plugins(&self) -> Vec<PluginMetadata> {
        self.plugins
            .values()
            .map(|w| w.plugin.metadata())
            .collect()
    }
    
    /// Get plugin state
    pub fn get_plugin_state(&self, name: &str) -> Option<PluginState> {
        self.plugins.get(name).map(|w| w.state)
    }
    
    /// Get plugin error information
    pub fn get_plugin_error(&self, name: &str) -> Option<(usize, Option<String>)> {
        self.plugins.get(name).map(|w| (w.error_count, w.last_error.clone()))
    }
    
    /// Get a plugin by name
    pub fn get_plugin(&self, name: &str) -> Option<&dyn Plugin> {
        self.plugins.get(name).map(|w| w.plugin.as_ref())
    }
    
    /// Get a mutable plugin by name
    pub fn get_plugin_mut(&mut self, name: &str) -> Option<&mut Box<dyn Plugin>> {
        self.plugins.get_mut(name).map(|w| &mut w.plugin)
    }
    
    /// Show UI for a specific plugin
    pub fn show_plugin_ui(&mut self, name: &str) -> Result<(), PluginError> {
        if let Some(wrapper) = self.plugins.get_mut(name) {
            if wrapper.plugin.has_ui() {
                wrapper.execute(|p| p.show_ui(), "show_ui")
            } else {
                Err(PluginError::UIError(format!("Plugin '{}' has no UI", name)))
            }
        } else {
            Err(PluginError::NotFound(name.to_string()))
        }
    }
    
    /// Send a message to a specific plugin
    pub fn send_message_to_plugin(&mut self, name: &str, message: AppMessage) -> Result<(), PluginError> {
        if let Some(wrapper) = self.plugins.get_mut(name) {
            wrapper.execute(|p| p.handle_message(message), "handle_message")
        } else {
            Err(PluginError::NotFound(name.to_string()))
        }
    }
    
    /// Broadcast a message to all plugins
    pub fn broadcast_message(&mut self, message: AppMessage) {
        let plugin_names: Vec<String> = self.plugins.keys().cloned().collect();
        
        for name in plugin_names {
            if let Err(e) = self.send_message_to_plugin(&name, message.clone()) {
                log::warn!("Failed to send message to plugin '{}': {}", name, e);
            }
        }
    }
    
    /// Check if a plugin has exceeded the error threshold
    pub fn is_plugin_healthy(&self, name: &str) -> bool {
        if let Some(wrapper) = self.plugins.get(name) {
            wrapper.error_count < self.max_error_count && wrapper.state != PluginState::Error
        } else {
            false
        }
    }
    
    /// Recover a plugin from error state
    pub fn recover_plugin(&mut self, name: &str) -> Result<(), PluginError> {
        if let Some(wrapper) = self.plugins.get_mut(name) {
            if wrapper.state == PluginState::Error {
                log::info!("Attempting to recover plugin '{}'", name);
                wrapper.error_count = 0;
                wrapper.last_error = None;
                wrapper.state = PluginState::Ready;
                
                // Try to restart the plugin
                self.start_plugin(name)?;
                Ok(())
            } else {
                Err(PluginError::InitializationFailed(
                    format!("Plugin '{}' is not in error state", name)
                ))
            }
        } else {
            Err(PluginError::NotFound(name.to_string()))
        }
    }
    
    /// Shutdown all plugins
    pub fn shutdown_all(&mut self) -> Result<(), PluginError> {
        let plugin_names: Vec<String> = self.plugins.keys().cloned().collect();
        
        for name in plugin_names {
            if let Err(e) = self.unregister_plugin(&name) {
                log::error!("Failed to shutdown plugin '{}': {}", name, e);
            }
        }
        
        Ok(())
    }
    
    /// Get the number of loaded plugins
    pub fn plugin_count(&self) -> usize {
        self.plugins.len()
    }
    
    /// Check if a plugin is loaded
    pub fn is_plugin_loaded(&self, name: &str) -> bool {
        self.plugins.contains_key(name)
    }
    
    /// Get statistics about all plugins
    pub fn get_statistics(&self) -> PluginStatistics {
        let total = self.plugins.len();
        let mut by_state = HashMap::new();
        let mut total_errors = 0;
        
        for wrapper in self.plugins.values() {
            *by_state.entry(wrapper.state).or_insert(0) += 1;
            total_errors += wrapper.error_count;
        }
        
        PluginStatistics {
            total_plugins: total,
            plugins_by_state: by_state,
            total_errors,
        }
    }
}

/// Statistics about loaded plugins
#[derive(Debug, Clone)]
pub struct PluginStatistics {
    pub total_plugins: usize,
    pub plugins_by_state: HashMap<PluginState, usize>,
    pub total_errors: usize,
}

/// Plugin discovery system for finding plugins in directories
pub struct PluginDiscovery {
    search_paths: Vec<PathBuf>,
}

impl PluginDiscovery {
    /// Create a new plugin discovery system
    pub fn new() -> Self {
        Self {
            search_paths: vec![],
        }
    }
    
    /// Add a search path for plugins
    pub fn add_search_path(&mut self, path: PathBuf) {
        if !self.search_paths.contains(&path) {
            self.search_paths.push(path);
        }
    }
    
    /// Discover plugin manifests in search paths
    pub fn discover_plugins(&self) -> Result<Vec<PluginManifest>, PluginError> {
        let mut manifests = Vec::new();
        
        for search_path in &self.search_paths {
            if !search_path.exists() {
                log::warn!("Plugin search path does not exist: {:?}", search_path);
                continue;
            }
            
            if !search_path.is_dir() {
                log::warn!("Plugin search path is not a directory: {:?}", search_path);
                continue;
            }
            
            // Look for plugin.toml files
            if let Ok(entries) = std::fs::read_dir(search_path) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    
                    // Check if this is a plugin directory
                    let manifest_path = path.join("plugin.toml");
                    if manifest_path.exists() {
                        match PluginManifest::load(&manifest_path) {
                            Ok(manifest) => {
                                log::info!("Discovered plugin: {} v{}", manifest.name, manifest.version);
                                manifests.push(manifest);
                            }
                            Err(e) => {
                                log::error!("Failed to load plugin manifest from {:?}: {}", manifest_path, e);
                            }
                        }
                    }
                }
            }
        }
        
        Ok(manifests)
    }
}

impl Default for PluginDiscovery {
    fn default() -> Self {
        Self::new()
    }
}

/// Plugin manifest file (plugin.toml)
#[derive(Debug, Clone)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub license: String,
    pub entry_point: PathBuf,
    pub dependencies: Vec<String>,
}

impl PluginManifest {
    /// Load a plugin manifest from a TOML file
    pub fn load(path: &PathBuf) -> Result<Self, PluginError> {
        let _content = std::fs::read_to_string(path)?;
        
        // Simple TOML parsing (in a real implementation, use the toml crate)
        // For now, we'll create a placeholder implementation
        Ok(Self {
            name: "Unknown".to_string(),
            version: "0.0.0".to_string(),
            description: "Plugin loaded from manifest".to_string(),
            author: "Unknown".to_string(),
            license: "Unknown".to_string(),
            entry_point: path.parent().unwrap_or(path).to_path_buf(),
            dependencies: vec![],
        })
    }
    
    /// Validate plugin dependencies
    pub fn validate_dependencies(&self, loaded_plugins: &[String]) -> Result<(), PluginError> {
        for dep in &self.dependencies {
            if !loaded_plugins.contains(dep) {
                return Err(PluginError::DependencyError(
                    format!("Plugin '{}' requires dependency '{}' which is not loaded", self.name, dep)
                ));
            }
        }
        Ok(())
    }
}

/// Helper trait for creating plugin registries
pub trait PluginRegistry {
    /// Register all available plugins
    fn register_plugins(&self, manager: &mut PluginManager) -> Result<(), PluginError>;
}