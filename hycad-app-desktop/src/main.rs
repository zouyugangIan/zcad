use anyhow::Result;
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowAttributes, WindowId},
};

use hycad_commands::CommandManager;
use hycad_core::{CadRenderer, Scene};
use hycad_parser::{DxfParser, FileParser};
use hycad_plugin_api::{PluginManager, PluginMetadata, PluginMessage};
use hycad_ui_egui::{CadUI, UIEvent};

/// Desktop application state
struct DesktopApp {
    window: Option<Arc<Window>>,
    renderer: Option<CadRenderer>,
    ui: CadUI,
    scene: Scene,
    _command_manager: CommandManager,
    plugin_manager: PluginManager,
    message_receiver: std::sync::mpsc::Receiver<PluginMessage>,
    egui_state: Option<egui_winit::State>,
    egui_ctx: egui::Context,
    mouse_pos: (f64, f64),
    is_panning: bool,
    last_pan_pos: Option<(f64, f64)>,
    current_file: Option<String>,
    show_plugin_manager: bool,
}

impl DesktopApp {
    fn new() -> Self {
        let (plugin_manager, message_receiver) = PluginManager::new();
        
        Self {
            window: None,
            renderer: None,
            ui: CadUI::new(),
            scene: Scene::new(),
            _command_manager: CommandManager::new(),
            plugin_manager,
            message_receiver,
            egui_state: None,
            egui_ctx: egui::Context::default(),
            mouse_pos: (0.0, 0.0),
            is_panning: false,
            last_pan_pos: None,
            current_file: None,
            show_plugin_manager: false,
        }
    }

    /// Open a file dialog and load a DXF file
    fn open_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("DXF Files", &["dxf"])
            .add_filter("All Files", &["*"])
            .pick_file()
        {
            match self.load_dxf_file(&path) {
                Ok(_) => {
                    self.current_file = Some(path.display().to_string());
                    log::info!("Successfully loaded file: {}", path.display());
                    
                    // Fit view to content after loading
                    self.fit_view();
                }
                Err(e) => {
                    log::error!("Failed to load file: {}", e);
                }
            }
        }
    }

    /// Load a DXF file from path
    fn load_dxf_file(&mut self, path: &std::path::Path) -> Result<()> {
        let parser = DxfParser::new();
        let geometry = parser.parse_file(path)?;
        
        log::info!(
            "Loaded {} entities from {}",
            geometry.entities.len(),
            path.display()
        );
        
        self.scene.update_geometry(geometry);
        
        if let Some(renderer) = &mut self.renderer {
            renderer.update_scene(&self.scene)?;
        }
        
        Ok(())
    }

    /// Save the current drawing to a file
    fn save_file(&mut self) {
        if let Some(current_file) = &self.current_file {
            // Save to current file
            if let Err(e) = self.save_dxf_file(std::path::Path::new(current_file)) {
                log::error!("Failed to save file: {}", e);
            }
        } else {
            self.save_file_as();
        }
    }

    /// Save the current drawing to a new file
    fn save_file_as(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("DXF Files", &["dxf"])
            .set_file_name("drawing.dxf")
            .save_file()
        {
            match self.save_dxf_file(&path) {
                Ok(_) => {
                    self.current_file = Some(path.display().to_string());
                    log::info!("Successfully saved file: {}", path.display());
                }
                Err(e) => {
                    log::error!("Failed to save file: {}", e);
                }
            }
        }
    }

    /// Save geometry to a DXF file
    fn save_dxf_file(&self, path: &std::path::Path) -> Result<()> {
        use hycad_parser::DxfExporter;
        
        let exporter = DxfExporter::new();
        let geometry = self.scene.get_geometry();
        exporter.export_file(&geometry, path)?;
        
        log::info!("Saved {} entities to {}", geometry.entities.len(), path.display());
        Ok(())
    }

    /// Fit view to show all content
    fn fit_view(&mut self) {
        let geometry = self.scene.get_geometry();
        if !geometry.entities.is_empty() {
            let bounds = geometry.bounds;
            
            // Calculate center and scale to fit content
            let center_x = (bounds.min.x + bounds.max.x) / 2.0;
            let center_y = (bounds.min.y + bounds.max.y) / 2.0;
            let width = bounds.max.x - bounds.min.x;
            let height = bounds.max.y - bounds.min.y;
            
            if let Some(window) = &self.window {
                let window_size = window.inner_size();
                let window_width = window_size.width as f64;
                let window_height = window_size.height as f64;
                
                // Calculate scale to fit with some padding (90% of window)
                let scale_x = (window_width * 0.9) / width;
                let scale_y = (window_height * 0.9) / height;
                let scale = scale_x.min(scale_y);
                
                // Create view transform
                let mut transform = hycad_core_types::ViewTransform::identity();
                transform.scale = scale;
                transform.translation = hycad_core_types::Point2D::new(-center_x, -center_y);
                
                self.scene.set_view_transform(transform);
                
                log::info!(
                    "Fit view: center=({:.2}, {:.2}), scale={:.4}",
                    center_x,
                    center_y,
                    scale
                );
            }
        }
    }

    /// Reset view to default
    fn reset_view(&mut self) {
        self.scene.set_view_transform(hycad_core_types::ViewTransform::identity());
    }

    /// Handle zoom operation
    fn zoom(&mut self, factor: f64, center_x: f64, center_y: f64) {
        let mut transform = self.scene.get_view_transform().clone();
        
        // Convert screen coordinates to world coordinates before zoom
        let world_x = (center_x - transform.translation.x) / transform.scale;
        let world_y = (center_y - transform.translation.y) / transform.scale;
        
        // Apply zoom
        transform.scale *= factor;
        
        // Wide scale range for CAD applications (like AutoCAD)
        transform.scale = transform.scale.clamp(1e-8, 1e8);
        
        // Adjust translation to keep the point under cursor fixed
        transform.translation.x = center_x - world_x * transform.scale;
        transform.translation.y = center_y - world_y * transform.scale;
        
        self.scene.set_view_transform(transform);
    }

    /// Handle pan operation
    fn pan(&mut self, dx: f64, dy: f64) {
        let mut transform = self.scene.get_view_transform().clone();
        transform.translation.x += dx;
        transform.translation.y += dy;
        self.scene.set_view_transform(transform);
    }

    /// Render the current frame
    fn render(&mut self) -> Result<()> {
        // Check for messages from plugins
        self.process_plugin_messages();
        
        if let (Some(renderer), Some(window)) = (&mut self.renderer, &self.window) {
            let view_transform = self.scene.get_view_transform();
            renderer.render_with_transform(view_transform)?;
            
            // Render egui UI
            if let Some(egui_state) = &mut self.egui_state {
                let raw_input = egui_state.take_egui_input(window);
                
                // Collect data needed for UI rendering
                let show_plugin_manager = self.show_plugin_manager;
                let plugins = self.plugin_manager.list_plugins();
                
                let full_output = self.egui_ctx.run(raw_input, |ctx| {
                    self.ui.show(ctx);
                    
                    // Show plugin manager UI inline
                    if show_plugin_manager {
                        Self::render_plugin_manager_ui(ctx, &mut self.show_plugin_manager, &plugins);
                    }
                });
                
                egui_state.handle_platform_output(window, full_output.platform_output);
                
                // Process UI events
                let events = self.ui.take_events();
                self.process_ui_events(events);
            }
        }
        Ok(())
    }
    
    /// Process messages from plugins
    fn process_plugin_messages(&mut self) {
        let mut messages = Vec::new();
        while let Ok(message) = self.message_receiver.try_recv() {
            messages.push(message);
        }
        
        for message in messages {
            match message {
                PluginMessage::GeometryUpdate(delta) => {
                    self.scene.apply_delta(delta.clone());
                    if let Some(renderer) = &mut self.renderer {
                        renderer.update_geometry(delta);
                    }
                }
                PluginMessage::Log { level, message } => {
                    use hycad_plugin_api::LogLevel;
                    match level {
                        LogLevel::Debug => log::debug!("[Plugin] {}", message),
                        LogLevel::Info => log::info!("[Plugin] {}", message),
                        LogLevel::Warning => log::warn!("[Plugin] {}", message),
                        LogLevel::Error => log::error!("[Plugin] {}", message),
                    }
                }
                PluginMessage::Notification { title, message } => {
                    log::info!("[Plugin Notification] {}: {}", title, message);
                    // In a real implementation, show a toast notification
                }
                PluginMessage::RequestScene => {
                    // Send current scene to all plugins
                    let geometry = self.scene.get_geometry();
                    self.plugin_manager.broadcast_message(
                        hycad_plugin_api::AppMessage::SceneUpdate(geometry)
                    );
                }
                PluginMessage::OpenFileDialog { filters } => {
                    log::info!("[Plugin] Requested file dialog with filters: {:?}", filters);
                    // Handle file dialog request
                }
            }
        }
    }
    
    /// Render the plugin manager UI (static method to avoid borrowing issues)
    fn render_plugin_manager_ui(
        ctx: &egui::Context,
        show_plugin_manager: &mut bool,
        plugins: &[PluginMetadata],
    ) {
        let response = egui::Window::new("Plugin Manager")
            .open(show_plugin_manager)
            .default_width(500.0)
            .show(ctx, |ui| {
                ui.heading("Plugin Manager");
                ui.separator();
                
                if plugins.is_empty() {
                    ui.label("No plugins installed");
                    ui.add_space(10.0);
                    ui.label("To add plugins:");
                    ui.label("• Use Ctrl+P to open this window");
                    ui.label("• Plugins can be registered programmatically");
                    ui.label("• Place plugins in the plugins directory");
                    ui.label("• Use the 'Discover Plugins' button to scan for new plugins");
                } else {
                    ui.label(format!("Loaded plugins: {}", plugins.len()));
                    ui.add_space(5.0);
                    
                    egui::ScrollArea::vertical()
                        .max_height(400.0)
                        .show(ui, |ui| {
                            for plugin in plugins {
                                ui.group(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.strong(&plugin.name);
                                        ui.label(format!("v{}", plugin.version));
                                    });
                                    ui.label(&plugin.description);
                                    
                                    ui.horizontal(|ui| {
                                        ui.label(format!("Author: {}", plugin.author));
                                        ui.label(format!("License: {}", plugin.license));
                                    });
                                    
                                    if !plugin.dependencies.is_empty() {
                                        ui.label(format!("Dependencies: {}", plugin.dependencies.join(", ")));
                                    }
                                    
                                    ui.horizontal(|ui| {
                                        if ui.button("Show UI").clicked() {
                                            log::info!("Show UI for plugin: {}", plugin.name);
                                            // Plugin UI interaction will be handled via plugin_manager
                                        }
                                        
                                        if ui.button("Start").clicked() {
                                            log::info!("Start plugin: {}", plugin.name);
                                        }
                                        
                                        if ui.button("Stop").clicked() {
                                            log::info!("Stop plugin: {}", plugin.name);
                                        }
                                        
                                        if ui.button("Reload").clicked() {
                                            log::info!("Reload plugin: {}", plugin.name);
                                        }
                                        
                                        if ui.button("Unload").clicked() {
                                            log::info!("Unload plugin: {}", plugin.name);
                                        }
                                    });
                                });
                                ui.add_space(5.0);
                            }
                        });
                }
                
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Discover Plugins").clicked() {
                        log::info!("Scanning for plugins in plugin directories...");
                        // Plugin discovery will be triggered
                    }
                    
                    if ui.button("Load Plugin...").clicked() {
                        log::info!("Opening file dialog to load plugin...");
                        // File dialog for manual plugin loading
                    }
                    
                    if ui.button("Refresh").clicked() {
                        log::info!("Refreshing plugin list...");
                    }
                });
            });
        
        // Window was closed by the X button
        if response.is_none() {
            *show_plugin_manager = false;
        }
    }

    /// Process UI events and execute commands
    fn process_ui_events(&mut self, events: Vec<UIEvent>) {
        for event in events {
            match event {
                UIEvent::FileOpen(path) => {
                    if let Err(e) = self.load_dxf_file(&path) {
                        log::error!("Failed to load file: {}", e);
                    } else {
                        self.current_file = Some(path.display().to_string());
                        self.fit_view();
                    }
                }
                UIEvent::FileSave(path) => {
                    if let Err(e) = self.save_dxf_file(&path) {
                        log::error!("Failed to save file: {}", e);
                    } else {
                        self.current_file = Some(path.display().to_string());
                    }
                }
                UIEvent::ViewportReset => {
                    self.reset_view();
                }
                UIEvent::ViewportPan(dx, dy) => {
                    self.pan(dx as f64, dy as f64);
                }
                UIEvent::ViewportZoom(factor) => {
                    let (x, y) = self.mouse_pos;
                    self.zoom(factor as f64, x, y);
                }
                UIEvent::LayerColorChanged(layer_name, color) => {
                    let mut geometry = self.scene.get_geometry();
                    if let Some(layer) = geometry.layers.get_mut(&layer_name) {
                        layer.color = hycad_core_types::Color::Rgba(
                            color[0], color[1], color[2], color[3]
                        );
                        self.scene.update_geometry(geometry);
                        if let Some(renderer) = &mut self.renderer {
                            if let Err(e) = renderer.update_scene(&self.scene) {
                                log::error!("Failed to update renderer: {}", e);
                            }
                        }
                    }
                }
                UIEvent::ShowPluginManager => {
                    self.show_plugin_manager = true;
                }
                _ => {
                    // Handle other events as needed
                    log::debug!("Unhandled UI event: {:?}", event);
                }
            }
        }
    }
}

impl ApplicationHandler for DesktopApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let window_attributes = WindowAttributes::default()
                .with_title("Hy-CAD Desktop")
                .with_inner_size(winit::dpi::LogicalSize::new(1280, 720));

            match event_loop.create_window(window_attributes) {
                Ok(window) => {
                    let window = Arc::new(window);
                    
                    // Initialize egui
                    let egui_state = egui_winit::State::new(
                        self.egui_ctx.clone(),
                        egui::ViewportId::ROOT,
                        &window,
                        None,
                        None,
                        None,
                    );
                    self.egui_state = Some(egui_state);
                    
                    // Initialize renderer
                    match pollster::block_on(CadRenderer::new_with_window(window.clone())) {
                        Ok(renderer) => {
                            self.renderer = Some(renderer);
                            log::info!("Renderer initialized successfully");
                        }
                        Err(e) => {
                            log::error!("Failed to initialize renderer: {}", e);
                        }
                    }
                    
                    self.window = Some(window);
                }
                Err(e) => {
                    log::error!("Failed to create window: {}", e);
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        // Let egui handle the event first
        if let Some(egui_state) = &mut self.egui_state {
            if let Some(window) = &self.window {
                let response = egui_state.on_window_event(window, &event);
                if response.consumed {
                    return;
                }
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                log::info!("Close requested");
                event_loop.exit();
            }
            WindowEvent::Resized(physical_size) => {
                if let Some(renderer) = &mut self.renderer {
                    if let Err(e) = renderer.resize(physical_size.width, physical_size.height) {
                        log::error!("Failed to resize renderer: {}", e);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.render() {
                    log::error!("Render error: {}", e);
                }
                
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse_pos = (position.x, position.y);
                
                if self.is_panning {
                    if let Some(last_pos) = self.last_pan_pos {
                        let dx = position.x - last_pos.0;
                        let dy = position.y - last_pos.1;
                        self.pan(dx, dy);
                    }
                    self.last_pan_pos = Some((position.x, position.y));
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                match button {
                    MouseButton::Middle | MouseButton::Right => {
                        match state {
                            ElementState::Pressed => {
                                self.is_panning = true;
                                self.last_pan_pos = Some(self.mouse_pos);
                            }
                            ElementState::Released => {
                                self.is_panning = false;
                                self.last_pan_pos = None;
                            }
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scroll_delta = match delta {
                    MouseScrollDelta::LineDelta(_x, y) => y as f64 * 20.0,
                    MouseScrollDelta::PixelDelta(pos) => pos.y,
                };
                
                let zoom_factor = 1.0 - (scroll_delta * 0.001);
                let (x, y) = self.mouse_pos;
                self.zoom(zoom_factor, x, y);
            }
            WindowEvent::KeyboardInput {
                event: KeyEvent {
                    physical_key: PhysicalKey::Code(key_code),
                    state: ElementState::Pressed,
                    ..
                },
                ..
            } => {
                match key_code {
                    KeyCode::KeyO if self.egui_ctx.input(|i| i.modifiers.ctrl) => {
                        self.open_file();
                    }
                    KeyCode::KeyS if self.egui_ctx.input(|i| i.modifiers.ctrl) => {
                        if self.egui_ctx.input(|i| i.modifiers.shift) {
                            self.save_file_as();
                        } else {
                            self.save_file();
                        }
                    }
                    KeyCode::KeyP if self.egui_ctx.input(|i| i.modifiers.ctrl) => {
                        self.show_plugin_manager = !self.show_plugin_manager;
                    }
                    KeyCode::KeyF => {
                        self.fit_view();
                    }
                    KeyCode::KeyR => {
                        self.reset_view();
                    }
                    KeyCode::Escape => {
                        self.ui.clear_selection();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

fn main() -> Result<()> {
    // Initialize logging
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Info)
        .init();

    log::info!("Starting Hy-CAD Desktop Application");

    // Create event loop
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);

    // Create application
    let mut app = DesktopApp::new();

    // Run event loop
    event_loop.run_app(&mut app)?;

    Ok(())
}
