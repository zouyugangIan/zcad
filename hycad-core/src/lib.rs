pub use hycad_core_types::*;

mod adaptive_quality;
pub mod awareness;
mod batch_manager;
mod buffer_manager;
mod color_lut;
mod color_resolver;
pub mod crdt_sync;
mod curve_fitting;
mod dimension_renderer;
mod enhanced_arrow_generator;
mod enhanced_dimension_renderer;
mod enhanced_hatch_renderer;
pub mod font_catalog;
mod geometry_kernel;
mod geometry_processor;
mod gpu_culling;
mod gpu_tessellation;
mod hatch_renderer;
mod incremental_renderer;
mod indirect_draw;
mod large_coordinate_precision;
mod linetype_resolver;
mod lineweight_resolver;
mod lyon_tessellator;
mod nurbs_evaluator;
mod nurbs_surface;
mod packed_instance;
mod per_layer_buffer;
mod performance_metrics;
mod persistent_buffer;
pub mod remote_cursor;
mod render_bundle_cache;
mod renderer;
mod resource_manager;
mod scene_listener;
mod spatial_index;
mod tessellation_cache;
mod text_layout_cache;
mod text_renderer_gpu;
mod vertex;

#[cfg(test)]
mod renderer_tests;

#[cfg(any(test, feature = "performance-tests"))]
pub mod performance_tests;

pub use adaptive_quality::*;
pub use batch_manager::*;
pub use buffer_manager::*;
pub use color_lut::*;
pub use curve_fitting::*;
pub use dimension_renderer::*;
pub use enhanced_arrow_generator::*;
pub use enhanced_dimension_renderer::*;
pub use enhanced_hatch_renderer::*;
pub use font_catalog::*;
pub use geometry_kernel::*;
pub use geometry_processor::*;
pub use gpu_culling::*;
pub use gpu_tessellation::*;
pub use hatch_renderer::*;
pub use incremental_renderer::*;
pub use indirect_draw::*;
pub use large_coordinate_precision::*;
pub use linetype_resolver::*;
pub use lyon_tessellator::*;
pub use nurbs_evaluator::*;
pub use nurbs_surface::*;
pub use packed_instance::*;
pub use per_layer_buffer::*;
pub use performance_metrics::*;
pub use persistent_buffer::*;
pub use remote_cursor::*;
pub use render_bundle_cache::*;
pub use renderer::{
    CadRenderer, RenderError, RenderState, RenderTheme, SurfaceAcquireError, ViewTransform,
};
pub use resource_manager::*;
pub use scene_listener::*;
pub use spatial_index::*;
pub use tessellation_cache::*;
pub use text_layout_cache::*;
pub use text_renderer_gpu::*;
pub use vertex::*;
