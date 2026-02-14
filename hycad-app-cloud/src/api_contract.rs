use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometryInfoContract {
    pub schema_version: String,
    pub build_id: String,
    pub entity_count: u64,
    pub layer_count: u64,
    pub bounds: BoundsContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundsContract {
    pub min: PointContract,
    pub max: PointContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PointContract {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderStatsContract {
    pub schema_version: String,
    pub build_id: String,
    pub viewport: ViewportContract,
    pub zoom: f64,
    pub selection_overlay: bool,
    pub degraded_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewportContract {
    pub width: u32,
    pub height: u32,
}
