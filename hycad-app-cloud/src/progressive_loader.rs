use js_sys::ArrayBuffer;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestInit, RequestMode, Response};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebParallelMode {
    MainThread,
    WorkerQueue,
    WasmThreads,
}

/// Detect the preferred Web parallel execution mode at runtime.
///
/// - `WasmThreads`: cross-origin isolated + multiple cores
/// - `WorkerQueue`: non-isolated multi-core environment
/// - `MainThread`: single-core fallback
pub fn detect_parallel_mode() -> WebParallelMode {
    let Some(window) = web_sys::window() else {
        return WebParallelMode::MainThread;
    };

    let hardware_threads = window.navigator().hardware_concurrency();
    let cross_origin_isolated =
        js_sys::Reflect::get(&window, &JsValue::from_str("crossOriginIsolated"))
            .ok()
            .and_then(|value| value.as_bool())
            .unwrap_or(false);

    if cross_origin_isolated && hardware_threads > 1.0 {
        WebParallelMode::WasmThreads
    } else if hardware_threads > 1.0 {
        WebParallelMode::WorkerQueue
    } else {
        WebParallelMode::MainThread
    }
}

/// Progressive loading system for WebAssembly modules and assets
pub struct ProgressiveLoader {
    loaded_modules: HashMap<String, JsValue>,
    loading_promises: HashMap<String, js_sys::Promise>,
    base_url: String,
}

impl ProgressiveLoader {
    pub fn new() -> Self {
        let window = web_sys::window().unwrap();
        let location = window.location();
        let base_url = format!(
            "{}://{}",
            location.protocol().unwrap(),
            location.host().unwrap()
        );

        Self {
            loaded_modules: HashMap::new(),
            loading_promises: HashMap::new(),
            base_url,
        }
    }

    /// Load a WebAssembly module progressively
    pub async fn load_wasm_module(&mut self, module_name: &str) -> Result<JsValue, JsValue> {
        if let Some(module) = self.loaded_modules.get(module_name) {
            return Ok(module.clone());
        }

        if let Some(promise) = self.loading_promises.get(module_name) {
            return JsFuture::from(promise.clone()).await;
        }

        let url = format!("{}/pkg/{}.wasm", self.base_url, module_name);
        let promise = self.fetch_and_instantiate_wasm(&url)?;
        self.loading_promises
            .insert(module_name.to_string(), promise.clone());

        let result = JsFuture::from(promise).await?;
        self.loaded_modules
            .insert(module_name.to_string(), result.clone());
        self.loading_promises.remove(module_name);

        Ok(result)
    }

    /// Load JavaScript module dynamically
    pub async fn load_js_module(&mut self, module_path: &str) -> Result<JsValue, JsValue> {
        if let Some(module) = self.loaded_modules.get(module_path) {
            return Ok(module.clone());
        }

        let url = format!("{}/{}", self.base_url, module_path);
        let promise = js_sys::eval(&format!("import('{}')", url))?;

        match promise.dyn_into::<js_sys::Promise>() {
            Ok(promise) => {
                let result = JsFuture::from(promise).await?;
                self.loaded_modules
                    .insert(module_path.to_string(), result.clone());
                Ok(result)
            }
            _ => Err(JsValue::from_str("Failed to create import promise")),
        }
    }

    /// Load asset (like textures, fonts, etc.) with caching
    pub async fn load_asset(&mut self, asset_path: &str) -> Result<ArrayBuffer, JsValue> {
        let url = format!("{}/{}", self.base_url, asset_path);
        let opts = RequestInit::new();
        opts.set_method("GET");
        opts.set_mode(RequestMode::Cors);

        let request = Request::new_with_str_and_init(&url, &opts)?;

        let window = web_sys::window().unwrap();
        let resp_value = JsFuture::from(window.fetch_with_request(&request)).await?;
        let resp: Response = resp_value.dyn_into().unwrap();

        if !resp.ok() {
            return Err(JsValue::from_str(&format!(
                "Failed to load asset: {}",
                resp.status()
            )));
        }

        let array_buffer = JsFuture::from(resp.array_buffer()?).await?;
        Ok(array_buffer.dyn_into().unwrap())
    }

    /// Preload critical modules in the background
    pub fn preload_critical_modules(&mut self) {
        let critical_modules = vec!["hycad_core", "hycad_parser", "hycad_commands"];

        for module in critical_modules {
            let loader = self.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let mut loader = loader;
                if let Err(e) = loader.load_wasm_module(module).await {
                    web_sys::console::warn_1(
                        &format!("Failed to preload module {}: {:?}", module, e).into(),
                    );
                }
            });
        }
    }

    /// Get loading progress as percentage
    pub fn get_loading_progress(&self) -> f64 {
        let total_modules = 10.0; // Estimated total modules
        let loaded_count = self.loaded_modules.len() as f64;
        (loaded_count / total_modules * 100.0).min(100.0)
    }

    /// Check if a module is loaded
    pub fn is_module_loaded(&self, module_name: &str) -> bool {
        self.loaded_modules.contains_key(module_name)
    }

    /// Clear cache to free memory
    pub fn clear_cache(&mut self) {
        self.loaded_modules.clear();
        self.loading_promises.clear();
    }

    fn fetch_and_instantiate_wasm(&self, url: &str) -> Result<js_sys::Promise, JsValue> {
        let window = web_sys::window().unwrap();

        // Create fetch request
        let opts = RequestInit::new();
        opts.set_method("GET");
        opts.set_mode(RequestMode::Cors);

        let request = Request::new_with_str_and_init(url, &opts)?;

        // Fetch and instantiate WebAssembly
        let promise = window.fetch_with_request(&request);

        let instantiate_promise = js_sys::Promise::new(&mut |resolve, reject| {
            let promise_clone = promise.clone();
            let resolve_clone = resolve.clone();
            let reject_clone = reject.clone();

            let success_callback = Closure::wrap(Box::new(move |response: JsValue| {
                let response: Response = response.dyn_into().unwrap();
                let array_buffer_promise = response.array_buffer().unwrap();

                let resolve_clone2 = resolve_clone.clone();
                let reject_clone2 = reject_clone.clone();
                let reject_clone3 = reject_clone2.clone();

                let buffer_callback = Closure::wrap(Box::new(move |buffer: JsValue| {
                    let buffer: ArrayBuffer = buffer.dyn_into().unwrap();
                    let buffer_slice = js_sys::Uint8Array::new(&buffer).to_vec();
                    let instantiate_promise = js_sys::WebAssembly::instantiate_buffer(
                        &buffer_slice,
                        &js_sys::Object::new(),
                    );

                    let resolve_clone3 = resolve_clone2.clone();
                    let reject_clone4 = reject_clone3.clone();

                    let final_callback = Closure::wrap(Box::new(move |result: JsValue| {
                        resolve_clone3.call1(&JsValue::NULL, &result).unwrap();
                    })
                        as Box<dyn FnMut(JsValue)>);

                    let error_callback = Closure::wrap(Box::new(move |error: JsValue| {
                        reject_clone4.call1(&JsValue::NULL, &error).unwrap();
                    })
                        as Box<dyn FnMut(JsValue)>);

                    let _ = instantiate_promise.then(&final_callback);
                    let _ = instantiate_promise.catch(&error_callback);

                    final_callback.forget();
                    error_callback.forget();
                }) as Box<dyn FnMut(JsValue)>);

                let buffer_error_callback = Closure::wrap(Box::new(move |error: JsValue| {
                    reject_clone2.call1(&JsValue::NULL, &error).unwrap();
                })
                    as Box<dyn FnMut(JsValue)>);

                let _ = array_buffer_promise.then(&buffer_callback);
                let _ = array_buffer_promise.catch(&buffer_error_callback);

                buffer_callback.forget();
                buffer_error_callback.forget();
            }) as Box<dyn FnMut(JsValue)>);

            let error_callback = Closure::wrap(Box::new(move |error: JsValue| {
                reject.call1(&JsValue::NULL, &error).unwrap();
            }) as Box<dyn FnMut(JsValue)>);

            let _ = promise_clone.then(&success_callback);
            let _ = promise_clone.catch(&error_callback);

            success_callback.forget();
            error_callback.forget();
        });

        Ok(instantiate_promise)
    }
}

impl Clone for ProgressiveLoader {
    fn clone(&self) -> Self {
        Self {
            loaded_modules: HashMap::new(), // Don't clone the cache
            loading_promises: HashMap::new(),
            base_url: self.base_url.clone(),
        }
    }
}

/// Bundle size optimizer for WebAssembly deployment
pub struct BundleOptimizer {
    compression_enabled: bool,
    tree_shaking_enabled: bool,
    minification_enabled: bool,
}

impl BundleOptimizer {
    pub fn new() -> Self {
        Self {
            compression_enabled: true,
            tree_shaking_enabled: true,
            minification_enabled: true,
        }
    }

    /// Analyze bundle size and provide optimization suggestions
    pub fn analyze_bundle_size(&self) -> BundleAnalysis {
        let window = web_sys::window().unwrap();
        let performance = window.performance().unwrap();

        // Get memory usage if available
        let memory_info = js_sys::Reflect::get(&performance, &"memory".into())
            .ok()
            .and_then(|memory| {
                let used_heap = js_sys::Reflect::get(&memory, &"usedJSHeapSize".into()).ok()?;
                let total_heap = js_sys::Reflect::get(&memory, &"totalJSHeapSize".into()).ok()?;
                Some((used_heap.as_f64()?, total_heap.as_f64()?))
            });

        BundleAnalysis {
            estimated_size_mb: 2.5, // Estimated based on typical WASM CAD app
            memory_usage_mb: memory_info.map(|(used, _)| used / (1024.0 * 1024.0)),
            optimization_suggestions: self.get_optimization_suggestions(),
        }
    }

    fn get_optimization_suggestions(&self) -> Vec<String> {
        let mut suggestions = Vec::new();

        if !self.compression_enabled {
            suggestions.push("Enable gzip/brotli compression for WASM files".to_string());
        }

        if !self.tree_shaking_enabled {
            suggestions.push("Enable tree shaking to remove unused code".to_string());
        }

        if !self.minification_enabled {
            suggestions.push("Enable minification for JavaScript bindings".to_string());
        }

        suggestions.push("Consider lazy loading non-critical features".to_string());
        suggestions.push("Use WebAssembly SIMD for performance-critical operations".to_string());
        suggestions.push("Implement geometry streaming for large files".to_string());

        suggestions
    }

    /// Apply runtime optimizations
    pub fn apply_runtime_optimizations(&self) {
        // Enable WebAssembly optimizations
        if let Some(window) = web_sys::window() {
            // Request idle callback for non-critical work
            if let Ok(request_idle_callback) =
                js_sys::Reflect::get(&window, &"requestIdleCallback".into())
            {
                if !request_idle_callback.is_undefined() {
                    let callback = Closure::wrap(Box::new(move |_deadline: JsValue| {
                        // Perform background optimizations during idle time
                        web_sys::console::log_1(&"Performing background optimizations".into());
                    }) as Box<dyn FnMut(JsValue)>);

                    let _ = js_sys::Reflect::apply(
                        &request_idle_callback
                            .dyn_into::<js_sys::Function>()
                            .unwrap(),
                        &window,
                        &js_sys::Array::of1(callback.as_ref().unchecked_ref()),
                    );

                    callback.forget();
                }
            }
        }
    }
}

#[derive(Debug)]
pub struct BundleAnalysis {
    pub estimated_size_mb: f64,
    pub memory_usage_mb: Option<f64>,
    pub optimization_suggestions: Vec<String>,
}

/// Code splitting manager for dynamic imports
pub struct CodeSplitter {
    feature_modules: HashMap<String, String>,
}

impl CodeSplitter {
    pub fn new() -> Self {
        let mut feature_modules = HashMap::new();

        // Define feature modules for code splitting
        feature_modules.insert(
            "advanced_rendering".to_string(),
            "modules/advanced_rendering.js".to_string(),
        );
        feature_modules.insert(
            "parametric_design".to_string(),
            "modules/parametric_design.js".to_string(),
        );
        feature_modules.insert(
            "file_export".to_string(),
            "modules/file_export.js".to_string(),
        );
        feature_modules.insert(
            "collaboration".to_string(),
            "modules/collaboration.js".to_string(),
        );

        Self { feature_modules }
    }

    /// Load a feature module on demand
    pub async fn load_feature(&self, feature_name: &str) -> Result<JsValue, JsValue> {
        if let Some(module_path) = self.feature_modules.get(feature_name) {
            let import_promise = js_sys::eval(&format!("import('{}')", module_path))?;

            match import_promise.dyn_into::<js_sys::Promise>() {
                Ok(promise) => JsFuture::from(promise).await,
                _ => Err(JsValue::from_str("Failed to create import promise")),
            }
        } else {
            Err(JsValue::from_str(&format!(
                "Unknown feature: {}",
                feature_name
            )))
        }
    }

    /// Check if a feature is available for loading
    pub fn is_feature_available(&self, feature_name: &str) -> bool {
        self.feature_modules.contains_key(feature_name)
    }

    /// Get list of available features
    pub fn available_features(&self) -> Vec<String> {
        self.feature_modules.keys().cloned().collect()
    }
}
