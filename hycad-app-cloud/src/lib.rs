use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use hycad_core::{CadRenderer, RenderTheme, TextDisplayMode};
use hycad_core_types::{Entity, GeometryData};
use hycad_runtime::CadRuntime;
use std::collections::HashSet;

const API_SCHEMA_VERSION: &str = "2026.2";
const API_BUILD_ID: &str = concat!(env!("CARGO_PKG_NAME"), "@", env!("CARGO_PKG_VERSION"));

mod api_contract;
mod app_state;
mod cloud_app;
pub mod collaboration_bridge;
mod command_feedback;
mod export_manager;
pub mod network_client;
mod progressive_loader;
mod responsive_design;
mod wasm_api;
mod web_canvas;
mod web_error_handler;

pub use api_contract::{
    BoundsContract, GeometryInfoContract, PointContract, RenderStatsContract, ViewportContract,
};
pub use app_state::WebAppState;
pub use collaboration_bridge::{
    CollaborationBridge, CollaborationBridgeConfig, CollaborationStats, SyncFrame, SyncFrameKind,
};
pub use command_feedback::{CommandFeedbackSystem, FeedbackMessage, FeedbackState, FeedbackType};
pub use export_manager::{ExportManager, ExportOptions};
pub use network_client::{CancellationToken, NetworkClient, NetworkClientConfig};
pub use progressive_loader::{
    BundleOptimizer, CodeSplitter, ProgressiveLoader, WebParallelMode, detect_parallel_mode,
};
pub use responsive_design::{ResponsiveDesignManager, UILayout};
pub use web_canvas::WebCanvasManager;
pub use web_error_handler::{ErrorSeverity, WebError, WebErrorHandler};

/// Main WebAssembly cloud application
#[wasm_bindgen]
pub struct CloudApp {
    renderer: Option<CadRenderer>,
    pending_geometry: GeometryData,
    // Single-part entities already carry the logical ID. Only index extra parts.
    parts: std::collections::HashMap<hycad_runtime::doc::Handle, Vec<hycad_core_types::EntityId>>,
    runtime: CadRuntime,
    active_tab: u32,
    pick_list: Option<hycad_runtime::PickList>,
    inactive_tabs: std::collections::HashMap<u32, CadRuntime>,
    command_feedback: CommandFeedbackSystem,
    app_state: WebAppState,
    bundle_optimizer: BundleOptimizer,
    responsive_design: ResponsiveDesignManager,
    error_handler: WebErrorHandler,
    export_manager: ExportManager,
    render_theme: RenderTheme,
    text_display_mode: TextDisplayMode,
}

#[wasm_bindgen]
impl CloudApp {
    pub fn new() -> Self {
        console_error_panic_hook::set_once();

        let mut app = Self {
            renderer: None,
            pending_geometry: GeometryData::new(),
            parts: Default::default(),
            runtime: CadRuntime::new(),
            active_tab: 0,
            pick_list: None,
            inactive_tabs: Default::default(),
            command_feedback: CommandFeedbackSystem::new(),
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
            render_theme: RenderTheme::Dark,
            text_display_mode: TextDisplayMode::default(),
        };
        let (width, height) = app.app_state.get_viewport_size();
        app.runtime
            .resize_viewport(f64::from(width), f64::from(height));
        cloud_app::runtime::apply_view(&mut app);
        app
    }

    /// Initialize the application with a canvas element
    #[cfg(target_arch = "wasm32")]
    pub async fn initialize(
        &mut self,
        canvas: HtmlCanvasElement,
        backend_preference: Option<String>,
    ) -> Result<(), JsValue> {
        let force_gl_fallback = matches!(
            backend_preference.as_deref(),
            Some("gl") | Some("webgl") | Some("webgl2")
        );

        // The browser canvas has one owner: the renderer. Creating a temporary
        // winit Window around the same canvas and dropping it at the end of
        // initialization destroys the underlying WebGPU device on some browsers.
        let mut renderer =
            CadRenderer::new_from_canvas_with_backend(canvas.clone(), force_gl_fallback)
                .await
                .map_err(|e| JsValue::from_str(&format!("Failed to create renderer: {:?}", e)))?;

        if let Some(previous) = self.renderer.take() {
            renderer.set_geometry(previous.into_geometry());
        } else if !self.pending_geometry.entities.is_empty()
            || !self.pending_geometry.layers.is_empty()
        {
            renderer.set_geometry(std::mem::take(&mut self.pending_geometry));
        }
        self.renderer = Some(renderer);
        cloud_app::runtime::apply_view(self);

        // Apply lineweight settings from localStorage to renderer
        let lw_settings = self.app_state.get_lineweight_settings();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_lineweight_display_enabled(lw_settings.enabled);
            renderer.set_lineweight_scale(lw_settings.scale);
            renderer.set_render_theme(self.render_theme);
            renderer.set_text_display_mode(self.text_display_mode);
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

    // Keep exactly one display projection. Before a canvas is attached the
    // host owns it. Once initialized the renderer owns it, including edits.
    fn geometry(&self) -> &GeometryData {
        self.renderer
            .as_ref()
            .map_or(&self.pending_geometry, CadRenderer::geometry)
    }

    fn index_parts(&mut self) {
        self.parts.clear();
        let geometry = self
            .renderer
            .as_ref()
            .map_or(&self.pending_geometry, CadRenderer::geometry);
        for e in &geometry.entities {
            if let Some(h) = hycad_runtime::handle(e.id())
                && e.id() != hycad_runtime::entity_id(h)
            {
                self.parts.entry(h).or_default().push(e.id());
            }
        }
    }

    fn set_geometry(&mut self, geometry: GeometryData) {
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_dimension_preview();
            renderer.set_geometry(geometry);
        } else {
            self.pending_geometry = geometry;
        }
        self.index_parts();
    }

    fn screen_point_to_world(&self, x: f64, y: f64) -> hycad_core_types::Point2D {
        self.runtime
            .screen_to_world(hycad_runtime::geom::Vec2::new(x, y))
            .map_or_else(
                |_| self.app_state.screen_to_world(x, y),
                |point| hycad_core_types::Point2D::new(point.x, point.y),
            )
    }

    /// Handle file upload from web interface
    pub async fn load_file(&mut self, file_data: &[u8], filename: &str) -> Result<(), JsValue> {
        self.runtime
            .open_dxf(file_data, filename)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        cloud_app::runtime::sync(self)?;
        self.app_state.set_file_loaded(filename.to_owned());
        Ok(())
    }

    /// Load rkyv-serialized geometry data (worker/streaming path)
    pub fn load_geometry_rkyv(
        &mut self,
        data: js_sys::Uint8Array,
        filename: &str,
    ) -> Result<(), JsValue> {
        let geometry = self
            .runtime
            .open_snapshot(&data.to_vec(), filename)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        cloud_app::runtime::apply_view(self);
        self.set_geometry(geometry);
        self.app_state.clear_selection();
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_selection_highlights();
            renderer.clear_preselect_highlights();
        }
        self.app_state.set_file_loaded(filename.to_owned());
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

    pub fn set_navigating(&mut self, moving: bool) {
        if let Some(renderer) = &mut self.renderer {
            renderer.set_navigating(moving);
        }
    }

    /// Render the current frame
    pub fn render(&mut self) -> Result<(), JsValue> {
        if let Some(renderer) = &mut self.renderer {
            renderer.render().map_err(|e| {
                web_sys::console::error_1(&format!("[RENDER] Error: {:?}", e).into());
                JsValue::from_str(&format!("Render error: {:?}", e))
            })?;
        }
        Ok(())
    }

    /// Handle window resize
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        if width == 0 || height == 0 {
            return Ok(());
        }

        if let Some(renderer) = &mut self.renderer {
            renderer
                .resize(width, height)
                .map_err(|e| JsValue::from_str(&format!("Resize error: {:?}", e)))?;
        }

        self.app_state.set_viewport_size(width, height);
        self.runtime
            .resize_viewport(f64::from(width), f64::from(height));
        cloud_app::runtime::sync(self)
    }

    /// Handle mouse events with pan support
    pub fn handle_mouse_event(
        &mut self,
        event_type: &str,
        x: f64,
        y: f64,
        button: Option<u32>,
    ) -> Result<(), JsValue> {
        if event_type == "mousedown" && button.unwrap_or(0) == 0 {
            self.handle_command_click(x, y);
        }
        Ok(())
    }

    /// Handle pan operation
    pub fn pan(&mut self, dx: f64, dy: f64) -> Result<(), JsValue> {
        self.pan_gesture(dx, dy, None)
    }

    pub fn pan_gesture(&mut self, dx: f64, dy: f64, group: Option<u32>) -> Result<(), JsValue> {
        self.runtime
            .pan_pixels(dx, dy, group)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        cloud_app::runtime::navigate(self)
    }

    /// Zoom by a factor (e.g., 1.2 to zoom in, 0.8 to zoom out)
    pub fn zoom(&mut self, factor: f64) -> Result<(), JsValue> {
        cloud_app::runtime::execute(
            self,
            "zoom",
            &serde_json::json!({"mode":"realtime","factor":factor}),
        )
        .map(|_| ())
    }

    /// A backing-store pixel sample for the active core Realtime zoom command.
    pub fn realtime_zoom(&mut self, dy: f64) -> Result<(), JsValue> {
        self.runtime
            .realtime_zoom(dy)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        cloud_app::runtime::navigate(self)
    }

    /// Handle mouse wheel events for zooming
    /// Implements smooth, continuous zoom like AutoCAD
    pub fn handle_wheel_event(&mut self, x: f64, y: f64, delta_y: f64) -> Result<(), JsValue> {
        self.wheel_zoom(vec![x, y, delta_y], None)
    }

    pub fn wheel_zoom(&mut self, samples: Vec<f64>, group: Option<u32>) -> Result<(), JsValue> {
        let (samples, remainder) = samples.as_chunks::<3>();
        if !remainder.is_empty() {
            return Err(JsValue::from_str(
                "Wheel samples must contain x, y and delta",
            ));
        }
        self.runtime
            .wheel_zoom(samples, group)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        cloud_app::runtime::navigate(self)
    }

    /// Fit view to show all content
    pub fn fit_view(&mut self) -> Result<(), JsValue> {
        self.zoom_extents()
    }

    /// Fit view to current selection extents.
    pub fn fit_view_to_selection(&mut self) -> Result<(), JsValue> {
        cloud_app::runtime::execute(self, "zoom.object", &serde_json::json!({})).map(|_| ())
    }

    /// Reset view to default (fit to content)
    pub fn reset_view(&mut self) -> Result<(), JsValue> {
        self.zoom_extents()
    }

    /// Handle keyboard events
    pub fn handle_keyboard_event(&mut self, event_type: &str, key: &str) -> Result<(), JsValue> {
        if event_type != "keydown" {
            return Ok(());
        }
        match key {
            "Delete" => {
                self.delete_selection();
            }
            "Escape" => self.cancel_command(),
            "Enter" => {
                self.parse_command("");
            }
            _ => {}
        }
        Ok(())
    }

    /// Get current application state for UI
    pub fn get_app_state(&self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.app_state).unwrap()
    }

    /// Get geometry information (entity count, bounds, etc.)
    pub fn get_geometry_info(&self) -> JsValue {
        let geometry = self.geometry();
        let bounds = &geometry.bounds;
        let text_meta = geometry.build_text_metadata_snapshot();

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "schema_version": API_SCHEMA_VERSION,
            "build_id": API_BUILD_ID,
            "entity_count": self.runtime.drawing().ok().and_then(|d| d.space(&self.runtime.edit_space())).map_or(0,|store| store.len()),
            "display_entity_count": geometry.entities.len(),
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
        let value: serde_json::Value =
            serde_wasm_bindgen::from_value(raw).unwrap_or_else(|_| serde_json::json!({}));

        let bounds = value
            .get("bounds")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({}));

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
            entity_count: value
                .get("entity_count")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
            layer_count: value
                .get("layer_count")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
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
        let value: serde_json::Value =
            serde_wasm_bindgen::from_value(raw).unwrap_or_else(|_| serde_json::json!({}));

        let viewport = value
            .get("viewport")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({ "width": 0, "height": 0 }));

        let flags = value.get("flags").cloned().unwrap_or_else(
            || serde_json::json!({ "selection_overlay": false, "degraded_mode": false }),
        );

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
                width: viewport.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                height: viewport.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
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
                "version": "2026.7.0",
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
        let geometry = self.geometry();
        let mut primary_fonts = HashSet::<String>::new();
        let mut fallback_fonts = HashSet::<String>::new();
        let mut shx_count = 0usize;

        for entity in geometry
            .entities
            .iter()
            .chain(geometry.blocks.values().flat_map(|b| &b.entities))
        {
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

    /// Optional diagnostic comparison on the same authoritative drawing.
    pub fn set_culling_mode(&mut self, mode: &str) -> bool {
        let Some(renderer) = &mut self.renderer else {return false};
        if !matches!(mode,"off"|"chunks"|"gpu") {return false;}
        renderer.set_spatial_culling_enabled(mode!="off");
        renderer.set_gpu_driven_rendering(mode=="gpu");
        mode!="gpu" || renderer.is_gpu_driven_rendering()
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
                "buffer_generation": stats.buffer_generation,
                "submission": stats.submission,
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
                    "atlas_rebuilds": text_stats.atlas_rebuilds,
                    "candidate_text_count": text_stats.candidate_text_count,
                    "rendered_text_count": text_stats.rendered_text_count,
                    "key_text_rendered_count": text_stats.key_text_rendered_count,
                    "critical_mode_frames": text_stats.critical_mode_frames,
                    "atlas_fail_streak": text_stats.atlas_fail_streak,
                    "critical_text_mode": text_stats.critical_text_mode,
                    "frame_input": text_stats.frame_input_text_count,
                    "frame_candidates": text_stats.frame_candidate_text_count,
                    "frame_rendered": text_stats.frame_rendered_text_count,
                    "frame_too_small": text_stats.frame_too_small_text_count,
                    "frame_invalid": text_stats.frame_invalid_text_count,
                    "frame_offscreen": text_stats.frame_offscreen_text_count,
                    "frame_dense_deduplicated": text_stats.frame_dense_deduplicated_count,
                    "frame_atlas_rejected": text_stats.frame_atlas_rejected_text_count,
                    "frame_raster_glyphs": text_stats.frame_raster_glyph_count,
                    "frame_outline_glyphs": text_stats.frame_outline_glyph_count,
                    "frame_empty": text_stats.frame_empty_text_count,
                    "atlas_pages": text_stats.atlas_pages,
                    "atlas_texture_bytes": text_stats.atlas_texture_bytes,
                    "zero_output_frames": text_stats.zero_output_frames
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
                    "last_uncaptured_error_message": recovery.last_uncaptured_error_message,
                    "text_pending": recovery.text_pending,
                    "text_recovery_attempts": recovery.text_recovery_attempts,
                    "text_recovery_events": recovery.text_recovery_events,
                    "text_gpu_rebuilds": recovery.text_gpu_rebuilds,
                    "last_text_frame_status": recovery.last_text_frame_status,
                    "last_text_error": recovery.last_text_error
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
            "buffer_generation": 0,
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
                "critical_text_mode": false,
                "frame_input": 0,
                "frame_candidates": 0,
                "frame_rendered": 0,
                "frame_too_small": 0,
                "frame_invalid": 0,
                "frame_offscreen": 0,
                "frame_dense_deduplicated": 0,
                "frame_atlas_rejected": 0,
                "zero_output_frames": 0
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
                    "version": "2026.7.0",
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

    pub fn drawing_spaces(&self) -> JsValue {
        let current = match self.runtime.display_space() {
            hycad_runtime::doc::Space::Model => "Model".to_string(),
            hycad_runtime::doc::Space::Paper(n) => n,
        };
        let mut names = vec!["Model".to_owned()];
        if let Ok(d) = self.runtime.drawing() {
            names.extend(d.layouts.iter().map(|l| l.name.clone()));
        }
        cloud_app::runtime::js(
            &serde_json::json!({"current":current,"names":names, "viewports": self.runtime.viewport_info(),
                "isolated": self.runtime.drawing().is_ok_and(|d| d.layer_isolation.is_some())}),
        )
    }

    pub fn viewport_at_pixel(&self, x: f64, y: f64) -> Option<String> {
        self.runtime
            .viewport_at_pixel(hycad_runtime::geom::Vec2::new(x, y))
            .map(|h| h.hex())
    }

    pub fn selection_grips(&self) -> JsValue {
        cloud_app::runtime::js(&self.runtime.selection_grips())
    }

    pub fn set_layers(
        &mut self,
        revision: u64,
        names: Vec<String>,
        property: &str,
        value: bool,
    ) -> Result<(), JsValue> {
        if !matches!(property, "visible" | "locked") {
            return Err(JsValue::from_str("Unknown layer property"));
        }
        self.runtime
            .edit_layers(revision, &names, |l| {
                if property == "locked" {
                    l.locked = value
                } else {
                    l.on = value;
                    if value {
                        l.frozen = false;
                    }
                }
            })
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        cloud_app::runtime::sync(self)
    }

    pub fn refresh_detail(&mut self) -> Result<(), JsValue> {
        cloud_app::runtime::sync(self)
    }

    /// Get all layers with their properties
    pub fn get_layers(&self) -> JsValue {
        let Ok(drawing) = self.runtime.drawing() else {
            return cloud_app::runtime::js(&Vec::<serde_json::Value>::new());
        };
        let mut counts = std::collections::HashMap::<&str, usize>::new();
        for entity in drawing
            .space(&self.runtime.edit_space())
            .into_iter()
            .flat_map(|s| s.iter())
        {
            *counts.entry(&entity.common.layer).or_default() += 1;
        }
        let layers: Vec<_> = drawing.layers.iter().map(|layer| {
            let rgb = layer.color.resolve(hycad_runtime::doc::color::Color::Index(7),hycad_runtime::doc::color::Color::Index(7));
            serde_json::json!({
                "name":layer.name, "visible":layer.visible(), "locked":layer.locked,
                "color":rgb.hex(), "entity_count":counts.get(layer.name.as_str()).copied().unwrap_or(0),
                "line_type":layer.linetype, "lineweight":layer.lineweight.name(), "lineweight_dxf":layer.lineweight.to_dxf(),
            })
        }).collect();
        cloud_app::runtime::js(&layers)
    }

    /// Toggle layer visibility (optimized zero-copy version)
    pub fn toggle_layer_visibility(&mut self, layer_name: String) -> Result<(), JsValue> {
        self.runtime
            .edit_layer(&layer_name, |layer| {
                if layer.visible() {
                    layer.on = false;
                } else {
                    layer.on = true;
                    layer.frozen = false;
                }
            })
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        cloud_app::runtime::sync(self)
    }

    /// Toggle layer lock status (optimized zero-copy version)
    pub fn toggle_layer_lock(&mut self, layer_name: String) -> Result<(), JsValue> {
        self.runtime
            .edit_layer(&layer_name, |layer| layer.locked = !layer.locked)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        cloud_app::runtime::sync(self)
    }

    /// Get entities for a specific layer
    pub fn get_layer_entities(&self, layer_name: String) -> JsValue {
        let geometry = self.geometry();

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

    /// Export current geometry to file
    pub async fn export_geometry(
        &mut self,
        format: &str,
        filename: Option<String>,
    ) -> Result<(), JsValue> {
        cloud_app::export::export_geometry(self, format, filename).await
    }

    /// Handle responsive design changes
    pub fn handle_responsive_change(&mut self) -> Result<(), JsValue> {
        cloud_app::core::handle_responsive_change(self)
    }

    /// Handle application errors
    pub fn handle_error(&mut self, error_type: &str, message: &str) -> Result<(), JsValue> {
        cloud_app::core::handle_error(self, error_type, message)
    }

    /// Get current responsive design info
    pub fn get_responsive_info(&self) -> String {
        cloud_app::core::get_responsive_info(self)
    }

    /// Report currently recommended Web parallel mode.
    pub fn get_parallel_mode(&self) -> String {
        cloud_app::core::get_parallel_mode(self)
    }

    /// Get supported export formats
    pub fn get_export_formats(&self) -> Vec<String> {
        cloud_app::export::get_export_formats(self)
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
        self.runtime
            .edit_layer(&layer_name, |layer| {
                layer.color =
                    hycad_runtime::doc::color::Color::True(hycad_runtime::doc::color::Rgb(r, g, b));
                layer.transparency = ((1.0 - f32::from(a) / 255.0) * 100.0).round().min(90.0) as u8;
            })
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        cloud_app::runtime::sync(self)
    }

    /// Update the lineweight of a layer
    /// dxf_value: DXF lineweight enum value (-3=Default, -2=ByBlock, -1=ByLayer, 0-211=mm*100)
    pub fn update_layer_lineweight(
        &mut self,
        layer_name: String,
        dxf_value: i16,
    ) -> Result<(), JsValue> {
        self.runtime
            .edit_layer(&layer_name, |layer| {
                layer.lineweight = hycad_runtime::doc::Lineweight::from_dxf(dxf_value)
            })
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        cloud_app::runtime::sync(self)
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
        cloud_app::commands::execute_line_command(self, start_x, start_y, end_x, end_y, layer)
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
        cloud_app::commands::execute_circle_command(self, center_x, center_y, radius, layer)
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
        cloud_app::commands::execute_arc_command(
            self,
            center_x,
            center_y,
            radius,
            start_angle,
            end_angle,
            layer,
        )
    }

    /// Undo the last command
    pub fn undo(&mut self) -> Result<bool, JsValue> {
        let changed = self
            .runtime
            .undo()
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        cloud_app::runtime::sync(self)?;
        Ok(changed)
    }

    /// Redo the last undone command
    pub fn redo(&mut self) -> Result<bool, JsValue> {
        let changed = self
            .runtime
            .redo()
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        cloud_app::runtime::sync(self)?;
        Ok(changed)
    }

    /// Check if undo is available
    pub fn can_undo(&self) -> bool {
        self.runtime.can_undo()
    }

    /// Check if redo is available
    pub fn can_redo(&self) -> bool {
        self.runtime.can_redo()
    }

    /// Get undo description
    pub fn get_undo_description(&self) -> Option<String> {
        self.runtime.undo_description()
    }

    /// Get redo description
    pub fn get_redo_description(&self) -> Option<String> {
        self.runtime.redo_description()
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

    pub fn get_renderer_backend(&self) -> String {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.backend_name())
            .unwrap_or_else(|| "Unknown".to_string())
    }

    pub fn set_text_display_mode(&mut self, mode: &str) -> Result<(), JsValue> {
        self.text_display_mode = match mode {
            "comfort" => TextDisplayMode::Comfort,
            "original" => TextDisplayMode::Original,
            _ => return Err(JsValue::from_str("Unknown text display mode")),
        };
        if let Some(renderer) = &mut self.renderer {
            renderer.set_text_display_mode(self.text_display_mode);
        }
        Ok(())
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

    pub fn set_render_theme(&mut self, theme: &str) -> Result<(), JsValue> {
        let theme = match theme.trim().to_ascii_lowercase().as_str() {
            "dark" => RenderTheme::Dark,
            "light" => RenderTheme::Light,
            value => {
                return Err(JsValue::from_str(&format!(
                    "Unsupported render theme '{}'; expected 'dark' or 'light'",
                    value
                )));
            }
        };

        self.render_theme = theme;
        if let Some(renderer) = &mut self.renderer {
            renderer.set_render_theme(theme);
        }
        Ok(())
    }

    pub fn get_render_theme(&self) -> String {
        match self.render_theme {
            RenderTheme::Dark => "dark",
            RenderTheme::Light => "light",
        }
        .to_string()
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
            hycad_runtime::register_font(family_name, font_data);
            if self.runtime.display_space() != hycad_runtime::doc::Space::Model {
                self.runtime.invalidate_projection();
                let _ = cloud_app::runtime::sync(self);
            }
            let _ = self.render();
        }

        loaded
    }

    // ========== Command Parser Interface ==========

    /// All text input, buttons and points share the same core command session.
    pub fn parse_command(&mut self, input: &str) -> JsValue {
        cloud_app::runtime::text(self, input)
    }

    pub fn start_command(&mut self, command_name: &str) -> JsValue {
        cloud_app::runtime::start(self, command_name)
    }

    pub fn handle_command_click(&mut self, screen_x: f64, screen_y: f64) -> JsValue {
        let p = self.screen_point_to_world(screen_x, screen_y);
        cloud_app::runtime::point(self, p.x, p.y, false)
    }

    pub fn command_point(&mut self, x: f64, y: f64, shift: bool) -> JsValue {
        cloud_app::runtime::point(self, x, y, shift)
    }

    pub fn command_window(
        &mut self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        crossing: bool,
    ) -> JsValue {
        let result = self.runtime.window(
            hycad_runtime::geom::Vec2::new(x1, y1),
            hycad_runtime::geom::Vec2::new(x2, y2),
            crossing,
        );
        cloud_app::runtime::finish(self, result)
    }

    pub fn command_preview(&mut self, x: f64, y: f64) -> JsValue {
        match self.runtime.preview(hycad_runtime::geom::Vec2::new(x, y)) {
            Ok(entities) => cloud_app::runtime::js(&entities),
            Err(e) => cloud_app::runtime::error(e),
        }
    }

    /// Draw temporary labels and solids with the drawing renderer. Only the
    /// short measurement readout crosses into the DOM.
    pub fn dimension_preview(&mut self, x: f64, y: f64) -> JsValue {
        let preview = self.runtime.dimension_preview(hycad_runtime::geom::Vec2::new(x, y));
        cloud_app::runtime::preview(self, preview)
    }

    pub fn dimension_grip_preview(&mut self, handle: &str, index: usize, x: f64, y: f64) -> JsValue {
        let preview = self.runtime.dimension_grip_preview(handle, index, hycad_runtime::geom::Vec2::new(x, y));
        cloud_app::runtime::preview(self, preview)
    }

    pub fn clear_dimension_preview(&mut self) {
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_dimension_preview();
        }
    }

    pub fn execute_command(&mut self, command: &str, params: JsValue) -> JsValue {
        match serde_wasm_bindgen::from_value::<serde_json::Value>(params) {
            Ok(params) => cloud_app::runtime::execute_js(self, command, &params),
            Err(e) => cloud_app::runtime::error(e),
        }
    }

    pub fn get_command_catalog(&self) -> JsValue {
        cloud_app::runtime::js(&self.runtime.catalog())
    }

    pub fn get_command_prompt(&self) -> String {
        self.runtime.prompt()
    }
    pub fn is_command_in_progress(&self) -> bool {
        self.runtime.is_active()
    }
    pub fn cancel_command(&mut self) {
        let result = self.runtime.cancel();
        cloud_app::runtime::finish(self, result);
    }
    pub fn set_command_layer(&mut self, layer: String) -> Result<(), JsValue> {
        self.runtime
            .set_layer(&layer)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        cloud_app::runtime::sync(self)
    }
    pub fn get_command_layer(&self) -> String {
        self.runtime.layer()
    }
    pub fn get_command_state(&self) -> JsValue {
        cloud_app::runtime::js(&serde_json::json!({
            "inProgress": self.runtime.is_active(), "active": self.runtime.is_active(),
            "command": self.runtime.command(), "prompt": self.runtime.prompt(),
            "selection_prompt": self.runtime.selection_prompt(), "input": self.runtime.input_prompt(),
            "realtime_zoom": self.runtime.realtime_zoom_active(),
            "dimensioning": self.runtime.dimension_command(),
            "cycling": self.runtime.cycling_mode(),
            "currentLayer": self.runtime.layer(), "canUndo": self.runtime.can_undo(), "canRedo": self.runtime.can_redo()
        }))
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
        cloud_app::commands::execute_rectangle_command(self, x1, y1, x2, y2, layer)
    }

    /// Execute a POLYLINE command
    pub fn execute_polyline_command(
        &mut self,
        points_json: &str,
        closed: bool,
        layer: Option<String>,
    ) -> Result<(), JsValue> {
        cloud_app::commands::execute_polyline_command(self, points_json, closed, layer)
    }

    /// Execute a POINT command
    pub fn execute_point_command(
        &mut self,
        x: f64,
        y: f64,
        layer: Option<String>,
    ) -> Result<(), JsValue> {
        cloud_app::commands::execute_point_command(self, x, y, layer)
    }

    /// Execute a HATCH command with one polyline boundary path.
    pub fn execute_hatch_command(
        &mut self,
        boundary_points_json: &str,
        pattern_name: Option<String>,
        solid: bool,
        layer: Option<String>,
    ) -> Result<(), JsValue> {
        cloud_app::commands::execute_hatch_command(
            self,
            boundary_points_json,
            pattern_name,
            solid,
            layer,
        )
    }

    /// Execute a HATCH command using currently selected boundary objects.
    pub fn execute_hatch_from_selection(
        &mut self,
        pattern_name: Option<String>,
        solid: bool,
        layer: Option<String>,
    ) -> JsValue {
        cloud_app::commands::execute_hatch_from_selection(self, pattern_name, solid, layer)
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
        self.fit_view()
    }

    /// Zoom to fit all entities in the view (Zoom Extents command)
    /// This is the programmatic equivalent of AutoCAD's ZOOM EXTENTS command
    pub fn zoom_extents(&mut self) -> Result<(), JsValue> {
        cloud_app::runtime::execute(self, "zoom.extents", &serde_json::json!({})).map(|_| ())
    }

    /// Zoom to a specific window/region defined by two corner points
    /// This implements AutoCAD's ZOOM WINDOW command
    pub fn zoom_window(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) -> Result<(), JsValue> {
        cloud_app::runtime::execute(
            self,
            "zoom.window",
            &serde_json::json!({"p1":[x1,y1],"p2":[x2,y2]}),
        )
        .map(|_| ())
    }

    /// Zoom to previous view (like AutoCAD's ZOOM PREVIOUS)
    pub fn zoom_previous(&mut self) -> Result<(), JsValue> {
        cloud_app::runtime::execute(self, "zoom.previous", &serde_json::json!({})).map(|_| ())
    }

    /// Run REGEN through the document's command session.
    pub fn regen(&mut self) -> Result<(), JsValue> {
        cloud_app::runtime::execute(self, "regen", &serde_json::json!({})).map(|_| ())
    }

    // ========== Measurement Commands ==========

    /// Measure distance between two points (like AutoCAD's DIST command)
    /// Returns measurement result as JsValue
    pub fn measure_distance(&self, x1: f64, y1: f64, x2: f64, y2: f64) -> JsValue {
        cloud_app::selection::measure_distance(self, x1, y1, x2, y2)
    }

    // ========== Selection Commands ==========

    pub fn overlap_at(&self, x: f64, y: f64) -> bool {
        self.runtime.overlap_at(hycad_runtime::geom::Vec2::new(x, y))
    }

    pub fn pick_choices(&mut self, x: f64, y: f64) -> JsValue {
        self.pick_list = None;
        match self.runtime.pick_list(hycad_runtime::geom::Vec2::new(x, y)) {
            Ok(Some((list, data))) => {
                self.pick_list = Some(list);
                cloud_app::runtime::js(&data)
            }
            Ok(None) => JsValue::NULL,
            Err(e) => cloud_app::runtime::error(e),
        }
    }

    pub fn choose_pick(&mut self, id: &str, modifier: &str) -> JsValue {
        cloud_app::selection::choose_pick(self, id, modifier)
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
        cloud_app::selection::select_entity_at_point(self, world_x, world_y, modifier, tolerance_px)
    }

    /// Handle left mouse click for entity selection
    /// This is the main entry point for click-to-select functionality
    pub fn handle_left_click(&mut self, screen_x: f64, screen_y: f64) -> JsValue {
        cloud_app::selection::handle_left_click(self, screen_x, screen_y)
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
        cloud_app::selection::box_select(self, x1, y1, x2, y2, mode, modifier)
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
        cloud_app::selection::preview_box_select(self, x1, y1, x2, y2, mode)
    }

    /// Export a compact snapshot for worker-side box-select preview acceleration.
    pub fn get_selection_preview_snapshot(&self) -> JsValue {
        cloud_app::selection::get_selection_preview_snapshot(self)
    }

    /// Apply preselection highlights from externally computed entity IDs.
    pub fn set_preview_selection_ids(&mut self, ids: JsValue, mode: &str) -> JsValue {
        cloud_app::selection::set_preview_selection_ids(self, ids, mode)
    }

    /// Clear current selection
    pub fn clear_selection(&mut self) -> JsValue {
        cloud_app::selection::clear_selection(self)
    }

    /// Clear preselection highlights
    pub fn clear_preselect_highlights(&mut self) -> JsValue {
        cloud_app::selection::clear_preselect_highlights(self)
    }

    /// Pick entity at a given world coordinate without changing selection
    pub fn pick_entities_at_point(
        &self,
        world_x: f64,
        world_y: f64,
        tolerance_px: Option<f64>,
    ) -> JsValue {
        cloud_app::selection::pick_entities_at_point(self, world_x, world_y, tolerance_px)
    }

    /// Pick entity at a given world coordinate without changing selection
    pub fn pick_entity_at_point(
        &self,
        world_x: f64,
        world_y: f64,
        tolerance_px: Option<f64>,
    ) -> JsValue {
        cloud_app::selection::pick_entity_at_point(self, world_x, world_y, tolerance_px)
    }

    // ========== Editing Commands ==========
    // **Requirements: 6.1, 6.2, 6.3**

    /// Move selected entities by the given offset
    /// **Requirements: 6.1**
    pub fn move_selection(&mut self, dx: f64, dy: f64) -> JsValue {
        cloud_app::editing::move_selection(self, dx, dy)
    }

    /// Copy selected entities to a new location with the given offset
    /// **Requirements: 6.2**
    pub fn copy_selection(&mut self, dx: f64, dy: f64) -> JsValue {
        cloud_app::editing::copy_selection(self, dx, dy)
    }

    /// Rotate selected entities around a base point
    pub fn rotate_selection(&mut self, center_x: f64, center_y: f64, angle_rad: f64) -> JsValue {
        cloud_app::editing::rotate_selection(self, center_x, center_y, angle_rad)
    }

    /// Scale selected entities around a base point
    pub fn scale_selection(&mut self, base_x: f64, base_y: f64, scale_factor: f64) -> JsValue {
        cloud_app::editing::scale_selection(self, base_x, base_y, scale_factor)
    }

    /// Mirror selected entities across a line
    pub fn mirror_selection(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, copy: bool) -> JsValue {
        cloud_app::editing::mirror_selection(self, x1, y1, x2, y2, copy)
    }

    /// Delete selected entities
    /// **Requirements: 6.3**
    pub fn delete_selection(&mut self) -> JsValue {
        cloud_app::editing::delete_selection(self)
    }

    /// Trim selected entities using cutting edges and a trim point
    pub fn trim_selection(&mut self, cutting_edges: JsValue, trim_x: f64, trim_y: f64) -> JsValue {
        cloud_app::editing::trim_selection(self, cutting_edges, trim_x, trim_y)
    }

    /// Offset selected entities by distance using a side point
    pub fn offset_selection(&mut self, distance: f64, side_x: f64, side_y: f64) -> JsValue {
        cloud_app::editing::offset_selection(self, distance, side_x, side_y)
    }

    /// Fillet two entities by ID
    pub fn fillet_entities(
        &mut self,
        entity1_id: String,
        entity2_id: String,
        radius: f64,
    ) -> JsValue {
        cloud_app::editing::fillet_entities(self, entity1_id, entity2_id, radius)
    }

    /// Chamfer two entities by ID
    pub fn chamfer_entities(
        &mut self,
        entity1_id: String,
        entity2_id: String,
        distance1: f64,
        distance2: f64,
    ) -> JsValue {
        cloud_app::editing::chamfer_entities(self, entity1_id, entity2_id, distance1, distance2)
    }

    /// Get current selection as JSON
    pub fn get_selection(&self) -> JsValue {
        cloud_app::selection::get_selection(self)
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

// Most wasm API exports are implemented in `src/wasm_api/*`.

// Object snap exports moved to `src/wasm_api/osnap.rs`.
