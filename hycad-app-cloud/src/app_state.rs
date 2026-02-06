use hycad_core_types::{EntityId, Point2D, ViewTransform};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Lineweight display settings for the web application
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineweightDisplaySettings {
    /// Whether lineweight display is enabled
    pub enabled: bool,
    /// Display scale factor (0.5 - 3.0)
    pub scale: f32,
}

impl Default for LineweightDisplaySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            scale: 1.0,
        }
    }
}

impl LineweightDisplaySettings {
    /// Create new settings with default values
    pub fn new() -> Self {
        Self::default()
    }

    /// Load settings from localStorage
    pub fn load_from_storage() -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(window) = web_sys::window() {
                if let Ok(Some(storage)) = window.local_storage() {
                    if let Ok(Some(json)) = storage.get_item("hycad-lineweight-settings") {
                        if let Ok(settings) =
                            serde_json::from_str::<LineweightDisplaySettings>(&json)
                        {
                            return settings;
                        }
                    }
                }
            }
        }
        Self::default()
    }

    /// Save settings to localStorage
    pub fn save_to_storage(&self) {
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(window) = web_sys::window() {
                if let Ok(Some(storage)) = window.local_storage() {
                    if let Ok(json) = serde_json::to_string(self) {
                        let _ = storage.set_item("hycad-lineweight-settings", &json);
                    }
                }
            }
        }
    }

    /// Set enabled state and persist
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.save_to_storage();
    }

    /// Set scale factor (clamped to 0.5 - 3.0) and persist
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale.clamp(0.5, 3.0);
        self.save_to_storage();
    }
}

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

    /// Lineweight display settings
    #[serde(default)]
    lineweight_settings: LineweightDisplaySettings,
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
    /// Selected entity IDs for editing commands
    #[serde(default)]
    pub selected_entity_ids: HashSet<EntityId>,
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
            lineweight_settings: LineweightDisplaySettings::load_from_storage(),
        }
    }

    // ========== Lineweight Settings ==========

    /// Get lineweight display settings
    pub fn get_lineweight_settings(&self) -> &LineweightDisplaySettings {
        &self.lineweight_settings
    }

    /// Get mutable lineweight display settings
    pub fn get_lineweight_settings_mut(&mut self) -> &mut LineweightDisplaySettings {
        &mut self.lineweight_settings
    }

    /// Set lineweight display enabled
    pub fn set_lineweight_enabled(&mut self, enabled: bool) {
        self.lineweight_settings.set_enabled(enabled);
    }

    /// Set lineweight display scale
    pub fn set_lineweight_scale(&mut self, scale: f32) {
        self.lineweight_settings.set_scale(scale);
    }

    /// Toggle lineweight display and return new state
    pub fn toggle_lineweight_display(&mut self) -> bool {
        let new_state = !self.lineweight_settings.enabled;
        self.lineweight_settings.set_enabled(new_state);
        new_state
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
        let anchor_world = self.view_transform.screen_to_world(
            center_x,
            center_y,
            self.viewport_width as f64,
            self.viewport_height as f64,
        );

        self.view_transform.zoom_at_point(factor, anchor_world);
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

    pub fn get_selection_count(&self) -> usize {
        self.ui_state.selection_count
    }

    /// Set selected entity IDs (replaces current selection)
    pub fn set_selected_entities(&mut self, ids: HashSet<EntityId>) {
        self.ui_state.selection_count = ids.len();
        self.ui_state.selected_entity_ids = ids;
    }

    /// Add entities to selection
    pub fn add_to_selection(&mut self, ids: impl IntoIterator<Item = EntityId>) {
        self.ui_state.selected_entity_ids.extend(ids);
        self.ui_state.selection_count = self.ui_state.selected_entity_ids.len();
    }

    /// Remove entities from selection
    pub fn remove_from_selection(&mut self, ids: impl IntoIterator<Item = EntityId>) {
        for id in ids {
            self.ui_state.selected_entity_ids.remove(&id);
        }
        self.ui_state.selection_count = self.ui_state.selected_entity_ids.len();
    }

    /// Toggle selection state for entities
    pub fn toggle_selection(&mut self, ids: impl IntoIterator<Item = EntityId>) {
        for id in ids {
            if self.ui_state.selected_entity_ids.contains(&id) {
                self.ui_state.selected_entity_ids.remove(&id);
            } else {
                self.ui_state.selected_entity_ids.insert(id);
            }
        }
        self.ui_state.selection_count = self.ui_state.selected_entity_ids.len();
    }

    /// Clear selection
    pub fn clear_selection(&mut self) {
        self.ui_state.selected_entity_ids.clear();
        self.ui_state.selection_count = 0;
    }

    /// Get selected entity IDs
    pub fn get_selected_entities(&self) -> &HashSet<EntityId> {
        &self.ui_state.selected_entity_ids
    }

    /// Get selected entity IDs as a vector
    pub fn get_selected_entities_vec(&self) -> Vec<EntityId> {
        self.ui_state.selected_entity_ids.iter().copied().collect()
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
                    let json = self
                        .to_json()
                        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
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
                                web_sys::console::warn_1(
                                    &format!("Failed to parse saved state: {}", e).into(),
                                );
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
            selected_entity_ids: HashSet::new(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lineweight_settings_default() {
        let settings = LineweightDisplaySettings::default();
        assert!(settings.enabled);
        assert_eq!(settings.scale, 1.0);
    }

    #[test]
    fn test_lineweight_settings_scale_clamping() {
        let mut settings = LineweightDisplaySettings::default();

        // Test lower bound
        settings.scale = 0.1;
        settings.set_scale(0.1);
        assert_eq!(settings.scale, 0.5);

        // Test upper bound
        settings.set_scale(5.0);
        assert_eq!(settings.scale, 3.0);

        // Test valid value
        settings.set_scale(2.0);
        assert_eq!(settings.scale, 2.0);
    }

    #[test]
    fn test_zoom_keeps_mouse_anchor_stable() {
        let mut state = WebAppState::new();
        state.set_viewport_size(1600, 900);
        state.set_view_transform(ViewTransform::new(Point2D::new(10.0, -5.0), 2.2, 0.2));

        let screen_x = 640.0;
        let screen_y = 280.0;
        let anchor_world = state.screen_to_world(screen_x, screen_y);

        state.zoom(1.4, screen_x, screen_y);

        let (after_x, after_y) = state.world_to_screen(anchor_world);
        assert!((after_x - screen_x).abs() < 1e-6);
        assert!((after_y - screen_y).abs() < 1e-6);
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        /// **Feature: lineweight-enhancement, Property 5: Lineweight Display Preference Persistence**
        /// Saving and loading settings should preserve the values (simulated without localStorage)
        #[test]
        fn prop_lineweight_settings_roundtrip(enabled in any::<bool>(), scale in 0.5f32..=3.0f32) {
            let settings = LineweightDisplaySettings {
                enabled,
                scale,
            };

            // Serialize and deserialize
            let json = serde_json::to_string(&settings).unwrap();
            let loaded: LineweightDisplaySettings = serde_json::from_str(&json).unwrap();

            prop_assert_eq!(settings.enabled, loaded.enabled);
            prop_assert!((settings.scale - loaded.scale).abs() < 0.001);
        }

        /// **Feature: lineweight-enhancement, Property 5: Lineweight Display Preference Persistence**
        /// Scale values should always be clamped to valid range
        #[test]
        fn prop_lineweight_scale_always_valid(scale in -10.0f32..=10.0f32) {
            let mut settings = LineweightDisplaySettings::default();
            settings.set_scale(scale);

            prop_assert!(settings.scale >= 0.5);
            prop_assert!(settings.scale <= 3.0);
        }
    }
}
