use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct SnapManager {
    pub enabled: bool,
    pub aperture_pixels: f64,
    #[wasm_bindgen(skip)]
    pub modes: SnapModes,
}

impl SnapManager {
    pub fn new() -> Self {
        Self {
            enabled: false,
            aperture_pixels: 10.0,
            modes: SnapModes::new(),
        }
    }

    pub fn find_snap_point(&self, _cursor: hycad_core_types::Point2D, _geometry: &hycad_core::GeometryData, _scale: f64) -> Option<SnapPoint> {
        None
    }

    pub fn toggle_mode(&mut self, _mode: &str) -> bool {
        false
    }

    pub fn enable_all(&mut self) {}
    pub fn disable_all(&mut self) {}
}

#[wasm_bindgen]
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct SnapModes {
    pub endpoint: bool,
    pub midpoint: bool,
    pub center: bool,
    pub intersection: bool,
    pub perpendicular: bool,
    pub tangent: bool,
    pub nearest: bool,
    pub quadrant: bool,
    pub node: bool,
}

impl SnapModes {
    pub fn new() -> Self {
        Self {
            endpoint: true,
            midpoint: true,
            center: true,
            intersection: true,
            perpendicular: true,
            tangent: true,
            nearest: true,
            quadrant: true,
            node: true,
        }
    }
}

#[wasm_bindgen]
pub struct SnapPoint {
    #[wasm_bindgen(skip)]
    pub point: hycad_core_types::Point2D,
    #[wasm_bindgen(skip)]
    pub snap_type: SnapType,
    #[wasm_bindgen(skip)]
    pub distance: f64,
    #[wasm_bindgen(skip)]
    pub layer: String,
}

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub struct SnapType;

impl SnapType {
    pub fn display_name(&self) -> String {
        "None".to_string()
    }
    
    pub fn marker_symbol(&self) -> String {
        "none".to_string()
    }
}
