use hycad_core_types::{ViewTransform, Point2D};
use serde::{Serialize, Deserialize};

/// Manages the application state for the web version
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebAppState {
    /// Current view transformation (pan, zoom, rotation)
    view_transform: ViewTransform,
    
    /// Viewport dimensions
    viewport_width: u32,
    viewport_height: u32,
    
    /// Currently loaded file information
    current_file: Option<FileInfo>,
    
    /// UI state
    ui_state: UIState,
    
    /// Performance metrics
    performance: PerformanceMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileInfo {
    pub filename: String,
    pub size_bytes: usize,
    pub entity_count: usize,
    pub load_time_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UIState {
    pub toolbar_visible: bool,
    pub layer_panel_visible: bool,
    pub property_panel_visible: bool,
    pub status_bar_visible: bool,
    pub current_tool: String,
    pub selection_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceMetrics {
    pub fps: f64,
    pub frame_time_ms: f64,
    pub memory_usage_mb: f64,
    pub render_time_ms: f64,
    pub last_update: u64,
}

impl WebAppState {
    pub fn new() -> Self {
        Self {
            view_transform: ViewTransform::identity(),
            viewport_width: 800,
            viewport_height: 600,
            current_file: None,
            ui_state: UIState::default(),
            performance: PerformanceMetrics::default(),
        }
    }

    /// Update the view transformation
    pub fn set_view_transform(&mut self, transform: ViewTransform) {
        self.view_transform = transform;
    }

    /// Get the current view transformation
    pub fn get_view_transform(&self) -> ViewTransform {
        self.view_transform.clone()
    }

    /// Pan the view by the given offset (in screen pixels)
    pub fn pan(&mut self, dx: f64, dy: f64) {
        // 鼠标向右拖动(dx>0) -> 视图向右移动 -> translation.x增加
        // 鼠标向下拖动(dy>0) -> 视图向下移动 -> translation.y减少(Y轴向上)
        // 重要：dx/dy是屏幕像素，需要转换为世界坐标单位
        // 世界单位 = 像素 / scale（因为scale是像素/世界单位）
        let world_dx = dx / self.view_transform.scale;
        let world_dy = dy / self.view_transform.scale;
        
        self.view_transform.translation.x += world_dx;
        self.view_transform.translation.y -= world_dy;
        self.view_transform.rotation = 0.0;
    }

    /// Zoom the view by the given factor at the specified point
    pub fn zoom(&mut self, factor: f64, center_x: f64, center_y: f64) {
        self.view_transform.zoom_at_point(factor, Point2D::new(center_x, center_y));
    }

    /// Set the viewport size
    pub fn set_viewport_size(&mut self, width: u32, height: u32) {
        self.viewport_width = width;
        self.viewport_height = height;
        
        // Update view transform aspect ratio if needed
        let aspect_ratio = width as f64 / height as f64;
        self.view_transform.set_aspect_ratio(aspect_ratio);
    }

    /// Get the viewport size
    pub fn get_viewport_size(&self) -> (u32, u32) {
        (self.viewport_width, self.viewport_height)
    }

    /// Set information about the currently loaded file
    pub fn set_file_loaded(&mut self, filename: String) {
        self.current_file = Some(FileInfo {
            filename,
            size_bytes: 0, // Will be updated when we have the actual data
            entity_count: 0,
            load_time_ms: 0,
        });
    }

    /// Update file information with actual data
    pub fn update_file_info(&mut self, size_bytes: usize, entity_count: usize, load_time_ms: u64) {
        if let Some(ref mut file_info) = self.current_file {
            file_info.size_bytes = size_bytes;
            file_info.entity_count = entity_count;
            file_info.load_time_ms = load_time_ms;
        }
    }

    /// Get current file information
    pub fn get_current_file(&self) -> Option<&FileInfo> {
        self.current_file.as_ref()
    }

    /// Clear the current file
    pub fn clear_file(&mut self) {
        self.current_file = None;
    }

    /// Update UI state
    pub fn set_toolbar_visible(&mut self, visible: bool) {
        self.ui_state.toolbar_visible = visible;
    }

    pub fn set_layer_panel_visible(&mut self, visible: bool) {
        self.ui_state.layer_panel_visible = visible;
    }

    pub fn set_property_panel_visible(&mut self, visible: bool) {
        self.ui_state.property_panel_visible = visible;
    }

    pub fn set_current_tool(&mut self, tool: String) {
        self.ui_state.current_tool = tool;
    }

    pub fn set_selection_count(&mut self, count: usize) {
        self.ui_state.selection_count = count;
    }

    /// Get UI state
    pub fn get_ui_state(&self) -> &UIState {
        &self.ui_state
    }

    /// Update performance metrics
    pub fn update_performance(&mut self, fps: f64, frame_time_ms: f64, render_time_ms: f64) {
        self.performance.fps = fps;
        self.performance.frame_time_ms = frame_time_ms;
        self.performance.render_time_ms = render_time_ms;
        self.performance.last_update = Self::current_time_ms();
        
        // Estimate memory usage (simplified)
        if let Some(window) = web_sys::window() {
            if let Ok(performance) = js_sys::Reflect::get(&window, &"performance".into()) {
                if let Ok(memory) = js_sys::Reflect::get(&performance, &"memory".into()) {
                    if let Ok(used_heap) = js_sys::Reflect::get(&memory, &"usedJSHeapSize".into()) {
                        if let Some(used_mb) = used_heap.as_f64() {
                            self.performance.memory_usage_mb = used_mb / (1024.0 * 1024.0);
                        }
                    }
                }
            }
        }
    }

    /// Get performance metrics
    pub fn get_performance(&self) -> &PerformanceMetrics {
        &self.performance
    }

    /// Convert screen coordinates to world coordinates
    pub fn screen_to_world(&self, screen_x: f64, screen_y: f64) -> Point2D {
        self.view_transform.screen_to_world(
            screen_x,
            screen_y,
            self.viewport_width as f64,
            self.viewport_height as f64,
        )
    }

    /// Convert world coordinates to screen coordinates
    pub fn world_to_screen(&self, world_point: Point2D) -> (f64, f64) {
        self.view_transform.world_to_screen(
            world_point,
            self.viewport_width as f64,
            self.viewport_height as f64,
        )
    }

    /// Fit the view to show all content
    pub fn fit_to_content(&mut self, bounds: Option<(Point2D, Point2D)>) {
        if let Some((min_point, max_point)) = bounds {
            self.view_transform.fit_to_bounds(
                min_point,
                max_point,
                self.viewport_width as f64,
                self.viewport_height as f64,
            );
        }
    }

    /// Reset view to default
    pub fn reset_view(&mut self) {
        self.view_transform = ViewTransform::identity();
        let aspect_ratio = self.viewport_width as f64 / self.viewport_height as f64;
        self.view_transform.set_aspect_ratio(aspect_ratio);
    }

    /// Serialize state to JSON for persistence
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Deserialize state from JSON
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Save state to browser local storage
    pub fn save_to_local_storage(&self) -> Result<(), wasm_bindgen::JsValue> {
        if let Some(window) = web_sys::window() {
            if let Ok(storage) = window.local_storage() {
                if let Some(storage) = storage {
                    let json = self.to_json().map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
                    storage.set_item("hycad-app-state", &json)?;
                }
            }
        }
        Ok(())
    }

    /// Load state from browser local storage
    pub fn load_from_local_storage() -> Result<Option<Self>, wasm_bindgen::JsValue> {
        if let Some(window) = web_sys::window() {
            if let Ok(storage) = window.local_storage() {
                if let Some(storage) = storage {
                    if let Ok(Some(json)) = storage.get_item("hycad-app-state") {
                        match Self::from_json(&json) {
                            Ok(state) => return Ok(Some(state)),
                            Err(e) => {
                                web_sys::console::warn_1(&format!("Failed to parse saved state: {}", e).into());
                                // Clear invalid state
                                let _ = storage.remove_item("hycad-app-state");
                            }
                        }
                    }
                }
            }
        }
        Ok(None)
    }

    fn current_time_ms() -> u64 {
        if let Some(window) = web_sys::window() {
            if let Some(performance) = window.performance() {
                return performance.now() as u64;
            }
        }
        0
    }
}

impl Default for UIState {
    fn default() -> Self {
        Self {
            toolbar_visible: true,
            layer_panel_visible: true,
            property_panel_visible: false,
            status_bar_visible: true,
            current_tool: "select".to_string(),
            selection_count: 0,
        }
    }
}

impl Default for PerformanceMetrics {
    fn default() -> Self {
        Self {
            fps: 60.0,
            frame_time_ms: 16.67,
            memory_usage_mb: 0.0,
            render_time_ms: 0.0,
            last_update: 0,
        }
    }
}