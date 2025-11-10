use wasm_bindgen::prelude::*;
use web_sys::console;

// /// Minimal WebAssembly entry point for testing
// #[wasm_bindgen(start)]
// pub fn main() {
//     console_error_panic_hook::set_once();
//     console::log_1(&"Hy-CAD WebAssembly module loaded successfully!".into());
// }

/// Simple test function
#[wasm_bindgen]
pub fn greet(name: &str) -> String {
    format!("Hello, {}! Hy-CAD is running in WebAssembly.", name)
}

/// Test canvas creation
#[wasm_bindgen]
pub fn test_canvas() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("No global window exists")?;
    let document = window.document().ok_or("No document found")?;

    let canvas = document.create_element("canvas")?;
    canvas.set_attribute("width", "400")?;
    canvas.set_attribute("height", "300")?;
    canvas.set_attribute("style", "border: 1px solid black")?;

    document
        .body()
        .ok_or("No body element")?
        .append_child(&canvas)?;

    console::log_1(&"Test canvas created successfully!".into());
    Ok(())
}
