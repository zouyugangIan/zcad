use std::sync::Arc;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;
use winit::platform::web::WindowAttributesExtWebSys;
use winit::{
    event_loop::EventLoop,
    window::{Window as WinitWindow, WindowAttributes},
};

use hycad_commands::CommandManager;
use hycad_core::{CadRenderer, Scene};
use hycad_parser::DxfParser;
use hycad_ui_egui::{CadUI, UIEvent};

mod app_state;
mod export_manager;
mod progressive_loader;
mod responsive_design;
mod viewport_interaction;
mod web_canvas;
mod web_error_handler;
mod web_file_handler;

pub use app_state::WebAppState;
pub use export_manager::{ExportManager, ExportOptions};
pub use progressive_loader::{BundleOptimizer, CodeSplitter, ProgressiveLoader};
pub use responsive_design::{ResponsiveDesignManager, UILayout};
pub use viewport_interaction::{InteractionEvent, ViewportInteraction};
pub use web_canvas::WebCanvasManager;
pub use web_error_handler::{ErrorSeverity, WebError, WebErrorHandler};
pub use web_file_handler::WebFileHandler;

/// Main WebAssembly cloud application
#[wasm_bindgen]
pub struct CloudApp {
    renderer: Option<CadRenderer>,
    ui: CadUI,
    scene: Scene,
    command_manager: CommandManager,
    canvas_manager: WebCanvasManager,
    file_handler: WebFileHandler,
    app_state: WebAppState,
    progressive_loader: ProgressiveLoader,
    bundle_optimizer: BundleOptimizer,
    responsive_design: ResponsiveDesignManager,
    error_handler: WebErrorHandler,
    export_manager: ExportManager,
    viewport_interaction: ViewportInteraction,
}

#[wasm_bindgen]
impl CloudApp {
    pub fn new() -> Self {
        console_error_panic_hook::set_once();

        Self {
            renderer: None,
            ui: CadUI::new(),
            scene: Scene::new(),
            command_manager: CommandManager::new(),
            canvas_manager: WebCanvasManager::new(),
            file_handler: WebFileHandler::new(),
            app_state: WebAppState::new(),
            progressive_loader: ProgressiveLoader::new(),
            bundle_optimizer: BundleOptimizer::new(),
            responsive_design: ResponsiveDesignManager::new().unwrap_or_else(|_| {
                // Create a minimal fallback
                ResponsiveDesignManager {
                    breakpoints: std::collections::HashMap::new(),
                    current_breakpoint: "desktop".to_string(),
                    media_queries: std::collections::HashMap::new(),
                    orientation: "landscape".to_string(),
                }
            }),
            error_handler: WebErrorHandler::new(),
            export_manager: ExportManager::new(),
            viewport_interaction: ViewportInteraction::new(),
        }
    }

    /// Initialize the application with a canvas element
    pub async fn initialize(&mut self, canvas: HtmlCanvasElement) -> Result<(), JsValue> {
        // Set up the canvas for WGPU
        self.canvas_manager.setup_canvas(&canvas)?;

        // Create winit window from canvas
        let event_loop = EventLoop::new().map_err(|e| JsValue::from_str(&e.to_string()))?;
        let window = self.create_window(&event_loop, &canvas).await?;

        // Initialize WGPU renderer
        let renderer = CadRenderer::new_for_web(window)
            .await
            .map_err(|e| JsValue::from_str(&format!("Failed to create renderer: {:?}", e)))?;

        self.renderer = Some(renderer);

        // Set up file handling
        self.file_handler.setup_file_handlers()?;

        Ok(())
    }

    async fn create_window(
        &self,
        event_loop: &EventLoop<()>,
        canvas: &HtmlCanvasElement,
    ) -> Result<Arc<WinitWindow>, JsValue> {
        let mut attributes = WindowAttributes::default();
        attributes = attributes.with_canvas(Some(canvas.clone()));
        let window = event_loop
            .create_window(attributes)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;

        Ok(Arc::new(window))
    }

    /// Handle file upload from web interface
    pub async fn load_file(&mut self, file_data: &[u8], filename: &str) -> Result<(), JsValue> {
        let parser = DxfParser::new();
        let geometry = parser
            .parse_bytes(file_data)
            .map_err(|e| JsValue::from_str(&format!("Parse error: {:?}", e)))?;

        self.scene.update_geometry(geometry);

        if let Some(renderer) = &mut self.renderer {
            renderer
                .update_scene(&self.scene)
                .map_err(|e| JsValue::from_str(&format!("Render update error: {:?}", e)))?;
        }

        self.app_state.set_file_loaded(filename.to_string());
        Ok(())
    }

    /// Render the current frame
    pub fn render(&mut self) -> Result<(), JsValue> {
        if let Some(renderer) = &mut self.renderer {
            // Update scene view transform
            let view_transform = self.app_state.get_view_transform();
            
            // Debug: log view transform every 60 frames (once per second at 60fps)
            static mut FRAME_COUNT: u32 = 0;
            unsafe {
                FRAME_COUNT += 1;
                if FRAME_COUNT % 60 == 0 {
                    web_sys::console::log_1(
                        &format!(
                            "Render: translation=({:.2}, {:.2}), scale={:.4}",
                            view_transform.translation.x,
                            view_transform.translation.y,
                            view_transform.scale
                        )
                        .into(),
                    );
                }
            }
            
            self.scene.set_view_transform(view_transform.clone());

            renderer
                .render_with_transform(&view_transform)
                .map_err(|e| JsValue::from_str(&format!("Render error: {:?}", e)))?;
        }
        Ok(())
    }

    /// Handle window resize
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        if let Some(renderer) = &mut self.renderer {
            renderer
                .resize(width, height)
                .map_err(|e| JsValue::from_str(&format!("Resize error: {:?}", e)))?;
        }
        self.app_state.set_viewport_size(width, height);
        Ok(())
    }

    /// Handle mouse events with pan support
    pub fn handle_mouse_event(
        &mut self,
        event_type: &str,
        x: f64,
        y: f64,
        button: Option<u32>,
    ) -> Result<(), JsValue> {
        let ui_event = match event_type {
            "mousedown" => UIEvent::MouseDown {
                x,
                y,
                button: button.unwrap_or(0),
            },
            "mouseup" => UIEvent::MouseUp {
                x,
                y,
                button: button.unwrap_or(0),
            },
            "mousemove" => UIEvent::MouseMove { x, y },
            _ => return Ok(()),
        };

        let commands = self.ui.handle_event(ui_event);
        for command in commands {
            let trait_command = command.to_command_trait();
            let delta = self
                .command_manager
                .execute_command(trait_command)
                .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

            // Apply the delta to the scene and the renderer
            self.scene.apply_delta(delta.clone());
            if let Some(renderer) = &mut self.renderer {
                renderer.update_geometry(delta);
            }
        }

        Ok(())
    }

    /// Handle pan operation
    pub fn pan(&mut self, dx: f64, dy: f64) -> Result<(), JsValue> {
        web_sys::console::log_1(&format!("Pan: dx={}, dy={}", dx, dy).into());
        self.app_state.pan(dx, dy);
        let transform = self.app_state.get_view_transform();
        web_sys::console::log_1(
            &format!(
                "View transform: translation=({}, {}), scale={}",
                transform.translation.x, transform.translation.y, transform.scale
            )
            .into(),
        );
        
        // CRITICAL: Trigger re-render after pan
        self.render()?;
        
        Ok(())
    }

    /// Handle mouse wheel events for zooming
    pub fn handle_wheel_event(&mut self, x: f64, y: f64, delta_y: f64) -> Result<(), JsValue> {
        web_sys::console::log_1(
            &format!("Wheel event: x={}, y={}, delta_y={}", x, y, delta_y).into(),
        );

        // Use smoother zoom calculation
        let zoom_factor = 1.0 - (delta_y * 0.001);

        web_sys::console::log_1(&format!("Zoom factor: {}", zoom_factor).into());

        // Get viewport size for proper coordinate transformation
        let (viewport_width, viewport_height) = self.app_state.get_viewport_size();

        // Convert screen coordinates to viewport-relative coordinates
        let center_x = x;
        let center_y = y;

        // Zoom at mouse position for natural feel
        self.app_state.zoom(zoom_factor, center_x, center_y);

        let transform = self.app_state.get_view_transform();
        web_sys::console::log_1(
            &format!(
                "After zoom: translation=({}, {}), scale={}",
                transform.translation.x, transform.translation.y, transform.scale
            )
            .into(),
        );

        Ok(())
    }

    /// Handle mouse down event for viewport interaction
    pub fn handle_mouse_down_viewport(
        &mut self,
        button: u32,
        x: f64,
        y: f64,
    ) -> Result<(), JsValue> {
        // Middle mouse button (1) or right mouse button (2) for panning
        if button == 1 || button == 2 {
            // Store initial position for pan calculation
            // This will be handled by the viewport_interaction module
        }
        Ok(())
    }

    /// Handle mouse up event for viewport interaction
    pub fn handle_mouse_up_viewport(&mut self, button: u32) -> Result<(), JsValue> {
        // End panning if middle or right mouse button released
        Ok(())
    }

    /// Handle mouse move event for viewport interaction
    pub fn handle_mouse_move_viewport(
        &mut self,
        x: f64,
        y: f64,
        buttons: u32,
    ) -> Result<(), JsValue> {
        // Check if middle mouse button (button mask 4) or right button (mask 2) is pressed
        if (buttons & 4) != 0 || (buttons & 2) != 0 {
            // Pan the viewport
            // Delta will be calculated from previous position
        }
        Ok(())
    }

    /// Fit view to show all content
    pub fn fit_view(&mut self) -> Result<(), JsValue> {
        let geometry = self.scene.get_geometry();
        web_sys::console::log_1(
            &format!("fit_view: entity count = {}", geometry.entities.len()).into(),
        );
        
        if !geometry.entities.is_empty() {
            let bounds = geometry.bounds;
            web_sys::console::log_1(
                &format!(
                    "Bounds: min=({}, {}), max=({}, {})",
                    bounds.min.x, bounds.min.y, bounds.max.x, bounds.max.y
                )
                .into(),
            );
            
            self.app_state
                .fit_to_content(Some((bounds.min, bounds.max)));
                
            let transform = self.app_state.get_view_transform();
            web_sys::console::log_1(
                &format!(
                    "After fit: translation=({}, {}), scale={}",
                    transform.translation.x, transform.translation.y, transform.scale
                )
                .into(),
            );
            
            // CRITICAL: Trigger re-render after fit view
            self.render()?;
        }
        Ok(())
    }

    /// Reset view to default
    pub fn reset_view(&mut self) -> Result<(), JsValue> {
        self.app_state.reset_view();
        // CRITICAL: Trigger re-render after reset view
        self.render()?;
        Ok(())
    }

    /// Handle keyboard events
    pub fn handle_keyboard_event(&mut self, event_type: &str, key: &str) -> Result<(), JsValue> {
        let ui_event = match event_type {
            "keydown" => UIEvent::KeyDown {
                key: key.to_string(),
            },
            "keyup" => UIEvent::KeyUp {
                key: key.to_string(),
            },
            _ => return Ok(()),
        };

        let commands = self.ui.handle_event(ui_event);
        for command in commands {
            let trait_command = command.to_command_trait();
            let delta = self
                .command_manager
                .execute_command(trait_command)
                .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

            // Apply the delta to the scene and the renderer
            self.scene.apply_delta(delta.clone());
            if let Some(renderer) = &mut self.renderer {
                renderer.update_geometry(delta);
            }
        }

        Ok(())
    }

    /// Get current application state for UI
    pub fn get_app_state(&self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.app_state).unwrap()
    }

    // ... (existing code) ...

    /// Load a feature module on demand
    pub async fn load_feature(&mut self, feature_name: &str) -> Result<(), JsValue> {
        let code_splitter = CodeSplitter::new();
        match code_splitter.load_feature(feature_name).await {
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Get bundle optimization analysis
    pub fn get_bundle_analysis(&self) -> String {
        let analysis = self.bundle_optimizer.analyze_bundle_size();
        serde_json::to_string(&serde_json::json!({
            "estimated_size_mb": analysis.estimated_size_mb,
            "memory_usage_mb": analysis.memory_usage_mb,
            "optimization_suggestions": analysis.optimization_suggestions
        }))
        .unwrap_or_else(|_| "{}".to_string())
    }

    /// Apply runtime optimizations
    pub fn optimize_performance(&self) {
        self.bundle_optimizer.apply_runtime_optimizations();
    }

    /// Setup offline support
    pub async fn setup_offline_support(&self) -> Result<(), JsValue> {
        self.file_handler.setup_offline_support().await
    }

    /// Export current geometry to file
    pub async fn export_geometry(
        &mut self,
        format: &str,
        filename: Option<String>,
    ) -> Result<(), JsValue> {
        let options = ExportOptions {
            format: format.to_string(),
            filename,
            ..Default::default()
        };

        let geometry = self.scene.get_geometry();
        self.export_manager
            .export_geometry(&geometry, options)
            .await
    }

    /// Handle responsive design changes
    pub fn handle_responsive_change(&mut self) -> Result<(), JsValue> {
        // Apply responsive styles
        self.responsive_design.apply_responsive_styles()?;

        // Get optimal canvas size
        let (width, height) = self.responsive_design.get_optimal_canvas_size()?;
        self.resize(width, height)?;

        // Update UI layout based on current screen
        let _layout = self.responsive_design.get_recommended_layout();

        Ok(())
    }

    /// Handle application errors
    pub fn handle_error(&mut self, error_type: &str, message: &str) -> Result<(), JsValue> {
        let web_error = WebError {
            error_type: error_type.to_string(),
            message: message.to_string(),
            stack_trace: None,
            timestamp: js_sys::Date::now() as u64,
            user_agent: web_sys::window()
                .and_then(|w| w.navigator().user_agent().ok())
                .unwrap_or_default(),
            url: web_sys::window()
                .and_then(|w| w.location().href().ok())
                .unwrap_or_default(),
            severity: ErrorSeverity::Error,
            context: std::collections::HashMap::new(),
            recovery_attempted: false,
        };

        self.error_handler.handle_error(web_error)
    }

    /// Get current responsive design info
    pub fn get_responsive_info(&self) -> String {
        serde_json::to_string(&serde_json::json!({
            "breakpoint": self.responsive_design.get_current_breakpoint(),
            "orientation": self.responsive_design.get_orientation(),
            "is_mobile": self.responsive_design.is_mobile(),
            "is_tablet": self.responsive_design.is_tablet(),
            "is_desktop": self.responsive_design.is_desktop(),
            "layout": format!("{:?}", self.responsive_design.get_recommended_layout())
        }))
        .unwrap_or_else(|_| "{}".to_string())
    }

    /// Get supported export formats
    pub fn get_export_formats(&self) -> Vec<String> {
        self.export_manager
            .get_supported_formats()
            .iter()
            .map(|f| format!("{} (*.{})", f.name, f.extension))
            .collect()
    }
}

/// WebAssembly entry point
#[wasm_bindgen(start)]
pub fn main() {
    console_log::init_with_level(log::Level::Info).expect("Failed to initialize logger");
}

/// Create a new cloud application instance
#[wasm_bindgen]
pub fn create_cloud_app() -> CloudApp {
    CloudApp::new()
}

/// Initialize the application with a canvas
#[wasm_bindgen]
pub async fn initialize_app(app: &mut CloudApp, canvas: HtmlCanvasElement) -> Result<(), JsValue> {
    app.initialize(canvas).await
}

/// Export geometry to a file
#[wasm_bindgen]
pub async fn export_geometry(
    app: &mut CloudApp,
    format: &str,
    filename: Option<String>,
) -> Result<(), JsValue> {
    app.export_geometry(format, filename).await
}

/// Handle responsive design changes
#[wasm_bindgen]
pub fn handle_responsive_change(app: &mut CloudApp) -> Result<(), JsValue> {
    app.handle_responsive_change()
}

/// Handle application errors
#[wasm_bindgen]
pub fn handle_error(app: &mut CloudApp, error_type: &str, message: &str) -> Result<(), JsValue> {
    app.handle_error(error_type, message)
}

/// Get responsive design information
#[wasm_bindgen]
pub fn get_responsive_info(app: &CloudApp) -> String {
    app.get_responsive_info()
}

/// Get supported export formats
#[wasm_bindgen]
pub fn get_export_formats(app: &CloudApp) -> Vec<String> {
    app.get_export_formats()
}

/// Handle mouse wheel event for zooming
#[wasm_bindgen]
pub fn handle_wheel_event(app: &mut CloudApp, x: f64, y: f64, delta_y: f64) -> Result<(), JsValue> {
    app.handle_wheel_event(x, y, delta_y)
}

/// Fit view to show all content
#[wasm_bindgen]
pub fn fit_view(app: &mut CloudApp) -> Result<(), JsValue> {
    app.fit_view()
}

/// Reset view to default
#[wasm_bindgen]
pub fn reset_view(app: &mut CloudApp) -> Result<(), JsValue> {
    app.reset_view()
}

/// Handle pan operation
#[wasm_bindgen]
pub fn pan(app: &mut CloudApp, dx: f64, dy: f64) -> Result<(), JsValue> {
    app.pan(dx, dy)
}

/// Get bundle analysis information
#[wasm_bindgen]
pub fn get_bundle_analysis(app: &CloudApp) -> String {
    app.get_bundle_analysis()
}

/// Apply performance optimizations
#[wasm_bindgen]
pub fn optimize_performance(app: &CloudApp) {
    app.optimize_performance()
}
