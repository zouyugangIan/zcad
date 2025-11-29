pub use hycad_core_types::*;

mod renderer;
mod vertex;
mod buffer_manager;
mod batch_manager;
mod spatial_index;
mod incremental_renderer;
mod color_resolver;
mod lineweight_resolver;
mod linetype_resolver;
mod geometry_kernel;
mod geometry_processor;
mod text_renderer_gpu;
mod per_layer_buffer;
mod color_lut;
mod performance_metrics;
mod resource_manager;
mod dimension_renderer;
mod hatch_renderer;
mod enhanced_arrow_generator;
mod enhanced_dimension_renderer;
mod enhanced_hatch_renderer;
mod gpu_culling;
mod indirect_draw;
mod gpu_tessellation;
mod persistent_buffer;
mod packed_instance;
mod render_bundle_cache;
mod large_coordinate_precision;
mod adaptive_quality;

#[cfg(test)]
mod renderer_tests;

#[cfg(any(test, feature = "performance-tests"))]
pub mod performance_tests;

pub use renderer::{CadRenderer, ViewTransform, RenderError};
pub use vertex::*;
pub use buffer_manager::*;
pub use batch_manager::*;
pub use spatial_index::*;
pub use incremental_renderer::*;
pub use color_resolver::*;
pub use lineweight_resolver::*;
pub use linetype_resolver::*;
pub use geometry_kernel::*;
pub use geometry_processor::*;
pub use text_renderer_gpu::*;
pub use per_layer_buffer::*;
pub use color_lut::*;
pub use performance_metrics::*;
pub use resource_manager::*;
pub use dimension_renderer::*;
pub use hatch_renderer::*;
pub use enhanced_arrow_generator::*;
pub use enhanced_dimension_renderer::*;
pub use enhanced_hatch_renderer::*;
pub use gpu_culling::*;
pub use indirect_draw::*;
pub use gpu_tessellation::*;
pub use persistent_buffer::*;
pub use packed_instance::*;
pub use render_bundle_cache::*;
pub use large_coordinate_precision::*;
pub use adaptive_quality::*;