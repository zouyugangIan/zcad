use std::sync::Arc;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use winit::{
    event_loop::EventLoop,
    window::{Window as WinitWindow, WindowAttributes},
};

use hycad_commands::CommandManager;
use hycad_core::{CadRenderer, Scene};
use hycad_core_types::geometry_store::GeometryStore;
use hycad_core_types::{BoundingBox, Entity, GeometryData, GeometryDelta, Point2D, ViewTransform};
use hycad_parser::DxfParser;
use hycad_ui_egui::{CadUI, UIEvent};
use std::collections::{HashMap, HashSet};

const ENABLE_RENDER_DIAGNOSTIC_LOGS: bool = false;
const API_SCHEMA_VERSION: &str = "2026.2";
const API_BUILD_ID: &str = concat!(env!("CARGO_PKG_NAME"), "@", env!("CARGO_PKG_VERSION"));
const VIEW_HISTORY_CAPACITY: usize = 64;

mod api_contract;
mod app_state;
pub mod collaboration_bridge;
mod command_feedback;
mod command_parser;
mod export_manager;
pub mod network_client;
mod progressive_loader;
mod responsive_design;
mod snap_manager;
mod text_renderer;
mod viewport_interaction;
mod web_canvas;
mod web_error_handler;
mod web_file_handler;

pub use api_contract::{BoundsContract, GeometryInfoContract, PointContract, RenderStatsContract, ViewportContract};
pub use app_state::WebAppState;
pub use collaboration_bridge::{
    CollaborationBridge, CollaborationBridgeConfig, CollaborationStats, SyncFrame, SyncFrameKind,
};
pub use command_feedback::{CommandFeedbackSystem, FeedbackMessage, FeedbackState, FeedbackType};
pub use command_parser::{CommandParser, ParsedCommand};
pub use export_manager::{ExportManager, ExportOptions};
pub use network_client::{CancellationToken, NetworkClient, NetworkClientConfig};
pub use progressive_loader::{
    detect_parallel_mode, BundleOptimizer, CodeSplitter, ProgressiveLoader, WebParallelMode,
};
pub use responsive_design::{ResponsiveDesignManager, UILayout};
pub use snap_manager::{SnapManager, SnapModes, SnapPoint, SnapType};
pub use text_renderer::TextRenderer;
pub use viewport_interaction::{InteractionEvent, ViewportInteraction};
pub use web_canvas::WebCanvasManager;
pub use web_error_handler::{ErrorSeverity, WebError, WebErrorHandler};
pub use web_file_handler::WebFileHandler;

/// Main WebAssembly cloud application
#[wasm_bindgen]
pub struct CloudApp {
    renderer: Option<CadRenderer>,
    text_renderer: Option<TextRenderer>,
    ui: CadUI,
    scene: Scene,
    command_manager: CommandManager,
    command_parser: CommandParser,
    command_feedback: CommandFeedbackSystem,
    #[cfg(target_arch = "wasm32")]
    canvas_manager: WebCanvasManager,
    file_handler: WebFileHandler,
    app_state: WebAppState,
    bundle_optimizer: BundleOptimizer,
    responsive_design: ResponsiveDesignManager,
    error_handler: WebErrorHandler,
    export_manager: ExportManager,
    snap_manager: SnapManager,
    geometry_store: Option<GeometryStore>,
    view_history: Vec<ViewTransform>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionModifier {
    Replace,
    Add,
    Toggle,
}

impl SelectionModifier {
    fn from_str(modifier: &str) -> Self {
        match modifier.to_lowercase().as_str() {
            "add" | "shift" => SelectionModifier::Add,
            "toggle" | "ctrl" | "control" => SelectionModifier::Toggle,
            "replace" | "set" | "" => SelectionModifier::Replace,
            _ => SelectionModifier::Replace,
        }
    }

    fn as_str(&self) -> &'static str {
        match self {
            SelectionModifier::Replace => "replace",
            SelectionModifier::Add => "add",
            SelectionModifier::Toggle => "toggle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoxSelectionMode {
    Window,
    Crossing,
}

impl BoxSelectionMode {
    fn from_mode(mode: &str, start_x: f64, end_x: f64) -> Self {
        match mode.to_lowercase().as_str() {
            "window" => BoxSelectionMode::Window,
            "crossing" => BoxSelectionMode::Crossing,
            _ => {
                if end_x >= start_x {
                    BoxSelectionMode::Window
                } else {
                    BoxSelectionMode::Crossing
                }
            }
        }
    }

    fn as_str(&self) -> &'static str {
        match self {
            BoxSelectionMode::Window => "window",
            BoxSelectionMode::Crossing => "crossing",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SelectionRect {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl SelectionRect {
    fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self {
            min_x: x1.min(x2),
            min_y: y1.min(y2),
            max_x: x1.max(x2),
            max_y: y1.max(y2),
        }
    }

    fn contains_point(&self, point: hycad_core_types::Point2D) -> bool {
        point.x >= self.min_x
            && point.x <= self.max_x
            && point.y >= self.min_y
            && point.y <= self.max_y
    }

    fn contains_bounds(&self, bounds: &hycad_core_types::BoundingBox) -> bool {
        bounds.min.x >= self.min_x
            && bounds.max.x <= self.max_x
            && bounds.min.y >= self.min_y
            && bounds.max.y <= self.max_y
    }

    fn intersects_bounds(&self, bounds: &hycad_core_types::BoundingBox) -> bool {
        !(bounds.max.x < self.min_x
            || bounds.min.x > self.max_x
            || bounds.max.y < self.min_y
            || bounds.min.y > self.max_y)
    }

    fn corners(&self) -> [hycad_core_types::Point2D; 4] {
        [
            hycad_core_types::Point2D::new(self.min_x, self.min_y),
            hycad_core_types::Point2D::new(self.max_x, self.min_y),
            hycad_core_types::Point2D::new(self.max_x, self.max_y),
            hycad_core_types::Point2D::new(self.min_x, self.max_y),
        ]
    }
}

#[wasm_bindgen]
impl CloudApp {
    pub fn new() -> Self {
        console_error_panic_hook::set_once();

        Self {
            renderer: None,
            text_renderer: None,
            ui: CadUI::new(),
            scene: Scene::new(),
            command_manager: CommandManager::new(),
            command_parser: CommandParser::new(),
            command_feedback: CommandFeedbackSystem::new(),
            #[cfg(target_arch = "wasm32")]
            canvas_manager: WebCanvasManager::new(),
            file_handler: WebFileHandler::new(),
            app_state: WebAppState::new(),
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
            snap_manager: SnapManager::new(),
            geometry_store: None,
            view_history: Vec::with_capacity(VIEW_HISTORY_CAPACITY),
        }
    }

    fn record_view_history_snapshot(&mut self) {
        let current = self.app_state.get_view_transform();

        if let Some(last) = self.view_history.last() {
            if last == &current {
                return;
            }
        }

        if self.view_history.len() >= VIEW_HISTORY_CAPACITY {
            self.view_history.remove(0);
        }

        self.view_history.push(current);
    }

    /// Initialize the application with a canvas element
    #[cfg(target_arch = "wasm32")]
    pub async fn initialize(
        &mut self,
        canvas: HtmlCanvasElement,
        backend_preference: Option<String>,
    ) -> Result<(), JsValue> {
        // Set up the canvas for WGPU
        self.canvas_manager.setup_canvas(&canvas)?;

        let force_gl_fallback = matches!(
            backend_preference.as_deref(),
            Some("gl") | Some("webgl") | Some("webgl2")
        );

        // Create event loop
        let event_loop = EventLoop::builder()
            .build()
            .map_err(|e| JsValue::from_str(&e.to_string()))?;

        // Create window with canvas (for future use with winit integration)
        let _window = self.create_window(&event_loop, &canvas)?;

        // Initialize WGPU renderer
        let renderer = CadRenderer::new_from_canvas_with_backend(canvas.clone(), force_gl_fallback)
            .await
            .map_err(|e| JsValue::from_str(&format!("Failed to create renderer: {:?}", e)))?;

        self.renderer = Some(renderer);

        // Create text overlay canvas
        let text_canvas = self.create_text_overlay_canvas(&canvas)?;
        let text_renderer = TextRenderer::new(text_canvas)?;
        self.text_renderer = Some(text_renderer);

        // Set up file handling
        self.file_handler.setup_file_handlers()?;

        // Apply lineweight settings from localStorage to renderer
        let lw_settings = self.app_state.get_lineweight_settings();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_lineweight_display_enabled(lw_settings.enabled);
            renderer.set_lineweight_scale(lw_settings.scale);
        }

        // CRITICAL FIX: Render initial frame to clear screen
        // This prevents the "blank screen" issue before the first animation frame
        if let Some(renderer) = &mut self.renderer {
            renderer
                .render()
                .map_err(|e| JsValue::from_str(&format!("Initial render failed: {:?}", e)))?;
        }

        web_sys::console::log_1(
            &format!(
                "[INIT] Lineweight settings loaded: enabled={}, scale={:.2}",
                lw_settings.enabled, lw_settings.scale
            )
            .into(),
        );

        Ok(())
    }

    /// Initialize the application with a canvas element (non-wasm stub)
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn initialize(
        &mut self,
        _canvas: HtmlCanvasElement,
        _backend_preference: Option<String>,
    ) -> Result<(), JsValue> {
        Err(JsValue::from_str(
            "CloudApp is only supported on wasm32 target",
        ))
    }

    /// Create a transparent canvas overlay for text rendering
    #[cfg(target_arch = "wasm32")]
    fn create_text_overlay_canvas(
        &self,
        webgl_canvas: &HtmlCanvasElement,
    ) -> Result<HtmlCanvasElement, JsValue> {
        use wasm_bindgen::JsCast;

        let window = web_sys::window().ok_or_else(|| JsValue::from_str("No window object"))?;
        let document = window
            .document()
            .ok_or_else(|| JsValue::from_str("No document object"))?;

        // Create overlay canvas
        let overlay = document
            .create_element("canvas")?
            .dyn_into::<HtmlCanvasElement>()?;

        // Set ID for debugging
        overlay.set_id("text-overlay-canvas");

        // Get WebGL canvas dimensions
        let canvas_width = webgl_canvas.width();
        let canvas_height = webgl_canvas.height();

        // Set canvas pixel dimensions
        overlay.set_width(canvas_width);
        overlay.set_height(canvas_height);

        // Position overlay on top of WebGL canvas
        let style = overlay.style();
        style.set_property("position", "absolute")?;
        style.set_property("left", "0")?;
        style.set_property("top", "0")?;
        style.set_property("width", &format!("{}px", canvas_width))?;
        style.set_property("height", &format!("{}px", canvas_height))?;
        style.set_property("pointer-events", "none")?;
        style.set_property("z-index", "5")?;

        // Append to canvas parent container
        if let Some(parent) = webgl_canvas.parent_element() {
            parent.append_child(&overlay)?;
        }

        web_sys::console::log_1(
            &format!(
                "Text overlay canvas created: {}x{}",
                canvas_width, canvas_height
            )
            .into(),
        );

        Ok(overlay)
    }

    #[cfg(target_arch = "wasm32")]
    #[allow(dead_code)]
    fn create_window(
        &self,
        event_loop: &EventLoop<()>,
        canvas: &HtmlCanvasElement,
    ) -> Result<Arc<WinitWindow>, JsValue> {
        use winit::platform::web::WindowAttributesExtWebSys;

        let attributes = WindowAttributes::default().with_canvas(Some(canvas.clone()));

        #[allow(deprecated)]
        let window = event_loop
            .create_window(attributes)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;

        Ok(Arc::new(window))
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[allow(dead_code)]
    fn create_window(
        &self,
        event_loop: &EventLoop<()>,
        _canvas: &HtmlCanvasElement,
    ) -> Result<Arc<WinitWindow>, JsValue> {
        let attributes = WindowAttributes::default();
        #[allow(deprecated)]
        let window = event_loop
            .create_window(attributes)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;

        Ok(Arc::new(window))
    }

    fn log_geometry_stats(&self, geometry: &GeometryData) {
        let mut line_count = 0;
        let mut circle_count = 0;
        let mut arc_count = 0;
        let mut text_count = 0;
        let mut other_count = 0;

        for entity in &geometry.entities {
            match entity {
                hycad_core_types::Entity::Line { .. } => line_count += 1,
                hycad_core_types::Entity::Circle { .. } => circle_count += 1,
                hycad_core_types::Entity::Arc { .. } => arc_count += 1,
                hycad_core_types::Entity::Text { .. } => text_count += 1,
                _ => other_count += 1,
            }
        }

        web_sys::console::log_1(
            &format!(
                "[LOAD] Loaded {} entities: {} lines, {} circles, {} arcs, {} text, {} other",
                geometry.entities.len(),
                line_count,
                circle_count,
                arc_count,
                text_count,
                other_count
            )
            .into(),
        );

        web_sys::console::log_1(
            &format!(
                "[LOAD] Bounds: min=({:.2}, {:.2}), max=({:.2}, {:.2}), size=({:.2}, {:.2})",
                geometry.bounds.min.x,
                geometry.bounds.min.y,
                geometry.bounds.max.x,
                geometry.bounds.max.y,
                geometry.bounds.max.x - geometry.bounds.min.x,
                geometry.bounds.max.y - geometry.bounds.min.y
            )
            .into(),
        );

        web_sys::console::log_1(&format!("[LOAD] {} layers", geometry.layers.len()).into());
    }

    fn set_geometry(&mut self, geometry: GeometryData) {
        self.geometry_store = Some(GeometryStore::from_owned(geometry.clone()));
        self.scene.update_geometry(geometry.clone());
        if let Some(renderer) = &mut self.renderer {
            renderer.set_geometry(geometry);
        }
    }

    fn apply_delta_to_store(&mut self, delta: &GeometryDelta) -> Result<(), JsValue> {
        if let Some(store) = &mut self.geometry_store {
            let geometry = store.ensure_owned().map_err(|e| {
                JsValue::from_str(&format!("Geometry store materialize error: {}", e))
            })?;
            delta.apply_to(geometry);
        }
        Ok(())
    }

    fn set_store_from_snapshot(&mut self, store: GeometryStore) {
        self.geometry_store = Some(store);
    }

    fn apply_geometry_with_bounds(
        &mut self,
        geometry: GeometryData,
        filename: &str,
        entity_count: usize,
        bounds: BoundingBox,
    ) -> Result<(), JsValue> {
        self.set_geometry(geometry);
        self.app_state.set_file_loaded(filename.to_string());
        self.fit_view_for_bounds(entity_count, bounds)
    }

    /// Handle file upload from web interface
    pub async fn load_file(&mut self, file_data: &[u8], filename: &str) -> Result<(), JsValue> {
        let t_start = js_sys::Date::now();
        web_sys::console::log_1(
            &format!("[LOAD] Parsing {} ({} bytes)", filename, file_data.len()).into(),
        );

        let parser = DxfParser::new();
        let geometry = parser.parse_bytes(file_data).map_err(|e| {
            web_sys::console::error_1(&format!("[LOAD] Parse error: {:?}", e).into());
            JsValue::from_str(&format!("Parse error: {:?}", e))
        })?;

        self.log_geometry_stats(&geometry);
        let entity_count = geometry.entities.len();
        let bounds = geometry.bounds.clone();
        self.apply_geometry_with_bounds(geometry, filename, entity_count, bounds)?;

        let t_total = js_sys::Date::now() - t_start;
        web_sys::console::log_1(&format!("✓ Loaded in {:.1}s", t_total / 1000.0).into());
        web_sys::console::log_1(&"[LOAD] Complete!".into());

        Ok(())
    }

    /// Load rkyv-serialized geometry data (worker/streaming path)
    pub fn load_geometry_rkyv(
        &mut self,
        data: js_sys::Uint8Array,
        filename: &str,
    ) -> Result<(), JsValue> {
        let bytes = data.to_vec();

        // R3: prefer loading as Archived container first.
        let store = GeometryStore::from_snapshot_bytes(&bytes)
            .map_err(|e| JsValue::from_str(&format!("Rkyv decode error: {}", e)))?;

        let view = store.as_view();
        let entity_count = view.entity_count();
        let layer_count = view.layer_count();
        let bounds = view.bounds();

        web_sys::console::log_1(
            &format!(
                "[LOAD] rkyv container ready: {} entities, {} layers",
                entity_count, layer_count
            )
            .into(),
        );

        // Renderer currently consumes owned geometry, so materialize from a clone.
        // The original archived store is kept for R5 edit-path lazy materialization.
        let geometry = store
            .clone()
            .into_owned()
            .map_err(|e| JsValue::from_str(&format!("Rkyv materialize error: {}", e)))?;

        self.log_geometry_stats(&geometry);
        self.apply_geometry_with_bounds(geometry, filename, entity_count, bounds)?;
        self.set_store_from_snapshot(store);
        Ok(())
    }

    /// Check if rendering is needed (event-driven rendering)
    /// Returns true if any dirty flag is set, false if no render needed
    /// Use this in JS render loop to skip unnecessary renders
    pub fn needs_render(&self) -> bool {
        if let Some(renderer) = &self.renderer {
            renderer.needs_render()
        } else {
            false
        }
    }

    /// Force invalidation to trigger a render
    pub fn invalidate(&mut self) {
        if let Some(renderer) = &mut self.renderer {
            renderer.invalidate();
        }
    }

    /// Render the current frame
    pub fn render(&mut self) -> Result<(), JsValue> {
        if let Some(renderer) = &mut self.renderer {
            // Update scene view transform
            let view_transform = self.app_state.get_view_transform();

            if ENABLE_RENDER_DIAGNOSTIC_LOGS {
                // Diagnostic logs are gated to avoid adding overhead in normal runs.
                static mut FRAME_COUNT: u32 = 0;
                static mut LAST_LOG_TIME: f64 = 0.0;
                unsafe {
                    FRAME_COUNT += 1;
                    let now = js_sys::Date::now();

                    // Log every 5 seconds and only if there are entities.
                    if now - LAST_LOG_TIME > 5000.0 {
                        let geometry = self.scene.get_geometry();
                        if !geometry.entities.is_empty() {
                            web_sys::console::log_1(
                                &format!(
                                    "[RENDER] {} entities, scale={:.3}",
                                    geometry.entities.len(),
                                    view_transform.scale
                                )
                                .into(),
                            );
                        }
                        LAST_LOG_TIME = now;
                    }
                }
            }

            self.scene.set_view_transform(view_transform.clone());

            // Convert app_state ViewTransform to renderer ViewTransform
            let renderer_transform = hycad_core::ViewTransform {
                translation: glam::Vec2::new(
                    view_transform.translation.x as f32,
                    view_transform.translation.y as f32,
                ),
                scale: view_transform.scale as f32,
                rotation: view_transform.rotation as f32,
            };

            // Set view transform and render
            renderer.set_view_transform(renderer_transform);
            renderer.render().map_err(|e| {
                web_sys::console::error_1(&format!("[RENDER] Error: {:?}", e).into());
                JsValue::from_str(&format!("Render error: {:?}", e))
            })?;

            // Text rendering is now handled by WebGPU (as bounding boxes)
            // Canvas 2D overlay is disabled to avoid coordinate mismatch
        }
        Ok(())
    }

    /// Handle window resize
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        // Only log significant size changes (>100px difference)
        use std::sync::atomic::{AtomicU32, Ordering};
        static LAST_WIDTH: AtomicU32 = AtomicU32::new(0);
        static LAST_HEIGHT: AtomicU32 = AtomicU32::new(0);

        let last_w = LAST_WIDTH.load(Ordering::Relaxed);
        let last_h = LAST_HEIGHT.load(Ordering::Relaxed);
        let width_diff = (width as i32 - last_w as i32).abs();
        let height_diff = (height as i32 - last_h as i32).abs();
        if width_diff > 100 || height_diff > 100 {
            web_sys::console::log_1(&format!("Resize: {}x{}", width, height).into());
            LAST_WIDTH.store(width, Ordering::Relaxed);
            LAST_HEIGHT.store(height, Ordering::Relaxed);
        }

        if let Some(renderer) = &mut self.renderer {
            renderer
                .resize(width, height)
                .map_err(|e| JsValue::from_str(&format!("Resize error: {:?}", e)))?;
        }

        // Resize text overlay canvas
        if let Some(text_renderer) = &mut self.text_renderer {
            text_renderer.resize(width, height);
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
            self.apply_delta_to_store(&delta)?;
            self.scene.apply_delta(delta.clone());
            if let Some(renderer) = &mut self.renderer {
                renderer.update_geometry(delta);
            }
        }

        Ok(())
    }

    /// Handle pan operation
    pub fn pan(&mut self, dx: f64, dy: f64) -> Result<(), JsValue> {
        self.record_view_history_snapshot();
        self.app_state.pan(dx, dy);

        // Mark view as dirty for event-driven rendering
        if let Some(renderer) = &mut self.renderer {
            renderer.invalidate_view();
        }

        Ok(())
    }

    /// Zoom by a factor (e.g., 1.2 to zoom in, 0.8 to zoom out)
    pub fn zoom(&mut self, factor: f64) -> Result<(), JsValue> {
        self.record_view_history_snapshot();
        let (width, height) = self.app_state.get_viewport_size();
        let center_x = width as f64 / 2.0;
        let center_y = height as f64 / 2.0;

        self.app_state.zoom(factor, center_x, center_y);

        // Mark view as dirty for event-driven rendering
        if let Some(renderer) = &mut self.renderer {
            renderer.invalidate_view();
        }

        Ok(())
    }

    /// Handle mouse wheel events for zooming
    /// Implements smooth, continuous zoom like AutoCAD
    pub fn handle_wheel_event(&mut self, x: f64, y: f64, delta_y: f64) -> Result<(), JsValue> {
        self.record_view_history_snapshot();
        // Use smoother zoom calculation - smaller factor for more gradual zoom
        let zoom_factor = 1.0 - (delta_y * 0.001);

        // Get viewport size for proper coordinate transformation
        let (_viewport_width, _viewport_height) = self.app_state.get_viewport_size();

        // Convert screen coordinates to viewport-relative coordinates
        let center_x = x;
        let center_y = y;

        // Zoom at mouse position for natural feel
        self.app_state.zoom(zoom_factor, center_x, center_y);

        // CRITICAL: Mark view as dirty and render immediately for smooth zoom
        if let Some(renderer) = &mut self.renderer {
            renderer.invalidate_view();
        }

        Ok(())
    }

    /// Handle mouse down event for viewport interaction
    pub fn handle_mouse_down_viewport(
        &mut self,
        button: u32,
        _x: f64,
        _y: f64,
    ) -> Result<(), JsValue> {
        // Middle mouse button (1) or right mouse button (2) for panning
        if button == 1 || button == 2 {
            // Store initial position for pan calculation
            // This will be handled by the viewport_interaction module
        }
        Ok(())
    }

    /// Handle mouse up event for viewport interaction
    pub fn handle_mouse_up_viewport(&mut self, _button: u32) -> Result<(), JsValue> {
        // End panning if middle or right mouse button released
        Ok(())
    }

    /// Handle mouse move event for viewport interaction
    pub fn handle_mouse_move_viewport(
        &mut self,
        _x: f64,
        _y: f64,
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
        self.fit_view_for_bounds(geometry.entities.len(), geometry.bounds)
    }

    fn selection_bounds(&self) -> Option<BoundingBox> {
        let selected_ids = self.app_state.get_selected_entities();
        if selected_ids.is_empty() {
            return None;
        }

        let geometry = self.scene.geometry();
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut found = false;

        for entity in &geometry.entities {
            if !selected_ids.contains(&entity.id()) {
                continue;
            }

            let bounds = entity.bounding_box();
            if !bounds.min.x.is_finite()
                || !bounds.min.y.is_finite()
                || !bounds.max.x.is_finite()
                || !bounds.max.y.is_finite()
            {
                continue;
            }

            min_x = min_x.min(bounds.min.x);
            min_y = min_y.min(bounds.min.y);
            max_x = max_x.max(bounds.max.x);
            max_y = max_y.max(bounds.max.y);
            found = true;
        }

        if !found {
            return None;
        }

        Some(BoundingBox::new(
            Point2D::new(min_x, min_y),
            Point2D::new(max_x, max_y),
        ))
    }

    /// Fit view to current selection extents.
    pub fn fit_view_to_selection(&mut self) -> Result<(), JsValue> {
        let bounds = self
            .selection_bounds()
            .ok_or_else(|| JsValue::from_str("No selected entities to fit"))?;

        self.record_view_history_snapshot();

        self.app_state
            .fit_to_content(Some((bounds.min, bounds.max)));

        if let Some(renderer) = &mut self.renderer {
            renderer.invalidate_view();
        }

        self.render()?;
        Ok(())
    }

    fn fit_view_for_bounds(
        &mut self,
        entity_count: usize,
        bounds: BoundingBox,
    ) -> Result<(), JsValue> {
        if entity_count == 0 {
            web_sys::console::warn_1(&"[FIT] No entities to fit".into());
            return Ok(());
        }

        self.record_view_history_snapshot();

        let width = bounds.max.x - bounds.min.x;
        let height = bounds.max.y - bounds.min.y;

        web_sys::console::log_1(
            &format!(
                "[FIT] Bounds: min=({:.2}, {:.2}), max=({:.2}, {:.2}), size=({:.2} x {:.2})",
                bounds.min.x, bounds.min.y, bounds.max.x, bounds.max.y, width, height
            )
            .into(),
        );

        // Check for degenerate bounds
        if width < 0.001 || height < 0.001 {
            web_sys::console::warn_1(
                &format!("[FIT] Degenerate bounds detected: {}x{}", width, height).into(),
            );
            self.app_state.reset_view();
        } else {
            self.app_state
                .fit_to_content(Some((bounds.min, bounds.max)));
        }

        let transform = self.app_state.get_view_transform();
        web_sys::console::log_1(
            &format!(
                "[FIT] View transform: translation=({:.2}, {:.2}), scale={:.4}",
                transform.translation.x, transform.translation.y, transform.scale
            )
            .into(),
        );

        // Mark view as dirty for event-driven rendering
        if let Some(renderer) = &mut self.renderer {
            renderer.invalidate_view();
        }

        // Trigger render after fit view.
        self.render()?;
        Ok(())
    }

    /// Reset view to default (fit to content)
    pub fn reset_view(&mut self) -> Result<(), JsValue> {
        self.record_view_history_snapshot();
        // Reset view should fit to content, not just reset to identity
        let geometry = self.scene.get_geometry();
        if !geometry.entities.is_empty() {
            let bounds = geometry.bounds;
            self.app_state
                .fit_to_content(Some((bounds.min, bounds.max)));
        } else {
            self.app_state.reset_view();
        }

        // Mark view as dirty for event-driven rendering
        if let Some(renderer) = &mut self.renderer {
            renderer.invalidate_view();
        }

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
            self.apply_delta_to_store(&delta)?;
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

    /// Get geometry information (entity count, bounds, etc.)
    pub fn get_geometry_info(&self) -> JsValue {
        let geometry = self.scene.get_geometry();
        let bounds = &geometry.bounds;
        let text_meta = geometry.build_text_metadata_snapshot();

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "schema_version": API_SCHEMA_VERSION,
            "build_id": API_BUILD_ID,
            "entity_count": geometry.entities.len(),
            "layer_count": geometry.layers.len(),
            "text_metadata": {
                "total_texts": text_meta.total_texts,
                "style_variants": text_meta.style_table.len(),
                "shx_texts": text_meta.shx_texts,
            },
            "bounds": {
                "min": {
                    "x": bounds.min.x,
                    "y": bounds.min.y
                },
                "max": {
                    "x": bounds.max.x,
                    "y": bounds.max.y
                }
            }
        }))
        .unwrap()
    }

    /// Stable geometry API contract (UF-API-T03).
    pub fn get_geometry_info_contract(&self) -> JsValue {
        let raw = self.get_geometry_info();
        let value: serde_json::Value = serde_wasm_bindgen::from_value(raw).unwrap_or_else(|_| serde_json::json!({}));

        let bounds = value.get("bounds").cloned().unwrap_or_else(|| serde_json::json!({}));

        let contract = GeometryInfoContract {
            schema_version: value
                .get("schema_version")
                .and_then(|v| v.as_str())
                .unwrap_or(API_SCHEMA_VERSION)
                .to_string(),
            build_id: value
                .get("build_id")
                .and_then(|v| v.as_str())
                .unwrap_or(API_BUILD_ID)
                .to_string(),
            entity_count: value.get("entity_count").and_then(|v| v.as_u64()).unwrap_or(0),
            layer_count: value.get("layer_count").and_then(|v| v.as_u64()).unwrap_or(0),
            bounds: BoundsContract {
                min: PointContract {
                    x: bounds
                        .get("min")
                        .and_then(|v| v.get("x"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0),
                    y: bounds
                        .get("min")
                        .and_then(|v| v.get("y"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0),
                },
                max: PointContract {
                    x: bounds
                        .get("max")
                        .and_then(|v| v.get("x"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0),
                    y: bounds
                        .get("max")
                        .and_then(|v| v.get("y"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0),
                },
            },
        };

        serde_wasm_bindgen::to_value(&contract).unwrap()
    }

    /// Stable render stats API contract (UF-API-T03).
    pub fn get_render_stats_contract(&self) -> JsValue {
        let raw = self.get_render_stats();
        let value: serde_json::Value = serde_wasm_bindgen::from_value(raw).unwrap_or_else(|_| serde_json::json!({}));

        let viewport = value
            .get("viewport")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({ "width": 0, "height": 0 }));

        let flags = value
            .get("flags")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({ "selection_overlay": false, "degraded_mode": false }));

        let contract = RenderStatsContract {
            schema_version: value
                .get("schema_version")
                .and_then(|v| v.as_str())
                .unwrap_or(API_SCHEMA_VERSION)
                .to_string(),
            build_id: value
                .get("build_id")
                .and_then(|v| v.as_str())
                .unwrap_or(API_BUILD_ID)
                .to_string(),
            viewport: ViewportContract {
                width: viewport
                    .get("width")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
                height: viewport
                    .get("height")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
            },
            zoom: value.get("zoom").and_then(|v| v.as_f64()).unwrap_or(1.0),
            selection_overlay: flags
                .get("selection_overlay")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            degraded_mode: flags
                .get("degraded_mode")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
        };

        serde_wasm_bindgen::to_value(&contract).unwrap()
    }

    /// Get text layout cache statistics for debugging/performance tuning
    pub fn get_text_cache_stats(&self) -> JsValue {
        if let Some(renderer) = &self.renderer {
            if let Some(stats) = renderer.text_cache_stats() {
                let font_probe = renderer.font_readiness_probe().unwrap_or_default();
                let glyph_miss_rate = if stats.prepare_calls > 0 {
                    stats.glyph_miss_count as f64 / stats.prepare_calls as f64
                } else {
                    0.0
                };
                let glyph_samples: Vec<serde_json::Value> = stats
                    .glyph_miss_samples
                    .iter()
                    .map(|sample| {
                        serde_json::json!({
                            "character": sample.character,
                            "codepoint": sample.codepoint,
                            "font_family": sample.font_family,
                            "fallback_chain": sample.fallback_chain,
                            "script_hint": sample.script_hint,
                        })
                    })
                    .collect();

                return serde_wasm_bindgen::to_value(&serde_json::json!({
                    "schema_version": API_SCHEMA_VERSION,
                    "build_id": API_BUILD_ID,
                    "hits": stats.hits,
                    "misses": stats.misses,
                    "rebuilds": stats.rebuilds,
                    "prepare_calls": stats.prepare_calls,
                    "parallel_prepare_calls": stats.parallel_prepare_calls,
                    "serial_prepare_calls": stats.serial_prepare_calls,
                    "parallel_items": stats.parallel_items,
                    "serial_items": stats.serial_items,
                    "parallel_threshold": stats.parallel_threshold,
                    "glyph_miss_count": stats.glyph_miss_count,
                    "glyph_resolve_miss_count": stats.glyph_resolve_miss_count,
                    "glyph_miss_rate": glyph_miss_rate,
                    "glyph_miss_samples": glyph_samples,
                    "font_probe": {
                        "profile": font_probe.profile,
                        "version": font_probe.version,
                        "loaded_family_count": font_probe.loaded_family_count,
                        "missing_primary": font_probe.missing_primary,
                        "missing_fallback": font_probe.missing_fallback,
                        "ready": font_probe.ready
                    }
                }))
                .unwrap();
            }
        }

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "schema_version": API_SCHEMA_VERSION,
            "build_id": API_BUILD_ID,
            "hits": 0u64,
            "misses": 0u64,
            "rebuilds": 0u64,
            "prepare_calls": 0u64,
            "parallel_prepare_calls": 0u64,
            "serial_prepare_calls": 0u64,
            "parallel_items": 0u64,
            "serial_items": 0u64,
            "parallel_threshold": 0usize,
            "glyph_miss_count": 0u64,
            "glyph_resolve_miss_count": 0u64,
            "glyph_miss_rate": 0.0,
            "glyph_miss_samples": [],
            "font_probe": {
                "profile": "CAD_Compat_2026",
                "version": "2026.1",
                "loaded_family_count": 0,
                "missing_primary": [],
                "missing_fallback": [],
                "ready": false
            }
        }))
        .unwrap()
    }

    /// Collect font inventory from loaded text entities for web-side preheat.
    pub fn get_text_font_inventory(&self) -> JsValue {
        let geometry = self.scene.get_geometry();
        let mut primary_fonts = HashSet::<String>::new();
        let mut fallback_fonts = HashSet::<String>::new();
        let mut shx_count = 0usize;

        for entity in &geometry.entities {
            if let Entity::Text { text_style, .. } = entity {
                if let Some(style) = text_style {
                    if !style.font_family.trim().is_empty() {
                        primary_fonts.insert(style.font_family.clone());
                    }
                    for fallback in &style.fallback_chain {
                        if !fallback.trim().is_empty() {
                            fallback_fonts.insert(fallback.clone());
                        }
                    }
                    if style.is_shx {
                        shx_count += 1;
                    }
                }
            }
        }

        let mut primary: Vec<String> = primary_fonts.into_iter().collect();
        let mut fallback: Vec<String> = fallback_fonts.into_iter().collect();
        primary.sort();
        fallback.sort();

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "schema_version": API_SCHEMA_VERSION,
            "build_id": API_BUILD_ID,
            "primary_fonts": primary,
            "fallback_fonts": fallback,
            "shx_text_count": shx_count,
        }))
        .unwrap()
    }

    /// Get renderer statistics for performance comparison
    pub fn get_render_stats(&self) -> JsValue {
        if let Some(renderer) = &self.renderer {
            let stats = renderer.get_render_stats();
            let culling = renderer.culling_cache_stats().unwrap_or((0, false));
            let text_stats = stats.text_stats.unwrap_or_default();
            let text_cache_stats = renderer.text_cache_stats().unwrap_or_default();
            let font_probe = renderer.font_readiness_probe().unwrap_or_default();
            let recovery = stats.recovery.clone();
            let glyph_miss_rate = if text_cache_stats.prepare_calls > 0 {
                text_cache_stats.glyph_miss_count as f64 / text_cache_stats.prepare_calls as f64
            } else {
                0.0
            };
            let glyph_samples: Vec<serde_json::Value> = text_cache_stats
                .glyph_miss_samples
                .iter()
                .map(|sample| {
                    serde_json::json!({
                        "character": sample.character,
                        "codepoint": sample.codepoint,
                        "font_family": sample.font_family,
                        "fallback_chain": sample.fallback_chain,
                        "script_hint": sample.script_hint,
                    })
                })
                .collect();

            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "schema_version": API_SCHEMA_VERSION,
                "build_id": API_BUILD_ID,
                "batch": {
                    "lines": stats.batch_stats.total_lines,
                    "circles": stats.batch_stats.total_circles,
                    "texts": stats.batch_stats.total_texts,
                    "triangles": stats.batch_stats.total_triangles,
                    "layers": stats.batch_stats.total_layers,
                    "visible_layers": stats.batch_stats.visible_layers
                },
                "spatial": {
                    "entries": stats.spatial_stats.total_entries,
                    "lod_counts": stats.spatial_stats.lod_counts
                },
                "incremental": {
                    "visible": stats.incremental_stats.visible_entities,
                    "dirty_regions": stats.incremental_stats.dirty_regions,
                    "pending_added": stats.incremental_stats.pending_added,
                    "pending_modified": stats.incremental_stats.pending_modified,
                    "pending_removed": stats.incremental_stats.pending_removed
                },
                "text": {
                    "prepare_ok_frames": text_stats.prepare_ok_frames,
                    "prepare_fail_frames": text_stats.prepare_fail_frames,
                    "atlas_full_events": text_stats.atlas_full_events,
                    "candidate_text_count": text_stats.candidate_text_count,
                    "rendered_text_count": text_stats.rendered_text_count,
                    "key_text_rendered_count": text_stats.key_text_rendered_count,
                    "critical_mode_frames": text_stats.critical_mode_frames,
                    "atlas_fail_streak": text_stats.atlas_fail_streak,
                    "critical_text_mode": text_stats.critical_text_mode
                },
                "text_cache": {
                    "hits": text_cache_stats.hits,
                    "misses": text_cache_stats.misses,
                    "rebuilds": text_cache_stats.rebuilds,
                    "prepare_calls": text_cache_stats.prepare_calls,
                    "parallel_prepare_calls": text_cache_stats.parallel_prepare_calls,
                    "serial_prepare_calls": text_cache_stats.serial_prepare_calls,
                    "parallel_items": text_cache_stats.parallel_items,
                    "serial_items": text_cache_stats.serial_items,
                    "parallel_threshold": text_cache_stats.parallel_threshold,
                    "glyph_miss_count": text_cache_stats.glyph_miss_count,
                    "glyph_resolve_miss_count": text_cache_stats.glyph_resolve_miss_count,
                    "glyph_miss_rate": glyph_miss_rate,
                    "glyph_miss_samples": glyph_samples,
                    "font_probe": {
                        "profile": font_probe.profile,
                        "version": font_probe.version,
                        "loaded_family_count": font_probe.loaded_family_count,
                        "missing_primary": font_probe.missing_primary,
                        "missing_fallback": font_probe.missing_fallback,
                        "ready": font_probe.ready
                    }
                },
                "lod": {
                    "level": stats.current_lod_level,
                    "detail": stats.detail_factor
                },
                "viewport": {
                    "width": stats.viewport_size.0,
                    "height": stats.viewport_size.1
                },
                "zoom": stats.zoom_level,
                "gpu_timing": {
                    "supported": stats.gpu_timing_supported,
                    "active": stats.gpu_timing_active,
                    "frame_ms": stats.gpu_time_ms,
                    "base_ms": stats.gpu_base_ms,
                    "overlay_ms": stats.gpu_overlay_ms,
                    "text_ms": stats.gpu_text_ms
                },
                "selection_mask": {
                    "generation": stats.selection_mask_generation,
                    "selected": stats.selection_selected_count,
                    "preselected": stats.selection_preselected_count
                },
                "recovery": {
                    "consecutive_surface_errors": recovery.consecutive_surface_errors,
                    "timeout_recoveries": recovery.timeout_recoveries,
                    "lost_recoveries": recovery.lost_recoveries,
                    "outdated_recoveries": recovery.outdated_recoveries,
                    "oom_recoveries": recovery.oom_recoveries,
                    "other_surface_errors": recovery.other_surface_errors,
                    "device_lost_events": recovery.device_lost_events,
                    "uncaptured_error_events": recovery.uncaptured_error_events,
                    "degraded_mode_active": recovery.degraded_mode_active,
                    "last_recovery_action": recovery.last_recovery_action.clone(),
                    "last_recovery_at_ms": recovery.last_recovery_at_ms,
                    "last_device_lost_message": recovery.last_device_lost_message,
                    "last_uncaptured_error_message": recovery.last_uncaptured_error_message
                },
                "flags": {
                    "gpu_driven": renderer.is_gpu_driven_rendering(),
                    "persistent_buffers": renderer.is_persistent_buffer_mode(),
                    "render_bundles": renderer.is_render_bundle_mode(),
                    "msaa_samples": renderer.msaa_sample_count(),
                    "msaa_enabled": renderer.is_msaa_enabled(),
                    "selection_overlay": stats.selection_overlay_enabled,
                    "text_overflow_clip": renderer.is_text_overflow_clip_enabled(),
                    "degraded_mode": recovery.degraded_mode_active
                },
                "culling_cache": {
                    "visible": culling.0,
                    "valid": culling.1
                }
            }))
            .unwrap();
        }

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "schema_version": API_SCHEMA_VERSION,
            "build_id": API_BUILD_ID,
            "batch": {
                "lines": 0,
                "circles": 0,
                "texts": 0,
                "triangles": 0,
                "layers": 0,
                "visible_layers": 0
            },
            "spatial": {
                "entries": 0,
                "lod_counts": [0, 0, 0, 0, 0, 0, 0, 0]
            },
            "incremental": {
                "visible": 0,
                "dirty_regions": 0,
                "pending_added": 0,
                "pending_modified": 0,
                "pending_removed": 0
            },
            "text": {
                "prepare_ok_frames": 0,
                "prepare_fail_frames": 0,
                "atlas_full_events": 0,
                "candidate_text_count": 0,
                "rendered_text_count": 0,
                "key_text_rendered_count": 0,
                "critical_mode_frames": 0,
                "atlas_fail_streak": 0,
                "critical_text_mode": false
            },
            "text_cache": {
                "hits": 0,
                "misses": 0,
                "rebuilds": 0,
                "prepare_calls": 0,
                "parallel_prepare_calls": 0,
                "serial_prepare_calls": 0,
                "parallel_items": 0,
                "serial_items": 0,
                "parallel_threshold": 0,
                "glyph_miss_count": 0,
                "glyph_resolve_miss_count": 0,
                "glyph_miss_rate": 0.0,
                "glyph_miss_samples": [],
                "font_probe": {
                    "profile": "CAD_Compat_2026",
                    "version": "2026.1",
                    "loaded_family_count": 0,
                    "missing_primary": [],
                    "missing_fallback": [],
                    "ready": false
                }
            },
            "lod": {
                "level": 0,
                "detail": 1.0
            },
            "viewport": {
                "width": 0,
                "height": 0
            },
            "zoom": 1.0,
            "gpu_timing": {
                "supported": false,
                "active": false,
                "frame_ms": null,
                "base_ms": null,
                "overlay_ms": null,
                "text_ms": null
            },
            "selection_mask": {
                "generation": 0,
                "selected": 0,
                "preselected": 0
            },
            "recovery": {
                "consecutive_surface_errors": 0,
                "timeout_recoveries": 0,
                "lost_recoveries": 0,
                "outdated_recoveries": 0,
                "oom_recoveries": 0,
                "other_surface_errors": 0,
                "device_lost_events": 0,
                "uncaptured_error_events": 0,
                "degraded_mode_active": false,
                "last_recovery_action": "none",
                "last_recovery_at_ms": 0.0,
                "last_device_lost_message": "none",
                "last_uncaptured_error_message": "none"
            },
            "flags": {
                "gpu_driven": false,
                "persistent_buffers": false,
                "render_bundles": false,
                "msaa_samples": 1,
                "msaa_enabled": false,
                "selection_overlay": true,
                "text_overflow_clip": false,
                "degraded_mode": false
            },
            "culling_cache": {
                "visible": 0,
                "valid": false
            }
        }))
        .unwrap()
    }

    /// Get all layers with their properties
    pub fn get_layers(&self) -> JsValue {
        let geometry = self.scene.get_geometry();

        let layers: Vec<serde_json::Value> = geometry
            .layers
            .iter()
            .map(|(name, layer)| {
                // Count entities in this layer
                let entity_count = geometry
                    .entities
                    .iter()
                    .filter(|e| e.layer() == name)
                    .count();

                // Convert color to hex string for UI display
                let color_hex = match layer.color {
                    hycad_core_types::Color::Index(idx) => {
                        // Use AutoCAD color index to RGB conversion
                        let (r, g, b, _) = hycad_core_types::Color::Index(idx)
                            .resolve_with_background(Some(layer), true);
                        format!("#{:02X}{:02X}{:02X}", r, g, b)
                    }
                    hycad_core_types::Color::Rgba(r, g, b, _) => {
                        format!("#{:02X}{:02X}{:02X}", r, g, b)
                    }
                    // TrueColor is stored as Rgba, not a separate variant
                    _ => "#FFFFFF".to_string(),
                };

                // Get lineweight info
                let lineweight_display = layer.lineweight.format_display();
                let lineweight_dxf = layer.lineweight.to_dxf_enum();

                serde_json::json!({
                    "name": name,
                    "visible": layer.visible,
                    "locked": layer.locked,
                    "color": color_hex,
                    "entity_count": entity_count,
                    "line_type": format!("{:?}", layer.line_type),
                    "lineweight": lineweight_display,
                    "lineweight_dxf": lineweight_dxf,
                })
            })
            .collect();

        serde_wasm_bindgen::to_value(&layers).unwrap()
    }

    /// Toggle layer visibility (optimized zero-copy version)
    pub fn toggle_layer_visibility(&mut self, layer_name: String) -> Result<(), JsValue> {
        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();

        // Zero-copy: toggle visibility directly in scene
        let new_visibility = match self.scene.toggle_layer_visibility(&layer_name) {
            Some(visible) => visible,
            None => {
                web_sys::console::warn_1(
                    &format!("[LAYER-RUST] Layer '{}' NOT FOUND", layer_name).into(),
                );
                return Ok(());
            }
        };

        // Fast path: only update batch manager visibility, not rebuild everything
        if let Some(renderer) = &mut self.renderer {
            renderer.set_layer_visibility(&layer_name, new_visibility);
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_elapsed = js_sys::Date::now() - t_start;
            if t_elapsed > 1.0 {
                web_sys::console::log_1(
                    &format!(
                        "[LAYER-PERF] toggle '{}' -> {} in {:.2}ms",
                        layer_name, new_visibility, t_elapsed
                    )
                    .into(),
                );
            }
        }

        // Trigger re-render
        self.render()?;

        Ok(())
    }

    /// Toggle layer lock status (optimized zero-copy version)
    pub fn toggle_layer_lock(&mut self, layer_name: String) -> Result<(), JsValue> {
        // Zero-copy: toggle lock directly in scene
        match self.scene.toggle_layer_lock(&layer_name) {
            Some(_new_locked) => {
                // Lock state doesn't affect rendering, no need to update renderer
            }
            None => {
                web_sys::console::warn_1(
                    &format!("[LAYER-RUST] Layer '{}' NOT FOUND", layer_name).into(),
                );
            }
        }

        Ok(())
    }

    /// Get entities for a specific layer
    pub fn get_layer_entities(&self, layer_name: String) -> JsValue {
        let geometry = self.scene.get_geometry();

        let entities: Vec<serde_json::Value> = geometry
            .entities
            .iter()
            .filter(|e| e.layer() == layer_name)
            .take(100) // Limit to first 100 entities for performance
            .map(|entity| match entity {
                hycad_core_types::Entity::Line {
                    id,
                    start,
                    end,
                    style,
                    ..
                } => {
                    serde_json::json!({
                        "id": id.to_string(),
                        "type": "Line",
                        "start": { "x": start.x, "y": start.y },
                        "end": { "x": end.x, "y": end.y },
                        "width": style.width,
                    })
                }
                hycad_core_types::Entity::Circle {
                    id,
                    center,
                    radius,
                    style,
                    ..
                } => {
                    serde_json::json!({
                        "id": id.to_string(),
                        "type": "Circle",
                        "center": { "x": center.x, "y": center.y },
                        "radius": radius,
                        "width": style.width,
                    })
                }
                hycad_core_types::Entity::Arc {
                    id,
                    center,
                    radius,
                    start_angle,
                    end_angle,
                    style,
                    ..
                } => {
                    serde_json::json!({
                        "id": id.to_string(),
                        "type": "Arc",
                        "center": { "x": center.x, "y": center.y },
                        "radius": radius,
                        "start_angle": start_angle,
                        "end_angle": end_angle,
                        "width": style.width,
                    })
                }
                hycad_core_types::Entity::Text {
                    id,
                    position,
                    content,
                    height,
                    ..
                } => {
                    serde_json::json!({
                        "id": id.to_string(),
                        "type": "Text",
                        "position": { "x": position.x, "y": position.y },
                        "content": content,
                        "height": height,
                    })
                }
                _ => {
                    serde_json::json!({
                        "id": "unknown",
                        "type": "Other",
                    })
                }
            })
            .collect();

        serde_wasm_bindgen::to_value(&entities).unwrap()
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

    /// Report currently recommended Web parallel mode.
    pub fn get_parallel_mode(&self) -> String {
        format!("{:?}", detect_parallel_mode())
    }

    /// Get supported export formats
    pub fn get_export_formats(&self) -> Vec<String> {
        self.export_manager
            .get_supported_formats()
            .iter()
            .map(|f| format!("{} (*.{})", f.name, f.extension))
            .collect()
    }

    /// Update the color of a layer
    pub fn update_layer_color(
        &mut self,
        layer_name: String,
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    ) -> Result<(), JsValue> {
        web_sys::console::log_1(
            &format!(
                "[LAYER-RUST] update_layer_color called for '{}' with RGB({}, {}, {})",
                layer_name, r, g, b
            )
            .into(),
        );

        let mut geometry = self.scene.get_geometry();
        if let Some(layer) = geometry.layers.get_mut(&layer_name) {
            layer.color = hycad_core_types::Color::Rgba(r, g, b, a);
            web_sys::console::log_1(&"[LAYER-RUST] Layer color updated in geometry".into());

            self.set_geometry(geometry);
            web_sys::console::log_1(&"[LAYER-RUST] Renderer geometry updated".into());

            // Trigger re-render
            self.render()?;
            web_sys::console::log_1(&"[LAYER-RUST] Render complete".into());
        } else {
            web_sys::console::warn_1(
                &format!("[LAYER-RUST] Layer '{}' NOT FOUND", layer_name).into(),
            );
        }
        Ok(())
    }

    /// Update the lineweight of a layer
    /// dxf_value: DXF lineweight enum value (-3=Default, -2=ByBlock, -1=ByLayer, 0-211=mm*100)
    pub fn update_layer_lineweight(
        &mut self,
        layer_name: String,
        dxf_value: i16,
    ) -> Result<(), JsValue> {
        web_sys::console::log_1(
            &format!(
                "[LAYER-RUST] update_layer_lineweight called for '{}' with dxf_value={}",
                layer_name, dxf_value
            )
            .into(),
        );

        let mut geometry = self.scene.get_geometry();
        if let Some(layer) = geometry.layers.get_mut(&layer_name) {
            let new_lineweight = hycad_core_types::Lineweight::from_dxf_enum(dxf_value);
            layer.set_lineweight(new_lineweight);

            web_sys::console::log_1(
                &format!(
                    "[LAYER-RUST] Layer lineweight updated to: {}",
                    new_lineweight.format_display()
                )
                .into(),
            );

            self.set_geometry(geometry);
            web_sys::console::log_1(&"[LAYER-RUST] Renderer geometry updated".into());

            // Trigger re-render
            self.render()?;
            web_sys::console::log_1(&"[LAYER-RUST] Render complete".into());
        } else {
            web_sys::console::warn_1(
                &format!("[LAYER-RUST] Layer '{}' NOT FOUND", layer_name).into(),
            );
        }
        Ok(())
    }

    // ========== Drawing Commands ==========

    /// Execute a LINE command
    /// start_x, start_y: starting point coordinates
    /// end_x, end_y: ending point coordinates
    /// layer: layer name (optional, defaults to "0")
    pub fn execute_line_command(
        &mut self,
        start_x: f64,
        start_y: f64,
        end_x: f64,
        end_y: f64,
        layer: Option<String>,
    ) -> Result<(), JsValue> {
        use hycad_commands::DrawLineCommand;
        use hycad_core_types::{Color, LineStyle, Point2D};

        let start = Point2D::new(start_x, start_y);
        let end = Point2D::new(end_x, end_y);
        let layer_name = layer.unwrap_or_else(|| "0".to_string());
        // Use white color for visibility on dark background
        let mut style = LineStyle::default();
        style.color = Color::Rgba(255, 255, 255, 255);

        let command = DrawLineCommand::new(start, end, style, layer_name);
        let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

        let delta = self
            .command_manager
            .execute_command(trait_command)
            .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

        web_sys::console::log_1(
            &format!(
                "[CMD] LINE delta: {} added, {} removed",
                delta.added.len(),
                delta.removed.len()
            )
            .into(),
        );

        // Apply delta to scene and renderer
        self.apply_delta_to_store(&delta)?;
        self.scene.apply_delta(delta.clone());

        // Get updated geometry and set it to renderer (full rebuild for now)
        let geometry = self.scene.get_geometry();
        web_sys::console::log_1(
            &format!("[CMD] Scene now has {} entities", geometry.entities.len()).into(),
        );

        if let Some(renderer) = &mut self.renderer {
            // Use set_geometry for full rebuild to ensure new entities are rendered
            renderer.set_geometry(geometry);
        }

        self.render()?;
        web_sys::console::log_1(
            &format!(
                "[CMD] LINE executed: ({}, {}) to ({}, {})",
                start_x, start_y, end_x, end_y
            )
            .into(),
        );
        Ok(())
    }

    /// Execute a CIRCLE command
    /// center_x, center_y: center point coordinates
    /// radius: circle radius
    /// layer: layer name (optional, defaults to "0")
    pub fn execute_circle_command(
        &mut self,
        center_x: f64,
        center_y: f64,
        radius: f64,
        layer: Option<String>,
    ) -> Result<(), JsValue> {
        use hycad_commands::DrawCircleCommand;
        use hycad_core_types::{Color, LineStyle, Point2D};

        let center = Point2D::new(center_x, center_y);
        let layer_name = layer.unwrap_or_else(|| "0".to_string());
        // Use white color for visibility on dark background
        let mut style = LineStyle::default();
        style.color = Color::Rgba(255, 255, 255, 255);

        let command = DrawCircleCommand::new(center, radius, style, layer_name);
        let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

        let delta = self
            .command_manager
            .execute_command(trait_command)
            .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

        self.apply_delta_to_store(&delta)?;
        self.scene.apply_delta(delta.clone());

        // Get updated geometry and set it to renderer (full rebuild)
        let geometry = self.scene.get_geometry();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_geometry(geometry);
        }

        self.render()?;
        web_sys::console::log_1(
            &format!(
                "[CMD] CIRCLE executed: center ({}, {}), radius {}",
                center_x, center_y, radius
            )
            .into(),
        );
        Ok(())
    }

    /// Execute an ARC command
    /// center_x, center_y: center point coordinates
    /// radius: arc radius
    /// start_angle, end_angle: angles in radians
    /// layer: layer name (optional, defaults to "0")
    pub fn execute_arc_command(
        &mut self,
        center_x: f64,
        center_y: f64,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        layer: Option<String>,
    ) -> Result<(), JsValue> {
        use hycad_commands::DrawArcCommand;
        use hycad_core_types::{LineStyle, Point2D};

        let center = Point2D::new(center_x, center_y);
        let layer_name = layer.unwrap_or_else(|| "0".to_string());
        let style = LineStyle::default();

        let command =
            DrawArcCommand::new(center, radius, start_angle, end_angle, style, layer_name);
        let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

        let delta = self
            .command_manager
            .execute_command(trait_command)
            .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

        self.apply_delta_to_store(&delta)?;
        self.scene.apply_delta(delta.clone());

        // Get updated geometry and set it to renderer (full rebuild)
        let geometry = self.scene.get_geometry();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_geometry(geometry);
        }

        self.render()?;
        web_sys::console::log_1(
            &format!(
                "[CMD] ARC executed: center ({}, {}), radius {}",
                center_x, center_y, radius
            )
            .into(),
        );
        Ok(())
    }

    /// Undo the last command
    pub fn undo(&mut self) -> Result<bool, JsValue> {
        match self.command_manager.undo() {
            Ok(Some(delta)) => {
                self.apply_delta_to_store(&delta)?;
                self.scene.apply_delta(delta.clone());
                if let Some(renderer) = &mut self.renderer {
                    renderer.update_geometry(delta);
                }
                self.render()?;
                web_sys::console::log_1(&"[CMD] Undo executed".into());
                Ok(true)
            }
            Ok(None) => {
                web_sys::console::log_1(&"[CMD] Nothing to undo".into());
                Ok(false)
            }
            Err(e) => Err(JsValue::from_str(&format!("Undo error: {:?}", e))),
        }
    }

    /// Redo the last undone command
    pub fn redo(&mut self) -> Result<bool, JsValue> {
        match self.command_manager.redo() {
            Ok(Some(delta)) => {
                self.apply_delta_to_store(&delta)?;
                self.scene.apply_delta(delta.clone());
                if let Some(renderer) = &mut self.renderer {
                    renderer.update_geometry(delta);
                }
                self.render()?;
                web_sys::console::log_1(&"[CMD] Redo executed".into());
                Ok(true)
            }
            Ok(None) => {
                web_sys::console::log_1(&"[CMD] Nothing to redo".into());
                Ok(false)
            }
            Err(e) => Err(JsValue::from_str(&format!("Redo error: {:?}", e))),
        }
    }

    /// Check if undo is available
    pub fn can_undo(&self) -> bool {
        self.command_manager.can_undo()
    }

    /// Check if redo is available
    pub fn can_redo(&self) -> bool {
        self.command_manager.can_redo()
    }

    /// Get undo description
    pub fn get_undo_description(&self) -> Option<String> {
        self.command_manager.undo_description()
    }

    /// Get redo description
    pub fn get_redo_description(&self) -> Option<String> {
        self.command_manager.redo_description()
    }

    // ========== Lineweight Display Control ==========

    /// Toggle lineweight display mode
    /// Returns the new enabled state
    pub fn toggle_lineweight_display(&mut self) -> bool {
        let new_state = self.app_state.toggle_lineweight_display();

        // Update renderer
        if let Some(renderer) = &mut self.renderer {
            renderer.set_lineweight_display_enabled(new_state);
        }

        // Trigger re-render
        let _ = self.render();

        web_sys::console::log_1(&format!("[LINEWEIGHT] Display toggled to: {}", new_state).into());

        new_state
    }

    /// Set lineweight display scale factor (0.5 - 3.0)
    pub fn set_lineweight_scale(&mut self, scale: f32) {
        self.app_state.set_lineweight_scale(scale);

        // Update renderer
        if let Some(renderer) = &mut self.renderer {
            renderer.set_lineweight_scale(scale);
        }

        // Trigger re-render
        let _ = self.render();

        web_sys::console::log_1(&format!("[LINEWEIGHT] Scale set to: {:.2}", scale).into());
    }

    /// Get current lineweight display settings as JSON
    pub fn get_lineweight_settings(&self) -> JsValue {
        let settings = self.app_state.get_lineweight_settings();
        serde_wasm_bindgen::to_value(&serde_json::json!({
            "enabled": settings.enabled,
            "scale": settings.scale
        }))
        .unwrap()
    }

    /// Check if lineweight display is enabled
    pub fn is_lineweight_display_enabled(&self) -> bool {
        self.app_state.get_lineweight_settings().enabled
    }

    /// Get current lineweight scale
    pub fn get_lineweight_scale(&self) -> f32 {
        self.app_state.get_lineweight_settings().scale
    }

    /// Toggle non-destructive selection overlay rendering.
    /// Returns the effective renderer state after applying the request.
    pub fn set_selection_overlay_enabled(&mut self, enabled: bool) -> bool {
        if self.renderer.is_none() {
            return enabled;
        }

        if let Some(renderer) = &mut self.renderer {
            renderer.set_selection_overlay_enabled(enabled);
        }
        let _ = self.render();
        self.renderer
            .as_ref()
            .map(|renderer| renderer.is_selection_overlay_enabled())
            .unwrap_or(enabled)
    }

    pub fn is_selection_overlay_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.is_selection_overlay_enabled())
            .unwrap_or(true)
    }

    pub fn set_text_overflow_clip_enabled(&mut self, enabled: bool) -> bool {
        if let Some(renderer) = &mut self.renderer {
            renderer.set_text_overflow_clip_enabled(enabled);
        }
        let _ = self.render();
        self.is_text_overflow_clip_enabled()
    }

    pub fn is_text_overflow_clip_enabled(&self) -> bool {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.is_text_overflow_clip_enabled())
            .unwrap_or(false)
    }

    pub fn load_runtime_font_data(&mut self, font_data: &[u8], family_name: &str) -> bool {
        if font_data.is_empty() {
            return false;
        }

        let loaded = self
            .renderer
            .as_mut()
            .map(|renderer| renderer.load_runtime_font_data(font_data, family_name))
            .unwrap_or(false);

        if loaded {
            let _ = self.render();
        }

        loaded
    }

    // ========== Command Parser Interface ==========

    /// Parse and execute a command string from the UI
    /// Returns a JSON object with the result
    pub fn parse_command(&mut self, input: &str) -> JsValue {
        use crate::command_parser::ParsedCommand;

        let result = self.command_parser.parse(input);

        match result {
            ParsedCommand::Line { start, end, layer } => {
                let layer_name = layer.unwrap_or_else(|| "0".to_string());
                match self.execute_line_command(start.x, start.y, end.x, end.y, Some(layer_name)) {
                    Ok(_) => serde_wasm_bindgen::to_value(&serde_json::json!({
                        "success": true,
                        "command": "line",
                        "message": format!("Line created from ({:.2}, {:.2}) to ({:.2}, {:.2})", start.x, start.y, end.x, end.y)
                    })).unwrap(),
                    Err(e) => serde_wasm_bindgen::to_value(&serde_json::json!({
                        "success": false,
                        "error": format!("{:?}", e)
                    })).unwrap(),
                }
            }
            ParsedCommand::Circle {
                center,
                radius,
                layer,
            } => {
                let layer_name = layer.unwrap_or_else(|| "0".to_string());
                match self.execute_circle_command(center.x, center.y, radius, Some(layer_name)) {
                    Ok(_) => serde_wasm_bindgen::to_value(&serde_json::json!({
                        "success": true,
                        "command": "circle",
                        "message": format!("Circle created at ({:.2}, {:.2}) with radius {:.2}", center.x, center.y, radius)
                    })).unwrap(),
                    Err(e) => serde_wasm_bindgen::to_value(&serde_json::json!({
                        "success": false,
                        "error": format!("{:?}", e)
                    })).unwrap(),
                }
            }
            ParsedCommand::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                layer,
            } => {
                let layer_name = layer.unwrap_or_else(|| "0".to_string());
                match self.execute_arc_command(
                    center.x,
                    center.y,
                    radius,
                    start_angle,
                    end_angle,
                    Some(layer_name),
                ) {
                    Ok(_) => serde_wasm_bindgen::to_value(&serde_json::json!({
                        "success": true,
                        "command": "arc",
                        "message": format!("Arc created at ({:.2}, {:.2})", center.x, center.y)
                    }))
                    .unwrap(),
                    Err(e) => serde_wasm_bindgen::to_value(&serde_json::json!({
                        "success": false,
                        "error": format!("{:?}", e)
                    }))
                    .unwrap(),
                }
            }
            ParsedCommand::Rectangle {
                corner1,
                corner2,
                layer,
            } => {
                // Rectangle is drawn as 4 lines
                let layer_name = layer.unwrap_or_else(|| "0".to_string());
                let _ = self.execute_line_command(
                    corner1.x,
                    corner1.y,
                    corner2.x,
                    corner1.y,
                    Some(layer_name.clone()),
                );
                let _ = self.execute_line_command(
                    corner2.x,
                    corner1.y,
                    corner2.x,
                    corner2.y,
                    Some(layer_name.clone()),
                );
                let _ = self.execute_line_command(
                    corner2.x,
                    corner2.y,
                    corner1.x,
                    corner2.y,
                    Some(layer_name.clone()),
                );
                let _ = self.execute_line_command(
                    corner1.x,
                    corner2.y,
                    corner1.x,
                    corner1.y,
                    Some(layer_name),
                );
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "rectangle",
                    "message": format!("Rectangle created from ({:.2}, {:.2}) to ({:.2}, {:.2})", corner1.x, corner1.y, corner2.x, corner2.y)
                })).unwrap()
            }
            ParsedCommand::Polyline {
                points,
                closed,
                layer,
            } => {
                let layer_name = layer.unwrap_or_else(|| "0".to_string());
                // Draw polyline as connected line segments
                for i in 1..points.len() {
                    let start = points[i - 1];
                    let end = points[i];
                    let _ = self.execute_line_command(
                        start.x,
                        start.y,
                        end.x,
                        end.y,
                        Some(layer_name.clone()),
                    );
                }
                // Close if needed
                if closed && points.len() >= 2 {
                    let start = points[points.len() - 1];
                    let end = points[0];
                    let _ =
                        self.execute_line_command(start.x, start.y, end.x, end.y, Some(layer_name));
                }
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "polyline",
                    "message": format!("Polyline created with {} points", points.len())
                }))
                .unwrap()
            }
            ParsedCommand::Zoom { factor } => {
                let _ = self.zoom(factor);
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "zoom",
                    "message": format!("Zoomed by factor {:.2}", factor)
                }))
                .unwrap()
            }
            ParsedCommand::Pan { dx, dy } => {
                let _ = self.pan(dx, dy);
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "pan",
                    "message": format!("Panned by ({:.2}, {:.2})", dx, dy)
                }))
                .unwrap()
            }
            ParsedCommand::Fit => {
                let _ = self.fit_view();
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "fit",
                    "message": "View fitted to content"
                }))
                .unwrap()
            }
            ParsedCommand::Regen => {
                let _ = self.regen();
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "regen",
                    "message": "Display regenerated"
                }))
                .unwrap()
            }
            ParsedCommand::Undo => match self.undo() {
                Ok(true) => serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "undo",
                    "message": "Undo successful"
                }))
                .unwrap(),
                Ok(false) => serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "command": "undo",
                    "message": "Nothing to undo"
                }))
                .unwrap(),
                Err(e) => serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "error": format!("{:?}", e)
                }))
                .unwrap(),
            },
            ParsedCommand::Redo => match self.redo() {
                Ok(true) => serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "redo",
                    "message": "Redo successful"
                }))
                .unwrap(),
                Ok(false) => serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "command": "redo",
                    "message": "Nothing to redo"
                }))
                .unwrap(),
                Err(e) => serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "error": format!("{:?}", e)
                }))
                .unwrap(),
            },
            ParsedCommand::Distance { start, end } => {
                self.measure_distance(start.x, start.y, end.x, end.y)
            }
            ParsedCommand::Select { point } => {
                self.select_entity_at_point(point.x, point.y, "replace", None)
            }
            ParsedCommand::NeedMoreInput { command, prompt } => {
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "needMoreInput": true,
                    "command": command,
                    "prompt": prompt
                }))
                .unwrap()
            }
            ParsedCommand::Unknown(msg) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "error": msg
            }))
            .unwrap(),
        }
    }

    /// Get the current command prompt
    pub fn get_command_prompt(&self) -> String {
        self.command_parser.get_prompt()
    }

    /// Check if a command is in progress
    pub fn is_command_in_progress(&self) -> bool {
        self.command_parser.is_command_in_progress()
    }

    /// Cancel the current command
    pub fn cancel_command(&mut self) {
        self.command_parser.cancel();
    }

    /// Set the current layer for new entities
    pub fn set_command_layer(&mut self, layer: String) {
        self.command_parser.set_current_layer(layer);
    }

    /// Get the current layer for new entities
    pub fn get_command_layer(&self) -> String {
        self.command_parser.current_layer().to_string()
    }

    // ========== Interactive Command System ==========

    /// Start an interactive command by name
    pub fn start_command(&mut self, command_name: &str) -> JsValue {
        // Parse the command name to start the command
        let result = self.command_parser.parse(command_name);

        match result {
            ParsedCommand::NeedMoreInput { command, prompt } => {
                self.command_feedback.set_prompt(prompt.clone());
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": command,
                    "prompt": prompt,
                    "needMoreInput": true
                }))
                .unwrap()
            }
            _ => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "error": "Command does not require interactive input"
            }))
            .unwrap(),
        }
    }

    /// Handle a click event during interactive command input
    pub fn handle_command_click(&mut self, screen_x: f64, screen_y: f64) -> JsValue {
        // Convert screen coordinates to world coordinates
        let world_point = self.app_state.screen_to_world(screen_x, screen_y);

        // Format as coordinate string for the parser
        let coord_str = format!("{:.6},{:.6}", world_point.x, world_point.y);

        web_sys::console::log_1(
            &format!(
                "[CMD] Click at screen ({:.1}, {:.1}) -> world ({:.4}, {:.4})",
                screen_x, screen_y, world_point.x, world_point.y
            )
            .into(),
        );

        // Pass to command parser
        let result = self.command_parser.parse(&coord_str);

        match result {
            ParsedCommand::Line { start, end, layer } => {
                let layer_name = layer.unwrap_or_else(|| "0".to_string());
                match self.execute_line_command(
                    start.x,
                    start.y,
                    end.x,
                    end.y,
                    Some(layer_name.clone()),
                ) {
                    Ok(_) => {
                        // Update last point for relative coordinates
                        self.command_parser.set_last_point(end);
                        self.command_feedback.success(format!(
                            "Line: ({:.2}, {:.2}) to ({:.2}, {:.2})",
                            start.x, start.y, end.x, end.y
                        ));

                        // Check if we should continue (LINE command continues until cancelled)
                        let prompt = self.command_parser.get_prompt();
                        serde_wasm_bindgen::to_value(&serde_json::json!({
                            "success": true,
                            "command": "line",
                            "completed": true,
                            "continueCommand": true,
                            "prompt": prompt,
                            "entity": {
                                "type": "line",
                                "start": { "x": start.x, "y": start.y },
                                "end": { "x": end.x, "y": end.y }
                            }
                        }))
                        .unwrap()
                    }
                    Err(e) => {
                        self.command_feedback.error(format!("Line failed: {:?}", e));
                        serde_wasm_bindgen::to_value(&serde_json::json!({
                            "success": false,
                            "error": format!("{:?}", e)
                        }))
                        .unwrap()
                    }
                }
            }
            ParsedCommand::Circle {
                center,
                radius,
                layer,
            } => {
                let layer_name = layer.unwrap_or_else(|| "0".to_string());
                match self.execute_circle_command(center.x, center.y, radius, Some(layer_name)) {
                    Ok(_) => {
                        self.command_feedback.success(format!(
                            "Circle: center ({:.2}, {:.2}), radius {:.2}",
                            center.x, center.y, radius
                        ));
                        serde_wasm_bindgen::to_value(&serde_json::json!({
                            "success": true,
                            "command": "circle",
                            "completed": true,
                            "continueCommand": false,
                            "entity": {
                                "type": "circle",
                                "center": { "x": center.x, "y": center.y },
                                "radius": radius
                            }
                        }))
                        .unwrap()
                    }
                    Err(e) => {
                        self.command_feedback
                            .error(format!("Circle failed: {:?}", e));
                        serde_wasm_bindgen::to_value(&serde_json::json!({
                            "success": false,
                            "error": format!("{:?}", e)
                        }))
                        .unwrap()
                    }
                }
            }
            ParsedCommand::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                layer,
            } => {
                let layer_name = layer.unwrap_or_else(|| "0".to_string());
                match self.execute_arc_command(
                    center.x,
                    center.y,
                    radius,
                    start_angle,
                    end_angle,
                    Some(layer_name),
                ) {
                    Ok(_) => {
                        self.command_feedback.success(format!(
                            "Arc: center ({:.2}, {:.2}), radius {:.2}",
                            center.x, center.y, radius
                        ));
                        serde_wasm_bindgen::to_value(&serde_json::json!({
                            "success": true,
                            "command": "arc",
                            "completed": true,
                            "continueCommand": false
                        }))
                        .unwrap()
                    }
                    Err(e) => {
                        self.command_feedback.error(format!("Arc failed: {:?}", e));
                        serde_wasm_bindgen::to_value(&serde_json::json!({
                            "success": false,
                            "error": format!("{:?}", e)
                        }))
                        .unwrap()
                    }
                }
            }
            ParsedCommand::Rectangle {
                corner1,
                corner2,
                layer,
            } => {
                let layer_name = layer.unwrap_or_else(|| "0".to_string());
                match self.execute_rectangle_command(
                    corner1.x,
                    corner1.y,
                    corner2.x,
                    corner2.y,
                    Some(layer_name),
                ) {
                    Ok(_) => {
                        self.command_feedback.success(format!(
                            "Rectangle: ({:.2}, {:.2}) to ({:.2}, {:.2})",
                            corner1.x, corner1.y, corner2.x, corner2.y
                        ));
                        serde_wasm_bindgen::to_value(&serde_json::json!({
                            "success": true,
                            "command": "rectangle",
                            "completed": true,
                            "continueCommand": false
                        }))
                        .unwrap()
                    }
                    Err(e) => {
                        self.command_feedback
                            .error(format!("Rectangle failed: {:?}", e));
                        serde_wasm_bindgen::to_value(&serde_json::json!({
                            "success": false,
                            "error": format!("{:?}", e)
                        }))
                        .unwrap()
                    }
                }
            }
            ParsedCommand::Polyline {
                points,
                closed,
                layer,
            } => {
                let layer_name = layer.unwrap_or_else(|| "0".to_string());
                // Draw polyline as connected line segments
                for i in 1..points.len() {
                    let start = points[i - 1];
                    let end = points[i];
                    let _ = self.execute_line_command(
                        start.x,
                        start.y,
                        end.x,
                        end.y,
                        Some(layer_name.clone()),
                    );
                }
                if closed && points.len() >= 2 {
                    let start = points[points.len() - 1];
                    let end = points[0];
                    let _ =
                        self.execute_line_command(start.x, start.y, end.x, end.y, Some(layer_name));
                }
                self.command_feedback
                    .success(format!("Polyline: {} points", points.len()));
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "polyline",
                    "completed": true,
                    "continueCommand": false
                }))
                .unwrap()
            }
            ParsedCommand::NeedMoreInput { command, prompt } => {
                self.command_feedback.set_prompt(prompt.clone());
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": command,
                    "needMoreInput": true,
                    "prompt": prompt,
                    "lastPoint": {
                        "x": world_point.x,
                        "y": world_point.y
                    }
                }))
                .unwrap()
            }
            ParsedCommand::Unknown(msg) => {
                self.command_feedback.error(msg.clone());
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "error": msg
                }))
                .unwrap()
            }
            _ => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "error": "Unexpected command result"
            }))
            .unwrap(),
        }
    }

    /// Get the current interactive command state
    pub fn get_command_state(&self) -> JsValue {
        let in_progress = self.command_parser.is_command_in_progress();
        let prompt = self.command_parser.get_prompt();
        let layer = self.command_parser.current_layer().to_string();

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "inProgress": in_progress,
            "prompt": prompt,
            "currentLayer": layer,
            "canUndo": self.command_manager.can_undo(),
            "canRedo": self.command_manager.can_redo()
        }))
        .unwrap()
    }

    /// Update preview entity position (for rubber-band effect)
    pub fn update_preview(&mut self, screen_x: f64, screen_y: f64) -> Result<(), JsValue> {
        // Convert screen to world coordinates
        let _world_point = self.app_state.screen_to_world(screen_x, screen_y);

        // Update the command parser's last point for preview calculation
        // The actual preview rendering will be done in JavaScript using Canvas 2D overlay
        // This is more efficient than rebuilding GPU buffers for every mouse move

        // Store preview point for JavaScript to query
        // We'll use a simple approach: store the preview data and let JS render it

        Ok(())
    }

    /// Clear the preview entity
    pub fn clear_preview(&mut self) -> Result<(), JsValue> {
        // Clear any preview state
        Ok(())
    }

    /// Execute a RECTANGLE command
    pub fn execute_rectangle_command(
        &mut self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        layer: Option<String>,
    ) -> Result<(), JsValue> {
        use hycad_commands::DrawRectangleCommand;
        use hycad_core_types::{LineStyle, Point2D};

        let corner1 = Point2D::new(x1, y1);
        let corner2 = Point2D::new(x2, y2);
        let layer_name = layer.unwrap_or_else(|| "0".to_string());
        let style = LineStyle::default();

        let command = DrawRectangleCommand::new(corner1, corner2, style, layer_name);
        let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

        let delta = self
            .command_manager
            .execute_command(trait_command)
            .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

        self.apply_delta_to_store(&delta)?;
        self.scene.apply_delta(delta.clone());

        // Get updated geometry and set it to renderer (full rebuild)
        let geometry = self.scene.get_geometry();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_geometry(geometry);
        }

        self.render()?;
        web_sys::console::log_1(
            &format!(
                "[CMD] RECTANGLE executed: ({}, {}) to ({}, {})",
                x1, y1, x2, y2
            )
            .into(),
        );
        Ok(())
    }

    /// Execute a POLYLINE command
    pub fn execute_polyline_command(
        &mut self,
        points_json: &str,
        closed: bool,
        layer: Option<String>,
    ) -> Result<(), JsValue> {
        use hycad_commands::DrawPolylineCommand;
        use hycad_core_types::{LineStyle, Point2D};

        // Parse points from JSON
        let points_data: Vec<serde_json::Value> = serde_json::from_str(points_json)
            .map_err(|e| JsValue::from_str(&format!("Invalid points JSON: {:?}", e)))?;

        let points: Vec<Point2D> = points_data
            .iter()
            .filter_map(|p| {
                let x = p.get("x")?.as_f64()?;
                let y = p.get("y")?.as_f64()?;
                Some(Point2D::new(x, y))
            })
            .collect();

        if points.len() < 2 {
            return Err(JsValue::from_str("Polyline requires at least 2 points"));
        }

        let layer_name = layer.unwrap_or_else(|| "0".to_string());
        let style = LineStyle::default();

        let command = DrawPolylineCommand::new(points.clone(), closed, style, layer_name);
        let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

        let delta = self
            .command_manager
            .execute_command(trait_command)
            .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

        self.apply_delta_to_store(&delta)?;
        self.scene.apply_delta(delta.clone());
        if let Some(renderer) = &mut self.renderer {
            renderer.update_geometry(delta);
        }

        self.render()?;
        web_sys::console::log_1(
            &format!(
                "[CMD] POLYLINE executed: {} points, closed={}",
                points.len(),
                closed
            )
            .into(),
        );
        Ok(())
    }

    // ========== Command Feedback Interface ==========

    /// Get the current feedback state as JSON
    pub fn get_feedback_state(&self) -> JsValue {
        let state = self.command_feedback.get_state();
        serde_wasm_bindgen::to_value(&state).unwrap()
    }

    /// Get recent feedback messages
    pub fn get_feedback_messages(&self, count: usize) -> JsValue {
        let messages: Vec<_> = self
            .command_feedback
            .get_messages(count)
            .into_iter()
            .collect();
        serde_wasm_bindgen::to_value(&messages).unwrap()
    }

    /// Clear all feedback messages
    pub fn clear_feedback_messages(&mut self) {
        self.command_feedback.clear_messages();
    }

    /// Get command history
    pub fn get_command_history(&self, count: usize) -> JsValue {
        let history: Vec<_> = self
            .command_feedback
            .get_history(count)
            .into_iter()
            .collect();
        serde_wasm_bindgen::to_value(&history).unwrap()
    }

    /// Navigate to previous command in history
    pub fn history_previous(&mut self) -> Option<String> {
        self.command_feedback
            .history_previous()
            .map(|s| s.to_string())
    }

    /// Navigate to next command in history
    pub fn history_next(&mut self) -> Option<String> {
        self.command_feedback.history_next().map(|s| s.to_string())
    }

    /// Add an info message to feedback
    pub fn feedback_info(&mut self, message: String) {
        self.command_feedback.info(message);
    }

    /// Add a success message to feedback
    pub fn feedback_success(&mut self, message: String) {
        self.command_feedback.success(message);
    }

    /// Add a warning message to feedback
    pub fn feedback_warning(&mut self, message: String) {
        self.command_feedback.warning(message);
    }

    /// Add an error message to feedback
    pub fn feedback_error(&mut self, message: String) {
        self.command_feedback.error(message);
    }

    /// Set verbose feedback mode
    pub fn set_verbose_feedback(&mut self, verbose: bool) {
        self.command_feedback.set_verbose(verbose);
    }

    // ========== Double-Click Zoom Extents (AutoCAD-style) ==========

    /// Handle double-click event for zoom extents
    /// This implements AutoCAD-style behavior where double-clicking fits the view to all content
    pub fn handle_double_click(&mut self, _x: f64, _y: f64) -> Result<(), JsValue> {
        web_sys::console::log_1(&"[ZOOM] Double-click detected - executing Zoom Extents".into());

        // Execute zoom extents (fit view to all content)
        self.fit_view()?;

        // Provide feedback
        self.command_feedback.info("Zoom Extents".to_string());

        Ok(())
    }

    /// Zoom to fit all entities in the view (Zoom Extents command)
    /// This is the programmatic equivalent of AutoCAD's ZOOM EXTENTS command
    pub fn zoom_extents(&mut self) -> Result<(), JsValue> {
        self.fit_view()
    }

    /// Zoom to a specific window/region defined by two corner points
    /// This implements AutoCAD's ZOOM WINDOW command
    pub fn zoom_window(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) -> Result<(), JsValue> {
        use hycad_core_types::Point2D;

        self.record_view_history_snapshot();

        // Convert screen coordinates to world coordinates
        let world_p1 = self.app_state.screen_to_world(x1, y1);
        let world_p2 = self.app_state.screen_to_world(x2, y2);

        // Calculate bounds
        let min_x = world_p1.x.min(world_p2.x);
        let max_x = world_p1.x.max(world_p2.x);
        let min_y = world_p1.y.min(world_p2.y);
        let max_y = world_p1.y.max(world_p2.y);

        // Fit to the specified window
        self.app_state.fit_to_content(Some((
            Point2D::new(min_x, min_y),
            Point2D::new(max_x, max_y),
        )));

        self.render()?;

        web_sys::console::log_1(
            &format!(
                "[ZOOM] Window zoom: ({:.2}, {:.2}) to ({:.2}, {:.2})",
                min_x, min_y, max_x, max_y
            )
            .into(),
        );

        Ok(())
    }

    /// Zoom to previous view (like AutoCAD's ZOOM PREVIOUS)
    pub fn zoom_previous(&mut self) -> Result<(), JsValue> {
        let Some(previous) = self.view_history.pop() else {
            self.command_feedback
                .warning("Zoom Previous: no history available".to_string());
            web_sys::console::warn_1(&"[ZOOM] Zoom Previous: no history available".into());
            return Ok(());
        };

        self.app_state.set_view_transform(previous);

        if let Some(renderer) = &mut self.renderer {
            renderer.invalidate_view();
        }

        self.render()?;
        self.command_feedback
            .info("Zoom Previous restored".to_string());
        Ok(())
    }

    /// Regenerate the display (like AutoCAD's REGEN command)
    ///
    /// This command forces a complete regeneration of the display:
    /// - Rebuilds all geometry buffers with full linetype processing
    /// - Generates dash patterns for CENTER, HIDDEN, etc. linetypes
    /// - Recalculates spatial index
    /// - Clears any cached render data
    ///
    /// Use this when:
    /// - Linetypes (CENTER, HIDDEN, etc.) need to be displayed with dash patterns
    /// - Graphics appear corrupted or missing after extreme zoom
    /// - Display needs to be refreshed after zoom limits are reached
    pub fn regen(&mut self) -> Result<(), JsValue> {
        web_sys::console::log_1(&"[REGEN] Regenerating display with linetype processing...".into());

        // Get current geometry
        let geometry = self.scene.get_geometry();

        // Force complete geometry rebuild WITH linetype processing
        if let Some(ref mut renderer) = self.renderer {
            renderer.set_geometry_with_linetypes(geometry);
        }

        web_sys::console::log_1(&"[REGEN] Display regenerated with linetypes".into());

        Ok(())
    }

    // ========== Measurement Commands ==========

    /// Measure distance between two points (like AutoCAD's DIST command)
    /// Returns measurement result as JsValue
    pub fn measure_distance(&self, x1: f64, y1: f64, x2: f64, y2: f64) -> JsValue {
        let dx = x2 - x1;
        let dy = y2 - y1;
        let distance = (dx * dx + dy * dy).sqrt();
        let angle_rad = dy.atan2(dx);
        let angle_deg = angle_rad.to_degrees();

        // Normalize angle to 0-360 range
        let angle_deg = if angle_deg < 0.0 {
            angle_deg + 360.0
        } else {
            angle_deg
        };

        web_sys::console::log_1(
            &format!(
                "[DIST] Distance: {:.4}, Delta X: {:.4}, Delta Y: {:.4}, Angle: {:.2}°",
                distance, dx, dy, angle_deg
            )
            .into(),
        );

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": true,
            "command": "dist",
            "message": format!("Distance = {:.4}", distance),
            "result": {
                "distance": distance,
                "deltaX": dx,
                "deltaY": dy,
                "angle": angle_deg,
                "startPoint": { "x": x1, "y": y1 },
                "endPoint": { "x": x2, "y": y2 }
            }
        }))
        .unwrap()
    }

    // ========== Selection Commands ==========

    fn pick_tolerance_world(&self, tolerance_px: Option<f64>) -> f64 {
        let view_transform = self.app_state.get_view_transform();
        let base_px = tolerance_px.unwrap_or(10.0);
        base_px / view_transform.scale.max(0.1)
    }

    fn find_entity_at_point(
        &self,
        world_x: f64,
        world_y: f64,
        tolerance_px: Option<f64>,
    ) -> Option<(
        hycad_core_types::EntityId,
        &'static str,
        String,
        hycad_core_types::BoundingBox,
    )> {
        let pick_point = hycad_core_types::Point2D::new(world_x, world_y);
        let pick_tolerance = self.pick_tolerance_world(tolerance_px);

        let geometry = self.scene.geometry();
        let mut closest: Option<(
            hycad_core_types::EntityId,
            &'static str,
            String,
            hycad_core_types::BoundingBox,
            f64,
        )> = None;

        for entity in &geometry.entities {
            if !is_layer_selectable(geometry, entity) {
                continue;
            }

            let bounds = entity.bounding_box();
            let pick_min_x = world_x - pick_tolerance;
            let pick_max_x = world_x + pick_tolerance;
            let pick_min_y = world_y - pick_tolerance;
            let pick_max_y = world_y + pick_tolerance;

            if bounds.max.x < pick_min_x
                || bounds.min.x > pick_max_x
                || bounds.max.y < pick_min_y
                || bounds.min.y > pick_max_y
            {
                continue;
            }

            let distance = self.distance_to_entity(entity, &pick_point);
            if distance > pick_tolerance {
                continue;
            }

            match closest {
                None => {
                    closest = Some((
                        entity.id(),
                        self.get_entity_type_name(entity),
                        entity.layer().to_string(),
                        bounds,
                        distance,
                    ));
                }
                Some((_, _, _, _, prev_distance)) if distance < prev_distance => {
                    closest = Some((
                        entity.id(),
                        self.get_entity_type_name(entity),
                        entity.layer().to_string(),
                        bounds,
                        distance,
                    ));
                }
                _ => {}
            }
        }

        closest.map(|(id, entity_type, layer, bounds, _)| (id, entity_type, layer, bounds))
    }

    fn apply_selection_modifier(
        &mut self,
        ids: Vec<hycad_core_types::EntityId>,
        modifier: SelectionModifier,
    ) {
        match modifier {
            SelectionModifier::Replace => {
                let mut selection = std::collections::HashSet::new();
                selection.extend(ids);
                self.app_state.set_selected_entities(selection);
            }
            SelectionModifier::Add => {
                self.app_state.add_to_selection(ids);
            }
            SelectionModifier::Toggle => {
                self.app_state.toggle_selection(ids);
            }
        }
    }

    fn sync_selection_highlights(&mut self) {
        if let Some(renderer) = &mut self.renderer {
            let ids = self.app_state.get_selected_entities_vec();
            renderer.replace_selection_highlights(&ids);
            renderer.clear_preselect_highlights();
        }
    }

    /// Selection changes should only mark dirty and let RAF own rendering.
    fn schedule_selection_redraw(&mut self) {
        if let Some(renderer) = &mut self.renderer {
            renderer.invalidate_selection();
        }
    }

    /// Select entity at a given world coordinate point
    /// Returns selection result as JsValue
    pub fn select_entity_at_point(
        &mut self,
        world_x: f64,
        world_y: f64,
        modifier: &str,
        tolerance_px: Option<f64>,
    ) -> JsValue {
        let modifier = SelectionModifier::from_str(modifier);

        if let Some((entity_id, entity_type, layer, bounds)) =
            self.find_entity_at_point(world_x, world_y, tolerance_px)
        {
            web_sys::console::log_1(
                &format!("[SELECT] ✓ {} on layer '{}'", entity_type, layer).into(),
            );

            self.apply_selection_modifier(vec![entity_id], modifier);
            self.sync_selection_highlights();
            self.schedule_selection_redraw();

            let selected_now = self.app_state.get_selected_entities().contains(&entity_id);
            let selection_count = self.app_state.get_selected_entities().len();

            let message = if selected_now {
                format!("Selected: {} on layer '{}'", entity_type, layer)
            } else {
                format!("Deselected: {} on layer '{}'", entity_type, layer)
            };

            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "select",
                "message": message,
                "selected": selected_now,
                "modifier": modifier.as_str(),
                "selection_count": selection_count,
                "entity": {
                    "id": entity_id.to_string(),
                    "type": entity_type,
                    "layer": layer,
                    "bounds": {
                        "min": { "x": bounds.min.x, "y": bounds.min.y },
                        "max": { "x": bounds.max.x, "y": bounds.max.y }
                    }
                }
            }))
            .unwrap()
        } else {
            web_sys::console::log_1(&"[SELECT] No entity found at pick point".into());

            if matches!(modifier, SelectionModifier::Replace) {
                self.app_state.clear_selection();
                if let Some(renderer) = &mut self.renderer {
                    renderer.clear_selection_highlights();
                    renderer.clear_preselect_highlights();
                }
                self.schedule_selection_redraw();
            }

            let selection_count = self.app_state.get_selected_entities().len();
            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "select",
                "message": "No entity found",
                "selected": false,
                "modifier": modifier.as_str(),
                "selection_count": selection_count
            }))
            .unwrap()
        }
    }

    /// Calculate distance from a point to an entity
    fn distance_to_entity(
        &self,
        entity: &hycad_core_types::Entity,
        point: &hycad_core_types::Point2D,
    ) -> f64 {
        use hycad_core_types::Entity;

        match entity {
            Entity::Line { start, end, .. } => self.point_to_line_distance(point, start, end),
            Entity::Circle { center, radius, .. } => {
                let dist_to_center =
                    ((point.x - center.x).powi(2) + (point.y - center.y).powi(2)).sqrt();
                (dist_to_center - radius).abs()
            }
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                ..
            } => {
                let angle = (point.y - center.y).atan2(point.x - center.x);
                let mut normalized_angle = angle;
                let mut start = *start_angle;
                let mut end = *end_angle;

                // Normalize angles
                while normalized_angle < 0.0 {
                    normalized_angle += std::f64::consts::TAU;
                }
                while start < 0.0 {
                    start += std::f64::consts::TAU;
                }
                while end < 0.0 {
                    end += std::f64::consts::TAU;
                }

                // Check if point angle is within arc range
                let in_arc = if start <= end {
                    normalized_angle >= start && normalized_angle <= end
                } else {
                    normalized_angle >= start || normalized_angle <= end
                };

                if in_arc {
                    let dist_to_center =
                        ((point.x - center.x).powi(2) + (point.y - center.y).powi(2)).sqrt();
                    (dist_to_center - radius).abs()
                } else {
                    // Distance to nearest endpoint
                    let start_pt = hycad_core_types::Point2D::new(
                        center.x + radius * start_angle.cos(),
                        center.y + radius * start_angle.sin(),
                    );
                    let end_pt = hycad_core_types::Point2D::new(
                        center.x + radius * end_angle.cos(),
                        center.y + radius * end_angle.sin(),
                    );
                    let d1 =
                        ((point.x - start_pt.x).powi(2) + (point.y - start_pt.y).powi(2)).sqrt();
                    let d2 = ((point.x - end_pt.x).powi(2) + (point.y - end_pt.y).powi(2)).sqrt();
                    d1.min(d2)
                }
            }
            Entity::Polyline { points, .. } => {
                if points.len() < 2 {
                    return f64::MAX;
                }
                let mut min_dist = f64::MAX;
                for i in 0..points.len() - 1 {
                    let dist = self.point_to_line_distance(point, &points[i], &points[i + 1]);
                    min_dist = min_dist.min(dist);
                }
                min_dist
            }
            Entity::Point { position, .. } => {
                ((point.x - position.x).powi(2) + (point.y - position.y).powi(2)).sqrt()
            }
            Entity::Text { .. } => {
                // For text, check if point is within text bounding box
                let bounds = entity.bounding_box();
                // If point is inside bounds, distance is 0
                if point.x >= bounds.min.x
                    && point.x <= bounds.max.x
                    && point.y >= bounds.min.y
                    && point.y <= bounds.max.y
                {
                    return 0.0;
                }
                // Otherwise, distance to nearest edge
                self.point_to_rect_distance(point, &bounds)
            }
            _ => {
                // For other entities (Insert, Hatch, Dimension, etc.),
                // use distance to bounding box edges, not center
                let bounds = entity.bounding_box();
                // If point is inside bounds, distance is 0
                if point.x >= bounds.min.x
                    && point.x <= bounds.max.x
                    && point.y >= bounds.min.y
                    && point.y <= bounds.max.y
                {
                    return 0.0;
                }
                // Otherwise, distance to nearest edge
                self.point_to_rect_distance(point, &bounds)
            }
        }
    }

    /// Calculate distance from a point to a rectangle (bounding box)
    fn point_to_rect_distance(
        &self,
        point: &hycad_core_types::Point2D,
        bounds: &hycad_core_types::BoundingBox,
    ) -> f64 {
        // Find the closest point on the rectangle to the given point
        let closest_x = point.x.clamp(bounds.min.x, bounds.max.x);
        let closest_y = point.y.clamp(bounds.min.y, bounds.max.y);

        ((point.x - closest_x).powi(2) + (point.y - closest_y).powi(2)).sqrt()
    }

    /// Calculate distance from a point to a line segment
    fn point_to_line_distance(
        &self,
        point: &hycad_core_types::Point2D,
        line_start: &hycad_core_types::Point2D,
        line_end: &hycad_core_types::Point2D,
    ) -> f64 {
        let dx = line_end.x - line_start.x;
        let dy = line_end.y - line_start.y;
        let line_len_sq = dx * dx + dy * dy;

        if line_len_sq < 1e-10 {
            // Line is a point
            return ((point.x - line_start.x).powi(2) + (point.y - line_start.y).powi(2)).sqrt();
        }

        // Calculate projection parameter
        let t = ((point.x - line_start.x) * dx + (point.y - line_start.y) * dy) / line_len_sq;
        let t = t.clamp(0.0, 1.0);

        // Calculate closest point on line
        let closest_x = line_start.x + t * dx;
        let closest_y = line_start.y + t * dy;

        ((point.x - closest_x).powi(2) + (point.y - closest_y).powi(2)).sqrt()
    }

    /// Get entity type name as string
    fn get_entity_type_name(&self, entity: &hycad_core_types::Entity) -> &'static str {
        use hycad_core_types::Entity;
        match entity {
            Entity::Line { .. } => "Line",
            Entity::Circle { .. } => "Circle",
            Entity::Arc { .. } => "Arc",
            Entity::Polyline { .. } => "Polyline",
            Entity::Ellipse { .. } => "Ellipse",
            Entity::Text { .. } => "Text",
            Entity::Point { .. } => "Point",
            Entity::Spline { .. } => "Spline",
            Entity::Hatch { .. } => "Hatch",
            Entity::Dimension { .. } => "Dimension",
            Entity::Insert { .. } => "Insert",
            Entity::ConstructionLine { .. } => "ConstructionLine",
            Entity::Ray { .. } => "Ray",
            Entity::Solid { .. } => "Solid",
            Entity::Leader { .. } => "Leader",
        }
    }

    /// Handle left mouse click for entity selection
    /// This is the main entry point for click-to-select functionality
    pub fn handle_left_click(&mut self, screen_x: f64, screen_y: f64) -> JsValue {
        // Convert screen coordinates to world coordinates
        let world_point = self.app_state.screen_to_world(screen_x, screen_y);

        // If a command is in progress, pass the click to the command
        if self.command_parser.is_command_in_progress() {
            return self.handle_command_click(screen_x, screen_y);
        }

        // Otherwise, perform entity selection
        self.select_entity_at_point(world_point.x, world_point.y, "replace", None)
    }

    /// Box selection (AutoCAD-style window/crossing selection)
    /// mode: "window", "crossing", or "auto" (direction-based)
    /// modifier: "replace", "add", or "toggle"
    /// Returns array of selected entity IDs and info
    pub fn box_select(
        &mut self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        mode: &str,
        modifier: &str,
    ) -> JsValue {
        let rect = SelectionRect::new(x1, y1, x2, y2);
        let mode = BoxSelectionMode::from_mode(mode, x1, x2);
        let modifier = SelectionModifier::from_str(modifier);

        let geometry = self.scene.geometry();
        let mut selected_entities: Vec<serde_json::Value> = Vec::new();
        let mut selected_ids: Vec<hycad_core_types::EntityId> = Vec::new();

        for entity in &geometry.entities {
            if !is_layer_selectable(geometry, entity) {
                continue;
            }

            let bounds = entity.bounding_box();
            if !rect.intersects_bounds(&bounds) {
                continue;
            }

            let is_selected = match mode {
                BoxSelectionMode::Window => entity_window_selected(entity, &rect),
                BoxSelectionMode::Crossing => entity_crossing_selected(entity, &rect),
            };

            if is_selected {
                let entity_id = entity.id();
                let entity_type = self.get_entity_type_name(entity);
                let layer = entity.layer().to_string();

                selected_ids.push(entity_id);
                selected_entities.push(serde_json::json!({
                    "id": entity_id.to_string(),
                    "type": entity_type,
                    "layer": layer,
                    "bounds": {
                        "min": { "x": bounds.min.x, "y": bounds.min.y },
                        "max": { "x": bounds.max.x, "y": bounds.max.y }
                    }
                }));
            }
        }

        let count = selected_entities.len();
        if count > 0 {
            web_sys::console::log_1(
                &format!("[BOX_SELECT] ✓ {} entities ({})", count, mode.as_str()).into(),
            );
        }

        self.apply_selection_modifier(selected_ids, modifier);
        self.sync_selection_highlights();
        self.schedule_selection_redraw();

        let selection_count = self.app_state.get_selected_entities().len();
        serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": true,
            "command": "box_select",
            "mode": mode.as_str(),
            "modifier": modifier.as_str(),
            "count": count,
            "selection_count": selection_count,
            "message": format!("{} entities selected ({})", count, mode.as_str()),
            "entities": selected_entities
        }))
        .unwrap()
    }

    /// Preview box selection without changing selection state
    pub fn preview_box_select(
        &mut self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        mode: &str,
    ) -> JsValue {
        let rect = SelectionRect::new(x1, y1, x2, y2);
        let mode = BoxSelectionMode::from_mode(mode, x1, x2);

        let geometry = self.scene.geometry();
        let mut preview_ids: Vec<hycad_core_types::EntityId> = Vec::new();

        for entity in &geometry.entities {
            if !is_layer_selectable(geometry, entity) {
                continue;
            }

            let bounds = entity.bounding_box();
            if !rect.intersects_bounds(&bounds) {
                continue;
            }

            let is_selected = match mode {
                BoxSelectionMode::Window => entity_window_selected(entity, &rect),
                BoxSelectionMode::Crossing => entity_crossing_selected(entity, &rect),
            };

            if is_selected {
                preview_ids.push(entity.id());
            }
        }

        if let Some(renderer) = &mut self.renderer {
            match mode {
                BoxSelectionMode::Window => renderer.set_prehighlight_color([0.0, 0.7, 1.0, 1.0]),
                BoxSelectionMode::Crossing => renderer.set_prehighlight_color([0.0, 1.0, 0.4, 1.0]),
            }
            renderer.replace_preselect_highlights(&preview_ids);
        }
        self.schedule_selection_redraw();

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": true,
            "command": "box_select_preview",
            "mode": mode.as_str(),
            "count": preview_ids.len()
        }))
        .unwrap()
    }

    /// Export a compact snapshot for worker-side box-select preview acceleration.
    pub fn get_selection_preview_snapshot(&self) -> JsValue {
        let geometry = self.scene.geometry();
        let mut entries: Vec<serde_json::Value> = Vec::new();

        for entity in &geometry.entities {
            if !is_layer_selectable(geometry, entity) {
                continue;
            }

            let bounds = entity.bounding_box();
            entries.push(serde_json::json!({
                "id": entity.id().to_string(),
                "min_x": bounds.min.x,
                "min_y": bounds.min.y,
                "max_x": bounds.max.x,
                "max_y": bounds.max.y,
            }));
        }

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "count": entries.len(),
            "entities": entries,
        }))
        .unwrap()
    }

    /// Apply preselection highlights from externally computed entity IDs.
    pub fn set_preview_selection_ids(&mut self, ids: JsValue, mode: &str) -> JsValue {
        let parsed: Result<Vec<String>, _> = serde_wasm_bindgen::from_value(ids);
        let id_strings = match parsed {
            Ok(v) => v,
            Err(err) => {
                return serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "command": "set_preview_selection_ids",
                    "message": format!("Invalid ID payload: {}", err),
                    "count": 0,
                }))
                .unwrap();
            }
        };

        let mut preview_ids: Vec<hycad_core_types::EntityId> = Vec::new();
        for raw in id_strings {
            if let Ok(id) = hycad_core_types::EntityId::parse_str(raw.trim()) {
                preview_ids.push(id);
            }
        }

        if let Some(renderer) = &mut self.renderer {
            if mode.eq_ignore_ascii_case("crossing") {
                renderer.set_prehighlight_color([0.0, 1.0, 0.4, 1.0]);
            } else {
                renderer.set_prehighlight_color([0.0, 0.7, 1.0, 1.0]);
            }
            renderer.replace_preselect_highlights(&preview_ids);
        }

        self.schedule_selection_redraw();

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": true,
            "command": "set_preview_selection_ids",
            "count": preview_ids.len(),
            "mode": if mode.eq_ignore_ascii_case("crossing") { "crossing" } else { "window" }
        }))
        .unwrap()
    }

    /// Clear current selection
    pub fn clear_selection(&mut self) -> JsValue {
        // Clear selection state
        self.app_state.clear_selection();

        // Clear renderer highlights
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_selection_highlights();
            renderer.clear_preselect_highlights();
        }

        self.schedule_selection_redraw();

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": true,
            "command": "clear_selection",
            "message": "Selection cleared"
        }))
        .unwrap()
    }

    /// Clear preselection highlights
    pub fn clear_preselect_highlights(&mut self) -> JsValue {
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_preselect_highlights();
        }
        self.schedule_selection_redraw();

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": true,
            "command": "clear_preselect",
            "message": "Preselection cleared"
        }))
        .unwrap()
    }

    /// Pick entity at a given world coordinate without changing selection
    pub fn pick_entity_at_point(
        &self,
        world_x: f64,
        world_y: f64,
        tolerance_px: Option<f64>,
    ) -> JsValue {
        if let Some((entity_id, entity_type, layer, bounds)) =
            self.find_entity_at_point(world_x, world_y, tolerance_px)
        {
            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "pick",
                "found": true,
                "entity": {
                    "id": entity_id.to_string(),
                    "type": entity_type,
                    "layer": layer,
                    "bounds": {
                        "min": { "x": bounds.min.x, "y": bounds.min.y },
                        "max": { "x": bounds.max.x, "y": bounds.max.y }
                    }
                }
            }))
            .unwrap()
        } else {
            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "pick",
                "found": false
            }))
            .unwrap()
        }
    }

    fn collect_selected_entities(
        &self,
    ) -> (
        Vec<hycad_core_types::EntityId>,
        HashMap<hycad_core_types::EntityId, hycad_core_types::Entity>,
    ) {
        let geometry = self.scene.geometry();
        let mut entity_ids = Vec::new();
        let mut entities = HashMap::new();

        for entity_id in self.app_state.get_selected_entities() {
            if let Some(entity) = geometry.find_entity(*entity_id) {
                entity_ids.push(*entity_id);
                entities.insert(*entity_id, entity.clone());
            }
        }

        (entity_ids, entities)
    }

    fn execute_edit_command(
        &mut self,
        command: Box<dyn hycad_commands::Command>,
    ) -> Result<hycad_core_types::GeometryDelta, JsValue> {
        let delta = self
            .command_manager
            .execute_command(command)
            .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

        self.apply_delta_to_store(&delta)?;
        self.scene.apply_delta(delta.clone());

        if let Some(renderer) = &mut self.renderer {
            renderer.update_geometry(delta.clone());
        }

        self.render()?;

        Ok(delta)
    }

    // ========== Editing Commands ==========
    // **Requirements: 6.1, 6.2, 6.3**

    /// Move selected entities by the given offset
    /// **Requirements: 6.1**
    pub fn move_selection(&mut self, dx: f64, dy: f64) -> JsValue {
        use hycad_commands::MoveCommand;
        use hycad_core_types::Point2D;

        let (entity_ids, original_entities) = self.collect_selected_entities();
        let selection_count = entity_ids.len();

        if selection_count == 0 {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "move",
                "message": "No entities selected"
            }))
            .unwrap();
        }

        let offset = Point2D::new(dx, dy);
        let command =
            MoveCommand::new(entity_ids.clone(), offset).with_original_entities(original_entities);

        match self.execute_edit_command(Box::new(command)) {
            Ok(_) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.replace_selection_highlights(&entity_ids);
                }
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "move",
                    "message": format!("Moved {} entities", selection_count),
                    "offset": { "x": dx, "y": dy }
                }))
                .unwrap()
            }
            Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "move",
                "message": err.as_string().unwrap_or_else(|| "Move failed".to_string())
            }))
            .unwrap(),
        }
    }

    /// Copy selected entities to a new location with the given offset
    /// **Requirements: 6.2**
    pub fn copy_selection(&mut self, dx: f64, dy: f64) -> JsValue {
        use hycad_commands::CopyCommand;
        use hycad_core_types::Point2D;

        let (entity_ids, original_entities) = self.collect_selected_entities();
        let selection_count = entity_ids.len();

        if selection_count == 0 {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "copy",
                "message": "No entities selected"
            }))
            .unwrap();
        }

        let offset = Point2D::new(dx, dy);
        let command =
            CopyCommand::new(entity_ids, offset, 1).with_original_entities(original_entities);

        match self.execute_edit_command(Box::new(command)) {
            Ok(delta) => {
                let new_ids: Vec<_> = delta.added.iter().map(|entity| entity.id()).collect();
                if new_ids.is_empty() {
                    return serde_wasm_bindgen::to_value(&serde_json::json!({
                        "success": false,
                        "command": "offset",
                        "message": "No offset geometry created"
                    }))
                    .unwrap();
                }
                if !new_ids.is_empty() {
                    let new_selection: std::collections::HashSet<_> =
                        new_ids.iter().copied().collect();
                    self.app_state.set_selected_entities(new_selection);
                    if let Some(renderer) = &mut self.renderer {
                        renderer.replace_selection_highlights(&new_ids);
                    }
                }

                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "copy",
                    "message": format!("Copied {} entities", selection_count),
                    "offset": { "x": dx, "y": dy }
                }))
                .unwrap()
            }
            Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "copy",
                "message": err.as_string().unwrap_or_else(|| "Copy failed".to_string())
            }))
            .unwrap(),
        }
    }

    /// Rotate selected entities around a base point
    pub fn rotate_selection(&mut self, center_x: f64, center_y: f64, angle_rad: f64) -> JsValue {
        use hycad_commands::RotateCommand;
        use hycad_core_types::Point2D;

        let (entity_ids, original_entities) = self.collect_selected_entities();
        let selection_count = entity_ids.len();

        if selection_count == 0 {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "rotate",
                "message": "No entities selected"
            }))
            .unwrap();
        }

        let center = Point2D::new(center_x, center_y);
        let command = RotateCommand::new(entity_ids.clone(), center, angle_rad)
            .with_original_entities(original_entities);

        match self.execute_edit_command(Box::new(command)) {
            Ok(_) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.replace_selection_highlights(&entity_ids);
                }
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "rotate",
                    "message": format!("Rotated {} entities", selection_count),
                    "angle": angle_rad
                }))
                .unwrap()
            }
            Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "rotate",
                "message": err.as_string().unwrap_or_else(|| "Rotate failed".to_string())
            }))
            .unwrap(),
        }
    }

    /// Scale selected entities around a base point
    pub fn scale_selection(&mut self, base_x: f64, base_y: f64, scale_factor: f64) -> JsValue {
        use hycad_commands::ScaleCommand;
        use hycad_core_types::Point2D;

        let (entity_ids, original_entities) = self.collect_selected_entities();
        let selection_count = entity_ids.len();

        if selection_count == 0 {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "scale",
                "message": "No entities selected"
            }))
            .unwrap();
        }

        let base_point = Point2D::new(base_x, base_y);
        let command = ScaleCommand::new(entity_ids.clone(), base_point, scale_factor)
            .with_original_entities(original_entities);

        match self.execute_edit_command(Box::new(command)) {
            Ok(_) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.replace_selection_highlights(&entity_ids);
                }
                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "scale",
                    "message": format!("Scaled {} entities", selection_count),
                    "scale": scale_factor
                }))
                .unwrap()
            }
            Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "scale",
                "message": err.as_string().unwrap_or_else(|| "Scale failed".to_string())
            }))
            .unwrap(),
        }
    }

    /// Mirror selected entities across a line
    pub fn mirror_selection(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, copy: bool) -> JsValue {
        use hycad_commands::MirrorCommand;
        use hycad_core_types::Point2D;

        let (entity_ids, original_entities) = self.collect_selected_entities();
        let selection_count = entity_ids.len();

        if selection_count == 0 {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "mirror",
                "message": "No entities selected"
            }))
            .unwrap();
        }

        let start = Point2D::new(x1, y1);
        let end = Point2D::new(x2, y2);
        let command = MirrorCommand::new(entity_ids.clone(), start, end, copy)
            .with_original_entities(original_entities);

        match self.execute_edit_command(Box::new(command)) {
            Ok(delta) => {
                if copy {
                    let new_ids: Vec<_> = delta.added.iter().map(|entity| entity.id()).collect();
                    if !new_ids.is_empty() {
                        let new_selection: std::collections::HashSet<_> =
                            new_ids.iter().copied().collect();
                        self.app_state.set_selected_entities(new_selection);
                        if let Some(renderer) = &mut self.renderer {
                            renderer.replace_selection_highlights(&new_ids);
                        }
                    }
                } else if let Some(renderer) = &mut self.renderer {
                    renderer.replace_selection_highlights(&entity_ids);
                }

                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "mirror",
                    "message": format!("Mirrored {} entities", selection_count),
                    "copy": copy
                }))
                .unwrap()
            }
            Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "mirror",
                "message": err.as_string().unwrap_or_else(|| "Mirror failed".to_string())
            }))
            .unwrap(),
        }
    }

    /// Delete selected entities
    /// **Requirements: 6.3**
    pub fn delete_selection(&mut self) -> JsValue {
        use hycad_commands::DeleteCommand;

        let (entity_ids, original_entities) = self.collect_selected_entities();
        let selection_count = entity_ids.len();

        if selection_count == 0 {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "delete",
                "message": "No entities selected"
            }))
            .unwrap();
        }

        let command = DeleteCommand::new(entity_ids).with_entities(original_entities);

        match self.execute_edit_command(Box::new(command)) {
            Ok(_) => {
                self.app_state.clear_selection();
                if let Some(renderer) = &mut self.renderer {
                    renderer.clear_selection_highlights();
                }

                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "delete",
                    "message": format!("Deleted {} entities", selection_count),
                    "deleted_count": selection_count
                }))
                .unwrap()
            }
            Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "delete",
                "message": err.as_string().unwrap_or_else(|| "Delete failed".to_string())
            }))
            .unwrap(),
        }
    }

    /// Trim selected entities using cutting edges and a trim point
    pub fn trim_selection(&mut self, cutting_edges: JsValue, trim_x: f64, trim_y: f64) -> JsValue {
        use hycad_commands::TrimCommand;
        use hycad_core_types::{EntityId, Point2D};

        let target_ids = self.app_state.get_selected_entities_vec();
        if target_ids.is_empty() {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "trim",
                "message": "No entities selected"
            }))
            .unwrap();
        }

        let cutting_edge_ids: Vec<String> =
            serde_wasm_bindgen::from_value(cutting_edges).unwrap_or_default();
        let mut cutting_ids = Vec::new();
        for id in cutting_edge_ids {
            if let Ok(entity_id) = EntityId::parse_str(&id) {
                cutting_ids.push(entity_id);
            }
        }

        if cutting_ids.is_empty() {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "trim",
                "message": "No cutting edges specified"
            }))
            .unwrap();
        }

        let geometry = self.scene.geometry();
        let mut original_entities = HashMap::new();
        for entity_id in target_ids.iter().chain(cutting_ids.iter()) {
            if let Some(entity) = geometry.find_entity(*entity_id) {
                original_entities.insert(*entity_id, entity.clone());
            }
        }

        let trim_point = Point2D::new(trim_x, trim_y);
        let command = TrimCommand::new(target_ids.clone(), cutting_ids, vec![trim_point])
            .with_original_entities(original_entities);

        match self.execute_edit_command(Box::new(command)) {
            Ok(_) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.replace_selection_highlights(&target_ids);
                }

                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "trim",
                    "message": format!("Trimmed {} entities", target_ids.len())
                }))
                .unwrap()
            }
            Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "trim",
                "message": err.as_string().unwrap_or_else(|| "Trim failed".to_string())
            }))
            .unwrap(),
        }
    }

    /// Offset selected entities by distance using a side point
    pub fn offset_selection(&mut self, distance: f64, side_x: f64, side_y: f64) -> JsValue {
        use hycad_commands::OffsetCommand;
        use hycad_core_types::Point2D;

        let (entity_ids, original_entities) = self.collect_selected_entities();
        let selection_count = entity_ids.len();

        if selection_count == 0 {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "offset",
                "message": "No entities selected"
            }))
            .unwrap();
        }

        let side_point = Point2D::new(side_x, side_y);
        let command = OffsetCommand::new(entity_ids.clone(), distance, side_point)
            .with_original_entities(original_entities);

        match self.execute_edit_command(Box::new(command)) {
            Ok(delta) => {
                let new_ids: Vec<_> = delta.added.iter().map(|entity| entity.id()).collect();
                if !new_ids.is_empty() {
                    let new_selection: std::collections::HashSet<_> =
                        new_ids.iter().copied().collect();
                    self.app_state.set_selected_entities(new_selection);
                    if let Some(renderer) = &mut self.renderer {
                        renderer.replace_selection_highlights(&new_ids);
                    }
                }

                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "offset",
                    "message": format!("Offset {} entities", selection_count),
                    "distance": distance
                }))
                .unwrap()
            }
            Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "offset",
                "message": err.as_string().unwrap_or_else(|| "Offset failed".to_string())
            }))
            .unwrap(),
        }
    }

    /// Fillet two entities by ID
    pub fn fillet_entities(
        &mut self,
        entity1_id: String,
        entity2_id: String,
        radius: f64,
    ) -> JsValue {
        use hycad_commands::FilletCommand;

        let entity1_id = match hycad_core_types::EntityId::parse_str(&entity1_id) {
            Ok(id) => id,
            Err(_) => {
                return serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "command": "fillet",
                    "message": "Invalid first entity ID"
                }))
                .unwrap();
            }
        };
        let entity2_id = match hycad_core_types::EntityId::parse_str(&entity2_id) {
            Ok(id) => id,
            Err(_) => {
                return serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "command": "fillet",
                    "message": "Invalid second entity ID"
                }))
                .unwrap();
            }
        };

        if entity1_id == entity2_id {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "fillet",
                "message": "Entities must be different"
            }))
            .unwrap();
        }

        let geometry = self.scene.geometry();
        let mut original_entities = HashMap::new();
        if let Some(entity) = geometry.find_entity(entity1_id) {
            original_entities.insert(entity1_id, entity.clone());
        }
        if let Some(entity) = geometry.find_entity(entity2_id) {
            original_entities.insert(entity2_id, entity.clone());
        }

        if original_entities.len() != 2 {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "fillet",
                "message": "Entities not found"
            }))
            .unwrap();
        }

        let command = FilletCommand::new(entity1_id, entity2_id, radius)
            .with_original_entities(original_entities);

        match self.execute_edit_command(Box::new(command)) {
            Ok(delta) => {
                let mut highlight_ids = vec![entity1_id, entity2_id];
                for entity in &delta.added {
                    highlight_ids.push(entity.id());
                }
                let selection: std::collections::HashSet<_> =
                    highlight_ids.iter().copied().collect();
                self.app_state.set_selected_entities(selection);
                if let Some(renderer) = &mut self.renderer {
                    renderer.replace_selection_highlights(&highlight_ids);
                }

                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "fillet",
                    "message": "Fillet complete",
                    "radius": radius
                }))
                .unwrap()
            }
            Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "fillet",
                "message": err.as_string().unwrap_or_else(|| "Fillet failed".to_string())
            }))
            .unwrap(),
        }
    }

    /// Chamfer two entities by ID
    pub fn chamfer_entities(
        &mut self,
        entity1_id: String,
        entity2_id: String,
        distance1: f64,
        distance2: f64,
    ) -> JsValue {
        use hycad_commands::ChamferCommand;

        let entity1_id = match hycad_core_types::EntityId::parse_str(&entity1_id) {
            Ok(id) => id,
            Err(_) => {
                return serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "command": "chamfer",
                    "message": "Invalid first entity ID"
                }))
                .unwrap();
            }
        };
        let entity2_id = match hycad_core_types::EntityId::parse_str(&entity2_id) {
            Ok(id) => id,
            Err(_) => {
                return serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "command": "chamfer",
                    "message": "Invalid second entity ID"
                }))
                .unwrap();
            }
        };

        if entity1_id == entity2_id {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "chamfer",
                "message": "Entities must be different"
            }))
            .unwrap();
        }

        let geometry = self.scene.geometry();
        let mut original_entities = HashMap::new();
        if let Some(entity) = geometry.find_entity(entity1_id) {
            original_entities.insert(entity1_id, entity.clone());
        }
        if let Some(entity) = geometry.find_entity(entity2_id) {
            original_entities.insert(entity2_id, entity.clone());
        }

        if original_entities.len() != 2 {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "chamfer",
                "message": "Entities not found"
            }))
            .unwrap();
        }

        let command = ChamferCommand::new(entity1_id, entity2_id, distance1, distance2)
            .with_original_entities(original_entities);

        match self.execute_edit_command(Box::new(command)) {
            Ok(delta) => {
                let mut highlight_ids = vec![entity1_id, entity2_id];
                for entity in &delta.added {
                    highlight_ids.push(entity.id());
                }
                let selection: std::collections::HashSet<_> =
                    highlight_ids.iter().copied().collect();
                self.app_state.set_selected_entities(selection);
                if let Some(renderer) = &mut self.renderer {
                    renderer.replace_selection_highlights(&highlight_ids);
                }

                serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": true,
                    "command": "chamfer",
                    "message": "Chamfer complete",
                    "distance1": distance1,
                    "distance2": distance2
                }))
                .unwrap()
            }
            Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "chamfer",
                "message": err.as_string().unwrap_or_else(|| "Chamfer failed".to_string())
            }))
            .unwrap(),
        }
    }

    /// Get current selection as JSON
    pub fn get_selection(&self) -> JsValue {
        let selected_ids = self.app_state.get_selected_entities_vec();
        let selection_count = selected_ids.len();

        let ids: Vec<String> = selected_ids.iter().map(|id| id.to_string()).collect();

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "count": selection_count,
            "entities": ids
        }))
        .unwrap()
    }
}

fn is_layer_selectable(geometry: &GeometryData, entity: &Entity) -> bool {
    if let Some(layer) = geometry.layers.get(entity.layer()) {
        if !layer.visible || layer.locked {
            return false;
        }
    }
    true
}

fn entity_window_selected(entity: &Entity, rect: &SelectionRect) -> bool {
    match entity {
        Entity::Line { start, end, .. } => rect.contains_point(*start) && rect.contains_point(*end),
        Entity::Circle { center, radius, .. } => {
            center.x - radius >= rect.min_x
                && center.x + radius <= rect.max_x
                && center.y - radius >= rect.min_y
                && center.y + radius <= rect.max_y
        }
        Entity::Arc {
            center,
            radius,
            start_angle,
            end_angle,
            ..
        } => {
            let bounds = arc_bounds(*center, *radius, *start_angle, *end_angle, true);
            rect.contains_bounds(&bounds)
        }
        Entity::Ellipse {
            center,
            major_axis,
            minor_axis_ratio,
            start_angle,
            end_angle,
            ..
        } => {
            let bounds = ellipse_arc_bounds(
                *center,
                *major_axis,
                *minor_axis_ratio,
                *start_angle,
                *end_angle,
            );
            rect.contains_bounds(&bounds)
        }
        Entity::Polyline {
            points,
            bulges,
            closed,
            ..
        } => polyline_within_rect(points, bulges, *closed, rect),
        Entity::Point { position, .. } => rect.contains_point(*position),
        Entity::Text { .. } => rect.contains_bounds(&entity.bounding_box()),
        Entity::ConstructionLine { .. } | Entity::Ray { .. } => false,
        Entity::Solid {
            point1,
            point2,
            point3,
            point4,
            ..
        } => [*point1, *point2, *point3, *point4]
            .iter()
            .all(|p| rect.contains_point(*p)),
        Entity::Leader { vertices, .. } => vertices.iter().all(|p| rect.contains_point(*p)),
        _ => rect.contains_bounds(&entity.bounding_box()),
    }
}

fn entity_crossing_selected(entity: &Entity, rect: &SelectionRect) -> bool {
    match entity {
        Entity::Line { start, end, .. } => segment_intersects_rect(*start, *end, rect),
        Entity::Circle { center, radius, .. } => circle_intersects_rect(*center, *radius, rect),
        Entity::Arc {
            center,
            radius,
            start_angle,
            end_angle,
            ..
        } => arc_intersects_rect(*center, *radius, *start_angle, *end_angle, true, rect),
        Entity::Ellipse {
            center,
            major_axis,
            minor_axis_ratio,
            start_angle,
            end_angle,
            ..
        } => ellipse_intersects_rect(
            *center,
            *major_axis,
            *minor_axis_ratio,
            *start_angle,
            *end_angle,
            rect,
        ),
        Entity::Polyline {
            points,
            bulges,
            closed,
            ..
        } => polyline_intersects_rect(points, bulges, *closed, rect),
        Entity::Point { position, .. } => rect.contains_point(*position),
        Entity::Text { .. } => rect.intersects_bounds(&entity.bounding_box()),
        Entity::ConstructionLine {
            position,
            direction,
            ..
        } => infinite_line_intersects_rect(*position, *direction, rect),
        Entity::Ray {
            start, direction, ..
        } => ray_intersects_rect(*start, *direction, rect),
        Entity::Solid {
            point1,
            point2,
            point3,
            point4,
            ..
        } => polygon_intersects_rect(&[*point1, *point2, *point3, *point4], rect),
        Entity::Leader { vertices, .. } => polyline_intersects_rect(vertices, &[], false, rect),
        _ => rect.intersects_bounds(&entity.bounding_box()),
    }
}

fn segment_intersects_rect(p1: Point2D, p2: Point2D, rect: &SelectionRect) -> bool {
    if rect.contains_point(p1) || rect.contains_point(p2) {
        return true;
    }

    let corners = rect.corners();
    let edges = [
        (corners[0], corners[1]),
        (corners[1], corners[2]),
        (corners[2], corners[3]),
        (corners[3], corners[0]),
    ];

    edges
        .iter()
        .any(|(a, b)| segments_intersect(p1, p2, *a, *b))
}

fn segments_intersect(p1: Point2D, p2: Point2D, p3: Point2D, p4: Point2D) -> bool {
    let d1 = cross_product(p3, p4, p1);
    let d2 = cross_product(p3, p4, p2);
    let d3 = cross_product(p1, p2, p3);
    let d4 = cross_product(p1, p2, p4);

    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return true;
    }

    let eps = 1e-10;
    if d1.abs() < eps && point_on_segment(p3, p4, p1) {
        return true;
    }
    if d2.abs() < eps && point_on_segment(p3, p4, p2) {
        return true;
    }
    if d3.abs() < eps && point_on_segment(p1, p2, p3) {
        return true;
    }
    if d4.abs() < eps && point_on_segment(p1, p2, p4) {
        return true;
    }

    false
}

fn cross_product(p1: Point2D, p2: Point2D, p3: Point2D) -> f64 {
    (p2.x - p1.x) * (p3.y - p1.y) - (p2.y - p1.y) * (p3.x - p1.x)
}

fn point_on_segment(p1: Point2D, p2: Point2D, p: Point2D) -> bool {
    let eps = 1e-10;
    p.x >= p1.x.min(p2.x) - eps
        && p.x <= p1.x.max(p2.x) + eps
        && p.y >= p1.y.min(p2.y) - eps
        && p.y <= p1.y.max(p2.y) + eps
}

fn circle_intersects_rect(center: Point2D, radius: f64, rect: &SelectionRect) -> bool {
    let closest_x = center.x.clamp(rect.min_x, rect.max_x);
    let closest_y = center.y.clamp(rect.min_y, rect.max_y);
    let dx = center.x - closest_x;
    let dy = center.y - closest_y;
    dx * dx + dy * dy <= radius * radius
}

fn arc_intersects_rect(
    center: Point2D,
    radius: f64,
    start_angle: f64,
    end_angle: f64,
    ccw: bool,
    rect: &SelectionRect,
) -> bool {
    if radius <= 0.0 {
        return false;
    }

    let (start, end) = normalize_ccw_arc(start_angle, end_angle, ccw);
    let sweep = arc_sweep_ccw(start, end);
    let segments = ((sweep / (std::f64::consts::PI / 8.0)).ceil() as usize).clamp(8, 64);

    let mut prev = arc_point(center, radius, start);
    if rect.contains_point(prev) {
        return true;
    }

    for i in 1..=segments {
        let t = i as f64 / segments as f64;
        let mut angle = start + sweep * t;
        if angle >= std::f64::consts::TAU {
            angle -= std::f64::consts::TAU;
        }
        let point = arc_point(center, radius, angle);
        if rect.contains_point(point) || segment_intersects_rect(prev, point, rect) {
            return true;
        }
        prev = point;
    }

    false
}

fn arc_bounds(
    center: Point2D,
    radius: f64,
    start_angle: f64,
    end_angle: f64,
    ccw: bool,
) -> BoundingBox {
    let (start, end) = normalize_ccw_arc(start_angle, end_angle, ccw);
    let sweep = arc_sweep_ccw(start, end);
    if sweep >= std::f64::consts::TAU - 1e-9 {
        return BoundingBox::new(
            Point2D::new(center.x - radius, center.y - radius),
            Point2D::new(center.x + radius, center.y + radius),
        );
    }
    let mut points = Vec::with_capacity(6);
    points.push(arc_point(center, radius, start));
    points.push(arc_point(center, radius, end));

    let cardinal_angles = [
        0.0,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
        3.0 * std::f64::consts::FRAC_PI_2,
    ];
    for angle in cardinal_angles {
        if angle_in_range(angle, start, end) {
            points.push(arc_point(center, radius, angle));
        }
    }

    bounds_from_points(&points)
}

fn arc_point(center: Point2D, radius: f64, angle: f64) -> Point2D {
    Point2D::new(
        center.x + radius * angle.cos(),
        center.y + radius * angle.sin(),
    )
}

fn normalize_ccw_arc(start_angle: f64, end_angle: f64, ccw: bool) -> (f64, f64) {
    let start = normalize_angle(start_angle);
    let end = normalize_angle(end_angle);
    if ccw {
        (start, end)
    } else {
        (end, start)
    }
}

fn normalize_angle(angle: f64) -> f64 {
    let mut a = angle % std::f64::consts::TAU;
    if a < 0.0 {
        a += std::f64::consts::TAU;
    }
    a
}

fn angle_in_range(angle: f64, start: f64, end: f64) -> bool {
    if start <= end {
        angle >= start && angle <= end
    } else {
        angle >= start || angle <= end
    }
}

fn arc_sweep_ccw(start: f64, end: f64) -> f64 {
    let sweep = if end >= start {
        end - start
    } else {
        (std::f64::consts::TAU - start) + end
    };

    if sweep.abs() < 1e-9 {
        std::f64::consts::TAU
    } else {
        sweep
    }
}

fn ellipse_point(center: Point2D, major_axis: Point2D, minor_ratio: f64, angle: f64) -> Point2D {
    let minor_axis = Point2D::new(-major_axis.y * minor_ratio, major_axis.x * minor_ratio);
    Point2D::new(
        center.x + major_axis.x * angle.cos() + minor_axis.x * angle.sin(),
        center.y + major_axis.y * angle.cos() + minor_axis.y * angle.sin(),
    )
}

fn ellipse_arc_bounds(
    center: Point2D,
    major_axis: Point2D,
    minor_ratio: f64,
    start_angle: f64,
    end_angle: f64,
) -> BoundingBox {
    let (start, end) = normalize_ccw_arc(start_angle, end_angle, true);
    let sweep = arc_sweep_ccw(start, end);
    let segments = ((sweep / (std::f64::consts::PI / 8.0)).ceil() as usize).clamp(8, 72);

    let mut points = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = i as f64 / segments as f64;
        let mut angle = start + sweep * t;
        if angle >= std::f64::consts::TAU {
            angle -= std::f64::consts::TAU;
        }
        points.push(ellipse_point(center, major_axis, minor_ratio, angle));
    }

    bounds_from_points(&points)
}

fn ellipse_intersects_rect(
    center: Point2D,
    major_axis: Point2D,
    minor_ratio: f64,
    start_angle: f64,
    end_angle: f64,
    rect: &SelectionRect,
) -> bool {
    let (start, end) = normalize_ccw_arc(start_angle, end_angle, true);
    let sweep = arc_sweep_ccw(start, end);
    let segments = ((sweep / (std::f64::consts::PI / 8.0)).ceil() as usize).clamp(8, 72);

    let mut prev = ellipse_point(center, major_axis, minor_ratio, start);
    if rect.contains_point(prev) {
        return true;
    }

    for i in 1..=segments {
        let t = i as f64 / segments as f64;
        let mut angle = start + sweep * t;
        if angle >= std::f64::consts::TAU {
            angle -= std::f64::consts::TAU;
        }
        let point = ellipse_point(center, major_axis, minor_ratio, angle);
        if rect.contains_point(point) || segment_intersects_rect(prev, point, rect) {
            return true;
        }
        prev = point;
    }

    false
}

fn polyline_within_rect(
    points: &[Point2D],
    bulges: &[f64],
    closed: bool,
    rect: &SelectionRect,
) -> bool {
    if points.is_empty() {
        return false;
    }

    if !points.iter().all(|p| rect.contains_point(*p)) {
        return false;
    }

    for i in 0..points.len().saturating_sub(1) {
        let bulge = bulges.get(i).copied().unwrap_or(0.0);
        if !segment_with_bulge_within_rect(points[i], points[i + 1], bulge, rect) {
            return false;
        }
    }

    if closed && points.len() > 1 {
        let bulge = bulges.get(points.len() - 1).copied().unwrap_or(0.0);
        if !segment_with_bulge_within_rect(points[points.len() - 1], points[0], bulge, rect) {
            return false;
        }
    }

    true
}

fn polyline_intersects_rect(
    points: &[Point2D],
    bulges: &[f64],
    closed: bool,
    rect: &SelectionRect,
) -> bool {
    if points.is_empty() {
        return false;
    }

    if points.iter().any(|p| rect.contains_point(*p)) {
        return true;
    }

    for i in 0..points.len().saturating_sub(1) {
        let bulge = bulges.get(i).copied().unwrap_or(0.0);
        if segment_with_bulge_intersects_rect(points[i], points[i + 1], bulge, rect) {
            return true;
        }
    }

    if closed && points.len() > 1 {
        let bulge = bulges.get(points.len() - 1).copied().unwrap_or(0.0);
        if segment_with_bulge_intersects_rect(points[points.len() - 1], points[0], bulge, rect) {
            return true;
        }
    }

    if closed {
        for corner in rect.corners() {
            if polygon_contains_point(points, corner) {
                return true;
            }
        }
    }

    false
}

fn segment_with_bulge_within_rect(
    start: Point2D,
    end: Point2D,
    bulge: f64,
    rect: &SelectionRect,
) -> bool {
    if bulge.abs() < 1e-12 {
        let bounds = bounds_from_points(&[start, end]);
        return rect.contains_bounds(&bounds);
    }

    if let Some((center, radius, start_angle, end_angle, ccw)) = bulge_to_arc(start, end, bulge) {
        let bounds = arc_bounds(center, radius, start_angle, end_angle, ccw);
        rect.contains_bounds(&bounds)
    } else {
        let bounds = bounds_from_points(&[start, end]);
        rect.contains_bounds(&bounds)
    }
}

fn segment_with_bulge_intersects_rect(
    start: Point2D,
    end: Point2D,
    bulge: f64,
    rect: &SelectionRect,
) -> bool {
    if bulge.abs() < 1e-12 {
        return segment_intersects_rect(start, end, rect);
    }

    if let Some((center, radius, start_angle, end_angle, ccw)) = bulge_to_arc(start, end, bulge) {
        arc_intersects_rect(center, radius, start_angle, end_angle, ccw, rect)
    } else {
        segment_intersects_rect(start, end, rect)
    }
}

fn bulge_to_arc(
    start: Point2D,
    end: Point2D,
    bulge: f64,
) -> Option<(Point2D, f64, f64, f64, bool)> {
    let chord_x = end.x - start.x;
    let chord_y = end.y - start.y;
    let chord_length = (chord_x * chord_x + chord_y * chord_y).sqrt();
    if chord_length < 1e-12 {
        return None;
    }

    let theta = 4.0 * bulge.atan();
    let half_theta = theta / 2.0;
    let sin_half = half_theta.sin();
    if sin_half.abs() < 1e-12 {
        return None;
    }

    let radius = chord_length / (2.0 * sin_half.abs());
    let sagitta = radius * (1.0 - half_theta.cos());
    let mid = Point2D::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);

    let chord_dir_x = chord_x / chord_length;
    let chord_dir_y = chord_y / chord_length;
    let (perp_x, perp_y) = if bulge > 0.0 {
        (-chord_dir_y, chord_dir_x)
    } else {
        (chord_dir_y, -chord_dir_x)
    };

    let center = Point2D::new(
        mid.x + perp_x * (radius - sagitta),
        mid.y + perp_y * (radius - sagitta),
    );

    let start_angle = (start.y - center.y).atan2(start.x - center.x);
    let end_angle = (end.y - center.y).atan2(end.x - center.x);
    let ccw = bulge > 0.0;

    Some((center, radius, start_angle, end_angle, ccw))
}

fn bounds_from_points(points: &[Point2D]) -> BoundingBox {
    let mut min_x = points[0].x;
    let mut max_x = points[0].x;
    let mut min_y = points[0].y;
    let mut max_y = points[0].y;

    for point in points.iter().skip(1) {
        min_x = min_x.min(point.x);
        max_x = max_x.max(point.x);
        min_y = min_y.min(point.y);
        max_y = max_y.max(point.y);
    }

    BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
}

fn polygon_intersects_rect(points: &[Point2D], rect: &SelectionRect) -> bool {
    if points.is_empty() {
        return false;
    }

    if points.iter().any(|p| rect.contains_point(*p)) {
        return true;
    }

    for corner in rect.corners() {
        if polygon_contains_point(points, corner) {
            return true;
        }
    }

    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        if segment_intersects_rect(a, b, rect) {
            return true;
        }
    }

    false
}

fn polygon_contains_point(points: &[Point2D], point: Point2D) -> bool {
    if points.len() < 3 {
        return false;
    }

    let mut inside = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let pi = points[i];
        let pj = points[j];
        if ((pi.y > point.y) != (pj.y > point.y))
            && (point.x < (pj.x - pi.x) * (point.y - pi.y) / (pj.y - pi.y) + pi.x)
        {
            inside = !inside;
        }
        j = i;
    }

    inside
}

fn infinite_line_intersects_rect(point: Point2D, direction: Point2D, rect: &SelectionRect) -> bool {
    if rect.contains_point(point) {
        return true;
    }

    let corners = rect.corners();
    let edges = [
        (corners[0], corners[1]),
        (corners[1], corners[2]),
        (corners[2], corners[3]),
        (corners[3], corners[0]),
    ];

    edges
        .iter()
        .any(|(a, b)| line_intersects_segment(point, direction, *a, *b, None))
}

fn ray_intersects_rect(start: Point2D, direction: Point2D, rect: &SelectionRect) -> bool {
    if rect.contains_point(start) {
        return true;
    }

    let corners = rect.corners();
    let edges = [
        (corners[0], corners[1]),
        (corners[1], corners[2]),
        (corners[2], corners[3]),
        (corners[3], corners[0]),
    ];

    edges
        .iter()
        .any(|(a, b)| line_intersects_segment(start, direction, *a, *b, Some(0.0)))
}

fn line_intersects_segment(
    line_point: Point2D,
    line_dir: Point2D,
    seg_a: Point2D,
    seg_b: Point2D,
    min_t: Option<f64>,
) -> bool {
    let r = line_dir;
    let eps = 1e-10;
    if r.x.abs() < eps && r.y.abs() < eps {
        return false;
    }
    let s = Point2D::new(seg_b.x - seg_a.x, seg_b.y - seg_a.y);
    let rxs = r.x * s.y - r.y * s.x;
    let q_p = Point2D::new(seg_a.x - line_point.x, seg_a.y - line_point.y);
    let qpxr = q_p.x * r.y - q_p.y * r.x;
    if rxs.abs() < eps {
        if qpxr.abs() >= eps {
            return false;
        }

        let t0 = if r.x.abs() >= r.y.abs() {
            (seg_a.x - line_point.x) / r.x
        } else {
            (seg_a.y - line_point.y) / r.y
        };
        let t1 = if r.x.abs() >= r.y.abs() {
            (seg_b.x - line_point.x) / r.x
        } else {
            (seg_b.y - line_point.y) / r.y
        };

        if let Some(min_t) = min_t {
            return t0 >= min_t - eps || t1 >= min_t - eps;
        }
        return true;
    }

    let t = (q_p.x * s.y - q_p.y * s.x) / rxs;
    let u = (q_p.x * r.y - q_p.y * r.x) / rxs;
    if u < -eps || u > 1.0 + eps {
        return false;
    }

    if let Some(min_t) = min_t {
        t >= min_t - eps
    } else {
        true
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
pub async fn initialize_app(
    app: &mut CloudApp,
    canvas: HtmlCanvasElement,
    backend_preference: Option<String>,
) -> Result<(), JsValue> {
    app.initialize(canvas, backend_preference).await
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

/// Update the color of a layer
#[wasm_bindgen]
pub fn update_layer_color(
    app: &mut CloudApp,
    layer_name: String,
    r: u8,
    g: u8,
    b: u8,
    a: u8,
) -> Result<(), JsValue> {
    app.update_layer_color(layer_name, r, g, b, a)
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

/// Fit view to currently selected entities
#[wasm_bindgen]
pub fn fit_view_to_selection(app: &mut CloudApp) -> Result<(), JsValue> {
    app.fit_view_to_selection()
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
    app.optimize_performance();
}

/// Get all layers with their properties
#[wasm_bindgen]
pub fn get_layers(app: &CloudApp) -> JsValue {
    app.get_layers()
}

/// Toggle layer visibility
#[wasm_bindgen]
pub fn toggle_layer_visibility(app: &mut CloudApp, layer_name: String) -> Result<(), JsValue> {
    app.toggle_layer_visibility(layer_name)
}

/// Toggle layer lock status
#[wasm_bindgen]
pub fn toggle_layer_lock(app: &mut CloudApp, layer_name: String) -> Result<(), JsValue> {
    app.toggle_layer_lock(layer_name)
}

/// Get entities for a specific layer
#[wasm_bindgen]
pub fn get_layer_entities(app: &CloudApp, layer_name: String) -> JsValue {
    app.get_layer_entities(layer_name)
}

/// Update layer lineweight
#[wasm_bindgen]
pub fn update_layer_lineweight(
    app: &mut CloudApp,
    layer_name: String,
    dxf_value: i16,
) -> Result<(), JsValue> {
    app.update_layer_lineweight(layer_name, dxf_value)
}

// ========== Drawing Command WASM Bindings ==========

/// Execute a LINE command
#[wasm_bindgen]
pub fn execute_line_command(
    app: &mut CloudApp,
    start_x: f64,
    start_y: f64,
    end_x: f64,
    end_y: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_line_command(start_x, start_y, end_x, end_y, layer)
}

/// Execute a CIRCLE command
#[wasm_bindgen]
pub fn execute_circle_command(
    app: &mut CloudApp,
    center_x: f64,
    center_y: f64,
    radius: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_circle_command(center_x, center_y, radius, layer)
}

/// Execute an ARC command
#[wasm_bindgen]
pub fn execute_arc_command(
    app: &mut CloudApp,
    center_x: f64,
    center_y: f64,
    radius: f64,
    start_angle: f64,
    end_angle: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_arc_command(center_x, center_y, radius, start_angle, end_angle, layer)
}

/// Undo the last command
#[wasm_bindgen]
pub fn undo(app: &mut CloudApp) -> Result<bool, JsValue> {
    app.undo()
}

/// Redo the last undone command
#[wasm_bindgen]
pub fn redo(app: &mut CloudApp) -> Result<bool, JsValue> {
    app.redo()
}

/// Check if undo is available
#[wasm_bindgen]
pub fn can_undo(app: &CloudApp) -> bool {
    app.can_undo()
}

/// Check if redo is available
#[wasm_bindgen]
pub fn can_redo(app: &CloudApp) -> bool {
    app.can_redo()
}

/// Get undo description
#[wasm_bindgen]
pub fn get_undo_description(app: &CloudApp) -> Option<String> {
    app.get_undo_description()
}

/// Get redo description
#[wasm_bindgen]
pub fn get_redo_description(app: &CloudApp) -> Option<String> {
    app.get_redo_description()
}

// ========== Lineweight Display Control WASM Bindings ==========

/// Toggle lineweight display mode
#[wasm_bindgen]
pub fn toggle_lineweight_display(app: &mut CloudApp) -> bool {
    app.toggle_lineweight_display()
}

/// Set lineweight display scale factor (0.5 - 3.0)
#[wasm_bindgen]
pub fn set_lineweight_scale(app: &mut CloudApp, scale: f32) {
    app.set_lineweight_scale(scale)
}

/// Get current lineweight display settings
#[wasm_bindgen]
pub fn get_lineweight_settings(app: &CloudApp) -> JsValue {
    app.get_lineweight_settings()
}

/// Check if lineweight display is enabled
#[wasm_bindgen]
pub fn is_lineweight_display_enabled(app: &CloudApp) -> bool {
    app.is_lineweight_display_enabled()
}

/// Get current lineweight scale
#[wasm_bindgen]
pub fn get_lineweight_scale(app: &CloudApp) -> f32 {
    app.get_lineweight_scale()
}

/// Enable or disable non-destructive selection overlay rendering.
#[wasm_bindgen]
pub fn set_selection_overlay_enabled(app: &mut CloudApp, enabled: bool) -> bool {
    app.set_selection_overlay_enabled(enabled)
}

#[wasm_bindgen]
pub fn is_selection_overlay_enabled(app: &CloudApp) -> bool {
    app.is_selection_overlay_enabled()
}

#[wasm_bindgen]
pub fn set_text_overflow_clip_enabled(app: &mut CloudApp, enabled: bool) -> bool {
    app.set_text_overflow_clip_enabled(enabled)
}

#[wasm_bindgen]
pub fn is_text_overflow_clip_enabled(app: &CloudApp) -> bool {
    app.is_text_overflow_clip_enabled()
}

#[wasm_bindgen]
pub fn load_runtime_font_data(
    app: &mut CloudApp,
    font_data: js_sys::Uint8Array,
    family_name: &str,
) -> bool {
    app.load_runtime_font_data(&font_data.to_vec(), family_name)
}

// ========== Command Parser WASM Bindings ==========

/// Parse and execute a command string from the UI
#[wasm_bindgen]
pub fn parse_command(app: &mut CloudApp, input: &str) -> JsValue {
    app.parse_command(input)
}

/// Get the current command prompt
#[wasm_bindgen]
pub fn get_command_prompt(app: &CloudApp) -> String {
    app.get_command_prompt()
}

/// Check if a command is in progress
#[wasm_bindgen]
pub fn is_command_in_progress(app: &CloudApp) -> bool {
    app.is_command_in_progress()
}

/// Cancel the current command
#[wasm_bindgen]
pub fn cancel_command(app: &mut CloudApp) {
    app.cancel_command()
}

/// Set the current layer for new entities
#[wasm_bindgen]
pub fn set_command_layer(app: &mut CloudApp, layer: String) {
    app.set_command_layer(layer)
}

/// Get the current layer for new entities
#[wasm_bindgen]
pub fn get_command_layer(app: &CloudApp) -> String {
    app.get_command_layer()
}

// ========== Command Feedback WASM Bindings ==========

/// Get the current feedback state as JSON
#[wasm_bindgen]
pub fn get_feedback_state(app: &CloudApp) -> JsValue {
    app.get_feedback_state()
}

/// Get recent feedback messages
#[wasm_bindgen]
pub fn get_feedback_messages(app: &CloudApp, count: usize) -> JsValue {
    app.get_feedback_messages(count)
}

/// Clear all feedback messages
#[wasm_bindgen]
pub fn clear_feedback_messages(app: &mut CloudApp) {
    app.clear_feedback_messages()
}

/// Get command history
#[wasm_bindgen]
pub fn get_command_history(app: &CloudApp, count: usize) -> JsValue {
    app.get_command_history(count)
}

/// Navigate to previous command in history
#[wasm_bindgen]
pub fn history_previous(app: &mut CloudApp) -> Option<String> {
    app.history_previous()
}

/// Navigate to next command in history
#[wasm_bindgen]
pub fn history_next(app: &mut CloudApp) -> Option<String> {
    app.history_next()
}

/// Add an info message to feedback
#[wasm_bindgen]
pub fn feedback_info(app: &mut CloudApp, message: String) {
    app.feedback_info(message)
}

/// Add a success message to feedback
#[wasm_bindgen]
pub fn feedback_success(app: &mut CloudApp, message: String) {
    app.feedback_success(message)
}

/// Add a warning message to feedback
#[wasm_bindgen]
pub fn feedback_warning(app: &mut CloudApp, message: String) {
    app.feedback_warning(message)
}

/// Add an error message to feedback
#[wasm_bindgen]
pub fn feedback_error(app: &mut CloudApp, message: String) {
    app.feedback_error(message)
}

/// Set verbose feedback mode
#[wasm_bindgen]
pub fn set_verbose_feedback(app: &mut CloudApp, verbose: bool) {
    app.set_verbose_feedback(verbose)
}

// ========== Double-Click Zoom WASM Bindings ==========

/// Handle double-click event for zoom extents (AutoCAD-style)
/// Double-clicking on the canvas will fit the view to show all content
#[wasm_bindgen]
pub fn handle_double_click(app: &mut CloudApp, x: f64, y: f64) -> Result<(), JsValue> {
    app.handle_double_click(x, y)
}

/// Zoom to fit all entities in the view (Zoom Extents command)
#[wasm_bindgen]
pub fn zoom_extents(app: &mut CloudApp) -> Result<(), JsValue> {
    app.zoom_extents()
}

/// Zoom to a specific window/region defined by two corner points
#[wasm_bindgen]
pub fn zoom_window(app: &mut CloudApp, x1: f64, y1: f64, x2: f64, y2: f64) -> Result<(), JsValue> {
    app.zoom_window(x1, y1, x2, y2)
}

// ========== Interactive Command System WASM Bindings ==========

/// Convert screen coordinates to world coordinates
/// This is essential for interactive drawing commands
#[wasm_bindgen]
pub fn screen_to_world(app: &CloudApp, screen_x: f64, screen_y: f64) -> JsValue {
    let world_point = app.app_state.screen_to_world(screen_x, screen_y);
    serde_wasm_bindgen::to_value(&serde_json::json!({
        "x": world_point.x,
        "y": world_point.y
    }))
    .unwrap()
}

/// Convert world coordinates to screen coordinates
#[wasm_bindgen]
pub fn world_to_screen(app: &CloudApp, world_x: f64, world_y: f64) -> JsValue {
    let (screen_x, screen_y) = app
        .app_state
        .world_to_screen(hycad_core_types::Point2D::new(world_x, world_y));
    serde_wasm_bindgen::to_value(&serde_json::json!({
        "x": screen_x,
        "y": screen_y
    }))
    .unwrap()
}

/// Handle a click event during interactive command input
/// Returns the result of processing the click (command completed, need more input, etc.)
#[wasm_bindgen]
pub fn handle_command_click(app: &mut CloudApp, screen_x: f64, screen_y: f64) -> JsValue {
    app.handle_command_click(screen_x, screen_y)
}

/// Start an interactive command by name (e.g., "line", "circle", "arc")
/// Returns the initial prompt for the command
#[wasm_bindgen]
pub fn start_command(app: &mut CloudApp, command_name: &str) -> JsValue {
    app.start_command(command_name)
}

/// Get the current interactive command state
#[wasm_bindgen]
pub fn get_command_state(app: &CloudApp) -> JsValue {
    app.get_command_state()
}

/// Parse DXF bytes and return rkyv-serialized geometry plus basic info.
#[wasm_bindgen]
pub fn parse_dxf_bytes_rkyv(file_data: Vec<u8>) -> Result<JsValue, JsValue> {
    let parser = DxfParser::new();
    let geometry = parser
        .parse_bytes(&file_data)
        .map_err(|e| JsValue::from_str(&format!("Parse error: {:?}", e)))?;

    let bytes = geometry
        .serialize_snapshot()
        .map_err(|e| JsValue::from_str(&format!("Rkyv encode error: {}", e)))?;

    let text_meta_bytes = geometry
        .serialize_text_metadata_snapshot()
        .map_err(|e| JsValue::from_str(&format!("Text metadata encode error: {}", e)))?;
    let text_meta = geometry.build_text_metadata_snapshot();

    let bounds = &geometry.bounds;
    let info = serde_json::json!({
        "entity_count": geometry.entities.len(),
        "layer_count": geometry.layers.len(),
        "text_metadata": {
            "total_texts": text_meta.total_texts,
            "style_variants": text_meta.style_table.len(),
            "shx_texts": text_meta.shx_texts,
        },
        "bounds": {
            "min": { "x": bounds.min.x, "y": bounds.min.y },
            "max": { "x": bounds.max.x, "y": bounds.max.y }
        }
    });

    let obj = js_sys::Object::new();
    js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("bytes"),
        &js_sys::Uint8Array::from(bytes.as_slice()),
    )?;
    js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("info"),
        &serde_wasm_bindgen::to_value(&info).unwrap(),
    )?;
    js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("text_meta_bytes"),
        &js_sys::Uint8Array::from(text_meta_bytes.as_slice()),
    )?;
    Ok(obj.into())
}

/// Decode rkyv text metadata snapshot bytes and return stats for warmup/diagnostics.
#[wasm_bindgen]
pub fn parse_text_metadata_rkyv(data: js_sys::Uint8Array) -> Result<JsValue, JsValue> {
    let bytes = data.to_vec();
    let snapshot = GeometryData::deserialize_text_metadata_snapshot(&bytes)
        .map_err(|e| JsValue::from_str(&format!("Text metadata decode error: {}", e)))?;

    let info = serde_json::json!({
        "total_texts": snapshot.total_texts,
        "style_variants": snapshot.style_table.len(),
        "run_count": snapshot.runs.len(),
        "shx_texts": snapshot.shx_texts,
    });

    serde_wasm_bindgen::to_value(&info)
        .map_err(|e| JsValue::from_str(&format!("Text metadata JSON encode error: {}", e)))
}

// ========== Selection and Measurement WASM Bindings ==========

/// Handle left mouse click for entity selection or command input
/// If a command is in progress, passes the click to the command
/// Otherwise, performs entity selection at the click point
#[wasm_bindgen]
pub fn handle_left_click(app: &mut CloudApp, screen_x: f64, screen_y: f64) -> JsValue {
    app.handle_left_click(screen_x, screen_y)
}

/// Select entity at a given world coordinate point
/// Returns selection result with entity info if found
#[wasm_bindgen]
pub fn select_entity_at_point(
    app: &mut CloudApp,
    world_x: f64,
    world_y: f64,
    modifier: &str,
    tolerance_px: Option<f64>,
) -> JsValue {
    app.select_entity_at_point(world_x, world_y, modifier, tolerance_px)
}

/// Pick entity at a given world coordinate point without changing selection
#[wasm_bindgen]
pub fn pick_entity_at_point(
    app: &CloudApp,
    world_x: f64,
    world_y: f64,
    tolerance_px: Option<f64>,
) -> JsValue {
    app.pick_entity_at_point(world_x, world_y, tolerance_px)
}

/// Box selection (AutoCAD-style window/crossing selection)
/// mode: "window" (left-to-right, entities must be fully enclosed)
///       "crossing" (right-to-left, entities touching or enclosed)
#[wasm_bindgen]
pub fn box_select(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    mode: &str,
    modifier: &str,
) -> JsValue {
    app.box_select(x1, y1, x2, y2, mode, modifier)
}

/// Preview box selection without changing selection state
#[wasm_bindgen]
pub fn preview_box_select(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    mode: &str,
) -> JsValue {
    app.preview_box_select(x1, y1, x2, y2, mode)
}

/// Export selection preview snapshot for worker-side filtering.
#[wasm_bindgen]
pub fn get_selection_preview_snapshot(app: &CloudApp) -> JsValue {
    app.get_selection_preview_snapshot()
}

/// Apply preselection IDs produced by worker-side filtering.
#[wasm_bindgen]
pub fn set_preview_selection_ids(app: &mut CloudApp, ids: JsValue, mode: &str) -> JsValue {
    app.set_preview_selection_ids(ids, mode)
}

/// Clear preselection highlights
#[wasm_bindgen]
pub fn clear_preselect_highlights(app: &mut CloudApp) -> JsValue {
    app.clear_preselect_highlights()
}

/// Clear current selection
#[wasm_bindgen]
pub fn clear_selection(app: &mut CloudApp) -> JsValue {
    app.clear_selection()
}

/// Measure distance between two world coordinate points
/// Returns distance, delta X, delta Y, and angle
#[wasm_bindgen]
pub fn measure_distance(app: &CloudApp, x1: f64, y1: f64, x2: f64, y2: f64) -> JsValue {
    app.measure_distance(x1, y1, x2, y2)
}

/// Regenerate the display (like AutoCAD's REGEN command)
#[wasm_bindgen]
pub fn regen(app: &mut CloudApp) -> Result<(), JsValue> {
    app.regen()
}

/// Update preview entity position (for rubber-band effect)
#[wasm_bindgen]
pub fn update_preview(app: &mut CloudApp, screen_x: f64, screen_y: f64) -> Result<(), JsValue> {
    app.update_preview(screen_x, screen_y)
}

/// Clear the preview entity
#[wasm_bindgen]
pub fn clear_preview(app: &mut CloudApp) -> Result<(), JsValue> {
    app.clear_preview()
}

/// Execute a RECTANGLE command
#[wasm_bindgen]
pub fn execute_rectangle_command(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_rectangle_command(x1, y1, x2, y2, layer)
}

/// Execute a POLYLINE command
#[wasm_bindgen]
pub fn execute_polyline_command(
    app: &mut CloudApp,
    points_json: &str,
    closed: bool,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_polyline_command(points_json, closed, layer)
}

// ========== Editing Commands WASM Bindings ==========
// **Requirements: 6.1, 6.2, 6.3**

/// Move selected entities by the given offset
/// Returns result with success status and message
/// **Requirements: 6.1**
#[wasm_bindgen]
pub fn move_selection(app: &mut CloudApp, dx: f64, dy: f64) -> JsValue {
    app.move_selection(dx, dy)
}

/// Copy selected entities to a new location with the given offset
/// Returns result with success status and new entity IDs
/// **Requirements: 6.2**
#[wasm_bindgen]
pub fn copy_selection(app: &mut CloudApp, dx: f64, dy: f64) -> JsValue {
    app.copy_selection(dx, dy)
}

/// Rotate selected entities around a base point
/// Returns result with success status and message
#[wasm_bindgen]
pub fn rotate_selection(
    app: &mut CloudApp,
    center_x: f64,
    center_y: f64,
    angle_rad: f64,
) -> JsValue {
    app.rotate_selection(center_x, center_y, angle_rad)
}

/// Scale selected entities around a base point
/// Returns result with success status and message
#[wasm_bindgen]
pub fn scale_selection(app: &mut CloudApp, base_x: f64, base_y: f64, scale_factor: f64) -> JsValue {
    app.scale_selection(base_x, base_y, scale_factor)
}

/// Mirror selected entities across a line
/// Returns result with success status and message
#[wasm_bindgen]
pub fn mirror_selection(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    copy: bool,
) -> JsValue {
    app.mirror_selection(x1, y1, x2, y2, copy)
}

/// Delete selected entities
/// Returns result with success status and count of deleted entities
/// **Requirements: 6.3**
#[wasm_bindgen]
pub fn delete_selection(app: &mut CloudApp) -> JsValue {
    app.delete_selection()
}

/// Trim selected entities using cutting edges and trim point
#[wasm_bindgen]
pub fn trim_selection(
    app: &mut CloudApp,
    cutting_edges: JsValue,
    trim_x: f64,
    trim_y: f64,
) -> JsValue {
    app.trim_selection(cutting_edges, trim_x, trim_y)
}

/// Offset selected entities by distance using side point
#[wasm_bindgen]
pub fn offset_selection(app: &mut CloudApp, distance: f64, side_x: f64, side_y: f64) -> JsValue {
    app.offset_selection(distance, side_x, side_y)
}

/// Fillet two entities by ID
#[wasm_bindgen]
pub fn fillet_entities(
    app: &mut CloudApp,
    entity1_id: String,
    entity2_id: String,
    radius: f64,
) -> JsValue {
    app.fillet_entities(entity1_id, entity2_id, radius)
}

/// Chamfer two entities by ID
#[wasm_bindgen]
pub fn chamfer_entities(
    app: &mut CloudApp,
    entity1_id: String,
    entity2_id: String,
    distance1: f64,
    distance2: f64,
) -> JsValue {
    app.chamfer_entities(entity1_id, entity2_id, distance1, distance2)
}

/// Get current selection as JSON
/// Returns array of selected entity IDs
#[wasm_bindgen]
pub fn get_selection(app: &CloudApp) -> JsValue {
    app.get_selection()
}

// ========== Object Snap (OSNAP) WASM Bindings ==========

/// Find snap point near cursor position
/// Returns snap point info if found, null otherwise
#[wasm_bindgen]
pub fn find_snap_point(app: &CloudApp, world_x: f64, world_y: f64) -> JsValue {
    let cursor = hycad_core_types::Point2D::new(world_x, world_y);
    let geometry = app.scene.get_geometry();
    let scale = app.app_state.get_view_transform().scale;

    match app.snap_manager.find_snap_point(cursor, &geometry, scale) {
        Some(snap) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "found": true,
            "x": snap.point.x,
            "y": snap.point.y,
            "type": snap.snap_type.display_name(),
            "symbol": snap.snap_type.marker_symbol(),
            "distance": snap.distance,
            "layer": snap.layer
        }))
        .unwrap(),
        None => serde_wasm_bindgen::to_value(&serde_json::json!({
            "found": false
        }))
        .unwrap(),
    }
}

/// Toggle snap enabled state
#[wasm_bindgen]
pub fn toggle_snap(app: &mut CloudApp) -> bool {
    app.snap_manager.enabled = !app.snap_manager.enabled;
    app.snap_manager.enabled
}

/// Check if snap is enabled
#[wasm_bindgen]
pub fn is_snap_enabled(app: &CloudApp) -> bool {
    app.snap_manager.enabled
}

/// Toggle a specific snap mode
/// mode: "endpoint", "midpoint", "center", "intersection", "perpendicular", "tangent", "nearest", "quadrant", "node"
#[wasm_bindgen]
pub fn toggle_snap_mode(app: &mut CloudApp, mode: &str) -> bool {
    app.snap_manager.toggle_mode(mode)
}

/// Enable all snap modes
#[wasm_bindgen]
pub fn enable_all_snaps(app: &mut CloudApp) {
    app.snap_manager.enable_all();
}

/// Disable all snap modes
#[wasm_bindgen]
pub fn disable_all_snaps(app: &mut CloudApp) {
    app.snap_manager.disable_all();
}

/// Get current snap settings as JSON
#[wasm_bindgen]
pub fn get_snap_settings(app: &CloudApp) -> JsValue {
    let modes = &app.snap_manager.modes;
    serde_wasm_bindgen::to_value(&serde_json::json!({
        "enabled": app.snap_manager.enabled,
        "aperture": app.snap_manager.aperture_pixels,
        "modes": {
            "endpoint": modes.endpoint,
            "midpoint": modes.midpoint,
            "center": modes.center,
            "intersection": modes.intersection,
            "perpendicular": modes.perpendicular,
            "tangent": modes.tangent,
            "nearest": modes.nearest,
            "quadrant": modes.quadrant,
            "node": modes.node
        }
    }))
    .unwrap()
}

/// Set snap aperture size in pixels
#[wasm_bindgen]
pub fn set_snap_aperture(app: &mut CloudApp, pixels: f64) {
    app.snap_manager.aperture_pixels = pixels.clamp(3.0, 50.0);
}
