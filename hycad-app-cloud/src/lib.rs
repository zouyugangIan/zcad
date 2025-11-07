use wasm_bindgen::prelude::*;
use web_sys::{console, HtmlCanvasElement};

mod minimal;

pub use minimal::*;

/// Minimal cloud application for testing
#[wasm_bindgen]
pub struct MinimalCloudApp {
    initialized: bool,
}

#[wasm_bindgen]
impl MinimalCloudApp {
    #[wasm_bindgen(constructor)]
    pub fn new() -> MinimalCloudApp {
        console_error_panic_hook::set_once();
        console::log_1(&"MinimalCloudApp created".into());
        
        MinimalCloudApp {
            initialized: false,
        }
    }

    #[wasm_bindgen]
    pub async fn initialize(&mut self, canvas: HtmlCanvasElement) -> Result<(), JsValue> {
        console::log_1(&"Initializing MinimalCloudApp...".into());
        
        // Set canvas properties
        canvas.set_width(800);
        canvas.set_height(600);
        canvas.style().set_property("background-color", "#1e1e1e")?;
        
        self.initialized = true;
        console::log_1(&"MinimalCloudApp initialized successfully!".into());
        Ok(())
    }

    #[wasm_bindgen]
    pub fn render(&self) -> Result<(), JsValue> {
        if !self.initialized {
            return Err(JsValue::from_str("App not initialized"));
        }
        
        // Simple render test - just log that we're rendering
        console::log_1(&"Rendering frame...".into());
        Ok(())
    }

    #[wasm_bindgen]
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }
}

/// WebAssembly entry point
#[wasm_bindgen(start)]
pub fn main() {
    console_error_panic_hook::set_once();
    console::log_1(&"Hy-CAD Minimal WebAssembly module loaded".into());
}