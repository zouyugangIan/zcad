use crate::batch_manager::BatchManager;
use crate::buffer_manager::BufferManager;
use crate::gpu_culling::{AABB, GpuCullingSystem, ViewFrustum};
use crate::incremental_renderer::IncrementalRenderer;
use crate::indirect_draw::{DrawIndexedIndirectArgs, IndirectDrawSystem};
use crate::lineweight_resolver::LineweightResolver;
use crate::lyon_tessellator::RenderQuality;
use crate::persistent_buffer::PersistentBufferManager;
use crate::spatial_index::{LodManager, SpatialIndex};
use crate::tessellation_cache::TessellationCache;
use crate::vertex::{CircleInstance, LineInstance, QuadVertex, TriangleInstance};
use crate::{BoundingBox, Color, EntityId, GeometryData, GeometryDelta, RkyvGeometryError};
use glam::{Mat4, Vec2, Vec3};
use hycad_core_types::geometry_store::GeometryStore;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use wgpu::util::DeviceExt;

const TEXT_CULL_SCREEN_PADDING_PX: f32 = 8.0;
const TEXT_HARD_FAILURES_BEFORE_GPU_REBUILD: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderTheme {
    Dark,
    Light,
}

impl RenderTheme {
    fn background_is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    fn clear_color(self) -> wgpu::Color {
        match self {
            Self::Dark => wgpu::Color {
                r: 4.0 / 255.0,
                g: 7.0 / 255.0,
                b: 16.0 / 255.0,
                a: 1.0,
            },
            Self::Light => wgpu::Color {
                r: 238.0 / 255.0,
                g: 241.0 / 255.0,
                b: 245.0 / 255.0,
                a: 1.0,
            },
        }
    }
}

fn rotated_view_aabb_half_extents(
    viewport_width: u32,
    viewport_height: u32,
    scale: f32,
    rotation: f32,
    buffer_factor: f32,
) -> (f32, f32) {
    let scale = scale.abs().max(1.0e-8);
    let buffer_scale = 1.0 + buffer_factor.max(0.0);
    let half_width = (viewport_width as f32 / scale) * 0.5 * buffer_scale;
    let half_height = (viewport_height as f32 / scale) * 0.5 * buffer_scale;
    let (sin_r, cos_r) = rotation.sin_cos();

    (
        cos_r.abs() * half_width + sin_r.abs() * half_height,
        sin_r.abs() * half_width + cos_r.abs() * half_height,
    )
}

fn view_center_world(translation: Vec2, rotation: f32) -> Vec2 {
    // Canonical camera contract: P_view = Rotation * P_world + Translation.
    // The world point at the viewport center therefore is R^-1 * -Translation.
    let (sin_r, cos_r) = rotation.sin_cos();
    let view_center = -translation;
    Vec2::new(
        view_center.x * cos_r + view_center.y * sin_r,
        -view_center.x * sin_r + view_center.y * cos_r,
    )
}
const DEFERRED_REBUILD_DELAY_FRAMES: u32 = 2;

static DEVICE_LOST_EVENT_COUNT: AtomicU64 = AtomicU64::new(0);
static UNCAPTURED_ERROR_EVENT_COUNT: AtomicU64 = AtomicU64::new(0);
static LAST_DEVICE_LOST_MESSAGE: Mutex<Option<String>> = Mutex::new(None);
static LAST_UNCAPTURED_ERROR_MESSAGE: Mutex<Option<String>> = Mutex::new(None);
static LAST_LOGGED_ENTITY_COUNT: AtomicUsize = AtomicUsize::new(usize::MAX);
static LAST_LOGGED_TRIANGLE_COUNT: AtomicUsize = AtomicUsize::new(usize::MAX);

/// View transformation for camera controls
#[derive(Debug, Clone)]
pub struct ViewTransform {
    pub translation: Vec2,
    pub scale: f32,
    pub rotation: f32,
}

impl ViewTransform {
    pub fn identity() -> Self {
        Self {
            translation: Vec2::ZERO,
            scale: 1.0,
            rotation: 0.0,
        }
    }

    pub fn new(translation: Vec2, scale: f32, rotation: f32) -> Self {
        Self {
            translation,
            scale,
            rotation,
        }
    }

    /// Pan the view by the given offset
    pub fn pan(&mut self, offset: Vec2) {
        if offset.is_nan() {
            log::warn!("Attempted to pan with NaN offset");
            return;
        }
        self.translation += offset;
    }

    /// Zoom the view by the given factor
    pub fn zoom(&mut self, factor: f32) {
        if factor.is_nan() {
            log::warn!("Attempted to zoom with NaN factor");
            return;
        }
        self.scale *= factor;
        // Very wide scale range for CAD applications (like AutoCAD)
        // Supports both extremely large drawings and extreme zoom-in
        self.scale = self.scale.clamp(1e-8, 1e8);

        if self.scale.is_nan() {
            log::error!("Scale became NaN after zoom!");
            self.scale = 1.0;
        }
    }

    /// Zoom to a specific point in screen space
    pub fn zoom_to_point(&mut self, factor: f32, point: Vec2, viewport_size: Vec2) {
        if factor.is_nan() || point.is_nan() || viewport_size.is_nan() {
            log::warn!("Attempted to zoom_to_point with NaN values");
            return;
        }

        let old_scale = self.scale;
        self.zoom(factor);
        let new_scale = self.scale;

        // Adjust translation to keep the zoom point fixed
        let center = viewport_size * 0.5;
        let offset_from_center = point - center;
        let adjustment = offset_from_center * (1.0 / new_scale - 1.0 / old_scale);

        if adjustment.is_nan() {
            log::error!("Zoom adjustment became NaN");
            return;
        }

        self.translation += adjustment;
    }

    /// Rotate the view by the given angle in radians
    pub fn rotate(&mut self, angle: f32) {
        if angle.is_nan() {
            log::warn!("Attempted to rotate with NaN angle");
            return;
        }
        self.rotation += angle;
        // Normalize rotation to [0, 2π]
        self.rotation = self.rotation % (2.0 * std::f32::consts::PI);
        if self.rotation < 0.0 {
            self.rotation += 2.0 * std::f32::consts::PI;
        }
    }

    /// Reset the view to identity
    pub fn reset(&mut self) {
        *self = Self::identity();
    }

    /// Fit the view to show the given bounding box
    pub fn fit_to_bounds(&mut self, bounds: &crate::BoundingBox, viewport_size: Vec2, margin: f32) {
        let bounds_size = Vec2::new(bounds.width() as f32, bounds.height() as f32);
        let bounds_center = Vec2::new(
            (bounds.min.x + bounds.max.x) as f32 * 0.5,
            (bounds.min.y + bounds.max.y) as f32 * 0.5,
        );

        log::info!(
            "fit_to_bounds: bounds=({:.2}, {:.2}) to ({:.2}, {:.2}), size=({:.2}, {:.2}), center=({:.2}, {:.2}), viewport=({:.2}, {:.2})",
            bounds.min.x,
            bounds.min.y,
            bounds.max.x,
            bounds.max.y,
            bounds_size.x,
            bounds_size.y,
            bounds_center.x,
            bounds_center.y,
            viewport_size.x,
            viewport_size.y
        );

        // Handle empty or invalid bounds
        if bounds_size.x <= 0.0 || bounds_size.y <= 0.0 {
            log::warn!("Invalid bounds size, using default view");
            self.scale = 1.0;
            self.translation = Vec2::ZERO;
            self.rotation = 0.0;
            return;
        }

        // CRITICAL FIX: Scale should be viewport_pixels / world_units
        // This ensures the entire drawing fits in the viewport
        let margin_frac = if margin <= 0.5 { margin.max(0.0) } else { 0.1 };
        let padded_width = bounds_size.x * (1.0 + margin_frac * 2.0);
        let padded_height = bounds_size.y * (1.0 + margin_frac * 2.0);

        let scale_x = viewport_size.x / padded_width.max(1e-6);
        let scale_y = viewport_size.y / padded_height.max(1e-6);

        // Use the smaller scale to ensure everything fits
        self.scale = scale_x.min(scale_y).clamp(1e-8, 1e8);

        // Center on bounds (translation in world units)
        self.translation = -bounds_center;
        self.rotation = 0.0;

        log::info!(
            "fit_to_bounds result: scale={:.6}, translation=({:.2}, {:.2})",
            self.scale,
            self.translation.x,
            self.translation.y
        );
    }

    /// Convert to a 4x4 transformation matrix
    pub fn to_matrix(&self, viewport_width: f32, viewport_height: f32) -> Mat4 {
        // CRITICAL: Scale is pixels-per-world-unit
        // To get world units visible in viewport: world_units = viewport_pixels / scale
        let half_width_world = (viewport_width / self.scale) * 0.5;
        let half_height_world = (viewport_height / self.scale) * 0.5;

        // FIX: Use a fixed, large Z-range to prevent clipping when zooming in.
        // Previously, near/far planes were derived from max_extent, which shrinks when zooming in.
        // This caused geometry with large Z values (or even moderate ones) to be clipped
        // when the view was zoomed in (high scale).
        // Since we don't use depth testing for occlusion in 2D CAD, we can use a very large range.
        // 1e9 should cover almost any CAD coordinate system (e.g. state plane coordinates).
        let near_plane = -1.0e9;
        let far_plane = 1.0e9;

        // Create orthographic projection matrix
        let projection = Mat4::orthographic_rh(
            -half_width_world,
            half_width_world,
            -half_height_world,
            half_height_world,
            near_plane,
            far_plane,
        );

        // WGPU uses 0..1 for Z, but glam::orthographic_rh produces -1..1
        // We need to map -1..1 to 0..1 to use the full Z range and avoid clipping negative Z
        let wgpu_correction = Mat4::from_cols(
            glam::Vec4::new(1.0, 0.0, 0.0, 0.0),
            glam::Vec4::new(0.0, 1.0, 0.0, 0.0),
            glam::Vec4::new(0.0, 0.0, 0.5, 0.0),
            glam::Vec4::new(0.0, 0.0, 0.5, 1.0),
        );

        let projection = wgpu_correction * projection;

        // ═══════════════════════════════════════════════════════════════════════════
        // CANONICAL TRANSFORM ORDER (must match line.wgsl, text_renderer_gpu.rs)
        // P_clip = Projection * (Rotation * P_world + Translation)
        // Matrix form: projection * translation * rotation (applied right-to-left)
        // ═══════════════════════════════════════════════════════════════════════════
        let translation_matrix =
            Mat4::from_translation(Vec3::new(self.translation.x, self.translation.y, 0.0));
        let rotation_matrix = Mat4::from_rotation_z(self.rotation);

        projection * translation_matrix * rotation_matrix
    }
}

/// Render error types
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("WGPU surface error: {0}")]
    Wgpu(#[from] SurfaceAcquireError),
    #[error("Device error: {0}")]
    Device(String),
    #[error("Shader compilation error: {0}")]
    Shader(String),
    #[error("Buffer creation error: {0}")]
    Buffer(String),
}

/// Stable application-level surface acquisition errors.
///
/// wgpu 29 replaced `SurfaceError` with `CurrentSurfaceTexture`, so keeping our
/// own small error contract avoids leaking swap-chain API churn through HyCAD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SurfaceAcquireError {
    #[error("surface acquisition timed out")]
    Timeout,
    #[error("surface is occluded")]
    Occluded,
    #[error("surface configuration is outdated")]
    Outdated,
    #[error("surface was lost")]
    Lost,
    #[error("surface acquisition failed validation")]
    Validation,
    #[error("surface ran out of memory")]
    OutOfMemory,
}

fn instance_descriptor(backends: wgpu::Backends) -> wgpu::InstanceDescriptor {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends;
    descriptor
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug)]
struct BrowserDisplayHandle;

#[cfg(target_arch = "wasm32")]
impl wgpu::rwh::HasDisplayHandle for BrowserDisplayHandle {
    fn display_handle(&self) -> Result<wgpu::rwh::DisplayHandle<'_>, wgpu::rwh::HandleError> {
        Ok(wgpu::rwh::DisplayHandle::web())
    }
}

#[cfg(target_arch = "wasm32")]
fn canvas_instance_descriptor(backends: wgpu::Backends) -> wgpu::InstanceDescriptor {
    let mut descriptor = instance_descriptor(backends);

    // wgpu-core's WebGL backend needs a display handle before it can create a
    // surface. `SurfaceTarget::Canvas` supplies the Web canvas window handle,
    // but intentionally leaves the display handle to the instance. The Web
    // display handle carries no borrowed state, so it is safe to own here.
    descriptor.display = Some(Box::new(BrowserDisplayHandle));
    descriptor
}

fn acquire_surface_texture(
    surface: &wgpu::Surface<'_>,
) -> Result<wgpu::SurfaceTexture, SurfaceAcquireError> {
    match surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(texture)
        | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => Ok(texture),
        wgpu::CurrentSurfaceTexture::Timeout => Err(SurfaceAcquireError::Timeout),
        wgpu::CurrentSurfaceTexture::Occluded => Err(SurfaceAcquireError::Occluded),
        wgpu::CurrentSurfaceTexture::Outdated => Err(SurfaceAcquireError::Outdated),
        wgpu::CurrentSurfaceTexture::Lost => Err(SurfaceAcquireError::Lost),
        wgpu::CurrentSurfaceTexture::Validation => Err(SurfaceAcquireError::Validation),
    }
}

/// Comprehensive rendering statistics
#[derive(Debug, Clone)]
pub struct RenderStats {
    pub batch_stats: crate::BatchStats,
    pub spatial_stats: crate::SpatialIndexStats,
    pub incremental_stats: crate::IncrementalRenderStats,
    pub text_stats: Option<crate::TextRenderStats>,
    pub current_lod_level: u8,
    pub detail_factor: f32,
    pub viewport_size: (u32, u32),
    pub zoom_level: f32,
    pub gpu_time_ms: Option<f64>,
    pub gpu_base_ms: Option<f64>,
    pub gpu_overlay_ms: Option<f64>,
    pub gpu_text_ms: Option<f64>,
    pub gpu_timing_supported: bool,
    pub gpu_timing_active: bool,
    pub selection_overlay_enabled: bool,
    pub selection_mask_generation: u64,
    pub selection_selected_count: usize,
    pub selection_preselected_count: usize,
    pub recovery: RenderRecoveryStats,
}

/// Render recovery telemetry exposed to diagnostics HUD.
#[derive(Debug, Clone, Default)]
pub struct RenderRecoveryStats {
    pub consecutive_surface_errors: u32,
    pub timeout_recoveries: u64,
    pub lost_recoveries: u64,
    pub outdated_recoveries: u64,
    pub oom_recoveries: u64,
    pub other_surface_errors: u64,
    pub device_lost_events: u64,
    pub uncaptured_error_events: u64,
    pub degraded_mode_active: bool,
    pub degradation_state: String,
    pub blank_frame_suspect_events: u64,
    pub cache_stale_mismatch_events: u64,
    pub last_recovery_action: String,
    pub last_recovery_at_ms: f64,
    pub last_cache_mismatch_summary: String,
    pub last_device_lost_message: String,
    pub last_uncaptured_error_message: String,
    pub text_pending: bool,
    pub text_recovery_attempts: u32,
    pub text_recovery_events: u64,
    pub text_gpu_rebuilds: u64,
    pub last_text_frame_status: String,
    pub last_text_error: String,
}

#[derive(Debug, Clone, Copy)]
enum RenderRecoveryAction {
    Retry,
    RebuildSurface,
    DegradeMode,
    Abort,
}

impl RenderRecoveryAction {
    fn as_str(self) -> &'static str {
        match self {
            Self::Retry => "retry",
            Self::RebuildSurface => "rebuild_surface",
            Self::DegradeMode => "degrade_mode",
            Self::Abort => "abort",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RendererDegradationState {
    WebGpuPrimary,
    GlFallback,
    SafeMode,
}

impl RendererDegradationState {
    fn as_str(self) -> &'static str {
        match self {
            Self::WebGpuPrimary => "webgpu_primary",
            Self::GlFallback => "gl_fallback",
            Self::SafeMode => "safe_mode",
        }
    }
}

fn next_degradation_state(state: RendererDegradationState) -> RendererDegradationState {
    match state {
        RendererDegradationState::WebGpuPrimary => RendererDegradationState::GlFallback,
        RendererDegradationState::GlFallback => RendererDegradationState::SafeMode,
        RendererDegradationState::SafeMode => RendererDegradationState::SafeMode,
    }
}

fn hash_cache_key(key: &str) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RenderBackendProfile {
    WebGpu,
    Gl,
    Safe,
}

impl RenderBackendProfile {
    fn as_str(self) -> &'static str {
        match self {
            Self::WebGpu => "webgpu",
            Self::Gl => "gl",
            Self::Safe => "safe",
        }
    }
}

fn backend_supports_selection_overlay(backend: RenderBackendProfile) -> bool {
    matches!(backend, RenderBackendProfile::WebGpu)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameRenderMode {
    backend: RenderBackendProfile,
    aa_profile: crate::AAModeProfile,
    use_msaa: bool,
    use_render_bundles: bool,
    selection_overlay_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SelectionOverlayPassMode {
    use_msaa_attachment: bool,
    pipeline_sample_count: u32,
}

fn selection_overlay_pass_mode(
    _base_pass_uses_msaa: bool,
    _base_pass_sample_count: u32,
) -> SelectionOverlayPassMode {
    SelectionOverlayPassMode {
        use_msaa_attachment: false,
        pipeline_sample_count: 1,
    }
}

#[derive(Debug, Clone, Copy)]
struct SelectionTintPlanEntry {
    line_range: Option<(usize, usize)>,
    circle_index: Option<usize>,
    triangle_range: Option<(usize, usize)>,
    color: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionMaskClass {
    None,
    Preselected,
    Selected,
}

#[derive(Debug, Clone, Copy)]
enum InjectedSurfaceError {
    Timeout,
    Lost,
    Outdated,
    OutOfMemory,
}

impl InjectedSurfaceError {
    fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_lowercase().as_str() {
            "timeout" => Some(Self::Timeout),
            "lost" => Some(Self::Lost),
            "outdated" => Some(Self::Outdated),
            "oom" | "outofmemory" | "out_of_memory" => Some(Self::OutOfMemory),
            _ => None,
        }
    }

    fn as_surface_error(self) -> SurfaceAcquireError {
        match self {
            Self::Timeout => SurfaceAcquireError::Timeout,
            Self::Lost => SurfaceAcquireError::Lost,
            Self::Outdated => SurfaceAcquireError::Outdated,
            Self::OutOfMemory => SurfaceAcquireError::OutOfMemory,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct SelectionMask {
    selected: std::collections::HashSet<EntityId>,
    preselected: std::collections::HashSet<EntityId>,
    generation: u64,
}

impl SelectionMask {
    fn sync_from_sets(
        &mut self,
        selected: &std::collections::HashSet<EntityId>,
        preselected: &std::collections::HashSet<EntityId>,
    ) {
        if &self.selected == selected && &self.preselected == preselected {
            return;
        }
        self.selected = selected.clone();
        self.preselected = preselected.clone();
        self.generation = self.generation.wrapping_add(1);
    }

    fn classify(&self, entity_id: &EntityId) -> SelectionMaskClass {
        if self.selected.contains(entity_id) {
            SelectionMaskClass::Selected
        } else if self.preselected.contains(entity_id) {
            SelectionMaskClass::Preselected
        } else {
            SelectionMaskClass::None
        }
    }

    fn selected_ids(&self) -> impl Iterator<Item = &EntityId> {
        self.selected.iter()
    }

    fn preselected_ids(&self) -> impl Iterator<Item = &EntityId> {
        self.preselected.iter()
    }

    fn selected_len(&self) -> usize {
        self.selected.len()
    }

    fn preselected_len(&self) -> usize {
        self.preselected.len()
    }

    fn generation(&self) -> u64 {
        self.generation
    }

    fn is_empty(&self) -> bool {
        self.selected.is_empty() && self.preselected.is_empty()
    }
}

struct GpuTimingContext {
    query_set: wgpu::QuerySet,
    resolve_buffer: wgpu::Buffer,
    readback_buffers: [wgpu::Buffer; 2],
    frame_index: u64,
    active_slot: usize,
    timestamp_period_ns: f64,
    shared_last_gpu_timing: Arc<Mutex<Option<GpuTimingSnapshot>>>,
}

#[derive(Debug, Clone, Copy)]
struct GpuTimingSnapshot {
    frame_ms: f64,
    base_ms: f64,
    overlay_ms: f64,
    text_ms: f64,
}

impl GpuTimingContext {
    const QUERY_FRAME_START: u32 = 0;
    const QUERY_BASE_END: u32 = 1;
    const QUERY_OVERLAY_END: u32 = 2;
    const QUERY_TEXT_END: u32 = 3;
    const TIMESTAMP_QUERY_COUNT: u32 = 4;
    const TIMESTAMP_RESULT_BYTES: u64 = (Self::TIMESTAMP_QUERY_COUNT as u64) * 8;

    fn is_supported(features: wgpu::Features) -> bool {
        features.contains(wgpu::Features::TIMESTAMP_QUERY)
            && features.contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS)
    }

    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        let features = device.features();
        if !Self::is_supported(features) {
            return None;
        }

        let query_set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("gpu_timing_query_set"),
            ty: wgpu::QueryType::Timestamp,
            count: Self::TIMESTAMP_QUERY_COUNT,
        });

        let resolve_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu_timing_resolve_buffer"),
            size: Self::TIMESTAMP_RESULT_BYTES,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        let readback_a = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu_timing_readback_a"),
            size: Self::TIMESTAMP_RESULT_BYTES,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let readback_b = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu_timing_readback_b"),
            size: Self::TIMESTAMP_RESULT_BYTES,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        Some(Self {
            query_set,
            resolve_buffer,
            readback_buffers: [readback_a, readback_b],
            frame_index: 0,
            active_slot: 0,
            timestamp_period_ns: queue.get_timestamp_period() as f64,
            shared_last_gpu_timing: Arc::new(Mutex::new(None)),
        })
    }

    fn begin_frame(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.frame_index = self.frame_index.wrapping_add(1);
        self.active_slot = (self.frame_index as usize) & 1;
        encoder.write_timestamp(&self.query_set, Self::QUERY_FRAME_START);
    }

    fn mark_base_pass_end(&mut self, encoder: &mut wgpu::CommandEncoder) {
        encoder.write_timestamp(&self.query_set, Self::QUERY_BASE_END);
    }

    fn mark_overlay_pass_end(&mut self, encoder: &mut wgpu::CommandEncoder) {
        encoder.write_timestamp(&self.query_set, Self::QUERY_OVERLAY_END);
    }

    fn mark_text_pass_end(&mut self, encoder: &mut wgpu::CommandEncoder) {
        encoder.write_timestamp(&self.query_set, Self::QUERY_TEXT_END);
    }

    fn end_frame(&mut self, encoder: &mut wgpu::CommandEncoder) {
        encoder.resolve_query_set(
            &self.query_set,
            0..Self::TIMESTAMP_QUERY_COUNT,
            &self.resolve_buffer,
            0,
        );

        let readback = self.readback_buffers[self.active_slot].clone();
        encoder.copy_buffer_to_buffer(
            &self.resolve_buffer,
            0,
            &readback,
            0,
            Self::TIMESTAMP_RESULT_BYTES,
        );

        let shared_last_gpu_timing = Arc::clone(&self.shared_last_gpu_timing);
        let timestamp_period_ns = self.timestamp_period_ns;
        let readback_for_map = readback.clone();

        encoder.map_buffer_on_submit(
            &readback,
            wgpu::MapMode::Read,
            0..Self::TIMESTAMP_RESULT_BYTES,
            move |result| {
                if result.is_err() {
                    return;
                }

                let slice = readback_for_map.slice(..);
                let mapped = slice.get_mapped_range();
                if mapped.len() >= 32 {
                    let frame_start = u64::from_le_bytes([
                        mapped[0], mapped[1], mapped[2], mapped[3], mapped[4], mapped[5],
                        mapped[6], mapped[7],
                    ]);
                    let base_end = u64::from_le_bytes([
                        mapped[8], mapped[9], mapped[10], mapped[11], mapped[12], mapped[13],
                        mapped[14], mapped[15],
                    ]);
                    let overlay_end = u64::from_le_bytes([
                        mapped[16], mapped[17], mapped[18], mapped[19], mapped[20], mapped[21],
                        mapped[22], mapped[23],
                    ]);
                    let text_end = u64::from_le_bytes([
                        mapped[24], mapped[25], mapped[26], mapped[27], mapped[28], mapped[29],
                        mapped[30], mapped[31],
                    ]);

                    if text_end > frame_start
                        && base_end >= frame_start
                        && overlay_end >= base_end
                        && text_end >= overlay_end
                    {
                        let frame_ms =
                            ((text_end - frame_start) as f64 * timestamp_period_ns) / 1_000_000.0;
                        let base_ms =
                            ((base_end - frame_start) as f64 * timestamp_period_ns) / 1_000_000.0;
                        let overlay_ms =
                            ((overlay_end - base_end) as f64 * timestamp_period_ns) / 1_000_000.0;
                        let text_ms =
                            ((text_end - overlay_end) as f64 * timestamp_period_ns) / 1_000_000.0;

                        if let Ok(mut guard) = shared_last_gpu_timing.lock() {
                            *guard = Some(GpuTimingSnapshot {
                                frame_ms,
                                base_ms,
                                overlay_ms,
                                text_ms,
                            });
                        }
                    }
                }

                drop(mapped);
                readback_for_map.unmap();
            },
        );
    }

    fn latest_gpu_timing(&self) -> Option<GpuTimingSnapshot> {
        self.shared_last_gpu_timing
            .lock()
            .ok()
            .and_then(|guard| *guard)
    }
}

/// Cache for view culling results
/// Stores visible entity IDs from the last frame to avoid re-querying
/// the spatial index when the view hasn't changed significantly.
/// **Requirements: 5.3, 9.4**
#[derive(Debug, Clone)]
pub struct CullingCache {
    /// Cached visible entity IDs
    pub visible_entities: Vec<EntityId>,
    /// View bounds used for the cached query
    pub cached_bounds: BoundingBox,
    /// Frame number when cache was last updated
    pub frame_number: u64,
    /// Whether the cache is valid
    pub is_valid: bool,
}

impl CullingCache {
    /// Create a new empty culling cache
    pub fn new() -> Self {
        Self {
            visible_entities: Vec::new(),
            cached_bounds: BoundingBox::new(
                crate::Point2D::new(0.0, 0.0),
                crate::Point2D::new(0.0, 0.0),
            ),
            frame_number: 0,
            is_valid: false,
        }
    }

    /// Check if the cache is still valid for the given bounds
    /// Returns true if the new bounds are within the cached bounds
    pub fn is_valid_for_bounds(&self, new_bounds: &BoundingBox) -> bool {
        if !self.is_valid {
            return false;
        }

        // Cache is valid if new bounds are completely contained within cached bounds
        // This allows for small pans without re-querying
        new_bounds.min.x >= self.cached_bounds.min.x
            && new_bounds.min.y >= self.cached_bounds.min.y
            && new_bounds.max.x <= self.cached_bounds.max.x
            && new_bounds.max.y <= self.cached_bounds.max.y
    }

    /// Update the cache with new query results
    pub fn update(&mut self, visible_entities: Vec<EntityId>, bounds: BoundingBox, frame: u64) {
        self.visible_entities = visible_entities;
        self.cached_bounds = bounds;
        self.frame_number = frame;
        self.is_valid = true;
    }

    /// Invalidate the cache
    pub fn invalidate(&mut self) {
        self.is_valid = false;
    }
}

impl Default for CullingCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Heavy buffer work requested by a view/font change.
///
/// Keeping this as one state object avoids invalid combinations between the
/// former collection of `pending_*` booleans and makes pending work visible to
/// the on-demand frame scheduler.
#[derive(Debug, Clone, Copy, PartialEq)]
struct DeferredRebuild {
    remaining_frames: u32,
    clear_geometry_cache: bool,
    tessellation_zoom: Option<f32>,
}

impl DeferredRebuild {
    fn new(clear_geometry_cache: bool, tessellation_zoom: Option<f32>) -> Self {
        Self {
            remaining_frames: DEFERRED_REBUILD_DELAY_FRAMES,
            clear_geometry_cache,
            tessellation_zoom,
        }
    }

    fn reschedule(&mut self, clear_geometry_cache: bool, tessellation_zoom: Option<f32>) {
        self.remaining_frames = DEFERRED_REBUILD_DELAY_FRAMES;
        self.clear_geometry_cache |= clear_geometry_cache;
        if tessellation_zoom.is_some() {
            self.tessellation_zoom = tessellation_zoom;
        }
    }

    /// Returns true while this frame is still inside the stabilization window.
    fn wait_for_stability(&mut self) -> bool {
        if self.remaining_frames == 0 {
            return false;
        }
        self.remaining_frames -= 1;
        true
    }
}

/// Main CAD renderer using WGPU
pub struct CadRenderer {
    // WGPU core objects
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: Option<wgpu::Surface<'static>>,
    surface_config: Option<wgpu::SurfaceConfiguration>,

    // Render pipelines (dual-mode: MSAA and non-MSAA for performance)
    line_pipeline_msaa: Option<wgpu::RenderPipeline>,
    circle_pipeline_msaa: Option<wgpu::RenderPipeline>,
    line_pipeline_no_msaa: Option<wgpu::RenderPipeline>,
    circle_pipeline_no_msaa: Option<wgpu::RenderPipeline>,
    line_pipeline_msaa_gpu: Option<wgpu::RenderPipeline>,
    circle_pipeline_msaa_gpu: Option<wgpu::RenderPipeline>,
    line_pipeline_no_msaa_gpu: Option<wgpu::RenderPipeline>,
    circle_pipeline_no_msaa_gpu: Option<wgpu::RenderPipeline>,

    // Optional GPU timestamp query instrumentation
    gpu_timing_context: Option<GpuTimingContext>,

    // Tessellated line pipeline for high-quality rendering (TriangleList topology)
    tessellated_line_pipeline_msaa: Option<wgpu::RenderPipeline>,
    tessellated_line_pipeline_no_msaa: Option<wgpu::RenderPipeline>,

    // Triangle fill pipeline for hatches and solid arrows
    triangle_pipeline_msaa: Option<wgpu::RenderPipeline>,
    triangle_pipeline_no_msaa: Option<wgpu::RenderPipeline>,

    // MSAA texture for anti-aliasing
    msaa_texture: Option<wgpu::Texture>,
    msaa_texture_view: Option<wgpu::TextureView>,
    msaa_sample_count: u32,

    // MSAA state management (for performance during resize)
    msaa_enabled: bool,
    resize_frame_count: u32, // Use frame count instead of time for WASM compatibility

    // Buffer management
    buffer_manager: BufferManager,

    // Batch management for performance
    batch_manager: BatchManager,

    // Spatial indexing for culling
    spatial_index: SpatialIndex,

    // Level of detail management
    lod_manager: LodManager,

    // Incremental rendering
    incremental_renderer: IncrementalRenderer,

    // Geometry processing pipeline
    geometry_processor: crate::GeometryProcessor,

    // Text rendering
    text_renderer: Option<crate::text_renderer_gpu::GpuTextRenderer>,

    // Lineweight resolution for display
    lineweight_resolver: LineweightResolver,

    // Per-layer buffer manager for fast visibility updates
    per_layer_buffer_manager: crate::PerLayerBufferManager,

    // Uniform buffers
    view_uniform_buffer: wgpu::Buffer,
    view_bind_group: Option<wgpu::BindGroup>,
    view_bind_group_layout: wgpu::BindGroupLayout,
    visibility_bind_group: Option<wgpu::BindGroup>,
    visibility_bind_group_layout: wgpu::BindGroupLayout,

    // Current geometry data
    geometry: GeometryData,

    // Viewport dimensions
    viewport_width: u32,
    viewport_height: u32,

    // Current view transform
    view_transform: ViewTransform,

    // GPU-driven rendering systems (optional, initialized lazily)
    gpu_culling_system: Option<GpuCullingSystem>,
    indirect_draw_system: Option<IndirectDrawSystem>,

    // Flag to enable/disable GPU-driven rendering
    use_gpu_driven_rendering: bool,

    // Persistent buffer managers for efficient dirty region updates
    persistent_line_buffer: Option<PersistentBufferManager>,
    persistent_circle_buffer: Option<PersistentBufferManager>,

    // Flag to enable/disable persistent buffer mode
    use_persistent_buffers: bool,

    // Entity to buffer offset mapping for dirty region tracking
    entity_line_offsets: std::collections::HashMap<EntityId, (u64, u64)>, // (offset, size)
    entity_circle_offsets: std::collections::HashMap<EntityId, (u64, u64)>,

    // Render bundle cache for efficient command reuse
    render_bundle_cache: Option<crate::RenderBundleCache>,
    layer_version_tracker: crate::LayerVersionTracker,

    // Flag to enable/disable render bundle caching
    use_render_bundles: bool,

    // Large coordinate precision system
    precision_system: crate::LargeCoordinatePrecisionSystem,

    // Adaptive quality system
    adaptive_quality: crate::AdaptiveQualitySystem,

    // Render quality mode (Draft = fast LineList, High = tessellated triangles)
    render_quality: RenderQuality,
    render_theme: RenderTheme,

    // Tessellation cache for static geometry
    tessellation_cache: TessellationCache,

    // Last zoom level at which deferred geometry work was applied. Comparing
    // against this stable baseline also catches cumulative trackpad zoom made
    // from many sub-threshold deltas.
    last_rebuild_zoom: f32,

    // Deferred render work is explicit so the on-demand scheduler cannot stop
    // while a zoom/font rebuild is still waiting to run.
    deferred_rebuild: Option<DeferredRebuild>,

    // View culling cache - stores visible entity IDs from last frame
    // Used to avoid re-querying spatial index when view hasn't changed
    culling_cache: Option<CullingCache>,

    // Selection highlight state - stores highlighted entity IDs
    // Used for visual feedback when entities are selected
    // **Requirements: 8.1, 8.2**
    highlighted_entities: std::collections::HashSet<EntityId>,

    // Preselection highlight state - stores preview entity IDs
    // Used for hover/box selection preview
    prehighlighted_entities: std::collections::HashSet<EntityId>,

    // Highlight color constant (cyan for visibility)
    highlight_color: [f32; 4],

    // Preselection highlight color (amber for contrast)
    prehighlight_color: [f32; 4],

    // Render state for event-driven rendering (AutoCAD-style)
    // Tracks dirty flags to avoid redundant GPU operations
    render_state: RenderState,

    // Reusable buffers to avoid per-frame allocations
    line_instance_scratch: Vec<LineInstance>,
    circle_instance_scratch: Vec<CircleInstance>,
    triangle_instance_scratch: Vec<TriangleInstance>,
    text_cull_buffer: Vec<crate::Entity>,

    // Selection overlay buffers (non-destructive highlight rendering)
    selection_overlay_line_buffer: Option<wgpu::Buffer>,
    selection_overlay_circle_buffer: Option<wgpu::Buffer>,
    selection_overlay_triangle_buffer: Option<wgpu::Buffer>,
    selection_overlay_line_count: usize,
    selection_overlay_circle_count: usize,
    selection_overlay_triangle_count: usize,
    selection_overlay_dirty: bool,
    selection_overlay_enabled: bool,
    selection_mask: SelectionMask,
    selection_overlay_line_scratch: Vec<LineInstance>,
    selection_overlay_circle_scratch: Vec<CircleInstance>,
    selection_overlay_triangle_scratch: Vec<TriangleInstance>,

    fault_injected_surface_error: Option<InjectedSurfaceError>,
    fault_injection_period: u64,
    fault_injection_frame_index: u64,
    degradation_state: RendererDegradationState,
}

/// Render state for event-driven rendering
/// Tracks what needs to be updated to avoid redundant GPU operations
/// This is the industry-standard approach used by AutoCAD, SolidWorks, Blender
#[derive(Debug, Clone)]
pub struct RenderState {
    /// View transform has changed (pan/zoom/rotate)
    pub view_dirty: bool,
    /// Geometry data has changed (entities added/removed/modified)
    pub geometry_dirty: bool,
    /// Layer visibility has changed
    pub layers_dirty: bool,
    /// Selection has changed
    pub selection_dirty: bool,
    /// Viewport size has changed
    pub viewport_dirty: bool,
    /// Text work that was not fully encoded in the previous frame. This is
    /// intentionally independent from view/geometry dirtiness so frame commit
    /// cannot make a recoverable text failure disappear from the RAF scheduler.
    pub text_pending: bool,
    pub text_recovery_attempts: u32,
    pub text_recovery_events: u64,
    pub text_gpu_rebuilds: u64,
    pub last_text_frame_status: String,
    pub last_text_error: String,
    /// Frame counter for debugging
    pub frame_count: u64,
    /// Last render timestamp (ms)
    pub last_render_time: f64,
    /// Last GPU frame duration in milliseconds (if available)
    pub last_gpu_time_ms: Option<f64>,
    /// Last segmented GPU pass durations in milliseconds
    pub last_gpu_base_ms: Option<f64>,
    pub last_gpu_overlay_ms: Option<f64>,
    pub last_gpu_text_ms: Option<f64>,
    /// Number of consecutive surface acquisition failures
    pub consecutive_surface_errors: u32,
    /// Recovery counters by error category
    pub timeout_recoveries: u64,
    pub lost_recoveries: u64,
    pub outdated_recoveries: u64,
    pub oom_recoveries: u64,
    pub other_surface_errors: u64,
    /// Whether renderer is currently running in degraded mode
    pub degraded_mode_active: bool,
    /// Number of blank-frame suspects observed (`instance_count > 0 && draw_calls == 0`)
    pub blank_frame_suspect_events: u64,
    /// Number of bundle cache stale mismatches observed
    pub cache_stale_mismatch_events: u64,
    /// Last recovery action applied by the renderer
    pub last_recovery_action: String,
    /// Timestamp for the last recovery event
    pub last_recovery_at_ms: f64,
    /// Last mismatch summary for diagnostics
    pub last_cache_mismatch_summary: String,
    /// Monotonic invalidation generation used to preserve work requested while
    /// a frame is being rendered.
    invalidation_generation: u64,
}

#[derive(Debug, Clone, Copy)]
struct RenderFrameTicket {
    invalidation_generation: u64,
}

impl Default for RenderState {
    fn default() -> Self {
        Self {
            view_dirty: true,     // Initial render needed
            geometry_dirty: true, // Initial geometry sync needed
            layers_dirty: false,
            selection_dirty: false,
            viewport_dirty: true, // Initial viewport setup needed
            text_pending: false,
            text_recovery_attempts: 0,
            text_recovery_events: 0,
            text_gpu_rebuilds: 0,
            last_text_frame_status: "not_rendered".to_string(),
            last_text_error: "none".to_string(),
            frame_count: 0,
            last_render_time: 0.0,
            last_gpu_time_ms: None,
            last_gpu_base_ms: None,
            last_gpu_overlay_ms: None,
            last_gpu_text_ms: None,
            consecutive_surface_errors: 0,
            timeout_recoveries: 0,
            lost_recoveries: 0,
            outdated_recoveries: 0,
            oom_recoveries: 0,
            other_surface_errors: 0,
            degraded_mode_active: false,
            blank_frame_suspect_events: 0,
            cache_stale_mismatch_events: 0,
            last_recovery_action: "none".to_string(),
            last_recovery_at_ms: 0.0,
            last_cache_mismatch_summary: "none".to_string(),
            invalidation_generation: 0,
        }
    }
}

impl RenderState {
    /// Check if any dirty flag is set (render needed)
    #[inline]
    pub fn needs_render(&self) -> bool {
        self.view_dirty
            || self.geometry_dirty
            || self.layers_dirty
            || self.selection_dirty
            || self.viewport_dirty
            || self.text_pending
    }

    /// Unconditionally mark all flags as clean.
    ///
    /// This remains public for callers that explicitly reset standalone state.
    /// Renderer frames use `begin_frame`/`finish_frame` so invalidations raised
    /// during a frame are never erased by frame completion.
    pub fn mark_clean(&mut self) {
        self.clear_dirty_flags();
        self.text_pending = false;
        self.text_recovery_attempts = 0;
        self.last_text_frame_status = "manually_cleared".to_string();
        self.last_text_error = "none".to_string();
        self.complete_successful_frame();
    }

    fn begin_frame(&self) -> RenderFrameTicket {
        RenderFrameTicket {
            invalidation_generation: self.invalidation_generation,
        }
    }

    fn finish_frame(&mut self, ticket: RenderFrameTicket) {
        if self.invalidation_generation == ticket.invalidation_generation {
            self.clear_dirty_flags();
        }
        self.complete_successful_frame();
    }

    fn clear_dirty_flags(&mut self) {
        self.view_dirty = false;
        self.geometry_dirty = false;
        self.layers_dirty = false;
        self.selection_dirty = false;
        self.viewport_dirty = false;
    }

    fn record_text_frame(&mut self, outcome: &crate::TextFrameOutcome) -> bool {
        self.last_text_frame_status = outcome.status.as_str().to_string();

        match outcome.status {
            crate::TextFrameStatus::Complete => {
                self.text_pending = false;
                self.text_recovery_attempts = 0;
                self.last_text_error = "none".to_string();
                false
            }
            crate::TextFrameStatus::Recoverable => {
                self.text_pending = true;
                self.text_recovery_events = self.text_recovery_events.saturating_add(1);
                self.last_text_error = outcome
                    .reason
                    .clone()
                    .unwrap_or_else(|| "recoverable text frame".to_string());

                if outcome.hard_failure {
                    self.text_recovery_attempts = self.text_recovery_attempts.saturating_add(1);
                } else {
                    // A successfully encoded subset should keep RAF alive so
                    // the adaptive budget can expand, but it must not trigger
                    // destructive atlas rebuilds on every partial frame.
                    self.text_recovery_attempts = 0;
                }

                outcome.hard_failure
                    && self.text_recovery_attempts >= TEXT_HARD_FAILURES_BEFORE_GPU_REBUILD
            }
            crate::TextFrameStatus::Fatal => {
                self.text_pending = false;
                self.last_text_error = outcome
                    .reason
                    .clone()
                    .unwrap_or_else(|| "fatal text frame".to_string());
                false
            }
        }
    }

    fn record_text_gpu_rebuild(&mut self) {
        self.text_gpu_rebuilds = self.text_gpu_rebuilds.saturating_add(1);
        self.text_recovery_attempts = 0;
        self.text_pending = true;
        self.last_text_frame_status = "gpu_resources_rebuilt".to_string();
    }

    fn complete_successful_frame(&mut self) {
        self.frame_count += 1;
        self.consecutive_surface_errors = 0;
    }

    #[inline]
    fn record_invalidation(&mut self) {
        self.invalidation_generation = self.invalidation_generation.wrapping_add(1);
    }

    /// Mark view as dirty (pan/zoom/rotate)
    #[inline]
    pub fn invalidate_view(&mut self) {
        self.view_dirty = true;
        self.record_invalidation();
    }

    /// Mark geometry as dirty (entities changed)
    #[inline]
    pub fn invalidate_geometry(&mut self) {
        self.geometry_dirty = true;
        self.record_invalidation();
    }

    /// Mark layers as dirty (visibility changed)
    #[inline]
    pub fn invalidate_layers(&mut self) {
        self.layers_dirty = true;
        self.record_invalidation();
    }

    /// Mark selection as dirty
    #[inline]
    pub fn invalidate_selection(&mut self) {
        self.selection_dirty = true;
        self.record_invalidation();
    }

    /// Mark viewport as dirty (resize)
    #[inline]
    pub fn invalidate_viewport(&mut self) {
        self.viewport_dirty = true;
        self.record_invalidation();
    }
}

impl CadRenderer {
    fn resolve_surface_fault_injection() -> (Option<InjectedSurfaceError>, u64) {
        let injected_error = std::env::var("HYCAD_FAULT_INJECT_SURFACE_ERROR")
            .ok()
            .as_deref()
            .and_then(InjectedSurfaceError::parse);
        let period = std::env::var("HYCAD_FAULT_INJECT_PERIOD")
            .ok()
            .and_then(|raw| raw.parse::<u64>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(1);
        (injected_error, period)
    }

    fn maybe_inject_surface_error(&mut self) -> Option<SurfaceAcquireError> {
        let injected = self.fault_injected_surface_error?;
        self.fault_injection_frame_index = self.fault_injection_frame_index.wrapping_add(1);
        if self.fault_injection_period == 0 {
            return None;
        }
        if self.fault_injection_frame_index % self.fault_injection_period == 0 {
            return Some(injected.as_surface_error());
        }
        None
    }

    fn optional_device_features(adapter: &wgpu::Adapter) -> wgpu::Features {
        // Some browser adapters advertise timestamp-query but lose the device
        // once it is requested; the first glyph-buffer growth then panics in
        // WebGPU createBuffer(mappedAtCreation). Browser timing is already
        // available through the host render scheduler, so keep timestamps a
        // native-only optimization rather than a Web device requirement.
        #[cfg(target_arch = "wasm32")]
        {
            let _ = adapter;
            return wgpu::Features::empty();
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let adapter_features = adapter.features();
            let mut requested = wgpu::Features::empty();

            if GpuTimingContext::is_supported(adapter_features) {
                requested |= wgpu::Features::TIMESTAMP_QUERY
                    | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
            }

            requested
        }
    }

    fn install_device_callbacks(device: &wgpu::Device) {
        device.set_device_lost_callback(|reason, message| {
            DEVICE_LOST_EVENT_COUNT.fetch_add(1, Ordering::Relaxed);
            if let Ok(mut guard) = LAST_DEVICE_LOST_MESSAGE.lock() {
                *guard = Some(format!("{:?}: {}", reason, message));
            }
            log::error!("[RENDER] Device lost: {:?}: {}", reason, message);
        });

        device.on_uncaptured_error(Arc::new(|error| {
            UNCAPTURED_ERROR_EVENT_COUNT.fetch_add(1, Ordering::Relaxed);
            if let Ok(mut guard) = LAST_UNCAPTURED_ERROR_MESSAGE.lock() {
                *guard = Some(error.to_string());
            }
            log::error!("[RENDER] Uncaptured GPU error: {}", error);
        }));
    }

    fn adapter_supports_vertex_storage(adapter: &wgpu::Adapter) -> bool {
        adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::VERTEX_STORAGE)
    }

    fn create_visibility_bind_group_layout(
        device: &wgpu::Device,
        supports_vertex_storage: bool,
    ) -> wgpu::BindGroupLayout {
        if !supports_vertex_storage {
            // WebGL downlevel path: no vertex-stage storage buffer support.
            // Keep an empty layout so non-GPU-driven pipelines can still initialize.
            return device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[],
                label: Some("visibility_bind_group_layout_downlevel"),
            });
        }

        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
            label: Some("visibility_bind_group_layout"),
        })
    }
    /// Create a new CAD renderer with WGPU device and queue
    pub async fn new() -> Result<Self, RenderError> {
        // Initialize WGPU instance with platform-specific backend selection
        // Windows: DX12, Linux: Vulkan, macOS: Metal
        // Set WGPU_BACKEND env var to override: vulkan, dx12, metal, gl, or primary
        let backends = std::env::var("WGPU_BACKEND")
            .ok()
            .and_then(|s| match s.to_lowercase().as_str() {
                "vulkan" => Some(wgpu::Backends::VULKAN),
                "dx12" | "dx" => Some(wgpu::Backends::DX12),
                "metal" => Some(wgpu::Backends::METAL),
                "gl" | "opengl" => Some(wgpu::Backends::GL),
                "primary" => Some(wgpu::Backends::PRIMARY),
                "all" => Some(wgpu::Backends::all()),
                _ => None,
            })
            .unwrap_or_else(|| {
                // Platform-specific defaults
                #[cfg(target_os = "windows")]
                {
                    wgpu::Backends::DX12
                }
                #[cfg(target_os = "linux")]
                {
                    wgpu::Backends::VULKAN
                }
                #[cfg(target_os = "macos")]
                {
                    wgpu::Backends::METAL
                }
                #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
                {
                    wgpu::Backends::PRIMARY
                }
            });

        let instance = wgpu::Instance::new(instance_descriptor(backends));

        // Request adapter with high performance preference
        let adapter = match instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await
        {
            Ok(adapter) => adapter,
            Err(e) => {
                return Err(RenderError::Device(format!(
                    "Failed to find suitable adapter: {}",
                    e
                )));
            }
        };

        log::info!("Using adapter: {:?}", adapter.get_info());

        // Request device and queue with optimized limits for CAD rendering
        let adapter_info = adapter.get_info();
        let mut limits = adapter.limits();

        // For WebGPU, use more conservative limits
        if adapter_info.backend == wgpu::Backend::BrowserWebGpu {
            log::info!("Using WebGPU backend with optimized limits");
            // Request no more than our target profile and never exceed adapter caps.
            limits.max_buffer_size = limits.max_buffer_size.min(256 * 1024 * 1024); // 256MB
            limits.max_storage_buffer_binding_size = limits
                .max_storage_buffer_binding_size
                .min(128 * 1024 * 1024); // 128MB
        } else {
            log::info!(
                "Using native backend ({:?}) with high limits",
                adapter_info.backend
            );
            limits.max_buffer_size = limits.max_buffer_size.min(1024 * 1024 * 1024); // 1GB
            limits.max_storage_buffer_binding_size = limits
                .max_storage_buffer_binding_size
                .min(512 * 1024 * 1024); // 512MB
        }

        // Common profile caps for all backends.
        limits.max_uniform_buffer_binding_size =
            limits.max_uniform_buffer_binding_size.min(64 * 1024); // 64KB
        limits.max_vertex_buffers = limits.max_vertex_buffers.min(16);
        limits.max_vertex_attributes = limits.max_vertex_attributes.min(32);
        limits.max_vertex_buffer_array_stride = limits.max_vertex_buffer_array_stride.min(2048);

        let requested_features = Self::optional_device_features(&adapter);

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("CAD Renderer Device"),
                required_features: requested_features,
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::Performance,
                experimental_features: Default::default(),
                trace: Default::default(),
            })
            .await
            .map_err(|e| RenderError::Device(format!("Failed to create device: {}", e)))?;

        Self::install_device_callbacks(&device);
        let gpu_timing_context = GpuTimingContext::new(&device, &queue);

        log::info!(
            "Device created successfully with backend: {:?}",
            adapter_info.backend
        );

        let supports_vertex_storage = Self::adapter_supports_vertex_storage(&adapter);
        if !supports_vertex_storage {
            log::warn!(
                "Adapter {:?} lacks VERTEX_STORAGE downlevel flag; GPU-driven culling pipelines will be disabled",
                adapter_info.backend
            );
        }

        // Detect GPU tier for feature gating
        let gpu_tier = crate::detect_gpu_tier(&adapter_info);
        log::info!("Detected GPU tier: {:?}", gpu_tier);

        // Create adaptive quality system with detected GPU tier
        let adaptive_quality = crate::AdaptiveQualitySystem::new(gpu_tier);

        // Determine feature availability based on GPU tier and adapter support.
        let use_gpu_driven_rendering =
            adaptive_quality.is_feature_enabled("gpu_culling") && supports_vertex_storage;
        let use_persistent_buffers =
            adaptive_quality.is_feature_enabled("gpu_culling") && supports_vertex_storage;
        let use_render_bundles = adaptive_quality.is_feature_enabled("render_bundles");
        let msaa_sample_count: u32 = if adaptive_quality.is_feature_enabled("msaa") {
            4
        } else {
            1
        };

        log::info!(
            "Feature gating: gpu_culling={}, persistent_buffers={}, render_bundles={}, msaa={}",
            use_gpu_driven_rendering,
            use_persistent_buffers,
            use_render_bundles,
            msaa_sample_count > 1
        );

        // Create buffer manager
        let buffer_manager = BufferManager::new();

        // Create view uniform buffer and bind group layout
        let view_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
                label: Some("view_bind_group_layout"),
            });

        let visibility_bind_group_layout =
            Self::create_visibility_bind_group_layout(&device, supports_vertex_storage);

        // ViewUniform: proj(64) + rot(64) + trans(16) + viewport(8) + padding(8) = 160 bytes
        let view_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("View Uniform Buffer"),
            size: 160,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (fault_injected_surface_error, fault_injection_period) =
            Self::resolve_surface_fault_injection();

        Ok(Self {
            adapter,
            device,
            queue,
            surface: None,
            surface_config: None,
            line_pipeline_msaa: None,
            circle_pipeline_msaa: None,
            line_pipeline_no_msaa: None,
            circle_pipeline_no_msaa: None,
            line_pipeline_msaa_gpu: None,
            circle_pipeline_msaa_gpu: None,
            line_pipeline_no_msaa_gpu: None,
            circle_pipeline_no_msaa_gpu: None,
            gpu_timing_context,
            tessellated_line_pipeline_msaa: None,
            tessellated_line_pipeline_no_msaa: None,
            triangle_pipeline_msaa: None,
            triangle_pipeline_no_msaa: None,
            msaa_texture: None,
            msaa_texture_view: None,
            msaa_sample_count, // Set based on GPU tier feature gating
            msaa_enabled: msaa_sample_count > 1,
            resize_frame_count: 0,
            buffer_manager,
            batch_manager: BatchManager::new(),
            spatial_index: SpatialIndex::new(),
            lod_manager: LodManager::new(),
            incremental_renderer: IncrementalRenderer::new(),
            geometry_processor: crate::GeometryProcessor::new(),
            text_renderer: None, // Will be initialized when surface is ready
            lineweight_resolver: LineweightResolver::new(),
            per_layer_buffer_manager: crate::PerLayerBufferManager::new(),
            view_uniform_buffer,
            view_bind_group: None,
            view_bind_group_layout,
            visibility_bind_group: None,
            visibility_bind_group_layout,
            geometry: GeometryData::new(),
            viewport_width: 800,
            viewport_height: 600,
            view_transform: ViewTransform::identity(),
            gpu_culling_system: None,
            indirect_draw_system: None,
            use_gpu_driven_rendering, // Set based on GPU tier feature gating
            persistent_line_buffer: None,
            persistent_circle_buffer: None,
            use_persistent_buffers, // Set based on GPU tier feature gating
            entity_line_offsets: std::collections::HashMap::new(),
            entity_circle_offsets: std::collections::HashMap::new(),
            render_bundle_cache: None,
            layer_version_tracker: crate::LayerVersionTracker::new(),
            use_render_bundles, // Set based on GPU tier feature gating
            precision_system: crate::LargeCoordinatePrecisionSystem::new(),
            adaptive_quality,                     // Created with detected GPU tier
            render_quality: RenderQuality::Draft, // Start in fast mode
            render_theme: RenderTheme::Dark,
            tessellation_cache: TessellationCache::new(),
            last_rebuild_zoom: 1.0,
            deferred_rebuild: None,
            culling_cache: Some(CullingCache::new()),
            highlighted_entities: std::collections::HashSet::new(),
            highlight_color: [0.0, 1.0, 1.0, 1.0], // Cyan highlight
            prehighlighted_entities: std::collections::HashSet::new(),
            prehighlight_color: [1.0, 0.8, 0.0, 1.0], // Amber preselect
            render_state: RenderState::default(),
            line_instance_scratch: Vec::new(),
            circle_instance_scratch: Vec::new(),
            triangle_instance_scratch: Vec::new(),
            text_cull_buffer: Vec::new(),
            selection_overlay_line_buffer: None,
            selection_overlay_circle_buffer: None,
            selection_overlay_triangle_buffer: None,
            selection_overlay_line_count: 0,
            selection_overlay_circle_count: 0,
            selection_overlay_triangle_count: 0,
            selection_overlay_dirty: true,
            selection_overlay_enabled: adapter_info.backend != wgpu::Backend::Gl,
            selection_mask: SelectionMask::default(),
            selection_overlay_line_scratch: Vec::new(),
            selection_overlay_circle_scratch: Vec::new(),
            selection_overlay_triangle_scratch: Vec::new(),
            fault_injected_surface_error,
            fault_injection_period,
            fault_injection_frame_index: 0,
            degradation_state: if adapter_info.backend == wgpu::Backend::Gl {
                RendererDegradationState::GlFallback
            } else {
                RendererDegradationState::WebGpuPrimary
            },
        })
    }

    /// Initialize surface for rendering to a window
    pub fn init_surface(
        &mut self,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
    ) -> Result<(), RenderError> {
        // Get surface capabilities using self.adapter
        let surface_caps = surface.get_capabilities(&self.adapter);

        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            present_mode: surface_caps.present_modes[0],
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };

        surface.configure(&self.device, &config);

        self.surface = Some(surface);
        self.surface_config = Some(config);
        self.viewport_width = width;
        self.viewport_height = height;

        // Initialize quad buffers
        self.buffer_manager.init_quad_buffers(&self.device);

        // Create render pipelines
        self.create_render_pipelines()?;

        // Create view bind group
        self.create_view_bind_group();

        // Update view uniform
        self.update_view_uniform();

        // Create MSAA texture for anti-aliasing
        self.create_msaa_texture();

        // Initialize empty instance buffers to avoid "not available" errors
        self.buffer_manager
            .update_line_instances(&self.device, &self.queue, &[]);
        self.buffer_manager
            .update_circle_instances(&self.device, &self.queue, &[]);

        // Initialize text renderer with embedded font
        self.text_renderer = Some(crate::text_renderer_gpu::GpuTextRenderer::new(
            &self.device,
            &self.queue,
            surface_format,
        ));

        Ok(())
    }

    /// Create MSAA texture for anti-aliasing (professional CAD quality)
    fn create_msaa_texture(&mut self) {
        if self.msaa_sample_count <= 1 {
            // Clear MSAA textures if MSAA is disabled
            self.msaa_texture = None;
            self.msaa_texture_view = None;
            return;
        }

        // Ensure we have valid dimensions
        if self.viewport_width == 0 || self.viewport_height == 0 {
            return;
        }

        let size = wgpu::Extent3d {
            width: self.viewport_width,
            height: self.viewport_height,
            depth_or_array_layers: 1,
        };

        let msaa_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("MSAA Texture"),
            size,
            mip_level_count: 1,
            sample_count: self.msaa_sample_count,
            dimension: wgpu::TextureDimension::D2,
            format: self.surface_config.as_ref().unwrap().format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });

        let msaa_texture_view = msaa_texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.msaa_texture = Some(msaa_texture);
        self.msaa_texture_view = Some(msaa_texture_view);
    }

    /// Set viewport dimensions (called by resize)
    pub fn set_viewport(&mut self, width: u32, height: u32) {
        // Ignore zero-size viewports (can happen during window minimize)
        if width == 0 || height == 0 {
            return;
        }

        // Skip if size hasn't changed (avoid unnecessary reconfigure)
        if self.viewport_width == width && self.viewport_height == height {
            return;
        }

        self.viewport_width = width;
        self.viewport_height = height;

        if let (Some(surface), Some(config)) = (&self.surface, &mut self.surface_config) {
            config.width = width;
            config.height = height;
            surface.configure(&self.device, config);

            // Recreate MSAA texture with new dimensions
            self.create_msaa_texture();

            // Update view uniform with new viewport size
            self.update_view_uniform();
        }
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // Selection Highlighting Methods
    // **Requirements: 8.1, 8.2, 8.3**
    // ═══════════════════════════════════════════════════════════════════════════

    fn sync_selection_mask(&mut self) {
        self.selection_mask
            .sync_from_sets(&self.highlighted_entities, &self.prehighlighted_entities);
    }

    fn finalize_selection_change(&mut self) {
        self.sync_selection_mask();
        self.selection_overlay_dirty = true;
        if !self.selection_overlay_enabled {
            log::warn!(
                "[SEL-DIAG] finalize_selection_change: overlay=OFF, highlighted={}, calling update_buffers_for_selection",
                self.highlighted_entities.len(),
            );
            self.update_buffers_for_selection();
        }
    }

    fn finalize_selection_palette_change(&mut self) {
        self.selection_overlay_dirty = true;
        if !self.selection_overlay_enabled {
            self.update_buffers_for_selection();
        }
    }

    /// Set highlight state for an entity
    ///
    /// When an entity is selected, it will be rendered with a distinct highlight color.
    /// This method only updates the highlight state without rebuilding geometry.
    /// **Requirements: 8.1, 8.2, 8.3**
    pub fn set_selection_highlight(&mut self, entity_id: EntityId, highlighted: bool) {
        // Mark selection as dirty for event-driven rendering
        self.render_state.invalidate_selection();
        if highlighted {
            self.highlighted_entities.insert(entity_id);
        } else {
            self.highlighted_entities.remove(&entity_id);
        }
        self.finalize_selection_change();
        // Note: Highlight changes don't require full geometry rebuild (Requirement 8.3)
        // The render pass will check highlighted_entities and apply highlight color
    }

    /// Set highlight state for multiple entities at once
    ///
    /// More efficient than calling set_selection_highlight multiple times.
    /// **Requirements: 8.1, 8.2**
    pub fn set_selection_highlights(&mut self, entity_ids: &[EntityId], highlighted: bool) {
        // Mark selection as dirty for event-driven rendering
        self.render_state.invalidate_selection();
        for &id in entity_ids {
            if highlighted {
                self.highlighted_entities.insert(id);
            } else {
                self.highlighted_entities.remove(&id);
            }
        }
        self.finalize_selection_change();
    }

    /// Clear all selection highlights
    /// **Requirements: 8.2**
    pub fn clear_selection_highlights(&mut self) {
        let was_empty = self.highlighted_entities.is_empty();
        self.highlighted_entities.clear();
        // Only rebuild buffers if there were highlights to clear
        if !was_empty {
            // Mark selection as dirty for event-driven rendering
            self.render_state.invalidate_selection();
            self.finalize_selection_change();
        }
    }

    /// Replace all selection highlights with a new set
    /// More efficient than clear + set as it only rebuilds buffers once
    /// **Requirements: 8.1, 8.2**
    pub fn replace_selection_highlights(&mut self, entity_ids: &[EntityId]) {
        if entity_ids.len() == self.highlighted_entities.len()
            && entity_ids
                .iter()
                .all(|id| self.highlighted_entities.contains(id))
        {
            return;
        }

        // Mark selection as dirty for event-driven rendering
        self.render_state.invalidate_selection();
        self.highlighted_entities.clear();
        for &id in entity_ids {
            self.highlighted_entities.insert(id);
        }
        self.finalize_selection_change();
    }

    /// Check if an entity is highlighted
    pub fn is_highlighted(&self, entity_id: &EntityId) -> bool {
        self.highlighted_entities.contains(entity_id)
    }

    /// Get all highlighted entity IDs
    pub fn highlighted_entities(&self) -> &std::collections::HashSet<EntityId> {
        &self.highlighted_entities
    }

    /// Get the highlight color
    pub fn highlight_color(&self) -> [f32; 4] {
        self.highlight_color
    }

    /// Set the highlight color
    pub fn set_highlight_color(&mut self, color: [f32; 4]) {
        self.highlight_color = color;
        self.finalize_selection_palette_change();
    }

    /// Set preselection highlight state for an entity
    pub fn set_preselect_highlight(&mut self, entity_id: EntityId, highlighted: bool) {
        self.render_state.invalidate_selection();
        if highlighted {
            self.prehighlighted_entities.insert(entity_id);
        } else {
            self.prehighlighted_entities.remove(&entity_id);
        }
        self.finalize_selection_change();
    }

    /// Set preselection highlight state for multiple entities at once
    pub fn set_preselect_highlights(&mut self, entity_ids: &[EntityId], highlighted: bool) {
        self.render_state.invalidate_selection();
        for &id in entity_ids {
            if highlighted {
                self.prehighlighted_entities.insert(id);
            } else {
                self.prehighlighted_entities.remove(&id);
            }
        }
        self.finalize_selection_change();
    }

    /// Clear all preselection highlights
    pub fn clear_preselect_highlights(&mut self) {
        let was_empty = self.prehighlighted_entities.is_empty();
        self.prehighlighted_entities.clear();
        if !was_empty {
            self.render_state.invalidate_selection();
            self.finalize_selection_change();
        }
    }

    /// Replace all preselection highlights with a new set
    pub fn replace_preselect_highlights(&mut self, entity_ids: &[EntityId]) {
        if entity_ids.len() == self.prehighlighted_entities.len()
            && entity_ids
                .iter()
                .all(|id| self.prehighlighted_entities.contains(id))
        {
            return;
        }

        self.render_state.invalidate_selection();
        self.prehighlighted_entities.clear();
        for &id in entity_ids {
            self.prehighlighted_entities.insert(id);
        }
        self.finalize_selection_change();
    }

    /// Check if an entity is prehighlighted
    pub fn is_prehighlighted(&self, entity_id: &EntityId) -> bool {
        self.prehighlighted_entities.contains(entity_id)
    }

    /// Get all prehighlighted entity IDs
    pub fn prehighlighted_entities(&self) -> &std::collections::HashSet<EntityId> {
        &self.prehighlighted_entities
    }

    /// Get the preselection highlight color
    pub fn prehighlight_color(&self) -> [f32; 4] {
        self.prehighlight_color
    }

    /// Set the preselection highlight color
    pub fn set_prehighlight_color(&mut self, color: [f32; 4]) {
        self.prehighlight_color = color;
        self.finalize_selection_palette_change();
    }

    /// Update geometry data with incremental changes
    pub fn update_geometry(&mut self, delta: GeometryDelta) {
        // Mark geometry as dirty for event-driven rendering
        self.render_state.invalidate_geometry();

        // Track changes for incremental rendering
        let _render_change = self.incremental_renderer.apply_delta(&delta);

        let can_incremental = self.use_persistent_buffers
            && delta.added.is_empty()
            && delta.removed.is_empty()
            && delta.view_transform.is_none()
            && delta.modified.iter().all(|(_, entity)| {
                matches!(
                    entity,
                    crate::Entity::Line { .. } | crate::Entity::Circle { .. }
                )
            });

        // Apply delta to geometry
        delta.apply_to(&mut self.geometry);

        // Update spatial index
        self.spatial_index
            .build_from_entities(&self.geometry.entities);

        if can_incremental {
            let updated = self
                .batch_manager
                .update_entities_incremental(&self.geometry, &delta.modified);
            if updated {
                for (_, entity) in &delta.modified {
                    self.invalidate_layer_bundle(entity.layer());
                }
                for (id, _) in &delta.modified {
                    self.update_entity_buffer_internal(*id, false);
                }
                self.flush_dirty_regions();
                return;
            }
        }

        // Update batch manager
        self.batch_manager.update_from_geometry(&self.geometry);

        // Update buffers
        self.update_buffers();
    }

    /// Set complete geometry data (fast mode - no linetype processing)
    pub fn set_geometry(&mut self, geometry: GeometryData) {
        self.set_geometry_internal(geometry, false);
    }

    /// Set geometry using an owned payload plus archived store hint for faster bootstrap.
    pub fn set_geometry_with_store_hint(
        &mut self,
        geometry: GeometryData,
        store: &GeometryStore,
    ) -> Result<(), RkyvGeometryError> {
        self.set_geometry_internal_with_spatial_source(geometry, false, Some(store))
    }

    /// Set geometry from a `GeometryStore` with lazy archived materialization.
    pub fn set_geometry_store(&mut self, store: GeometryStore) -> Result<(), RkyvGeometryError> {
        let geometry = store.clone().into_owned()?;
        self.set_geometry_with_store_hint(geometry, &store)
    }

    /// Set geometry with full linetype processing (for REGEN command)
    pub fn set_geometry_with_linetypes(&mut self, geometry: GeometryData) {
        self.set_geometry_internal(geometry, true);
    }

    /// Internal geometry setter with optional linetype processing
    fn set_geometry_internal(&mut self, geometry: GeometryData, process_linetypes: bool) {
        self.set_geometry_internal_with_spatial_source(geometry, process_linetypes, None)
            .expect("set_geometry_internal without store hint should not fail");
    }

    fn set_geometry_internal_with_spatial_source(
        &mut self,
        geometry: GeometryData,
        process_linetypes: bool,
        spatial_source: Option<&GeometryStore>,
    ) -> Result<(), RkyvGeometryError> {
        // Mark geometry as dirty for event-driven rendering
        self.render_state.invalidate_geometry();

        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();

        // Check if this is the first load (no existing entities)
        let is_first_load = self.geometry.entities.is_empty();

        self.geometry = geometry;

        // Only analyze precision mode on first load to avoid changing world_origin
        // which would cause existing entities to shift position when new entities are added
        if is_first_load {
            self.analyze_geometry_precision();
        }

        // Rebuild spatial index
        #[cfg(target_arch = "wasm32")]
        let t_spatial_start = js_sys::Date::now();
        if let Some(store) = spatial_source {
            self.spatial_index.build_from_geometry_store(store)?;
        } else {
            self.spatial_index
                .build_from_entities(&self.geometry.entities);
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_spatial_end = js_sys::Date::now();
            log::info!(
                "[PERF] Spatial Index Build: {:.2}ms",
                t_spatial_end - t_spatial_start
            );
        }

        // Update batch manager
        #[cfg(target_arch = "wasm32")]
        let t_batch_start = js_sys::Date::now();

        if process_linetypes {
            self.batch_manager
                .update_from_geometry_with_linetypes(&self.geometry);
        } else {
            self.batch_manager.update_from_geometry(&self.geometry);
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_batch_end = js_sys::Date::now();
            log::info!(
                "[PERF] Batch Manager Update: {:.2}ms",
                t_batch_end - t_batch_start
            );
        }

        // Clear incremental renderer cache
        self.incremental_renderer.clear();

        // Update buffers
        #[cfg(target_arch = "wasm32")]
        let t_buffer_start = js_sys::Date::now();
        self.update_buffers();

        #[cfg(target_arch = "wasm32")]
        {
            let t_buffer_end = js_sys::Date::now();
            log::info!(
                "[PERF] Buffer Update: {:.2}ms",
                t_buffer_end - t_buffer_start
            );
            log::info!(
                "[PERF] Total Geometry Set Time: {:.2}ms",
                t_buffer_end - t_start
            );
        }

        Ok(())
    }

    /// Set layer visibility
    pub fn set_layer_visibility(&mut self, layer_name: &str, visible: bool) {
        if let Some(layer) = self.geometry.layers.get_mut(layer_name) {
            layer.visible = visible;
        }
        // Mark layers as dirty for event-driven rendering
        self.render_state.invalidate_layers();
        self.batch_manager.set_layer_visibility(layer_name, visible);
        self.per_layer_buffer_manager
            .set_layer_visibility(layer_name, visible);
        self.update_buffers();
    }

    /// Fast layer visibility update - O(1) operation
    /// Only updates visibility state and indirect draw commands, no buffer rebuild
    /// Use this for interactive layer toggling for best performance
    pub fn set_layer_visibility_fast(&mut self, layer_name: &str, visible: bool) {
        if let Some(layer) = self.geometry.layers.get_mut(layer_name) {
            layer.visible = visible;
        }
        // Mark layers as dirty for event-driven rendering
        self.render_state.invalidate_layers();
        self.batch_manager
            .set_layer_visibility_fast(layer_name, visible);
        self.per_layer_buffer_manager
            .set_layer_visibility(layer_name, visible);
        // Only update buffers if visibility actually changed
        if self.batch_manager.is_visibility_dirty() {
            self.update_buffers();
        }
    }

    /// Toggle layer visibility - fast O(1) operation
    /// Returns the new visibility state, or None if layer not found
    pub fn toggle_layer_visibility(&mut self, layer_name: &str) -> Option<bool> {
        let result = self.batch_manager.toggle_layer_visibility(layer_name);
        if let Some(visible) = result {
            if let Some(layer) = self.geometry.layers.get_mut(layer_name) {
                layer.visible = visible;
            }
            // Mark layers as dirty for event-driven rendering
            self.render_state.invalidate_layers();
            self.per_layer_buffer_manager
                .set_layer_visibility(layer_name, visible);
            self.update_buffers();
        }
        result
    }

    /// Get layer visibility
    pub fn is_layer_visible(&self, layer_name: &str) -> bool {
        self.batch_manager.is_layer_visible(layer_name)
    }

    /// Get current render quality mode
    pub fn render_quality(&self) -> RenderQuality {
        self.render_quality
    }

    /// Set render quality mode
    ///
    /// - `Draft`: Fast mode using LineList (1px lines), best for interactive editing
    /// - `High`: High quality mode using tessellated triangles, accurate lineweights
    pub fn set_render_quality(&mut self, quality: RenderQuality) {
        if self.render_quality != quality {
            self.render_quality = quality;

            // Clear tessellation cache when switching modes
            if quality == RenderQuality::Draft {
                self.tessellation_cache.clear();
            }

            // Update buffers to reflect new quality mode
            self.update_buffers();

            log::info!("[RENDER] Quality mode changed to {:?}", quality);
        }
    }

    pub fn render_theme(&self) -> RenderTheme {
        self.render_theme
    }

    pub fn set_render_theme(&mut self, theme: RenderTheme) {
        if self.render_theme == theme {
            return;
        }

        self.render_theme = theme;
        self.batch_manager
            .rebuild_for_background(theme.background_is_dark(), &self.geometry);
        self.update_buffers();
        self.render_state.invalidate_geometry();
        self.render_state.invalidate_view();
    }

    /// Toggle render quality between Draft and High
    /// Returns the new quality mode
    pub fn toggle_render_quality(&mut self) -> RenderQuality {
        let new_quality = match self.render_quality {
            RenderQuality::Draft => RenderQuality::High,
            RenderQuality::High => RenderQuality::Draft,
        };
        self.set_render_quality(new_quality);
        new_quality
    }

    /// Get tessellation cache statistics
    pub fn tessellation_cache_stats(&self) -> crate::tessellation_cache::TessellationCacheStats {
        self.tessellation_cache.stats()
    }

    /// Invalidate tessellation cache for specific entity
    pub fn invalidate_tessellation(&mut self, entity_id: EntityId) {
        self.tessellation_cache.invalidate(entity_id);
    }

    /// Clear entire tessellation cache
    pub fn clear_tessellation_cache(&mut self) {
        self.tessellation_cache.clear();
    }

    /// Handle layer color change - updates all entities using ByLayer color on this layer
    pub fn on_layer_color_changed(&mut self, layer_name: &str, new_color: crate::Color) {
        // Update the layer color in geometry
        if let Some(layer) = self.geometry.layers.get_mut(layer_name) {
            layer.set_color(new_color);
        }

        // Rebuild batches to update colors for all entities using ByLayer
        self.batch_manager.update_from_geometry(&self.geometry);

        // Update GPU buffers
        self.update_buffers();
    }

    /// Update entity colors in GPU buffers (batch update for performance)
    pub fn update_entity_colors(&mut self) {
        // Rebuild batches with updated colors
        self.batch_manager.update_from_geometry(&self.geometry);

        // Update GPU buffers
        self.update_buffers();
    }

    /// Set view transform for camera controls
    /// Optimized for smooth zoom/pan - only updates view uniform for simple transforms
    pub fn set_view_transform(&mut self, transform: ViewTransform) {
        if self.view_transform.translation == transform.translation
            && self.view_transform.scale == transform.scale
            && self.view_transform.rotation == transform.rotation
        {
            return;
        }

        let zoom_level = transform.scale;
        let old_scale = self.view_transform.scale;
        let scale_changed = zoom_level != old_scale;
        self.view_transform = transform;

        // Mark view as dirty for event-driven rendering
        self.render_state.invalidate_view();

        // Update LOD manager with new zoom level
        self.lod_manager.update_zoom(zoom_level);

        // Update linetype view scale for dynamic dash pattern adjustment
        // This keeps linetype patterns visible at different zoom levels
        self.batch_manager.set_view_scale(zoom_level as f64);

        // CRITICAL: Always update view uniform for smooth rendering
        self.update_view_uniform();

        if scale_changed {
            let zoom_ratio =
                (zoom_level / self.last_rebuild_zoom).max(self.last_rebuild_zoom / zoom_level);
            let needs_tessellation = self.render_quality == RenderQuality::High && zoom_ratio > 1.5;
            let needs_geometry_rebuild =
                self.render_quality != RenderQuality::High && zoom_ratio > 1.1;
            let pending_tessellation = self
                .deferred_rebuild
                .as_ref()
                .is_some_and(|request| request.tessellation_zoom.is_some());

            if self.deferred_rebuild.is_some() {
                // Any scale input restarts the finite stabilization window. If
                // tessellation is already pending, keep its target on the most
                // recent zoom rather than applying an intermediate scale.
                self.schedule_deferred_rebuild(
                    needs_geometry_rebuild || needs_tessellation,
                    (pending_tessellation || needs_tessellation).then_some(zoom_level),
                );
            } else if needs_geometry_rebuild || needs_tessellation {
                self.schedule_deferred_rebuild(true, needs_tessellation.then_some(zoom_level));
            }
        }
        // Individual small zoom changes update only the view uniform. Their
        // cumulative ratio is still measured from the last applied rebuild.
    }

    fn schedule_deferred_rebuild(
        &mut self,
        clear_geometry_cache: bool,
        tessellation_zoom: Option<f32>,
    ) {
        if let Some(request) = &mut self.deferred_rebuild {
            request.reschedule(clear_geometry_cache, tessellation_zoom);
        } else {
            self.deferred_rebuild = Some(DeferredRebuild::new(
                clear_geometry_cache,
                tessellation_zoom,
            ));
        }
    }

    /// Set precision level for geometry processing
    pub fn set_precision(&mut self, precision: crate::Precision) {
        self.geometry_processor.set_precision(precision);
        // Reprocess all geometry with new precision
        self.update_buffers();
    }

    /// Get current precision level
    pub fn precision(&self) -> crate::Precision {
        self.geometry_processor.precision()
    }

    fn now_ms() -> f64 {
        #[cfg(target_arch = "wasm32")]
        {
            web_sys::window()
                .and_then(|w| w.performance())
                .map(|p| p.now())
                .unwrap_or(0.0)
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64() * 1000.0)
                .unwrap_or(0.0)
        }
    }

    fn record_recovery_event(&mut self, action: RenderRecoveryAction) {
        self.render_state.last_recovery_action = action.as_str().to_string();
        self.render_state.last_recovery_at_ms = Self::now_ms();
    }

    fn resolve_backend_profile(&self) -> RenderBackendProfile {
        if self.degradation_state == RendererDegradationState::SafeMode {
            return RenderBackendProfile::Safe;
        }

        if self.degradation_state == RendererDegradationState::GlFallback {
            return RenderBackendProfile::Gl;
        }

        if self.adapter.get_info().backend == wgpu::Backend::Gl {
            RenderBackendProfile::Gl
        } else {
            RenderBackendProfile::WebGpu
        }
    }

    fn resolve_frame_render_mode(&self) -> FrameRenderMode {
        let backend = self.resolve_backend_profile();
        let use_msaa = backend == RenderBackendProfile::WebGpu
            && self.msaa_enabled
            && self.msaa_sample_count > 1;
        let aa_profile = if use_msaa {
            crate::AAModeProfile::Msaa
        } else if backend == RenderBackendProfile::Gl {
            crate::AAModeProfile::PostAa
        } else {
            crate::AAModeProfile::Off
        };

        FrameRenderMode {
            backend,
            aa_profile,
            use_msaa,
            use_render_bundles: backend == RenderBackendProfile::WebGpu && self.use_render_bundles,
            // Overlay pass depends on multi-pass load/store guarantees that are only
            // considered stable in our WebGPU profile.
            selection_overlay_enabled: backend_supports_selection_overlay(backend)
                && self.selection_overlay_enabled,
        }
    }

    fn degrade_state_once(&mut self) {
        self.degradation_state = next_degradation_state(self.degradation_state);
        self.render_state.degraded_mode_active =
            self.degradation_state != RendererDegradationState::WebGpuPrimary;
    }

    fn record_cache_stale_mismatch(&mut self, summary: String) {
        self.render_state.cache_stale_mismatch_events = self
            .render_state
            .cache_stale_mismatch_events
            .wrapping_add(1);
        self.render_state.last_cache_mismatch_summary = summary.clone();
        log::warn!(
            "[CACHE] render.cache_stale_mismatch backend={} state={} detail={}",
            self.resolve_backend_profile().as_str(),
            self.degradation_state.as_str(),
            summary
        );
    }

    fn record_blank_frame_suspect(
        &mut self,
        draw_calls: u64,
        instance_count: u64,
        scene_generation: u64,
        mode: FrameRenderMode,
    ) {
        self.render_state.blank_frame_suspect_events =
            self.render_state.blank_frame_suspect_events.wrapping_add(1);
        log::error!(
            "[RENDER] render.blank_frame_suspect backend={} aa_profile={} draw_calls={} instance_count={} frame_id={} scene_generation={}",
            mode.backend.as_str(),
            mode.aa_profile.as_str(),
            draw_calls,
            instance_count,
            self.render_state.frame_count,
            scene_generation
        );
    }

    fn apply_degraded_render_mode(&mut self) {
        self.degrade_state_once();
        self.use_gpu_driven_rendering = false;
        self.use_persistent_buffers = false;
        self.persistent_line_buffer = None;
        self.persistent_circle_buffer = None;
        self.use_render_bundles = false;
        if let Some(cache) = &mut self.render_bundle_cache {
            cache.clear();
        }
        self.msaa_enabled = false;
        self.msaa_sample_count = 1;
        self.msaa_texture = None;
        self.msaa_texture_view = None;
        // Degraded profiles (GL fallback / safe mode) must keep selection in base
        // pass to avoid overlay-related blank-frame regressions.
        self.selection_overlay_enabled = false;
        self.selection_overlay_line_buffer = None;
        self.selection_overlay_circle_buffer = None;
        self.selection_overlay_triangle_buffer = None;
        self.selection_overlay_line_count = 0;
        self.selection_overlay_circle_count = 0;
        self.selection_overlay_triangle_count = 0;
        self.render_state.invalidate_view();
        log::warn!(
            "[RENDER] degradation state transitioned to {}",
            self.degradation_state.as_str()
        );
    }

    /// Process entity with geometry kernel and return processed geometry
    pub fn process_entity_with_kernel(
        &self,
        entity: &crate::Entity,
        color: [f32; 4],
    ) -> crate::ProcessedGeometry {
        let view_scale = self.view_transform.scale as f64;
        self.geometry_processor
            .process_entity(entity, view_scale, color)
    }

    /// Get geometry processor cache statistics
    pub fn geometry_cache_stats(&self) -> crate::CacheStats {
        self.geometry_processor.cache_stats()
    }

    /// Render the current geometry
    pub fn render(&mut self) -> Result<(), RenderError> {
        let render_start_ms = Self::now_ms();
        let frame_ticket = self.render_state.begin_frame();

        // Apply buffer/tessellation changes before preparing any frame-derived
        // culling or indirect draw state. Rebuilding afterwards can leave those
        // resources one generation behind and present a transient empty frame.
        self.maybe_apply_deferred_rebuild();

        if self.use_gpu_driven_rendering {
            self.update_gpu_culling();
            let aabbs = self.build_aabbs_for_culling();
            if let Some(ref mut culling) = self.gpu_culling_system {
                culling.update_aabbs(&self.queue, &aabbs);
            }
            self.setup_indirect_draw_commands();
        }

        let gpu_visibility_ready =
            self.use_gpu_driven_rendering && self.visibility_bind_group.is_some();
        let frame_mode = self.resolve_frame_render_mode();
        if self.selection_overlay_enabled != frame_mode.selection_overlay_enabled {
            self.selection_overlay_enabled = frame_mode.selection_overlay_enabled;
            self.selection_overlay_dirty = true;
        }

        if !frame_mode.use_render_bundles && self.use_render_bundles {
            // GL/safe profiles must not oscillate bundle mode at runtime.
            self.use_render_bundles = false;
            if let Some(cache) = &mut self.render_bundle_cache {
                cache.clear();
            }
        }
        if !frame_mode.use_msaa && self.msaa_enabled {
            self.msaa_enabled = false;
        }

        // DEBUG: Log render call and ViewTransform
        if cfg!(debug_assertions) {
            static RENDER_COUNT: std::sync::atomic::AtomicU32 =
                std::sync::atomic::AtomicU32::new(0);
            let count = RENDER_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;

            if count % 60 == 1 {
                let matrix = self
                    .view_transform
                    .to_matrix(self.viewport_width as f32, self.viewport_height as f32);
                log::info!(
                    "[RENDER] Frame {}: Scale={:.6}, Trans=({:.2}, {:.2}), Matrix[0]={:.6}, Matrix[12]={:.2}",
                    count,
                    self.view_transform.scale,
                    self.view_transform.translation.x,
                    self.view_transform.translation.y,
                    matrix.col(0).x,
                    matrix.col(3).x
                );
            }
        }

        let output_result = if let Some(injected) = self.maybe_inject_surface_error() {
            log::warn!("[FAULT] Injecting surface error: {:?}", injected);
            Err(injected)
        } else {
            let surface = self
                .surface
                .as_ref()
                .ok_or_else(|| RenderError::Device("Surface not initialized".to_string()))?;
            acquire_surface_texture(surface)
        };

        let output = match output_result {
            Ok(frame) => frame,
            Err(SurfaceAcquireError::Timeout) => {
                // Timeout is recoverable under heavy load; keep dirty and retry next RAF.
                self.render_state.timeout_recoveries += 1;
                self.render_state.consecutive_surface_errors += 1;
                self.record_recovery_event(RenderRecoveryAction::Retry);
                log::warn!("[RENDER] Surface timeout, retry next frame");
                self.render_state.invalidate_view();
                return Ok(());
            }
            Err(SurfaceAcquireError::Lost) => {
                // Surface can be transiently lost during rapid interaction/resize.
                self.render_state.lost_recoveries += 1;
                self.render_state.consecutive_surface_errors += 1;
                self.record_recovery_event(RenderRecoveryAction::RebuildSurface);
                if let (Some(surface), Some(config)) =
                    (self.surface.as_ref(), self.surface_config.as_ref())
                {
                    surface.configure(&self.device, config);
                    self.create_msaa_texture();
                }
                log::warn!("[RENDER] Surface lost, reconfigured surface");
                self.render_state.invalidate_view();
                return Ok(());
            }
            Err(SurfaceAcquireError::Outdated) => {
                self.render_state.outdated_recoveries += 1;
                self.render_state.consecutive_surface_errors += 1;
                self.record_recovery_event(RenderRecoveryAction::RebuildSurface);
                if let (Some(surface), Some(config)) =
                    (self.surface.as_ref(), self.surface_config.as_ref())
                {
                    surface.configure(&self.device, config);
                    self.create_msaa_texture();
                }
                log::warn!("[RENDER] Surface outdated, reconfigured surface");
                self.render_state.invalidate_view();
                return Ok(());
            }
            Err(SurfaceAcquireError::OutOfMemory) => {
                self.render_state.oom_recoveries += 1;
                self.render_state.consecutive_surface_errors += 1;
                if !self.render_state.degraded_mode_active {
                    self.record_recovery_event(RenderRecoveryAction::DegradeMode);
                    log::error!("[RENDER] Surface OOM, switching to degraded mode and retrying");
                    self.apply_degraded_render_mode();
                    return Ok(());
                }

                self.record_recovery_event(RenderRecoveryAction::Abort);
                return Err(RenderError::Wgpu(SurfaceAcquireError::OutOfMemory));
            }
            Err(SurfaceAcquireError::Occluded) => {
                // Minimized/covered windows are not a renderer failure. Wait for
                // the platform to invalidate the view when it becomes visible.
                self.render_state.consecutive_surface_errors = 0;
                return Ok(());
            }
            Err(other) => {
                self.render_state.other_surface_errors += 1;
                self.render_state.consecutive_surface_errors += 1;
                if self.render_state.consecutive_surface_errors <= 5 {
                    self.record_recovery_event(RenderRecoveryAction::Retry);
                    log::warn!(
                        "[RENDER] Surface error {:?}, scheduling retry ({}/5)",
                        other,
                        self.render_state.consecutive_surface_errors
                    );
                    self.render_state.invalidate_view();
                    return Ok(());
                }

                self.record_recovery_event(RenderRecoveryAction::Abort);
                return Err(RenderError::Wgpu(other));
            }
        };
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // Self-heal: if visible drawable layers exist but GPU buffers became empty,
        // rebuild once instead of presenting a persistent black frame.
        if self.buffer_manager.line_instance_count() == 0
            && self.buffer_manager.circle_instance_count() == 0
            && self.buffer_manager.triangle_instance_count() == 0
        {
            let visible_draw_calls: usize = self
                .batch_manager
                .layer_draw_ranges()
                .into_iter()
                .filter(|r| r.visible)
                .map(|r| r.line_count + r.circle_count)
                .sum();
            if visible_draw_calls > 0 {
                log::warn!(
                    "[RENDER] Empty GPU buffers with visible draw calls, forcing buffer rebuild"
                );
                self.update_buffers();
            }
        }

        // CRITICAL: Get actual surface texture size (this is the ground truth)
        let surface_width = output.texture.width();
        let surface_height = output.texture.height();

        // ALWAYS update view uniform before rendering
        // This ensures that any changes to view_transform (e.g. via direct access)
        // are reflected in the GPU buffer.
        self.update_view_uniform();

        // Check if viewport size changed
        let viewport_changed =
            self.viewport_width != surface_width || self.viewport_height != surface_height;

        if viewport_changed {
            log::info!(
                "[RESIZE] Surface size changed: {}x{} -> {}x{}",
                self.viewport_width,
                self.viewport_height,
                surface_width,
                surface_height
            );

            // Sync viewport with actual surface size
            self.viewport_width = surface_width;
            self.viewport_height = surface_height;

            // PERFORMANCE: Disable MSAA during resize for smooth interaction
            // This is the AutoCAD approach - quality during static, performance during interaction
            if frame_mode.backend == RenderBackendProfile::WebGpu && self.msaa_sample_count > 1 {
                log::info!("[RESIZE] Disabling MSAA during resize");
                self.msaa_enabled = false;
                self.resize_frame_count = 0; // Reset frame counter
            }

            // Drop old MSAA textures
            self.msaa_texture = None;
            self.msaa_texture_view = None;

            // Update view uniform with new viewport size
            self.update_view_uniform();
        } else if frame_mode.backend == RenderBackendProfile::WebGpu
            && self.msaa_sample_count > 1
            && !self.msaa_enabled
        {
            // Re-enable MSAA after resize has been stable for ~12 frames (200ms at 60fps)
            self.resize_frame_count += 1;
            if self.resize_frame_count > 12 {
                log::info!(
                    "[MSAA] Re-enabling MSAA after {} stable frames (backend={}, aa_profile={})",
                    self.resize_frame_count,
                    frame_mode.backend.as_str(),
                    frame_mode.aa_profile.as_str()
                );
                self.msaa_enabled = true;
                // CRITICAL FIX: Recreate MSAA texture when re-enabling
                self.create_msaa_texture();
            }
        }

        // Create or verify MSAA texture (only if enabled)
        if frame_mode.use_msaa && self.msaa_sample_count > 1 {
            // Check if we need to create MSAA texture
            let needs_create = if let Some(msaa_tex) = &self.msaa_texture {
                // Double-check size matches (should always match after viewport_changed check)
                msaa_tex.width() != surface_width || msaa_tex.height() != surface_height
            } else {
                true // Doesn't exist
            };

            if needs_create {
                log::info!(
                    "Creating MSAA texture: {}x{}",
                    surface_width,
                    surface_height
                );

                let size = wgpu::Extent3d {
                    width: surface_width,
                    height: surface_height,
                    depth_or_array_layers: 1,
                };

                let msaa_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("MSAA Texture"),
                    size,
                    mip_level_count: 1,
                    sample_count: self.msaa_sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.surface_config.as_ref().unwrap().format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });

                let msaa_view = msaa_texture.create_view(&wgpu::TextureViewDescriptor::default());
                self.msaa_texture = Some(msaa_texture);
                self.msaa_texture_view = Some(msaa_view);
            }
        }

        // Final verification before render pass
        if frame_mode.use_msaa && self.msaa_sample_count > 1 {
            if let Some(msaa_tex) = &self.msaa_texture {
                if msaa_tex.width() != surface_width || msaa_tex.height() != surface_height {
                    log::error!(
                        "CRITICAL: MSAA size mismatch! MSAA={}x{}, Surface={}x{}",
                        msaa_tex.width(),
                        msaa_tex.height(),
                        surface_width,
                        surface_height
                    );
                }
            }
        }

        if self.selection_overlay_dirty {
            log::warn!(
                "[SEL-DIAG] render: overlay_dirty=true, overlay_enabled={}, sel_count={}",
                self.selection_overlay_enabled,
                self.highlighted_entities.len(),
            );
            self.rebuild_selection_overlay_buffers();
        }

        // Log buffer state when selection is active (warn level for WASM visibility)
        if !self.selection_mask.is_empty() {
            log::warn!(
                "[SEL-DIAG] render: lines={}, circles={}, tris={}, use_bundles={}, msaa={}",
                self.buffer_manager.line_instance_count(),
                self.buffer_manager.circle_instance_count(),
                self.buffer_manager.triangle_instance_count(),
                frame_mode.use_render_bundles,
                frame_mode.use_msaa,
            );
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });
        let mut draw_calls: u64 = 0;

        if let Some(gpu_timing) = &mut self.gpu_timing_context {
            gpu_timing.begin_frame(&mut encoder);
        }

        {
            // Setup render pass with intelligent MSAA switching
            let (color_view, resolve_target) = if frame_mode.use_msaa && self.msaa_sample_count > 1
            {
                if let Some(ref msaa_view) = self.msaa_texture_view {
                    // Verify MSAA texture size one more time
                    if let Some(msaa_tex) = &self.msaa_texture {
                        if msaa_tex.width() == surface_width && msaa_tex.height() == surface_height
                        {
                            // MSAA enabled: render to MSAA texture, resolve to surface
                            (msaa_view, Some(&view))
                        } else {
                            log::warn!(
                                "[MSAA] Size mismatch detected! MSAA={}x{}, Surface={}x{}, falling back to no-MSAA",
                                msaa_tex.width(),
                                msaa_tex.height(),
                                surface_width,
                                surface_height
                            );
                            // Fallback: render directly to surface
                            (&view, None)
                        }
                    } else {
                        (&view, None)
                    }
                } else {
                    // Fallback: render directly to surface
                    (&view, None)
                }
            } else {
                // MSAA disabled (during resize or explicitly): render directly to surface
                (&view, None)
            };

            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.render_theme.clear_color()),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });

            // Select correct pipeline based on MSAA usage
            let use_msaa = resolve_target.is_some();
            let line_pipeline = if gpu_visibility_ready {
                if use_msaa {
                    self.line_pipeline_msaa_gpu.clone()
                } else {
                    self.line_pipeline_no_msaa_gpu.clone()
                }
            } else if use_msaa {
                self.line_pipeline_msaa.clone()
            } else {
                self.line_pipeline_no_msaa.clone()
            };
            let circle_pipeline = if gpu_visibility_ready {
                if use_msaa {
                    self.circle_pipeline_msaa_gpu.clone()
                } else {
                    self.circle_pipeline_no_msaa_gpu.clone()
                }
            } else if use_msaa {
                self.circle_pipeline_msaa.clone()
            } else {
                self.circle_pipeline_no_msaa.clone()
            };

            // DEBUG: Log pipeline status
            static LOGGED_PIPELINE: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !LOGGED_PIPELINE.swap(true, std::sync::atomic::Ordering::Relaxed) {
                log::info!(
                    "[RENDER] Pipelines: line_msaa={}, line_no_msaa={}, circle_msaa={}, circle_no_msaa={}, use_msaa={}",
                    self.line_pipeline_msaa.is_some(),
                    self.line_pipeline_no_msaa.is_some(),
                    self.circle_pipeline_msaa.is_some(),
                    self.circle_pipeline_no_msaa.is_some(),
                    use_msaa
                );
            }

            let line_count = self.buffer_manager.line_instance_count();
            let circle_count = self.buffer_manager.circle_instance_count();

            let quad_vertex_buffer = self.buffer_manager.quad_vertex_buffer().cloned();
            let quad_index_buffer = self.buffer_manager.quad_index_buffer().cloned();
            let bind_group = self.view_bind_group.clone();

            let line_instance_buffer = if self.use_persistent_buffers {
                self.persistent_line_buffer()
                    .cloned()
                    .or_else(|| self.buffer_manager.line_instance_buffer().cloned())
            } else {
                self.buffer_manager.line_instance_buffer().cloned()
            };
            let circle_instance_buffer = if self.use_persistent_buffers {
                self.persistent_circle_buffer()
                    .cloned()
                    .or_else(|| self.buffer_manager.circle_instance_buffer().cloned())
            } else {
                self.buffer_manager.circle_instance_buffer().cloned()
            };

            let layer_ranges = if frame_mode.use_render_bundles {
                Some(self.batch_manager.layer_draw_ranges())
            } else {
                None
            };
            let layer_versions = layer_ranges.as_ref().map(|ranges| {
                let mut versions = std::collections::HashMap::new();
                for range in ranges {
                    versions.insert(
                        range.layer_name.clone(),
                        self.layer_version_tracker.get(&range.layer_name),
                    );
                }
                versions
            });

            let mut used_bundles = false;
            if frame_mode.use_render_bundles {
                let mut bundle_cache = self.render_bundle_cache.take();
                let surface_format = self.surface_config.as_ref().map(|config| config.format);
                let visibility_bind_group = if gpu_visibility_ready {
                    self.visibility_bind_group.clone()
                } else {
                    None
                };
                if let (
                    Some(cache),
                    Some(bind_group),
                    Some(quad_vertex_buffer),
                    Some(quad_index_buffer),
                    Some(surface_format),
                ) = (
                    bundle_cache.as_mut(),
                    bind_group.as_ref(),
                    quad_vertex_buffer.as_ref(),
                    quad_index_buffer.as_ref(),
                    surface_format,
                ) {
                    used_bundles = true;
                    let sample_count = if use_msaa { self.msaa_sample_count } else { 1 };
                    cache.set_sample_count(sample_count);
                    let visibility_bind_group_ref = visibility_bind_group.as_ref();
                    let buffer_generation = self.buffer_manager.combined_generation();
                    let aa_profile = frame_mode.aa_profile;

                    let layer_ranges = layer_ranges.unwrap_or_default();
                    let layer_versions = layer_versions.unwrap_or_default();
                    for range in layer_ranges {
                        if !range.visible {
                            continue;
                        }

                        if range.line_count > 0 {
                            if let (Some(pipeline), Some(line_buffer)) =
                                (line_pipeline.as_ref(), line_instance_buffer.as_ref())
                            {
                                let key = format!("{}::line", range.layer_name);
                                let version =
                                    layer_versions.get(&range.layer_name).copied().unwrap_or(0);
                                let instance_start = range.line_offset as u32;
                                let instance_count = range.line_count as u32;
                                let stale_entry = cache.has_entry_with_range(
                                    &key,
                                    version,
                                    instance_start,
                                    instance_count,
                                ) && !cache.is_valid_with_range(
                                    &key,
                                    version,
                                    instance_start,
                                    instance_count,
                                    buffer_generation,
                                    aa_profile,
                                );
                                if stale_entry {
                                    self.record_cache_stale_mismatch(format!(
                                        "cache_key_hash={:016x} bundle_generation={} range={}..{} buffer_generation={} aa_profile={}",
                                        hash_cache_key(&key),
                                        version,
                                        instance_start,
                                        instance_start.saturating_add(instance_count),
                                        buffer_generation,
                                        aa_profile.as_str()
                                    ));
                                }
                                if !cache.is_valid_with_range(
                                    &key,
                                    version,
                                    instance_start,
                                    instance_count,
                                    buffer_generation,
                                    aa_profile,
                                ) {
                                    let bundle = self.build_line_bundle(
                                        &self.device,
                                        surface_format,
                                        sample_count,
                                        &range.layer_name,
                                        pipeline,
                                        bind_group,
                                        visibility_bind_group_ref,
                                        quad_vertex_buffer,
                                        quad_index_buffer,
                                        line_buffer,
                                        instance_start,
                                        instance_count,
                                    );
                                    cache.insert_bundle(
                                        key.clone(),
                                        version,
                                        instance_start,
                                        instance_count,
                                        buffer_generation,
                                        aa_profile,
                                        bundle,
                                    );
                                }
                                if let Some(bundle) = cache.get_with_range(
                                    &key,
                                    version,
                                    instance_start,
                                    instance_count,
                                    buffer_generation,
                                    aa_profile,
                                ) {
                                    render_pass.execute_bundles(std::iter::once(bundle));
                                    draw_calls += 1;
                                }
                            }
                        }

                        if range.circle_count > 0 {
                            if let (Some(pipeline), Some(circle_buffer)) =
                                (circle_pipeline.as_ref(), circle_instance_buffer.as_ref())
                            {
                                let key = format!("{}::circle", range.layer_name);
                                let version =
                                    layer_versions.get(&range.layer_name).copied().unwrap_or(0);
                                let instance_start = range.circle_offset as u32;
                                let instance_count = range.circle_count as u32;
                                let stale_entry = cache.has_entry_with_range(
                                    &key,
                                    version,
                                    instance_start,
                                    instance_count,
                                ) && !cache.is_valid_with_range(
                                    &key,
                                    version,
                                    instance_start,
                                    instance_count,
                                    buffer_generation,
                                    aa_profile,
                                );
                                if stale_entry {
                                    self.record_cache_stale_mismatch(format!(
                                        "cache_key_hash={:016x} bundle_generation={} range={}..{} buffer_generation={} aa_profile={}",
                                        hash_cache_key(&key),
                                        version,
                                        instance_start,
                                        instance_start.saturating_add(instance_count),
                                        buffer_generation,
                                        aa_profile.as_str()
                                    ));
                                }
                                if !cache.is_valid_with_range(
                                    &key,
                                    version,
                                    instance_start,
                                    instance_count,
                                    buffer_generation,
                                    aa_profile,
                                ) {
                                    let bundle = self.build_circle_bundle(
                                        &self.device,
                                        surface_format,
                                        sample_count,
                                        &range.layer_name,
                                        pipeline,
                                        bind_group,
                                        visibility_bind_group_ref,
                                        quad_vertex_buffer,
                                        quad_index_buffer,
                                        circle_buffer,
                                        instance_start,
                                        instance_count,
                                    );
                                    cache.insert_bundle(
                                        key.clone(),
                                        version,
                                        instance_start,
                                        instance_count,
                                        buffer_generation,
                                        aa_profile,
                                        bundle,
                                    );
                                }
                                if let Some(bundle) = cache.get_with_range(
                                    &key,
                                    version,
                                    instance_start,
                                    instance_count,
                                    buffer_generation,
                                    aa_profile,
                                ) {
                                    render_pass.execute_bundles(std::iter::once(bundle));
                                    draw_calls += 1;
                                }
                            }
                        }
                    }
                }
                self.render_bundle_cache = bundle_cache;
            }

            if used_bundles {
                // Skip direct draws when bundles are used.
                if !self.selection_mask.is_empty() {
                    let cache_size = self
                        .render_bundle_cache
                        .as_ref()
                        .map(|c| c.len())
                        .unwrap_or(0);
                    log::warn!(
                        "[SEL-DIAG] render: used_bundles=true, cache_size={}, sample_count={}",
                        cache_size,
                        if use_msaa { self.msaa_sample_count } else { 1 },
                    );
                }
            } else {
                if !self.selection_mask.is_empty() {
                    log::warn!(
                        "[SEL-DIAG] render: used_bundles=false, drawing lines={}, circles={}",
                        line_count,
                        circle_count,
                    );
                }
                if let (
                    Some(pipeline),
                    Some(quad_vertex_buffer),
                    Some(quad_index_buffer),
                    Some(line_instance_buffer),
                ) = (
                    line_pipeline.as_ref(),
                    quad_vertex_buffer.as_ref(),
                    quad_index_buffer.as_ref(),
                    line_instance_buffer.as_ref(),
                ) {
                    if line_count > 0 {
                        // DEBUG: Log first draw call
                        static LOGGED_DRAW: std::sync::atomic::AtomicBool =
                            std::sync::atomic::AtomicBool::new(false);
                        if !LOGGED_DRAW.swap(true, std::sync::atomic::Ordering::Relaxed) {
                            log::info!("[RENDER] Drawing {} lines", line_count);
                        }

                        render_pass.set_pipeline(pipeline);
                        if let Some(bind_group) = &bind_group {
                            render_pass.set_bind_group(0, bind_group, &[]);
                        }
                        if gpu_visibility_ready {
                            if let Some(visibility_bind_group) = &self.visibility_bind_group {
                                render_pass.set_bind_group(1, visibility_bind_group, &[]);
                            }
                        }
                        render_pass.set_vertex_buffer(0, quad_vertex_buffer.slice(..));
                        render_pass.set_vertex_buffer(1, line_instance_buffer.slice(..));
                        render_pass.set_index_buffer(
                            quad_index_buffer.slice(..),
                            wgpu::IndexFormat::Uint16,
                        );
                        if self.use_gpu_driven_rendering {
                            if let Some(indirect) = self.indirect_draw_system.as_ref() {
                                render_pass.draw_indexed_indirect(indirect.indirect_buffer(), 0);
                            } else {
                                render_pass.draw_indexed(0..6, 0, 0..line_count as u32);
                            }
                        } else {
                            render_pass.draw_indexed(0..6, 0, 0..line_count as u32);
                        }
                        draw_calls += 1;
                    }
                } else {
                    // DEBUG: Log why we're not rendering
                    static LOGGED_NO_RENDER: std::sync::atomic::AtomicBool =
                        std::sync::atomic::AtomicBool::new(false);
                    if !LOGGED_NO_RENDER.load(std::sync::atomic::Ordering::Relaxed)
                        && line_count > 0
                    {
                        log::error!(
                            "[RENDER] Cannot render {} lines! pipeline={}, quad_vb={}, quad_ib={}, line_ib={}",
                            line_count,
                            line_pipeline.is_some(),
                            quad_vertex_buffer.is_some(),
                            quad_index_buffer.is_some(),
                            line_instance_buffer.is_some()
                        );
                        LOGGED_NO_RENDER.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                }

                if let (
                    Some(pipeline),
                    Some(quad_vertex_buffer),
                    Some(quad_index_buffer),
                    Some(circle_instance_buffer),
                ) = (
                    circle_pipeline.as_ref(),
                    quad_vertex_buffer.as_ref(),
                    quad_index_buffer.as_ref(),
                    circle_instance_buffer.as_ref(),
                ) {
                    if circle_count > 0 {
                        render_pass.set_pipeline(pipeline);
                        if let Some(bind_group) = &bind_group {
                            render_pass.set_bind_group(0, bind_group, &[]);
                        }
                        if gpu_visibility_ready {
                            if let Some(visibility_bind_group) = &self.visibility_bind_group {
                                render_pass.set_bind_group(1, visibility_bind_group, &[]);
                            }
                        }
                        render_pass.set_vertex_buffer(0, quad_vertex_buffer.slice(..));
                        render_pass.set_vertex_buffer(1, circle_instance_buffer.slice(..));
                        render_pass.set_index_buffer(
                            quad_index_buffer.slice(..),
                            wgpu::IndexFormat::Uint16,
                        );
                        if self.use_gpu_driven_rendering {
                            if let Some(indirect) = self.indirect_draw_system.as_ref() {
                                let offset = indirect.buffer_offset(1);
                                render_pass
                                    .draw_indexed_indirect(indirect.indirect_buffer(), offset);
                            } else {
                                render_pass.draw_indexed(0..6, 0, 0..circle_count as u32);
                            }
                        } else {
                            render_pass.draw_indexed(0..6, 0, 0..circle_count as u32);
                        }
                        draw_calls += 1;
                    }
                }
            }

            // Render filled triangles (hatches, arrows)
            let triangle_pipeline = if use_msaa {
                &self.triangle_pipeline_msaa
            } else {
                &self.triangle_pipeline_no_msaa
            };

            if let Some(pipeline) = triangle_pipeline {
                if let Some(triangle_instance_buffer) =
                    self.buffer_manager.triangle_instance_buffer()
                {
                    let triangle_count = self.buffer_manager.triangle_instance_count();
                    if triangle_count > 0 {
                        // DEBUG: Log first triangle draw
                        static LOGGED_TRI_DRAW: std::sync::atomic::AtomicBool =
                            std::sync::atomic::AtomicBool::new(false);
                        if !LOGGED_TRI_DRAW.swap(true, std::sync::atomic::Ordering::Relaxed) {
                            log::info!(
                                "[RENDER] Drawing {} triangles (hatches/arrows)",
                                triangle_count
                            );
                        }

                        render_pass.set_pipeline(pipeline);
                        if let Some(bind_group) = &self.view_bind_group {
                            render_pass.set_bind_group(0, bind_group, &[]);
                        }
                        render_pass.set_vertex_buffer(0, triangle_instance_buffer.slice(..));
                        // Each triangle instance draws 3 vertices
                        render_pass.draw(0..3, 0..triangle_count as u32);
                        draw_calls += 1;
                    }
                }
            }
        }

        if let Some(gpu_timing) = &mut self.gpu_timing_context {
            gpu_timing.mark_base_pass_end(&mut encoder);
        }

        // Dedicated overlay stage: selection/preselection highlights.
        // This avoids rewriting base geometry buffers on every selection change.
        draw_calls += self.draw_selection_overlay_pass(&mut encoder, &view, frame_mode.use_msaa);

        if let Some(gpu_timing) = &mut self.gpu_timing_context {
            gpu_timing.mark_overlay_pass_end(&mut encoder);
        }

        let base_instance_count = self.buffer_manager.line_instance_count() as u64
            + self.buffer_manager.circle_instance_count() as u64
            + self.buffer_manager.triangle_instance_count() as u64;
        if base_instance_count > 0 && draw_calls == 0 {
            self.record_blank_frame_suspect(
                draw_calls,
                base_instance_count,
                self.buffer_manager.combined_generation(),
                frame_mode,
            );
            self.use_render_bundles = false;
            if let Some(cache) = &mut self.render_bundle_cache {
                cache.clear();
            }
            self.render_state.invalidate_view();
        }

        // Cull and render text
        // Calculate the visible bounds for culling before borrowing text_renderer
        let view_bounds = self.calculate_culling_bounds();
        let mut text_cull_bounds = view_bounds;
        let scale = self.view_transform.scale.abs().max(1.0e-5);
        let world_padding = (TEXT_CULL_SCREEN_PADDING_PX / scale) as f64;
        text_cull_bounds.min.x -= world_padding;
        text_cull_bounds.min.y -= world_padding;
        text_cull_bounds.max.x += world_padding;
        text_cull_bounds.max.y += world_padding;

        // Cull only text entities for per-frame text rendering.
        // Lines/circles are handled by GPU clipping and buffer updates.
        self.batch_manager
            .cull_texts_to_bounds_into(&text_cull_bounds, &mut self.text_cull_buffer);
        self.apply_text_selection_highlights();
        let (selected_text_ids, dimension_text_ids) =
            self.build_text_priority_sets(&self.text_cull_buffer);

        let text_outcome = self.text_renderer.as_mut().map(|text_renderer| {
            text_renderer.render(
                &self.device,
                &self.queue,
                &mut encoder,
                &view,
                surface_width,
                surface_height,
                &self.text_cull_buffer,
                &self.view_transform,
                self.deferred_rebuild.is_some(),
                &selected_text_ids,
                &dimension_text_ids,
            )
        });
        if let Some(outcome) = text_outcome {
            let rebuild_text_gpu = self.render_state.record_text_frame(&outcome);
            if outcome.requires_retry() {
                log::warn!(
                    "[TEXT] Frame requires retry: status={}, encoded={}/{}, reason={}",
                    outcome.status.as_str(),
                    outcome.encoded_text_count,
                    outcome.candidate_text_count,
                    outcome.reason.as_deref().unwrap_or("none")
                );
            }
            if rebuild_text_gpu {
                if let Some(text_renderer) = self.text_renderer.as_mut() {
                    text_renderer.rebuild_gpu_resources(&self.device, &self.queue);
                }
                self.render_state.record_text_gpu_rebuild();
                self.render_state.invalidate_view();
                log::warn!(
                    "[TEXT] Rebuilt glyph GPU resources after repeated recoverable failures"
                );
            }
        }

        if let Some(gpu_timing) = &mut self.gpu_timing_context {
            gpu_timing.mark_text_pass_end(&mut encoder);
            gpu_timing.end_frame(&mut encoder);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        let _ = self.device.poll(wgpu::PollType::Poll);

        if let Some(gpu_timing) = &self.gpu_timing_context {
            if let Some(snapshot) = gpu_timing.latest_gpu_timing() {
                self.render_state.last_gpu_time_ms = Some(snapshot.frame_ms);
                self.render_state.last_gpu_base_ms = Some(snapshot.base_ms);
                self.render_state.last_gpu_overlay_ms = Some(snapshot.overlay_ms);
                self.render_state.last_gpu_text_ms = Some(snapshot.text_ms);
            } else {
                self.render_state.last_gpu_time_ms = None;
                self.render_state.last_gpu_base_ms = None;
                self.render_state.last_gpu_overlay_ms = None;
                self.render_state.last_gpu_text_ms = None;
            }
        } else {
            self.render_state.last_gpu_time_ms = None;
            self.render_state.last_gpu_base_ms = None;
            self.render_state.last_gpu_overlay_ms = None;
            self.render_state.last_gpu_text_ms = None;
        }

        output.present();

        // Consume only work that existed when this frame started. Recovery or
        // invalidation requests raised during rendering must survive for RAF.
        self.render_state.finish_frame(frame_ticket);
        self.render_state.last_render_time = Self::now_ms() - render_start_ms;

        Ok(())
    }

    /// Apply deferred buffer rebuild after zoom stabilizes
    fn maybe_apply_deferred_rebuild(&mut self) {
        let Some(request) = self.deferred_rebuild.as_mut() else {
            return;
        };

        if request.wait_for_stability() {
            return;
        }

        let request = self
            .deferred_rebuild
            .take()
            .expect("deferred rebuild must exist after stability check");

        if request.clear_geometry_cache {
            self.geometry_processor.clear_cache();
        }

        if let Some(tessellation_zoom) = request.tessellation_zoom {
            self.tessellation_cache.clear();
            log::info!(
                "[RENDER] Deferred re-tessellation at zoom {:.2}",
                tessellation_zoom
            );
        }

        self.update_buffers();
        self.last_rebuild_zoom = self.view_transform.scale;

        // Buffer recreation and its first draw share this submission. WebGL
        // implementations can occasionally fail to retain that presentation
        // even though draw encoding succeeded. Request exactly one follow-up
        // frame so the on-demand scheduler presents the settled buffers without
        // requiring a pointer event to wake it.
        self.render_state.invalidate_view();
    }

    /// Create render pipelines for different geometry types
    /// Creates dual pipelines (MSAA + non-MSAA) for maximum performance
    fn create_render_pipelines(&mut self) -> Result<(), RenderError> {
        // Shader modules (shared between MSAA and non-MSAA pipelines)
        let line_shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Line Shader"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(include_str!(
                    "shaders/line.wgsl"
                ))),
            });

        let line_shader_gpu = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Line Shader GPU"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(include_str!(
                    "shaders/line_gpu.wgsl"
                ))),
            });

        let circle_shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Circle Shader"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(include_str!(
                    "shaders/circle.wgsl"
                ))),
            });

        let circle_shader_gpu = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Circle Shader GPU"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(include_str!(
                    "shaders/circle_gpu.wgsl"
                ))),
            });

        let supports_vertex_storage = Self::adapter_supports_vertex_storage(&self.adapter);
        if !supports_vertex_storage {
            // Keep standard pipelines available; GPU-driven path requires vertex-stage storage.
            self.use_gpu_driven_rendering = false;
            self.visibility_bind_group = None;
            log::warn!(
                "Skipping GPU-driven pipelines: adapter {:?} lacks DownlevelFlags::VERTEX_STORAGE",
                self.adapter.get_info().backend
            );
        }

        // Create line pipeline layout (shared)
        let line_pipeline_layout =
            self.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Line Pipeline Layout"),
                    bind_group_layouts: &[Some(&self.view_bind_group_layout)],
                    immediate_size: 0,
                });

        let line_pipeline_layout_gpu = if supports_vertex_storage {
            Some(
                self.device
                    .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("Line Pipeline Layout GPU"),
                        bind_group_layouts: &[
                            Some(&self.view_bind_group_layout),
                            Some(&self.visibility_bind_group_layout),
                        ],
                        immediate_size: 0,
                    }),
            )
        } else {
            None
        };

        // Create MSAA line pipeline
        self.line_pipeline_msaa = Some(self.device.create_render_pipeline(
            &wgpu::RenderPipelineDescriptor {
                label: Some("Line Pipeline MSAA"),
                layout: Some(&line_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &line_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[QuadVertex::desc(), LineInstance::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &line_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.surface_config.as_ref().unwrap().format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: self.msaa_sample_count,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            },
        ));

        // Create non-MSAA line pipeline
        self.line_pipeline_no_msaa = Some(self.device.create_render_pipeline(
            &wgpu::RenderPipelineDescriptor {
                label: Some("Line Pipeline No-MSAA"),
                layout: Some(&line_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &line_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[QuadVertex::desc(), LineInstance::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &line_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.surface_config.as_ref().unwrap().format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: 1, // No MSAA
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            },
        ));

        if let Some(line_pipeline_layout_gpu) = line_pipeline_layout_gpu.as_ref() {
            // Create MSAA line pipeline (GPU-driven)
            self.line_pipeline_msaa_gpu = Some(self.device.create_render_pipeline(
                &wgpu::RenderPipelineDescriptor {
                    label: Some("Line Pipeline MSAA GPU"),
                    layout: Some(line_pipeline_layout_gpu),
                    vertex: wgpu::VertexState {
                        module: &line_shader_gpu,
                        entry_point: Some("vs_main"),
                        buffers: &[QuadVertex::desc(), LineInstance::desc()],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &line_shader_gpu,
                        entry_point: Some("fs_main"),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: self.surface_config.as_ref().unwrap().format,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        strip_index_format: None,
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: None,
                        polygon_mode: wgpu::PolygonMode::Fill,
                        unclipped_depth: false,
                        conservative: false,
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState {
                        count: self.msaa_sample_count,
                        mask: !0,
                        alpha_to_coverage_enabled: false,
                    },
                    multiview_mask: None,
                    cache: None,
                },
            ));

            // Create non-MSAA line pipeline (GPU-driven)
            self.line_pipeline_no_msaa_gpu = Some(self.device.create_render_pipeline(
                &wgpu::RenderPipelineDescriptor {
                    label: Some("Line Pipeline No-MSAA GPU"),
                    layout: Some(line_pipeline_layout_gpu),
                    vertex: wgpu::VertexState {
                        module: &line_shader_gpu,
                        entry_point: Some("vs_main"),
                        buffers: &[QuadVertex::desc(), LineInstance::desc()],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &line_shader_gpu,
                        entry_point: Some("fs_main"),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: self.surface_config.as_ref().unwrap().format,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        strip_index_format: None,
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: None,
                        polygon_mode: wgpu::PolygonMode::Fill,
                        unclipped_depth: false,
                        conservative: false,
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState {
                        count: 1,
                        mask: !0,
                        alpha_to_coverage_enabled: false,
                    },
                    multiview_mask: None,
                    cache: None,
                },
            ));
        } else {
            self.line_pipeline_msaa_gpu = None;
            self.line_pipeline_no_msaa_gpu = None;
        }

        // Create circle pipeline layout (shared)
        let circle_pipeline_layout =
            self.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Circle Pipeline Layout"),
                    bind_group_layouts: &[Some(&self.view_bind_group_layout)],
                    immediate_size: 0,
                });

        let circle_pipeline_layout_gpu = if supports_vertex_storage {
            Some(
                self.device
                    .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("Circle Pipeline Layout GPU"),
                        bind_group_layouts: &[
                            Some(&self.view_bind_group_layout),
                            Some(&self.visibility_bind_group_layout),
                        ],
                        immediate_size: 0,
                    }),
            )
        } else {
            None
        };

        // Create MSAA circle pipeline
        self.circle_pipeline_msaa = Some(self.device.create_render_pipeline(
            &wgpu::RenderPipelineDescriptor {
                label: Some("Circle Pipeline MSAA"),
                layout: Some(&circle_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &circle_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[QuadVertex::desc(), CircleInstance::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &circle_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.surface_config.as_ref().unwrap().format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: self.msaa_sample_count,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            },
        ));

        // Create non-MSAA circle pipeline
        self.circle_pipeline_no_msaa = Some(self.device.create_render_pipeline(
            &wgpu::RenderPipelineDescriptor {
                label: Some("Circle Pipeline No-MSAA"),
                layout: Some(&circle_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &circle_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[QuadVertex::desc(), CircleInstance::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &circle_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.surface_config.as_ref().unwrap().format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: 1, // No MSAA
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            },
        ));

        if let Some(circle_pipeline_layout_gpu) = circle_pipeline_layout_gpu.as_ref() {
            // Create MSAA circle pipeline (GPU-driven)
            self.circle_pipeline_msaa_gpu = Some(self.device.create_render_pipeline(
                &wgpu::RenderPipelineDescriptor {
                    label: Some("Circle Pipeline MSAA GPU"),
                    layout: Some(circle_pipeline_layout_gpu),
                    vertex: wgpu::VertexState {
                        module: &circle_shader_gpu,
                        entry_point: Some("vs_main"),
                        buffers: &[QuadVertex::desc(), CircleInstance::desc()],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &circle_shader_gpu,
                        entry_point: Some("fs_main"),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: self.surface_config.as_ref().unwrap().format,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        strip_index_format: None,
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: None,
                        polygon_mode: wgpu::PolygonMode::Fill,
                        unclipped_depth: false,
                        conservative: false,
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState {
                        count: self.msaa_sample_count,
                        mask: !0,
                        alpha_to_coverage_enabled: false,
                    },
                    multiview_mask: None,
                    cache: None,
                },
            ));

            // Create non-MSAA circle pipeline (GPU-driven)
            self.circle_pipeline_no_msaa_gpu = Some(self.device.create_render_pipeline(
                &wgpu::RenderPipelineDescriptor {
                    label: Some("Circle Pipeline No-MSAA GPU"),
                    layout: Some(circle_pipeline_layout_gpu),
                    vertex: wgpu::VertexState {
                        module: &circle_shader_gpu,
                        entry_point: Some("vs_main"),
                        buffers: &[QuadVertex::desc(), CircleInstance::desc()],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &circle_shader_gpu,
                        entry_point: Some("fs_main"),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: self.surface_config.as_ref().unwrap().format,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        strip_index_format: None,
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: None,
                        polygon_mode: wgpu::PolygonMode::Fill,
                        unclipped_depth: false,
                        conservative: false,
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState {
                        count: 1,
                        mask: !0,
                        alpha_to_coverage_enabled: false,
                    },
                    multiview_mask: None,
                    cache: None,
                },
            ));
        } else {
            self.circle_pipeline_msaa_gpu = None;
            self.circle_pipeline_no_msaa_gpu = None;
        }

        // Create tessellated line shader for high-quality rendering
        let tessellated_line_shader =
            self.device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("Tessellated Line Shader"),
                    source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(include_str!(
                        "shaders/tessellated_line.wgsl"
                    ))),
                });

        // Create tessellated line pipeline layout (shared with line pipeline)
        let tessellated_line_pipeline_layout =
            self.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Tessellated Line Pipeline Layout"),
                    bind_group_layouts: &[Some(&self.view_bind_group_layout)],
                    immediate_size: 0,
                });

        // Create MSAA tessellated line pipeline
        self.tessellated_line_pipeline_msaa = Some(self.device.create_render_pipeline(
            &wgpu::RenderPipelineDescriptor {
                label: Some("Tessellated Line Pipeline MSAA"),
                layout: Some(&tessellated_line_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &tessellated_line_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[crate::vertex::TessellatedLineVertex::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &tessellated_line_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.surface_config.as_ref().unwrap().format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: self.msaa_sample_count,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            },
        ));

        // Create non-MSAA tessellated line pipeline
        self.tessellated_line_pipeline_no_msaa = Some(self.device.create_render_pipeline(
            &wgpu::RenderPipelineDescriptor {
                label: Some("Tessellated Line Pipeline No-MSAA"),
                layout: Some(&tessellated_line_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &tessellated_line_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[crate::vertex::TessellatedLineVertex::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &tessellated_line_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.surface_config.as_ref().unwrap().format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: 1, // No MSAA
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            },
        ));

        // Create triangle shader for filled geometry (hatches, arrows)
        let triangle_shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Triangle Shader"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(include_str!(
                    "shaders/triangle.wgsl"
                ))),
            });

        // Create triangle pipeline layout
        let triangle_pipeline_layout =
            self.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Triangle Pipeline Layout"),
                    bind_group_layouts: &[Some(&self.view_bind_group_layout)],
                    immediate_size: 0,
                });

        // Create MSAA triangle pipeline
        self.triangle_pipeline_msaa = Some(self.device.create_render_pipeline(
            &wgpu::RenderPipelineDescriptor {
                label: Some("Triangle Pipeline MSAA"),
                layout: Some(&triangle_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &triangle_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[crate::vertex::TriangleInstance::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &triangle_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.surface_config.as_ref().unwrap().format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: self.msaa_sample_count,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            },
        ));

        // Create non-MSAA triangle pipeline
        self.triangle_pipeline_no_msaa = Some(self.device.create_render_pipeline(
            &wgpu::RenderPipelineDescriptor {
                label: Some("Triangle Pipeline No-MSAA"),
                layout: Some(&triangle_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &triangle_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[crate::vertex::TriangleInstance::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &triangle_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.surface_config.as_ref().unwrap().format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: 1, // No MSAA
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            },
        ));

        Ok(())
    }
    fn create_view_bind_group(&mut self) {
        self.view_bind_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &self.view_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.view_uniform_buffer.as_entire_binding(),
            }],
            label: Some("view_bind_group"),
        }));
    }

    fn build_view_uniform_data(
        view_transform: &ViewTransform,
        viewport_width: u32,
        viewport_height: u32,
    ) -> [f32; 40] {
        // Decompose the view transform into components for high-precision rendering

        // 1. Projection Matrix (Scale + Ortho + WGPU Correction)
        // We construct this manually to exclude translation/rotation
        let viewport_width = viewport_width as f32;
        let viewport_height = viewport_height as f32;

        // Orthographic projection centered at 0,0
        let half_width = (viewport_width / view_transform.scale) * 0.5;
        let half_height = (viewport_height / view_transform.scale) * 0.5;

        let left = -half_width;
        let right = half_width;
        let bottom = -half_height;
        let top = half_height;

        // Use fixed large Z range
        let near = -1.0e9;
        let far = 1.0e9;

        let projection = glam::Mat4::orthographic_rh(left, right, bottom, top, near, far);

        // WGPU correction (Z: -1..1 -> 0..1)
        let wgpu_correction = glam::Mat4::from_cols(
            glam::Vec4::new(1.0, 0.0, 0.0, 0.0),
            glam::Vec4::new(0.0, 1.0, 0.0, 0.0),
            glam::Vec4::new(0.0, 0.0, 0.5, 0.0),
            glam::Vec4::new(0.0, 0.0, 0.5, 1.0),
        );

        let final_projection = wgpu_correction * projection;

        // 2. Rotation Matrix
        let rotation = glam::Mat4::from_rotation_z(view_transform.rotation);

        // 3. Translation Vector
        // Note: view_transform.translation is the camera offset.
        // In the shader we do: P + Translation.
        let translation = glam::Vec4::new(
            view_transform.translation.x,
            view_transform.translation.y,
            0.0,
            0.0,
        );

        // Write data to buffer (40 floats = 160 bytes)
        let mut uniform_data = [0.0f32; 40];
        uniform_data[0..16].copy_from_slice(&final_projection.to_cols_array());
        uniform_data[16..32].copy_from_slice(&rotation.to_cols_array());
        uniform_data[32..36].copy_from_slice(&translation.to_array());
        uniform_data[36] = viewport_width;
        uniform_data[37] = viewport_height;
        uniform_data[38] = 0.0; // padding
        uniform_data[39] = 0.0; // padding

        uniform_data
    }

    /// Update view uniform buffer with current transform
    fn update_view_uniform(&mut self) {
        let uniform_data = Self::build_view_uniform_data(
            &self.view_transform,
            self.viewport_width,
            self.viewport_height,
        );

        self.queue.write_buffer(
            &self.view_uniform_buffer,
            0,
            bytemuck::cast_slice(&uniform_data),
        );
    }

    fn build_selection_tint_plan(&mut self) -> Vec<SelectionTintPlanEntry> {
        if self.selection_mask.is_empty() {
            return Vec::new();
        }

        let mut selected_ids: Vec<EntityId> = self.selection_mask.selected_ids().copied().collect();
        selected_ids.sort_unstable();
        let mut preselected_ids: Vec<EntityId> =
            self.selection_mask.preselected_ids().copied().collect();
        preselected_ids.sort_unstable();

        let mut plan = Vec::<SelectionTintPlanEntry>::with_capacity(
            selected_ids.len() + preselected_ids.len(),
        );
        for entity_id in selected_ids {
            if let Some((line_range, circle_index, triangle_range)) =
                self.collect_overlay_ranges_for_entity(&entity_id)
            {
                plan.push(SelectionTintPlanEntry {
                    line_range,
                    circle_index,
                    triangle_range,
                    color: self.highlight_color,
                });
            }
        }

        for entity_id in preselected_ids {
            if self.selection_mask.classify(&entity_id) == SelectionMaskClass::Selected {
                continue;
            }
            if let Some((line_range, circle_index, triangle_range)) =
                self.collect_overlay_ranges_for_entity(&entity_id)
            {
                plan.push(SelectionTintPlanEntry {
                    line_range,
                    circle_index,
                    triangle_range,
                    color: self.prehighlight_color,
                });
            }
        }

        plan
    }

    fn apply_selection_tint_plan_to_instances(
        tint_plan: &[SelectionTintPlanEntry],
        line_instances: &mut [LineInstance],
        circle_instances: &mut [CircleInstance],
        triangle_instances: &mut [TriangleInstance],
    ) {
        for entry in tint_plan {
            if let Some((start, count)) = entry.line_range {
                if start < line_instances.len() {
                    let end = start.saturating_add(count).min(line_instances.len());
                    for line in &mut line_instances[start..end] {
                        line.color = entry.color;
                    }
                }
            }

            if let Some(index) = entry.circle_index {
                if let Some(circle) = circle_instances.get_mut(index) {
                    circle.color = entry.color;
                }
            }

            if let Some((start, count)) = entry.triangle_range {
                if start < triangle_instances.len() {
                    let end = start.saturating_add(count).min(triangle_instances.len());
                    for triangle in &mut triangle_instances[start..end] {
                        triangle.color = entry.color;
                    }
                }
            }
        }
    }

    fn update_buffers_internal(&mut self, invalidate_bundles: bool) {
        if invalidate_bundles {
            self.invalidate_all_bundles();

            // Build entity ID to instance mapping aligned to batch layer ordering
            let line_instance_size = std::mem::size_of::<LineInstance>() as u64;
            let circle_instance_size = std::mem::size_of::<CircleInstance>() as u64;
            self.batch_manager.fill_entity_offsets(
                line_instance_size,
                circle_instance_size,
                &mut self.entity_line_offsets,
                &mut self.entity_circle_offsets,
            );
        }

        // Get all instances from batch manager
        let (all_line_instances, all_circle_instances) =
            self.batch_manager.get_line_and_circle_instances_ref();

        // Log only when geometry changes (not every frame)
        if invalidate_bundles {
            let entity_count = self.geometry.entities.len();
            if LAST_LOGGED_ENTITY_COUNT.swap(entity_count, Ordering::Relaxed) != entity_count {
                log::info!(
                    "BatchManager: {} entities -> {} lines, {} circles",
                    entity_count,
                    all_line_instances.len(),
                    all_circle_instances.len()
                );
            }
        }

        // For 2D CAD, spatial culling is unnecessary and error-prone
        // Modern GPUs can easily handle hundreds of thousands of line segments
        // Let GPU hardware do the culling (viewport clipping) - it's faster and bug-free

        // Apply lineweight display settings to line instances
        let mut processed_lines = std::mem::take(&mut self.line_instance_scratch);
        processed_lines.clear();
        processed_lines.reserve(all_line_instances.len());
        if self.lineweight_resolver.is_display_enabled() {
            // Apply scale factor to line widths
            let scale = self.lineweight_resolver.display_scale();
            for instance in all_line_instances.iter() {
                let mut instance = *instance;
                instance.width = (instance.width * scale).max(1.0).min(50.0);
                processed_lines.push(instance);
            }
        } else {
            // Lineweight display disabled - all lines render at 1px
            for instance in all_line_instances.iter() {
                let mut instance = *instance;
                instance.width = 1.0;
                processed_lines.push(instance);
            }
        }

        let mut processed_circles = std::mem::take(&mut self.circle_instance_scratch);
        processed_circles.clear();
        processed_circles.extend(all_circle_instances.iter().copied());

        let tint_plan = if self.selection_overlay_enabled {
            Vec::new()
        } else {
            self.build_selection_tint_plan()
        };
        if !tint_plan.is_empty() {
            Self::apply_selection_tint_plan_to_instances(
                &tint_plan,
                processed_lines.as_mut_slice(),
                processed_circles.as_mut_slice(),
                &mut [],
            );
        }

        // Use persistent buffers if enabled, otherwise use standard buffer manager
        let line_instances = processed_lines.as_slice();
        let circle_instances = processed_circles.as_slice();
        if self.use_persistent_buffers {
            self.update_buffers_persistent(line_instances, circle_instances);
        } else {
            // Simple approach: render all instances
            // GPU will handle viewport clipping automatically (hardware accelerated)
            self.buffer_manager
                .update_line_instances(&self.device, &self.queue, line_instances);
            self.buffer_manager.update_circle_instances(
                &self.device,
                &self.queue,
                circle_instances,
            );
        }

        // Get triangle instances for filled geometry (hatches, arrows)
        let all_triangle_instances = self.batch_manager.get_triangle_instances_ref();

        // Log triangle count when geometry changes
        if invalidate_bundles && !all_triangle_instances.is_empty() {
            let triangle_count = all_triangle_instances.len();
            if LAST_LOGGED_TRIANGLE_COUNT.swap(triangle_count, Ordering::Relaxed) != triangle_count
            {
                log::info!(
                    "BatchManager: {} triangles (hatches/arrows)",
                    triangle_count
                );
            }
        }

        let mut processed_triangles = std::mem::take(&mut self.triangle_instance_scratch);
        processed_triangles.clear();
        if !self.selection_overlay_enabled && !tint_plan.is_empty() {
            processed_triangles.extend(all_triangle_instances.iter().copied());
            Self::apply_selection_tint_plan_to_instances(
                &tint_plan,
                &mut [],
                &mut [],
                processed_triangles.as_mut_slice(),
            );
            self.buffer_manager.update_triangle_instances(
                &self.device,
                &self.queue,
                processed_triangles.as_slice(),
            );
        } else {
            // Overlay mode keeps base geometry immutable and renders selection in a separate pass.
            self.buffer_manager.update_triangle_instances(
                &self.device,
                &self.queue,
                all_triangle_instances,
            );
        }

        // Return scratch buffers for reuse
        self.line_instance_scratch = processed_lines;
        self.circle_instance_scratch = processed_circles;
        self.triangle_instance_scratch = processed_triangles;
        self.selection_overlay_dirty = true;
    }

    /// Update vertex buffers based on current geometry.
    fn update_buffers(&mut self) {
        self.update_buffers_internal(true);
    }

    /// Selection-only buffer update: re-writes instance colors without
    /// invalidating render bundles. This is safe because the buffer object
    /// identity and instance layout (count, offsets) are unchanged — only
    /// per-instance color fields are patched via `queue.write_buffer`.
    fn update_buffers_for_selection(&mut self) {
        self.update_buffers_internal(false);
    }

    fn apply_text_selection_highlights(&mut self) {
        if self.selection_mask.is_empty() {
            return;
        }

        let highlight_color = Self::rgba_f32_to_color(self.highlight_color);
        let prehighlight_color = Self::rgba_f32_to_color(self.prehighlight_color);

        for entity in self.text_cull_buffer.iter_mut() {
            if let crate::Entity::Text { id, style, .. } = entity {
                match self.selection_mask.classify(id) {
                    SelectionMaskClass::Selected => style.color = highlight_color,
                    SelectionMaskClass::Preselected => style.color = prehighlight_color,
                    SelectionMaskClass::None => {}
                }
            }
        }
    }

    fn collect_overlay_ranges_for_entity(
        &mut self,
        entity_id: &EntityId,
    ) -> Option<(
        Option<(usize, usize)>,
        Option<usize>,
        Option<(usize, usize)>,
    )> {
        let line_range = self.batch_manager.combined_line_range_for_entity(entity_id);
        let circle_index = self
            .batch_manager
            .combined_circle_index_for_entity(entity_id);
        let triangle_range = self
            .batch_manager
            .combined_triangle_range_for_entity(entity_id);

        if line_range.is_none() && circle_index.is_none() && triangle_range.is_none() {
            return None;
        }

        Some((line_range, circle_index, triangle_range))
    }

    fn rebuild_selection_overlay_buffers(&mut self) {
        if !self.selection_overlay_dirty {
            return;
        }

        self.selection_overlay_dirty = false;

        if !self.selection_overlay_enabled {
            self.selection_overlay_line_buffer = None;
            self.selection_overlay_circle_buffer = None;
            self.selection_overlay_triangle_buffer = None;
            self.selection_overlay_line_count = 0;
            self.selection_overlay_circle_count = 0;
            self.selection_overlay_triangle_count = 0;
            self.selection_overlay_line_scratch.clear();
            self.selection_overlay_circle_scratch.clear();
            self.selection_overlay_triangle_scratch.clear();
            return;
        }

        if self.selection_mask.is_empty() {
            self.selection_overlay_line_buffer = None;
            self.selection_overlay_circle_buffer = None;
            self.selection_overlay_triangle_buffer = None;
            self.selection_overlay_line_count = 0;
            self.selection_overlay_circle_count = 0;
            self.selection_overlay_triangle_count = 0;
            self.selection_overlay_line_scratch.clear();
            self.selection_overlay_circle_scratch.clear();
            self.selection_overlay_triangle_scratch.clear();
            return;
        }

        let mut overlay_lines = std::mem::take(&mut self.selection_overlay_line_scratch);
        let mut overlay_circles = std::mem::take(&mut self.selection_overlay_circle_scratch);
        let mut overlay_triangles = std::mem::take(&mut self.selection_overlay_triangle_scratch);

        overlay_lines.clear();
        overlay_circles.clear();
        overlay_triangles.clear();

        let lineweight_enabled = self.lineweight_resolver.is_display_enabled();
        let lineweight_scale = self.lineweight_resolver.display_scale();

        let overlay_plan = self.build_selection_tint_plan();

        let (all_lines, all_circles, all_triangles) =
            self.batch_manager.get_all_combined_instances_ref();

        for entry in overlay_plan {
            if let Some((start, count)) = entry.line_range {
                if start < all_lines.len() {
                    let end = start.saturating_add(count).min(all_lines.len());
                    for line in &all_lines[start..end] {
                        let mut overlay_line = *line;
                        if lineweight_enabled {
                            overlay_line.width =
                                (overlay_line.width * lineweight_scale).max(1.0).min(50.0);
                        } else {
                            overlay_line.width = 1.0;
                        }
                        overlay_line.color = entry.color;
                        overlay_lines.push(overlay_line);
                    }
                }
            }

            if let Some(index) = entry.circle_index {
                if let Some(circle) = all_circles.get(index) {
                    let mut overlay_circle = *circle;
                    overlay_circle.color = entry.color;
                    overlay_circles.push(overlay_circle);
                }
            }

            if let Some((start, count)) = entry.triangle_range {
                if start < all_triangles.len() {
                    let end = start.saturating_add(count).min(all_triangles.len());
                    for tri in &all_triangles[start..end] {
                        let mut overlay_tri = *tri;
                        overlay_tri.color = entry.color;
                        overlay_triangles.push(overlay_tri);
                    }
                }
            }
        }

        self.selection_overlay_line_count = overlay_lines.len();
        self.selection_overlay_circle_count = overlay_circles.len();
        self.selection_overlay_triangle_count = overlay_triangles.len();

        self.selection_overlay_line_buffer = if overlay_lines.is_empty() {
            None
        } else {
            Some(
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("selection_overlay_line_buffer"),
                        contents: bytemuck::cast_slice(&overlay_lines),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
            )
        };

        self.selection_overlay_circle_buffer = if overlay_circles.is_empty() {
            None
        } else {
            Some(
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("selection_overlay_circle_buffer"),
                        contents: bytemuck::cast_slice(&overlay_circles),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
            )
        };

        self.selection_overlay_triangle_buffer = if overlay_triangles.is_empty() {
            None
        } else {
            Some(
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("selection_overlay_triangle_buffer"),
                        contents: bytemuck::cast_slice(&overlay_triangles),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
            )
        };

        self.selection_overlay_line_scratch = overlay_lines;
        self.selection_overlay_circle_scratch = overlay_circles;
        self.selection_overlay_triangle_scratch = overlay_triangles;
    }

    fn draw_selection_overlay_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        base_pass_uses_msaa: bool,
    ) -> u64 {
        if !self.selection_overlay_enabled {
            return 0;
        }

        if self.selection_overlay_line_count == 0
            && self.selection_overlay_circle_count == 0
            && self.selection_overlay_triangle_count == 0
        {
            return 0;
        }

        let overlay_mode = selection_overlay_pass_mode(base_pass_uses_msaa, self.msaa_sample_count);
        debug_assert_eq!(overlay_mode.pipeline_sample_count, 1);
        debug_assert!(!overlay_mode.use_msaa_attachment);

        // The base pass has already resolved MSAA into the surface. Composite
        // selection directly onto that surface so a second resolve cannot
        // overwrite the base drawing with overlay-only contents.
        let color_view = view;
        let resolve_target: Option<&wgpu::TextureView> = None;

        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Selection Overlay Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color_view,
                resolve_target,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });

        let line_pipeline = if overlay_mode.pipeline_sample_count > 1 {
            self.line_pipeline_msaa.as_ref()
        } else {
            self.line_pipeline_no_msaa.as_ref()
        };
        let circle_pipeline = if overlay_mode.pipeline_sample_count > 1 {
            self.circle_pipeline_msaa.as_ref()
        } else {
            self.circle_pipeline_no_msaa.as_ref()
        };
        let triangle_pipeline = if overlay_mode.pipeline_sample_count > 1 {
            self.triangle_pipeline_msaa.as_ref()
        } else {
            self.triangle_pipeline_no_msaa.as_ref()
        };
        let mut draw_calls = 0u64;

        if let (Some(pipeline), Some(quad_vb), Some(quad_ib), Some(instance_buffer)) = (
            line_pipeline,
            self.buffer_manager.quad_vertex_buffer(),
            self.buffer_manager.quad_index_buffer(),
            self.selection_overlay_line_buffer.as_ref(),
        ) {
            if self.selection_overlay_line_count > 0 {
                render_pass.set_pipeline(pipeline);
                if let Some(bind_group) = &self.view_bind_group {
                    render_pass.set_bind_group(0, bind_group, &[]);
                }
                render_pass.set_vertex_buffer(0, quad_vb.slice(..));
                render_pass.set_vertex_buffer(1, instance_buffer.slice(..));
                render_pass.set_index_buffer(quad_ib.slice(..), wgpu::IndexFormat::Uint16);
                render_pass.draw_indexed(0..6, 0, 0..self.selection_overlay_line_count as u32);
                draw_calls += 1;
            }
        }

        if let (Some(pipeline), Some(quad_vb), Some(quad_ib), Some(instance_buffer)) = (
            circle_pipeline,
            self.buffer_manager.quad_vertex_buffer(),
            self.buffer_manager.quad_index_buffer(),
            self.selection_overlay_circle_buffer.as_ref(),
        ) {
            if self.selection_overlay_circle_count > 0 {
                render_pass.set_pipeline(pipeline);
                if let Some(bind_group) = &self.view_bind_group {
                    render_pass.set_bind_group(0, bind_group, &[]);
                }
                render_pass.set_vertex_buffer(0, quad_vb.slice(..));
                render_pass.set_vertex_buffer(1, instance_buffer.slice(..));
                render_pass.set_index_buffer(quad_ib.slice(..), wgpu::IndexFormat::Uint16);
                render_pass.draw_indexed(0..6, 0, 0..self.selection_overlay_circle_count as u32);
                draw_calls += 1;
            }
        }

        if let (Some(pipeline), Some(instance_buffer)) = (
            triangle_pipeline,
            self.selection_overlay_triangle_buffer.as_ref(),
        ) {
            if self.selection_overlay_triangle_count > 0 {
                render_pass.set_pipeline(pipeline);
                if let Some(bind_group) = &self.view_bind_group {
                    render_pass.set_bind_group(0, bind_group, &[]);
                }
                render_pass.set_vertex_buffer(0, instance_buffer.slice(..));
                render_pass.draw(0..3, 0..self.selection_overlay_triangle_count as u32);
                draw_calls += 1;
            }
        }
        draw_calls
    }

    fn build_text_priority_sets(
        &self,
        text_entities: &[crate::Entity],
    ) -> (
        std::collections::HashSet<EntityId>,
        std::collections::HashSet<EntityId>,
    ) {
        let mut selected = self.highlighted_entities.clone();
        selected.extend(self.prehighlighted_entities.iter().copied());

        let dimension_entity_ids: std::collections::HashSet<EntityId> = self
            .geometry
            .entities
            .iter()
            .filter_map(|entity| match entity {
                crate::Entity::Dimension { id, .. } => Some(*id),
                _ => None,
            })
            .collect();

        let mut selected_text_ids = std::collections::HashSet::new();
        let mut dimension_text_ids = std::collections::HashSet::new();

        for entity in text_entities {
            if let crate::Entity::Text { id, .. } = entity {
                let owner_id = self.batch_manager.text_owner_id(*id);
                if selected.contains(&owner_id) {
                    selected_text_ids.insert(*id);
                }
                if dimension_entity_ids.contains(&owner_id) {
                    dimension_text_ids.insert(*id);
                }
            }
        }

        (selected_text_ids, dimension_text_ids)
    }

    fn rgba_f32_to_color(rgba: [f32; 4]) -> Color {
        let to_u8 = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color::Rgba(
            to_u8(rgba[0]),
            to_u8(rgba[1]),
            to_u8(rgba[2]),
            to_u8(rgba[3]),
        )
    }

    fn build_line_bundle(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        sample_count: u32,
        layer_name: &str,
        pipeline: &wgpu::RenderPipeline,
        bind_group: &wgpu::BindGroup,
        visibility_bind_group: Option<&wgpu::BindGroup>,
        quad_vertex_buffer: &wgpu::Buffer,
        quad_index_buffer: &wgpu::Buffer,
        instance_buffer: &wgpu::Buffer,
        instance_start: u32,
        instance_count: u32,
    ) -> wgpu::RenderBundle {
        let mut encoder =
            device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                label: Some(&format!("Layer {} Line Bundle", layer_name)),
                color_formats: &[Some(format)],
                depth_stencil: None,
                sample_count,
                multiview: None,
            });

        encoder.set_pipeline(pipeline);
        encoder.set_bind_group(0, bind_group, &[]);
        if let Some(visibility_bind_group) = visibility_bind_group {
            encoder.set_bind_group(1, visibility_bind_group, &[]);
        }
        encoder.set_vertex_buffer(0, quad_vertex_buffer.slice(..));
        encoder.set_vertex_buffer(1, instance_buffer.slice(..));
        encoder.set_index_buffer(quad_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
        encoder.draw_indexed(0..6, 0, instance_start..instance_start + instance_count);

        encoder.finish(&wgpu::RenderBundleDescriptor {
            label: Some(&format!("Layer {} Line Bundle", layer_name)),
        })
    }

    fn build_circle_bundle(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        sample_count: u32,
        layer_name: &str,
        pipeline: &wgpu::RenderPipeline,
        bind_group: &wgpu::BindGroup,
        visibility_bind_group: Option<&wgpu::BindGroup>,
        quad_vertex_buffer: &wgpu::Buffer,
        quad_index_buffer: &wgpu::Buffer,
        instance_buffer: &wgpu::Buffer,
        instance_start: u32,
        instance_count: u32,
    ) -> wgpu::RenderBundle {
        let mut encoder =
            device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                label: Some(&format!("Layer {} Circle Bundle", layer_name)),
                color_formats: &[Some(format)],
                depth_stencil: None,
                sample_count,
                multiview: None,
            });

        encoder.set_pipeline(pipeline);
        encoder.set_bind_group(0, bind_group, &[]);
        if let Some(visibility_bind_group) = visibility_bind_group {
            encoder.set_bind_group(1, visibility_bind_group, &[]);
        }
        encoder.set_vertex_buffer(0, quad_vertex_buffer.slice(..));
        encoder.set_vertex_buffer(1, instance_buffer.slice(..));
        encoder.set_index_buffer(quad_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
        encoder.draw_indexed(0..6, 0, instance_start..instance_start + instance_count);

        encoder.finish(&wgpu::RenderBundleDescriptor {
            label: Some(&format!("Layer {} Circle Bundle", layer_name)),
        })
    }

    /// Update buffers using persistent buffer manager (dirty region tracking)
    fn update_buffers_persistent(
        &mut self,
        line_instances: &[LineInstance],
        circle_instances: &[CircleInstance],
    ) {
        let line_instance_size = std::mem::size_of::<LineInstance>() as u64;
        let circle_instance_size = std::mem::size_of::<CircleInstance>() as u64;

        // Calculate required buffer sizes
        let line_buffer_size = (line_instances.len() as u64) * line_instance_size;
        let circle_buffer_size = (circle_instances.len() as u64) * circle_instance_size;

        // Ensure minimum buffer size (at least 1KB to avoid frequent reallocations)
        let min_buffer_size = 1024u64;
        let line_capacity = line_buffer_size.max(min_buffer_size);
        let circle_capacity = circle_buffer_size.max(min_buffer_size);

        // Initialize or resize persistent line buffer if needed
        let needs_line_reinit = match &self.persistent_line_buffer {
            None => true,
            Some(buf) => buf.capacity() < line_buffer_size,
        };

        if needs_line_reinit && !line_instances.is_empty() {
            // Allocate with 50% extra capacity for future growth
            let new_capacity = (line_capacity as f64 * 1.5) as u64;
            self.persistent_line_buffer = Some(PersistentBufferManager::new(
                &self.device,
                new_capacity,
                "Line Instance",
            ));
        }

        // Initialize or resize persistent circle buffer if needed
        let needs_circle_reinit = match &self.persistent_circle_buffer {
            None => true,
            Some(buf) => buf.capacity() < circle_buffer_size,
        };

        if needs_circle_reinit && !circle_instances.is_empty() {
            let new_capacity = (circle_capacity as f64 * 1.5) as u64;
            self.persistent_circle_buffer = Some(PersistentBufferManager::new(
                &self.device,
                new_capacity,
                "Circle Instance",
            ));
        }

        // Write line instances to persistent buffer
        if let Some(ref mut line_buffer) = self.persistent_line_buffer {
            if !line_instances.is_empty() {
                let data = bytemuck::cast_slice(line_instances);
                line_buffer.write(0, data);
                line_buffer.flush(&self.queue);
            }
        }

        // Write circle instances to persistent buffer
        if let Some(ref mut circle_buffer) = self.persistent_circle_buffer {
            if !circle_instances.is_empty() {
                let data = bytemuck::cast_slice(circle_instances);
                circle_buffer.write(0, data);
                circle_buffer.flush(&self.queue);
            }
        }

        // Also update the standard buffer manager for compatibility
        // (render() still uses buffer_manager for now)
        self.buffer_manager
            .update_line_instances(&self.device, &self.queue, line_instances);
        self.buffer_manager
            .update_circle_instances(&self.device, &self.queue, circle_instances);
    }

    /// Enable or disable persistent buffer mode
    pub fn set_persistent_buffer_mode(&mut self, enabled: bool) {
        self.use_persistent_buffers = enabled;
        if enabled {
            log::info!("Persistent buffer mode enabled");
        } else {
            log::info!("Persistent buffer mode disabled");
            // Clear persistent buffers when disabled
            self.persistent_line_buffer = None;
            self.persistent_circle_buffer = None;
        }
    }

    /// Check if persistent buffer mode is enabled
    pub fn is_persistent_buffer_mode(&self) -> bool {
        self.use_persistent_buffers
    }

    /// Update a single entity's buffer region (dirty region update)
    /// This is an O(1) operation that only updates the modified entity's data
    pub fn update_entity_buffer(&mut self, entity_id: EntityId) {
        self.update_entity_buffer_internal(entity_id, true);
    }

    fn update_entity_buffer_internal(&mut self, entity_id: EntityId, flush: bool) {
        if !self.use_persistent_buffers {
            // Fall back to full buffer update if persistent buffers not enabled
            self.update_buffers();
            return;
        }

        // Get the entity from geometry
        let entity = self.geometry.entities.iter().find(|e| e.id() == entity_id);
        if entity.is_none() {
            return;
        }
        let entity = entity.unwrap();

        // Get the layer for color resolution
        let layer_name = entity.layer();
        let layer = self.geometry.layers.get(layer_name);

        // Resolve entity color using ColorResolver
        let color_resolver = crate::color_resolver::ColorResolver::new();
        let entity_color = match entity {
            crate::Entity::Line { style, .. } => &style.color,
            crate::Entity::Circle { style, .. } => &style.color,
            crate::Entity::Arc { style, .. } => &style.color,
            crate::Entity::Polyline { style, .. } => &style.color,
            _ => return, // Unsupported entity type
        };
        let mut color = color_resolver.resolve_entity_color(entity_color, layer);
        if !self.selection_overlay_enabled {
            if self.selection_mask.classify(&entity_id) == SelectionMaskClass::Selected {
                color = self.highlight_color;
            } else if self.selection_mask.classify(&entity_id) == SelectionMaskClass::Preselected {
                color = self.prehighlight_color;
            }
        }

        match entity {
            crate::Entity::Line {
                start, end, style, ..
            } => {
                if let Some(&(offset, _size)) = self.entity_line_offsets.get(&entity_id) {
                    let width_mm = style.effective_width();
                    let width_px = (width_mm * 4.0).max(1.0);
                    let mut instance = LineInstance::new(
                        Vec2::new(start.x as f32, start.y as f32),
                        Vec2::new(end.x as f32, end.y as f32),
                        color,
                        width_px,
                    );

                    if self.lineweight_resolver.is_display_enabled() {
                        let scale = self.lineweight_resolver.display_scale();
                        instance.width = (instance.width * scale).max(1.0).min(50.0);
                    } else {
                        instance.width = 1.0;
                    }

                    if let Some(ref mut line_buffer) = self.persistent_line_buffer {
                        let data = bytemuck::bytes_of(&instance);
                        line_buffer.write(offset, data);
                        if flush {
                            line_buffer.flush(&self.queue);
                        }
                    }
                }
            }
            crate::Entity::Circle {
                center,
                radius,
                style,
                ..
            } => {
                if let Some(&(offset, _size)) = self.entity_circle_offsets.get(&entity_id) {
                    let width_mm = style.effective_width();
                    let width_px = (width_mm * 4.0).max(1.0);
                    let instance = CircleInstance::new(
                        Vec2::new(center.x as f32, center.y as f32),
                        *radius as f32,
                        color,
                        width_px,
                    );

                    if let Some(ref mut circle_buffer) = self.persistent_circle_buffer {
                        let data = bytemuck::bytes_of(&instance);
                        circle_buffer.write(offset, data);
                        if flush {
                            circle_buffer.flush(&self.queue);
                        }
                    }
                }
            }
            // For complex entities like Polyline and Arc, we need to regenerate all segments
            // This is still more efficient than rebuilding the entire buffer
            _ => {
                // Fall back to full update for complex entities
                self.update_buffers();
            }
        }
    }

    /// Mark an entity's buffer region as dirty without immediate update
    /// Call flush_dirty_regions() to apply all pending updates
    pub fn mark_entity_dirty(&mut self, entity_id: EntityId) {
        if !self.use_persistent_buffers {
            return;
        }

        // Mark line region dirty if entity has line instances
        if let Some(&(offset, size)) = self.entity_line_offsets.get(&entity_id) {
            if let Some(ref mut line_buffer) = self.persistent_line_buffer {
                line_buffer.mark_dirty(offset, size);
            }
        }

        // Mark circle region dirty if entity has circle instances
        if let Some(&(offset, size)) = self.entity_circle_offsets.get(&entity_id) {
            if let Some(ref mut circle_buffer) = self.persistent_circle_buffer {
                circle_buffer.mark_dirty(offset, size);
            }
        }
    }

    /// Flush all dirty regions to GPU
    pub fn flush_dirty_regions(&mut self) {
        if let Some(ref mut line_buffer) = self.persistent_line_buffer {
            line_buffer.flush(&self.queue);
        }
        if let Some(ref mut circle_buffer) = self.persistent_circle_buffer {
            circle_buffer.flush(&self.queue);
        }
    }

    /// Get persistent line buffer for rendering (if enabled)
    pub fn persistent_line_buffer(&self) -> Option<&wgpu::Buffer> {
        self.persistent_line_buffer.as_ref().map(|b| b.gpu_buffer())
    }

    /// Get persistent circle buffer for rendering (if enabled)
    pub fn persistent_circle_buffer(&self) -> Option<&wgpu::Buffer> {
        self.persistent_circle_buffer
            .as_ref()
            .map(|b| b.gpu_buffer())
    }

    /// Enable or disable render bundle caching
    pub fn set_render_bundle_mode(&mut self, enabled: bool) {
        if enabled && self.resolve_backend_profile() != RenderBackendProfile::WebGpu {
            log::warn!(
                "Ignoring render bundle enable request on backend/state {}; bundle mode remains disabled",
                self.resolve_backend_profile().as_str()
            );
            self.use_render_bundles = false;
            if let Some(ref mut cache) = self.render_bundle_cache {
                cache.clear();
            }
            return;
        }

        self.use_render_bundles = enabled;
        if enabled {
            log::info!("Render bundle caching enabled");
            // Initialize render bundle cache if not already done
            if self.render_bundle_cache.is_none() {
                if let Some(config) = &self.surface_config {
                    self.render_bundle_cache = Some(crate::RenderBundleCache::new(
                        config.format,
                        self.msaa_sample_count,
                    ));
                }
            }
        } else {
            log::info!("Render bundle caching disabled");
            // Clear cached bundles when disabled
            if let Some(ref mut cache) = self.render_bundle_cache {
                cache.clear();
            }
        }
    }

    /// Check if render bundle mode is enabled
    pub fn is_render_bundle_mode(&self) -> bool {
        self.use_render_bundles
    }

    /// Enable or disable non-destructive selection overlay rendering.
    ///
    /// Disabled mode keeps a compatibility fallback path that bakes highlight colors
    /// into base geometry buffers for maximum compatibility.
    pub fn set_selection_overlay_enabled(&mut self, enabled: bool) {
        let backend = self.resolve_backend_profile();
        let effective_enabled = enabled && backend_supports_selection_overlay(backend);
        if enabled && !effective_enabled {
            log::warn!(
                "[SELECTION] Ignoring selection overlay enable on backend={}; forcing compatibility mode",
                backend.as_str()
            );
        }

        if self.selection_overlay_enabled == effective_enabled {
            return;
        }

        self.selection_overlay_enabled = effective_enabled;
        self.render_state.invalidate_selection();
        self.selection_overlay_dirty = true;

        // Rebuild base buffers when switching modes so colors are consistent.
        self.update_buffers();
    }

    pub fn is_selection_overlay_enabled(&self) -> bool {
        self.selection_overlay_enabled
    }

    pub fn set_text_overflow_clip_enabled(&mut self, enabled: bool) {
        if let Some(text_renderer) = self.text_renderer.as_mut() {
            text_renderer.set_text_overflow_clip_enabled(enabled);
        }
    }

    pub fn is_text_overflow_clip_enabled(&self) -> bool {
        self.text_renderer
            .as_ref()
            .map(|renderer| renderer.is_text_overflow_clip_enabled())
            .unwrap_or(false)
    }

    /// Get MSAA sample count
    pub fn msaa_sample_count(&self) -> u32 {
        self.msaa_sample_count
    }

    /// Check if MSAA is enabled
    pub fn is_msaa_enabled(&self) -> bool {
        self.msaa_enabled && self.msaa_sample_count > 1
    }

    /// Report the active wgpu backend for runtime compatibility decisions.
    pub fn backend_name(&self) -> String {
        format!("{:?}", self.adapter.get_info().backend)
    }

    /// Invalidate render bundle for a specific layer
    pub fn invalidate_layer_bundle(&mut self, layer_name: &str) {
        self.layer_version_tracker.increment(layer_name);
        if let Some(ref mut cache) = self.render_bundle_cache {
            cache.invalidate(layer_name);
        }
    }

    /// Invalidate all render bundles (e.g., after geometry change)
    pub fn invalidate_all_bundles(&mut self) {
        self.layer_version_tracker.clear();
        if let Some(ref mut cache) = self.render_bundle_cache {
            cache.clear();
        }
    }

    /// Get render bundle cache statistics
    pub fn render_bundle_stats(&self) -> (usize, Vec<&str>) {
        if let Some(ref cache) = self.render_bundle_cache {
            (cache.len(), cache.cached_layers())
        } else {
            (0, Vec::new())
        }
    }

    /// Analyze geometry and update precision mode
    /// Called automatically when geometry is set
    fn analyze_geometry_precision(&mut self) {
        // Calculate bounding box from all entities
        if self.geometry.entities.is_empty() {
            return;
        }

        let mut min_x = f64::MAX;
        let mut min_y = f64::MAX;
        let mut max_x = f64::MIN;
        let mut max_y = f64::MIN;

        for entity in &self.geometry.entities {
            let bounds = entity.bounding_box();
            min_x = min_x.min(bounds.min.x);
            min_y = min_y.min(bounds.min.y);
            max_x = max_x.max(bounds.max.x);
            max_y = max_y.max(bounds.max.y);
        }

        let min = [min_x, min_y];
        let max = [max_x, max_y];
        self.precision_system.analyze_geometry(min, max);

        log::info!(
            "Precision mode: {:?}, world origin: ({:.2}, {:.2})",
            self.precision_system.precision_mode(),
            self.precision_system.world_origin()[0],
            self.precision_system.world_origin()[1]
        );
    }

    /// Get current precision mode
    pub fn precision_mode(&self) -> crate::PrecisionMode {
        self.precision_system.precision_mode()
    }

    /// Get world origin for RTE rendering
    pub fn world_origin(&self) -> [f64; 2] {
        self.precision_system.world_origin()
    }

    /// Check if high precision culling is needed
    pub fn needs_high_precision_culling(&self) -> bool {
        self.precision_system.needs_high_precision_culling()
    }

    /// Record frame time for adaptive quality
    pub fn record_frame_time(&mut self, frame_time_ms: f32) {
        self.adaptive_quality.record_frame_time(frame_time_ms);
    }

    /// Get current quality level
    pub fn quality_level(&self) -> f32 {
        self.adaptive_quality.quality_level()
    }

    /// Get recommended tessellation segments based on quality
    pub fn tessellation_segments(&self) -> u32 {
        self.adaptive_quality.tessellation_segments()
    }

    /// Check if a feature should be enabled based on GPU tier
    pub fn is_feature_enabled(&self, feature: &str) -> bool {
        self.adaptive_quality.is_feature_enabled(feature)
    }

    /// Get GPU tier
    pub fn gpu_tier(&self) -> crate::GpuTier {
        self.adaptive_quality.gpu_tier()
    }

    /// Get text layout cache statistics (if text renderer is available)
    pub fn text_cache_stats(&self) -> Option<crate::TextCacheStats> {
        self.text_renderer
            .as_ref()
            .map(|renderer| renderer.text_cache_stats())
    }

    pub fn font_readiness_probe(&self) -> Option<crate::FontReadinessProbe> {
        self.text_renderer
            .as_ref()
            .map(|renderer| renderer.font_readiness_probe())
    }

    pub fn load_runtime_font_data(&mut self, font_data: &[u8], family_name: &str) -> bool {
        let Some(text_renderer) = self.text_renderer.as_mut() else {
            return false;
        };

        let loaded = text_renderer.load_runtime_font_data(font_data, family_name);
        if loaded {
            self.render_state.invalidate_view();
            self.render_state.invalidate_selection();
            self.schedule_deferred_rebuild(false, None);
        }

        loaded
    }

    /// Calculate culling bounds based on current view
    fn calculate_culling_bounds(&self) -> BoundingBox {
        let (half_width_world, half_height_world) = self.rotated_view_half_extents(0.0);

        let center = view_center_world(
            self.view_transform.translation,
            self.view_transform.rotation,
        );

        BoundingBox::new(
            crate::Point2D::new(
                (center.x - half_width_world) as f64,
                (center.y - half_height_world) as f64,
            ),
            crate::Point2D::new(
                (center.x + half_width_world) as f64,
                (center.y + half_height_world) as f64,
            ),
        )
    }

    /// Calculate culling bounds with buffer zone for prefetching
    /// The buffer zone helps avoid re-querying when the user pans slightly
    /// **Requirements: 5.3, 9.4**
    fn calculate_culling_bounds_with_buffer(&self, buffer_factor: f32) -> BoundingBox {
        let (half_width_world, half_height_world) =
            self.rotated_view_half_extents(buffer_factor.max(0.0));

        let center = view_center_world(
            self.view_transform.translation,
            self.view_transform.rotation,
        );

        BoundingBox::new(
            crate::Point2D::new(
                (center.x - half_width_world) as f64,
                (center.y - half_height_world) as f64,
            ),
            crate::Point2D::new(
                (center.x + half_width_world) as f64,
                (center.y + half_height_world) as f64,
            ),
        )
    }

    /// Conservative world-space AABB half extents for the rotated viewport.
    /// Text and geometry must share this camera math or rotated views can
    /// incorrectly discard labels that are still on screen.
    fn rotated_view_half_extents(&self, buffer_factor: f32) -> (f32, f32) {
        rotated_view_aabb_half_extents(
            self.viewport_width,
            self.viewport_height,
            self.view_transform.scale,
            self.view_transform.rotation,
            buffer_factor,
        )
    }

    /// Get visible entities using cached culling results when possible
    /// This method checks if the current view is within the cached bounds
    /// and returns cached results if so, otherwise queries the spatial index.
    /// **Requirements: 5.3, 9.4**
    pub fn get_visible_entities(&mut self, frame_number: u64) -> Vec<EntityId> {
        let current_bounds = self.calculate_culling_bounds();

        // Check if cache is valid
        if let Some(ref cache) = self.culling_cache {
            if cache.is_valid_for_bounds(&current_bounds) {
                // Cache hit - return cached results
                return cache.visible_entities.clone();
            }
        }

        // Cache miss - query spatial index with buffer zone
        let buffered_bounds = self.calculate_culling_bounds_with_buffer(0.2); // 20% buffer
        let visible_entities = self.spatial_index.query_bounds(&buffered_bounds);

        // Update cache
        if let Some(ref mut cache) = self.culling_cache {
            cache.update(visible_entities.clone(), buffered_bounds, frame_number);
        }

        visible_entities
    }

    /// Invalidate the culling cache (call when geometry changes)
    pub fn invalidate_culling_cache(&mut self) {
        if let Some(ref mut cache) = self.culling_cache {
            cache.invalidate();
        }
    }

    /// Get culling cache statistics
    pub fn culling_cache_stats(&self) -> Option<(usize, bool)> {
        self.culling_cache
            .as_ref()
            .map(|cache| (cache.visible_entities.len(), cache.is_valid))
    }

    /// Get rendering statistics
    pub fn get_render_stats(&self) -> RenderStats {
        let gpu_timing_supported = self
            .adapter
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY);
        let device_lost_events = DEVICE_LOST_EVENT_COUNT.load(Ordering::Relaxed);
        let uncaptured_error_events = UNCAPTURED_ERROR_EVENT_COUNT.load(Ordering::Relaxed);
        let last_device_lost_message = LAST_DEVICE_LOST_MESSAGE
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
            .unwrap_or_else(|| "none".to_string());
        let last_uncaptured_error_message = LAST_UNCAPTURED_ERROR_MESSAGE
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
            .unwrap_or_else(|| "none".to_string());
        let latest_gpu_timing = self
            .gpu_timing_context
            .as_ref()
            .and_then(|ctx| ctx.latest_gpu_timing());
        let latest_gpu_time_ms = latest_gpu_timing
            .map(|s| s.frame_ms)
            .or(self.render_state.last_gpu_time_ms);
        let latest_gpu_base_ms = latest_gpu_timing
            .map(|s| s.base_ms)
            .or(self.render_state.last_gpu_base_ms);
        let latest_gpu_overlay_ms = latest_gpu_timing
            .map(|s| s.overlay_ms)
            .or(self.render_state.last_gpu_overlay_ms);
        let latest_gpu_text_ms = latest_gpu_timing
            .map(|s| s.text_ms)
            .or(self.render_state.last_gpu_text_ms);

        RenderStats {
            batch_stats: self.batch_manager.get_stats(),
            spatial_stats: self.spatial_index.get_stats(),
            incremental_stats: self.incremental_renderer.get_stats(),
            text_stats: self
                .text_renderer
                .as_ref()
                .map(|renderer| renderer.text_render_stats()),
            current_lod_level: self.lod_manager.get_lod_level(),
            detail_factor: self.lod_manager.get_detail_factor(),
            viewport_size: (self.viewport_width, self.viewport_height),
            zoom_level: self.view_transform.scale,
            gpu_time_ms: latest_gpu_time_ms,
            gpu_base_ms: latest_gpu_base_ms,
            gpu_overlay_ms: latest_gpu_overlay_ms,
            gpu_text_ms: latest_gpu_text_ms,
            gpu_timing_supported,
            gpu_timing_active: gpu_timing_supported && latest_gpu_time_ms.is_some(),
            selection_overlay_enabled: self.selection_overlay_enabled,
            selection_mask_generation: self.selection_mask.generation(),
            selection_selected_count: self.selection_mask.selected_len(),
            selection_preselected_count: self.selection_mask.preselected_len(),
            recovery: RenderRecoveryStats {
                consecutive_surface_errors: self.render_state.consecutive_surface_errors,
                timeout_recoveries: self.render_state.timeout_recoveries,
                lost_recoveries: self.render_state.lost_recoveries,
                outdated_recoveries: self.render_state.outdated_recoveries,
                oom_recoveries: self.render_state.oom_recoveries,
                other_surface_errors: self.render_state.other_surface_errors,
                device_lost_events,
                uncaptured_error_events,
                degraded_mode_active: self.render_state.degraded_mode_active,
                degradation_state: self.degradation_state.as_str().to_string(),
                blank_frame_suspect_events: self.render_state.blank_frame_suspect_events,
                cache_stale_mismatch_events: self.render_state.cache_stale_mismatch_events,
                last_recovery_action: self.render_state.last_recovery_action.clone(),
                last_recovery_at_ms: self.render_state.last_recovery_at_ms,
                last_cache_mismatch_summary: self.render_state.last_cache_mismatch_summary.clone(),
                last_device_lost_message,
                last_uncaptured_error_message,
                text_pending: self.render_state.text_pending,
                text_recovery_attempts: self.render_state.text_recovery_attempts,
                text_recovery_events: self.render_state.text_recovery_events,
                text_gpu_rebuilds: self.render_state.text_gpu_rebuilds,
                last_text_frame_status: self.render_state.last_text_frame_status.clone(),
                last_text_error: self.render_state.last_text_error.clone(),
            },
        }
    }

    /// Enable or disable spatial culling
    pub fn set_spatial_culling_enabled(&mut self, enabled: bool) {
        if !enabled {
            // Clear spatial index to disable culling
            self.spatial_index.clear();
        } else if self.spatial_index.is_empty() {
            // Rebuild spatial index
            self.spatial_index
                .build_from_entities(&self.geometry.entities);
        }
    }

    /// Get current LOD level
    pub fn get_lod_level(&self) -> u8 {
        self.lod_manager.get_lod_level()
    }

    /// Check if incremental rendering is being used
    pub fn is_using_incremental_rendering(&self) -> bool {
        let view_bounds = self.calculate_culling_bounds();
        self.incremental_renderer
            .should_use_incremental(&view_bounds)
    }

    /// Get current geometry reference
    pub fn geometry(&self) -> &GeometryData {
        &self.geometry
    }

    /// Get current view transform
    pub fn view_transform(&self) -> &ViewTransform {
        &self.view_transform
    }

    /// Create a new CAD renderer for WebAssembly with an HTML canvas
    #[cfg(target_arch = "wasm32")]
    pub async fn new_from_canvas(canvas: web_sys::HtmlCanvasElement) -> Result<Self, RenderError> {
        Self::new_from_canvas_with_backend(canvas, false).await
    }

    /// Create a new CAD renderer for WebAssembly with an HTML canvas.
    ///
    /// When `force_gl_fallback` is true, only WebGL backend is attempted.
    #[cfg(target_arch = "wasm32")]
    pub async fn new_from_canvas_with_backend(
        canvas: web_sys::HtmlCanvasElement,
        force_gl_fallback: bool,
    ) -> Result<Self, RenderError> {
        // Initialize WGPU instance with WebGPU backend, with WebGL2 fallback
        log::info!(
            "Initializing WGPU for canvas (force_gl_fallback={})",
            force_gl_fallback
        );

        // Let wgpu perform its asynchronous WebGPU capability probe before it
        // selects a backend. Checking only for `navigator.gpu` is insufficient
        // on browsers which expose the property but cannot create an adapter.
        let webgpu = wgpu::Backends::BROWSER_WEBGPU;
        let webgl = wgpu::Backends::GL;
        let backend_attempts = if force_gl_fallback {
            vec![(webgl, false)]
        } else {
            // The explicit WebGL retry covers the rare case where a generic
            // WebGPU adapter exists but none is compatible with this canvas.
            vec![(webgpu | webgl, true), (webgl, false)]
        };

        let mut last_error = String::new();
        let mut adapter: Option<wgpu::Adapter> = None;
        let mut surface: Option<wgpu::Surface<'static>> = None;

        for (backends, detect_webgpu) in backend_attempts {
            log::info!(
                "Trying canvas backends: {:?} (detect_webgpu={})",
                backends,
                detect_webgpu
            );

            let descriptor = canvas_instance_descriptor(backends);
            let instance = if detect_webgpu {
                wgpu::util::new_instance_with_webgpu_detection(descriptor).await
            } else {
                wgpu::Instance::new(descriptor)
            };

            // Create surface from canvas
            let surf = match instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone())) {
                Ok(s) => s,
                Err(e) => {
                    log::warn!("Failed to create surface with {:?}: {}", backends, e);
                    last_error = format!("Surface creation failed: {}", e);
                    continue;
                }
            };

            // Try high performance adapter first (wgpu 27 returns Result)
            if let Ok(adp) = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(&surf),
                    force_fallback_adapter: false,
                })
                .await
            {
                log::info!("Found high-performance adapter: {:?}", adp.get_info());
                adapter = Some(adp);
                surface = Some(surf);
                break;
            }

            // Try low power adapter
            if let Ok(adp) = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    compatible_surface: Some(&surf),
                    force_fallback_adapter: false,
                })
                .await
            {
                log::info!("Found low-power adapter: {:?}", adp.get_info());
                adapter = Some(adp);
                surface = Some(surf);
                break;
            }

            // Try fallback (software) adapter constrained to the target surface.
            if let Ok(adp) = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    compatible_surface: Some(&surf),
                    force_fallback_adapter: true,
                })
                .await
            {
                log::info!(
                    "Using software fallback adapter (surface constrained): {:?}",
                    adp.get_info()
                );
                adapter = Some(adp);
                surface = Some(surf);
                break;
            }

            last_error = format!("No adapter found for {:?}", backends);
            log::warn!("{}", last_error);
        }

        let adapter = adapter.ok_or_else(|| {
            RenderError::Device(format!(
                "No GPU adapter available. Please try:\n\
                1. Update your graphics drivers\n\
                2. Enable hardware acceleration in browser settings\n\
                3. Ensure browser WebGPU/WebGL2 is not blocked by policy/VM/remote desktop\n\
                4. Try a different browser (Chrome/Edge latest)\n\
                Last error: {}",
                last_error
            ))
        })?;

        let surface = surface
            .ok_or_else(|| RenderError::Device("Failed to create rendering surface".to_string()))?;

        let adapter_info = adapter.get_info();
        log::info!("Canvas renderer using adapter: {:?}", adapter_info);
        let supports_vertex_storage = Self::adapter_supports_vertex_storage(&adapter);
        if !supports_vertex_storage {
            log::warn!(
                "Canvas adapter {:?} lacks VERTEX_STORAGE; GPU-driven culling path disabled",
                adapter_info.backend
            );
        }

        // Always request limits that the selected adapter actually supports.
        // This avoids WebGL fallback failing on compute-related limits
        // (e.g. max_compute_workgroups_per_dimension = 0 on WebGL adapters).
        let limits = adapter.limits();
        log::info!(
            "Using adapter-reported limits for {:?} backend (max_compute_workgroups_per_dimension={})",
            adapter_info.backend,
            limits.max_compute_workgroups_per_dimension
        );

        let requested_features = Self::optional_device_features(&adapter);

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Canvas CAD Renderer Device"),
                required_features: requested_features,
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::Performance,
                experimental_features: Default::default(),
                trace: Default::default(),
            })
            .await
            .map_err(|e| RenderError::Device(format!("Failed to create device: {}", e)))?;

        Self::install_device_callbacks(&device);
        let gpu_timing_context = GpuTimingContext::new(&device, &queue);

        // Create buffer manager
        let buffer_manager = BufferManager::new();

        // Create view uniform buffer and bind group layout
        let view_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
                label: Some("view_bind_group_layout"),
            });

        let visibility_bind_group_layout =
            Self::create_visibility_bind_group_layout(&device, supports_vertex_storage);

        let view_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("View Uniform Buffer"),
            size: 160,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (fault_injected_surface_error, fault_injection_period) =
            Self::resolve_surface_fault_injection();

        let mut renderer = Self {
            adapter,
            device,
            queue,
            surface: None,
            surface_config: None,
            line_pipeline_msaa: None,
            circle_pipeline_msaa: None,
            line_pipeline_no_msaa: None,
            circle_pipeline_no_msaa: None,
            line_pipeline_msaa_gpu: None,
            circle_pipeline_msaa_gpu: None,
            line_pipeline_no_msaa_gpu: None,
            circle_pipeline_no_msaa_gpu: None,
            gpu_timing_context,
            tessellated_line_pipeline_msaa: None,
            tessellated_line_pipeline_no_msaa: None,
            triangle_pipeline_msaa: None,
            triangle_pipeline_no_msaa: None,

            msaa_texture: None,
            msaa_texture_view: None,
            msaa_sample_count: 1, // TEMPORARILY DISABLE MSAA
            msaa_enabled: false,
            resize_frame_count: 0,
            buffer_manager,
            batch_manager: BatchManager::new(),
            spatial_index: SpatialIndex::new(),
            lod_manager: LodManager::new(),
            incremental_renderer: IncrementalRenderer::new(),
            geometry_processor: crate::GeometryProcessor::new(),
            text_renderer: None,
            lineweight_resolver: LineweightResolver::new(),
            per_layer_buffer_manager: crate::PerLayerBufferManager::new(),
            view_uniform_buffer,
            view_bind_group: None,
            view_bind_group_layout,
            visibility_bind_group: None,
            visibility_bind_group_layout,
            geometry: GeometryData::new(),
            viewport_width: 800,
            viewport_height: 600,
            view_transform: ViewTransform::identity(),
            // GPU-driven rendering (disabled for WebGPU)
            gpu_culling_system: None,
            indirect_draw_system: None,
            use_gpu_driven_rendering: false,
            // Persistent buffers (disabled for WebGPU)
            persistent_line_buffer: None,
            persistent_circle_buffer: None,
            use_persistent_buffers: false,
            entity_line_offsets: std::collections::HashMap::new(),
            entity_circle_offsets: std::collections::HashMap::new(),
            // Render bundle cache (disabled for WebGPU)
            render_bundle_cache: None,
            layer_version_tracker: crate::LayerVersionTracker::new(),
            use_render_bundles: false,
            // Large coordinate precision
            precision_system: crate::LargeCoordinatePrecisionSystem::new(),
            // Adaptive quality (use low tier for WebGPU)
            adaptive_quality: crate::AdaptiveQualitySystem::new(crate::GpuTier::Low),
            // Render quality and tessellation
            render_quality: RenderQuality::Draft,
            render_theme: RenderTheme::Dark,
            tessellation_cache: TessellationCache::new(),
            last_rebuild_zoom: 1.0,
            deferred_rebuild: None,
            culling_cache: Some(CullingCache::new()),
            highlighted_entities: std::collections::HashSet::new(),
            highlight_color: [0.0, 1.0, 1.0, 1.0], // Cyan highlight
            prehighlighted_entities: std::collections::HashSet::new(),
            prehighlight_color: [1.0, 0.8, 0.0, 1.0], // Amber preselect
            render_state: RenderState::default(),
            line_instance_scratch: Vec::new(),
            circle_instance_scratch: Vec::new(),
            triangle_instance_scratch: Vec::new(),
            text_cull_buffer: Vec::new(),
            selection_overlay_line_buffer: None,
            selection_overlay_circle_buffer: None,
            selection_overlay_triangle_buffer: None,
            selection_overlay_line_count: 0,
            selection_overlay_circle_count: 0,
            selection_overlay_triangle_count: 0,
            selection_overlay_dirty: true,
            selection_overlay_enabled: adapter_info.backend != wgpu::Backend::Gl,
            selection_mask: SelectionMask::default(),
            selection_overlay_line_scratch: Vec::new(),
            selection_overlay_circle_scratch: Vec::new(),
            selection_overlay_triangle_scratch: Vec::new(),
            fault_injected_surface_error,
            fault_injection_period,
            fault_injection_frame_index: 0,
            degradation_state: if adapter_info.backend == wgpu::Backend::Gl {
                RendererDegradationState::GlFallback
            } else {
                RendererDegradationState::WebGpuPrimary
            },
        };

        // Initialize surface with canvas dimensions
        let width = canvas.width();
        let height = canvas.height();
        renderer.init_surface(surface, width, height)?;

        Ok(renderer)
    }

    /// Create a new CAD renderer for WebAssembly with a winit window
    #[cfg(target_arch = "wasm32")]
    pub async fn new_for_web(
        window: std::sync::Arc<winit::window::Window>,
    ) -> Result<Self, RenderError> {
        // Initialize WGPU instance with WebGPU backend, with WebGL2 fallback
        log::info!("Initializing WGPU with BROWSER_WEBGPU backend for window");

        // Try WebGPU first, then fall back to WebGL2
        let backends = wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL;

        let instance = wgpu::Instance::new(instance_descriptor(backends));
        // Create surface from window
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| RenderError::Device(format!("Failed to create surface: {}", e)))?;

        // Request adapter with high performance preference
        // First try without fallback adapter
        let adapter = match instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
        {
            Ok(adapter) => {
                log::info!("Found adapter: {:?}", adapter.get_info());
                adapter
            }
            Err(e) => {
                log::warn!(
                    "No high-performance adapter found: {}, trying fallback...",
                    e
                );
                // Try with fallback adapter (software rendering)
                match instance
                    .request_adapter(&wgpu::RequestAdapterOptions {
                        power_preference: wgpu::PowerPreference::LowPower,
                        compatible_surface: Some(&surface),
                        force_fallback_adapter: true,
                    })
                    .await
                {
                    Ok(adapter) => {
                        log::info!("Using fallback adapter: {:?}", adapter.get_info());
                        adapter
                    }
                    Err(e2) => {
                        return Err(RenderError::Device(format!(
                            "Failed to find suitable adapter: {}",
                            e2
                        )));
                    }
                }
            }
        };

        let adapter_info = adapter.get_info();
        log::info!("Window renderer using adapter: {:?}", adapter_info);
        let supports_vertex_storage = Self::adapter_supports_vertex_storage(&adapter);
        if !supports_vertex_storage {
            log::warn!(
                "Window adapter {:?} lacks VERTEX_STORAGE; GPU-driven culling path disabled",
                adapter_info.backend
            );
        }

        // Always request limits that the selected adapter actually supports.
        let limits = adapter.limits();
        log::info!(
            "Using adapter-reported limits for {:?} backend (max_compute_workgroups_per_dimension={})",
            adapter_info.backend,
            limits.max_compute_workgroups_per_dimension
        );

        let requested_features = Self::optional_device_features(&adapter);

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Window CAD Renderer Device"),
                required_features: requested_features,
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::Performance,
                experimental_features: Default::default(),
                trace: Default::default(),
            })
            .await
            .map_err(|e| RenderError::Device(format!("Failed to create device: {}", e)))?;

        Self::install_device_callbacks(&device);
        let gpu_timing_context = GpuTimingContext::new(&device, &queue);

        // Create buffer manager
        let buffer_manager = BufferManager::new();

        // Create view uniform buffer and bind group layout
        let view_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
                label: Some("view_bind_group_layout"),
            });

        let visibility_bind_group_layout =
            Self::create_visibility_bind_group_layout(&device, supports_vertex_storage);

        let view_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("View Uniform Buffer"),
            size: 160,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (fault_injected_surface_error, fault_injection_period) =
            Self::resolve_surface_fault_injection();

        let mut renderer = Self {
            adapter,
            device,
            queue,
            surface: None,
            surface_config: None,
            line_pipeline_msaa: None,
            circle_pipeline_msaa: None,
            line_pipeline_no_msaa: None,
            circle_pipeline_no_msaa: None,
            line_pipeline_msaa_gpu: None,
            circle_pipeline_msaa_gpu: None,
            line_pipeline_no_msaa_gpu: None,
            circle_pipeline_no_msaa_gpu: None,
            gpu_timing_context,
            tessellated_line_pipeline_msaa: None,
            tessellated_line_pipeline_no_msaa: None,
            triangle_pipeline_msaa: None,
            triangle_pipeline_no_msaa: None,

            msaa_texture: None,
            msaa_texture_view: None,
            msaa_sample_count: 1, // TEMPORARILY DISABLE MSAA
            msaa_enabled: false,
            resize_frame_count: 0,
            buffer_manager,
            batch_manager: BatchManager::new(),
            spatial_index: SpatialIndex::new(),
            lod_manager: LodManager::new(),
            incremental_renderer: IncrementalRenderer::new(),
            geometry_processor: crate::GeometryProcessor::new(),
            text_renderer: None,
            lineweight_resolver: LineweightResolver::new(),
            per_layer_buffer_manager: crate::PerLayerBufferManager::new(),
            view_uniform_buffer,
            view_bind_group: None,
            view_bind_group_layout,
            visibility_bind_group: None,
            visibility_bind_group_layout,
            geometry: GeometryData::new(),
            viewport_width: 800,
            viewport_height: 600,
            view_transform: ViewTransform::identity(),
            // GPU-driven rendering (disabled for WebGPU)
            gpu_culling_system: None,
            indirect_draw_system: None,
            use_gpu_driven_rendering: false,
            // Persistent buffers (disabled for WebGPU)
            persistent_line_buffer: None,
            persistent_circle_buffer: None,
            use_persistent_buffers: false,
            entity_line_offsets: std::collections::HashMap::new(),
            entity_circle_offsets: std::collections::HashMap::new(),
            // Render bundle cache (disabled for WebGPU)
            render_bundle_cache: None,
            layer_version_tracker: crate::LayerVersionTracker::new(),
            use_render_bundles: false,
            // Large coordinate precision
            precision_system: crate::LargeCoordinatePrecisionSystem::new(),
            // Adaptive quality (use low tier for WebGPU)
            adaptive_quality: crate::AdaptiveQualitySystem::new(crate::GpuTier::Low),
            // Render quality and tessellation
            render_quality: RenderQuality::Draft,
            render_theme: RenderTheme::Dark,
            tessellation_cache: TessellationCache::new(),
            last_rebuild_zoom: 1.0,
            deferred_rebuild: None,
            culling_cache: Some(CullingCache::new()),
            highlighted_entities: std::collections::HashSet::new(),
            highlight_color: [0.0, 1.0, 1.0, 1.0], // Cyan highlight
            prehighlighted_entities: std::collections::HashSet::new(),
            prehighlight_color: [1.0, 0.8, 0.0, 1.0], // Amber preselect
            render_state: RenderState::default(),
            line_instance_scratch: Vec::new(),
            circle_instance_scratch: Vec::new(),
            triangle_instance_scratch: Vec::new(),
            text_cull_buffer: Vec::new(),
            selection_overlay_line_buffer: None,
            selection_overlay_circle_buffer: None,
            selection_overlay_triangle_buffer: None,
            selection_overlay_line_count: 0,
            selection_overlay_circle_count: 0,
            selection_overlay_triangle_count: 0,
            selection_overlay_dirty: true,
            selection_overlay_enabled: adapter_info.backend != wgpu::Backend::Gl,
            selection_mask: SelectionMask::default(),
            selection_overlay_line_scratch: Vec::new(),
            selection_overlay_circle_scratch: Vec::new(),
            selection_overlay_triangle_scratch: Vec::new(),
            fault_injected_surface_error,
            fault_injection_period,
            fault_injection_frame_index: 0,
            degradation_state: if adapter_info.backend == wgpu::Backend::Gl {
                RendererDegradationState::GlFallback
            } else {
                RendererDegradationState::WebGpuPrimary
            },
        };

        // Initialize surface
        let size = window.inner_size();
        renderer.init_surface(surface, size.width, size.height)?;

        Ok(renderer)
    }

    /// Create a new CAD renderer with a window (desktop application)
    pub async fn new_with_window(
        window: std::sync::Arc<winit::window::Window>,
    ) -> Result<Self, RenderError> {
        // Get backend configuration with platform-specific defaults
        let backends = std::env::var("WGPU_BACKEND")
            .ok()
            .and_then(|s| match s.to_lowercase().as_str() {
                "vulkan" => Some(wgpu::Backends::VULKAN),
                "dx12" | "dx" => Some(wgpu::Backends::DX12),
                "metal" => Some(wgpu::Backends::METAL),
                "gl" | "opengl" => Some(wgpu::Backends::GL),
                "primary" => Some(wgpu::Backends::PRIMARY),
                "all" => Some(wgpu::Backends::all()),
                _ => None,
            })
            .unwrap_or_else(|| {
                // Platform-specific defaults
                #[cfg(target_os = "windows")]
                {
                    wgpu::Backends::DX12
                }
                #[cfg(target_os = "linux")]
                {
                    wgpu::Backends::VULKAN
                }
                #[cfg(target_os = "macos")]
                {
                    wgpu::Backends::METAL
                }
                #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
                {
                    wgpu::Backends::PRIMARY
                }
            });

        // Initialize WGPU instance
        let instance = wgpu::Instance::new(instance_descriptor(backends));

        // Create surface from window
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| RenderError::Device(format!("Failed to create surface: {}", e)))?;

        // Request adapter
        let adapter = match instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
        {
            Ok(adapter) => adapter,
            Err(e) => {
                return Err(RenderError::Device(format!(
                    "Failed to find suitable adapter: {}",
                    e
                )));
            }
        };

        log::info!("Using adapter: {:?}", adapter.get_info());

        // Request device and queue with optimized limits
        let adapter_info = adapter.get_info();
        let mut limits = adapter.limits();

        if adapter_info.backend == wgpu::Backend::BrowserWebGpu {
            log::info!("Using WebGPU with conservative limits");
            limits.max_buffer_size = limits.max_buffer_size.min(256 * 1024 * 1024);
            limits.max_storage_buffer_binding_size = limits
                .max_storage_buffer_binding_size
                .min(128 * 1024 * 1024);
        } else {
            log::info!(
                "Using native backend ({:?}) with high limits",
                adapter_info.backend
            );
            limits.max_buffer_size = limits.max_buffer_size.min(1024 * 1024 * 1024);
            limits.max_storage_buffer_binding_size = limits
                .max_storage_buffer_binding_size
                .min(512 * 1024 * 1024);
        }

        limits.max_uniform_buffer_binding_size =
            limits.max_uniform_buffer_binding_size.min(64 * 1024);
        limits.max_vertex_buffers = limits.max_vertex_buffers.min(16);
        limits.max_vertex_attributes = limits.max_vertex_attributes.min(32);
        limits.max_vertex_buffer_array_stride = limits.max_vertex_buffer_array_stride.min(2048);

        let requested_features = Self::optional_device_features(&adapter);

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("CAD Renderer Device"),
                required_features: requested_features,
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::Performance,
                experimental_features: Default::default(),
                trace: Default::default(),
            })
            .await
            .map_err(|e| RenderError::Device(format!("Failed to create device: {}", e)))?;

        Self::install_device_callbacks(&device);
        let gpu_timing_context = GpuTimingContext::new(&device, &queue);

        log::info!(
            "Device created successfully with backend: {:?}",
            adapter_info.backend
        );

        let supports_vertex_storage = Self::adapter_supports_vertex_storage(&adapter);
        if !supports_vertex_storage {
            log::warn!(
                "Adapter {:?} lacks VERTEX_STORAGE; GPU-driven culling path disabled",
                adapter_info.backend
            );
        }

        // Create buffer manager
        let buffer_manager = BufferManager::new();

        // Create view uniform buffer and bind group layout
        let view_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
                label: Some("view_bind_group_layout"),
            });

        let visibility_bind_group_layout =
            Self::create_visibility_bind_group_layout(&device, supports_vertex_storage);

        let view_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("View Uniform Buffer"),
            size: 160,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (fault_injected_surface_error, fault_injection_period) =
            Self::resolve_surface_fault_injection();

        let mut renderer = Self {
            adapter,
            device,
            queue,
            surface: None,
            surface_config: None,
            line_pipeline_msaa: None,
            circle_pipeline_msaa: None,
            line_pipeline_no_msaa: None,
            circle_pipeline_no_msaa: None,
            line_pipeline_msaa_gpu: None,
            circle_pipeline_msaa_gpu: None,
            line_pipeline_no_msaa_gpu: None,
            circle_pipeline_no_msaa_gpu: None,
            gpu_timing_context,
            tessellated_line_pipeline_msaa: None,
            tessellated_line_pipeline_no_msaa: None,
            triangle_pipeline_msaa: None,
            triangle_pipeline_no_msaa: None,

            msaa_texture: None,
            msaa_texture_view: None,
            msaa_sample_count: 1, // TEMPORARILY DISABLE MSAA
            msaa_enabled: false,
            resize_frame_count: 0,
            buffer_manager,
            batch_manager: BatchManager::new(),
            spatial_index: SpatialIndex::new(),
            lod_manager: LodManager::new(),
            incremental_renderer: IncrementalRenderer::new(),
            geometry_processor: crate::GeometryProcessor::new(),
            text_renderer: None,
            lineweight_resolver: LineweightResolver::new(),
            per_layer_buffer_manager: crate::PerLayerBufferManager::new(),
            view_uniform_buffer,
            view_bind_group: None,
            view_bind_group_layout,
            visibility_bind_group: None,
            visibility_bind_group_layout,
            geometry: GeometryData::new(),
            viewport_width: 800,
            viewport_height: 600,
            view_transform: ViewTransform::identity(),
            gpu_culling_system: None,
            indirect_draw_system: None,
            use_gpu_driven_rendering: false,
            persistent_line_buffer: None,
            persistent_circle_buffer: None,
            use_persistent_buffers: false,
            entity_line_offsets: std::collections::HashMap::new(),
            entity_circle_offsets: std::collections::HashMap::new(),
            render_bundle_cache: None,
            layer_version_tracker: crate::LayerVersionTracker::new(),
            use_render_bundles: false,
            precision_system: crate::LargeCoordinatePrecisionSystem::new(),
            adaptive_quality: crate::AdaptiveQualitySystem::new(crate::GpuTier::Medium),
            render_quality: RenderQuality::Draft,
            render_theme: RenderTheme::Dark,
            tessellation_cache: TessellationCache::new(),
            last_rebuild_zoom: 1.0,
            deferred_rebuild: None,
            culling_cache: Some(CullingCache::new()),
            highlighted_entities: std::collections::HashSet::new(),
            highlight_color: [0.0, 1.0, 1.0, 1.0], // Cyan highlight
            prehighlighted_entities: std::collections::HashSet::new(),
            prehighlight_color: [1.0, 0.8, 0.0, 1.0], // Amber preselect
            render_state: RenderState::default(),
            line_instance_scratch: Vec::new(),
            circle_instance_scratch: Vec::new(),
            triangle_instance_scratch: Vec::new(),
            text_cull_buffer: Vec::new(),
            selection_overlay_line_buffer: None,
            selection_overlay_circle_buffer: None,
            selection_overlay_triangle_buffer: None,
            selection_overlay_line_count: 0,
            selection_overlay_circle_count: 0,
            selection_overlay_triangle_count: 0,
            selection_overlay_dirty: true,
            selection_overlay_enabled: adapter_info.backend != wgpu::Backend::Gl,
            selection_mask: SelectionMask::default(),
            selection_overlay_line_scratch: Vec::new(),
            selection_overlay_circle_scratch: Vec::new(),
            selection_overlay_triangle_scratch: Vec::new(),
            fault_injected_surface_error,
            fault_injection_period,
            fault_injection_frame_index: 0,
            degradation_state: if adapter_info.backend == wgpu::Backend::Gl {
                RendererDegradationState::GlFallback
            } else {
                RendererDegradationState::WebGpuPrimary
            },
        };

        // Configure surface directly (avoid adapter ID mismatch)
        let size = window.inner_size();
        let surface_caps = surface.get_capabilities(&renderer.adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        // Select best present mode - prefer Fifo (VSync) for stable rendering
        // Fifo is always supported per spec, prevents tearing and flickering
        let present_mode = if surface_caps
            .present_modes
            .contains(&wgpu::PresentMode::Fifo)
        {
            wgpu::PresentMode::Fifo
        } else {
            surface_caps.present_modes[0]
        };

        log::info!("Using present_mode: {:?}", present_mode);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width,
            height: size.height,
            present_mode,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };

        surface.configure(&renderer.device, &config);

        renderer.surface = Some(surface);
        renderer.surface_config = Some(config);
        renderer.viewport_width = size.width;
        renderer.viewport_height = size.height;

        // Initialize quad buffers
        renderer.buffer_manager.init_quad_buffers(&renderer.device);

        // Create render pipelines
        renderer.create_render_pipelines()?;

        // Create view bind group
        renderer.create_view_bind_group();

        // Update view uniform
        renderer.update_view_uniform();

        Ok(renderer)
    }

    /// Update scene with new geometry data
    pub fn update_scene(&mut self, scene: &crate::Scene) -> Result<(), RenderError> {
        // Extract geometry from scene
        let geometry = scene.get_geometry();
        self.set_geometry(geometry);
        Ok(())
    }

    /// Resize the renderer viewport
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), RenderError> {
        if width == 0 || height == 0 {
            return Ok(());
        }

        if self.viewport_width == width && self.viewport_height == height {
            return Ok(());
        }

        // Mark viewport as dirty for event-driven rendering only when the
        // backing-store size actually changed. Reconfiguring an unchanged
        // WebGPU canvas wastes a frame and may invalidate its current texture.
        self.render_state.invalidate_viewport();
        self.set_viewport(width, height);
        Ok(())
    }

    // ========================================================================
    // Event-Driven Rendering API (AutoCAD/SolidWorks/Blender style)
    // ========================================================================

    /// Check if rendering is needed (dirty state or deferred renderer work).
    /// Use this in the render loop to skip unnecessary renders
    #[inline]
    pub fn needs_render(&self) -> bool {
        self.render_state.needs_render() || self.deferred_rebuild.is_some()
    }

    /// Get current render state for debugging
    pub fn render_state(&self) -> &RenderState {
        &self.render_state
    }

    /// Force a render on next frame (mark all dirty)
    pub fn invalidate(&mut self) {
        self.render_state.invalidate_view();
        self.render_state.invalidate_geometry();
    }

    /// Mark view as dirty (call after pan/zoom/rotate)
    #[inline]
    pub fn invalidate_view(&mut self) {
        self.render_state.invalidate_view();
    }

    /// Mark geometry as dirty (call after entity changes)
    #[inline]
    pub fn invalidate_geometry(&mut self) {
        self.render_state.invalidate_geometry();
    }

    /// Mark layers as dirty (call after visibility changes)
    #[inline]
    pub fn invalidate_layers(&mut self) {
        self.render_state.invalidate_layers();
    }

    /// Mark selection as dirty (call after selection changes)
    #[inline]
    pub fn invalidate_selection(&mut self) {
        self.render_state.invalidate_selection();
        self.selection_overlay_dirty = true;
    }

    /// Get frame count since initialization
    pub fn frame_count(&self) -> u64 {
        self.render_state.frame_count
    }

    /// Render with a specific view transform
    pub fn render_with_transform(
        &mut self,
        view_transform: &hycad_core_types::ViewTransform,
    ) -> Result<(), RenderError> {
        // Convert from core types ViewTransform to renderer ViewTransform
        let renderer_transform = ViewTransform {
            translation: glam::Vec2::new(
                view_transform.translation.x as f32,
                view_transform.translation.y as f32,
            ),
            scale: view_transform.scale as f32,
            rotation: view_transform.rotation as f32,
        };

        log::debug!(
            "render_with_transform: translation=({:.2}, {:.2}), scale={:.6}, viewport={}x{}",
            renderer_transform.translation.x,
            renderer_transform.translation.y,
            renderer_transform.scale,
            self.viewport_width,
            self.viewport_height
        );

        self.set_view_transform(renderer_transform);
        self.render()
    }

    // ========== Lineweight Display Control ==========

    /// Set whether lineweight display is enabled
    /// When disabled, all lines render at 1px width
    pub fn set_lineweight_display_enabled(&mut self, enabled: bool) {
        self.lineweight_resolver.set_display_enabled(enabled);
        // Rebuild buffers with new lineweight settings
        self.update_buffers();
    }

    /// Get whether lineweight display is enabled
    pub fn is_lineweight_display_enabled(&self) -> bool {
        self.lineweight_resolver.is_display_enabled()
    }

    /// Set the lineweight display scale factor (0.5 - 3.0)
    pub fn set_lineweight_scale(&mut self, scale: f32) {
        self.lineweight_resolver.set_display_scale(scale);
        // Rebuild buffers with new scale
        self.update_buffers();
    }

    /// Get the current lineweight display scale factor
    pub fn lineweight_scale(&self) -> f32 {
        self.lineweight_resolver.display_scale()
    }

    /// Toggle lineweight display mode
    /// Returns the new enabled state
    pub fn toggle_lineweight_display(&mut self) -> bool {
        let new_state = !self.lineweight_resolver.is_display_enabled();
        self.set_lineweight_display_enabled(new_state);
        new_state
    }

    /// Get the lineweight resolver for external use
    pub fn lineweight_resolver(&self) -> &LineweightResolver {
        &self.lineweight_resolver
    }

    /// Get mutable lineweight resolver
    pub fn lineweight_resolver_mut(&mut self) -> &mut LineweightResolver {
        &mut self.lineweight_resolver
    }

    // ========== LTSCALE (Linetype Scale) Control ==========

    /// Set the global linetype scale (LTSCALE)
    /// This affects all linetype patterns (dashed, dotted, etc.)
    /// AutoCAD default is 1.0
    /// Smaller values = shorter dashes/gaps, larger values = longer dashes/gaps
    pub fn set_ltscale(&mut self, scale: f64) {
        self.batch_manager.set_ltscale(scale);
        self.update_buffers();
    }

    /// Get the current LTSCALE value
    pub fn ltscale(&self) -> f64 {
        self.batch_manager.ltscale()
    }

    /// Update the view scale for dynamic linetype adjustment
    /// This should be called when zoom level changes significantly
    /// It helps keep linetype patterns visible at different zoom levels
    pub fn update_linetype_view_scale(&mut self, view_scale: f64) {
        self.batch_manager.set_view_scale(view_scale);
    }

    // ========== GPU-Driven Rendering ==========

    /// Initialize GPU-driven rendering systems
    /// This enables GPU culling and indirect draw for better performance with large datasets
    pub fn init_gpu_driven_rendering(&mut self, max_instances: u32) {
        if !Self::adapter_supports_vertex_storage(&self.adapter) {
            self.use_gpu_driven_rendering = false;
            self.visibility_bind_group = None;
            log::warn!(
                "GPU-driven rendering requested but adapter {:?} lacks DownlevelFlags::VERTEX_STORAGE",
                self.adapter.get_info().backend
            );
            return;
        }

        log::info!(
            "Initializing GPU-driven rendering with max {} instances",
            max_instances
        );

        // Initialize GPU culling system
        self.gpu_culling_system = Some(GpuCullingSystem::new(&self.device, max_instances));

        if let Some(ref culling) = self.gpu_culling_system {
            self.visibility_bind_group =
                Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Visibility Bind Group"),
                    layout: &self.visibility_bind_group_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: culling.visibility_buffer().as_entire_binding(),
                    }],
                }));
        }

        // Initialize indirect draw system (2 draw commands: lines and circles)
        self.indirect_draw_system = Some(IndirectDrawSystem::new(&self.device, 2));

        self.use_gpu_driven_rendering = true;
        log::info!("GPU-driven rendering initialized successfully");
    }

    /// Enable or disable GPU-driven rendering
    pub fn set_gpu_driven_rendering(&mut self, enabled: bool) {
        if enabled && !Self::adapter_supports_vertex_storage(&self.adapter) {
            log::warn!(
                "Ignoring GPU-driven enable request: adapter {:?} does not support vertex-stage storage buffers",
                self.adapter.get_info().backend
            );
            self.use_gpu_driven_rendering = false;
            self.visibility_bind_group = None;
            return;
        }

        if enabled && self.gpu_culling_system.is_none() {
            // Auto-initialize with default capacity
            self.init_gpu_driven_rendering(100_000);
        }
        self.use_gpu_driven_rendering = enabled;
        if !enabled {
            self.visibility_bind_group = None;
        }
    }

    /// Check if GPU-driven rendering is enabled
    pub fn is_gpu_driven_rendering(&self) -> bool {
        self.use_gpu_driven_rendering && self.gpu_culling_system.is_some()
    }

    /// Update GPU culling system with current view frustum
    pub fn update_gpu_culling(&mut self) {
        if !self.use_gpu_driven_rendering {
            return;
        }

        if let Some(ref mut culling) = self.gpu_culling_system {
            // Create view frustum from current transform
            let frustum = ViewFrustum::from_view_transform(
                [
                    self.view_transform.translation.x,
                    self.view_transform.translation.y,
                ],
                self.view_transform.scale,
                self.viewport_width as f32,
                self.viewport_height as f32,
            );
            culling.update_frustum(&self.queue, &frustum);
        }
    }

    /// Build AABBs from current geometry for GPU culling
    pub fn build_aabbs_for_culling(&mut self) -> Vec<AABB> {
        let mut aabbs = Vec::new();

        // Build AABBs for line instances
        for line in self.batch_manager.get_line_instances_ref() {
            let min_x = line.start[0].min(line.end[0]) - line.width;
            let min_y = line.start[1].min(line.end[1]) - line.width;
            let max_x = line.start[0].max(line.end[0]) + line.width;
            let max_y = line.start[1].max(line.end[1]) + line.width;
            aabbs.push(AABB::new(min_x, min_y, max_x, max_y));
        }

        // Build AABBs for circle instances
        for circle in self.batch_manager.get_circle_instances_ref() {
            let r = circle.radius + circle.width;
            aabbs.push(AABB::new(
                circle.center[0] - r,
                circle.center[1] - r,
                circle.center[0] + r,
                circle.center[1] + r,
            ));
        }

        aabbs
    }

    /// Setup indirect draw commands for current geometry
    pub fn setup_indirect_draw_commands(&mut self) {
        if let Some(ref mut indirect) = self.indirect_draw_system {
            let line_count = self.buffer_manager.line_instance_count();
            let circle_count = self.buffer_manager.circle_instance_count();

            // Line draw command (index 0)
            if line_count > 0 {
                let line_args = DrawIndexedIndirectArgs::new(6, line_count as u32);
                indirect.set_draw_command(&self.queue, 0, line_args);
            }

            // Circle draw command (index 1)
            if circle_count > 0 {
                let circle_args = DrawIndexedIndirectArgs::new(6, circle_count as u32);
                indirect.set_draw_command(&self.queue, 1, circle_args);
            }
        }
    }

    /// Get the indirect draw system (for advanced usage)
    pub fn indirect_draw_system(&self) -> Option<&IndirectDrawSystem> {
        self.indirect_draw_system.as_ref()
    }

    /// Get the GPU culling system (for advanced usage)
    pub fn gpu_culling_system(&self) -> Option<&GpuCullingSystem> {
        self.gpu_culling_system.as_ref()
    }

    /// Update tessellation configuration based on current zoom level
    /// This should be called when zoom changes to adjust tessellation quality
    pub fn update_tessellation_for_zoom(&mut self) {
        let zoom_level = self.view_transform.scale;

        // Update LOD manager with zoom level
        self.lod_manager.update_zoom(zoom_level);

        // Log zoom-based tessellation update
        log::debug!(
            "Tessellation config updated for zoom level: {:.4}",
            zoom_level
        );
    }

    // ========== Device/Queue Access for External Rendering ==========

    /// Get a reference to the WGPU device
    /// Useful for external renderers (e.g., egui) that need to share the device
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// Get a reference to the WGPU queue
    /// Useful for external renderers (e.g., egui) that need to share the queue
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Get the current surface format
    /// Returns None if surface is not initialized
    pub fn surface_format(&self) -> Option<wgpu::TextureFormat> {
        self.surface_config.as_ref().map(|c| c.format)
    }

    /// Get the current viewport dimensions
    pub fn viewport_size(&self) -> (u32, u32) {
        (self.viewport_width, self.viewport_height)
    }

    /// Get the current surface texture for external rendering
    /// This allows external renderers (e.g., egui) to render on top of CAD content
    /// Returns the texture and its view, or an error if surface is not available
    pub fn get_current_frame(&self) -> Result<wgpu::SurfaceTexture, RenderError> {
        let surface = self
            .surface
            .as_ref()
            .ok_or_else(|| RenderError::Device("Surface not initialized".to_string()))?;

        acquire_surface_texture(surface).map_err(RenderError::from)
    }

    /// Create a command encoder for external use
    pub fn create_command_encoder(&self, label: &str) -> wgpu::CommandEncoder {
        self.device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) })
    }

    /// Submit command buffers to the queue
    pub fn submit_commands(&self, commands: impl IntoIterator<Item = wgpu::CommandBuffer>) {
        self.queue.submit(commands);
    }

    /// Render CAD content to a provided texture view without presenting
    /// This is useful when you want to composite CAD content with other UI (e.g., egui)
    /// The caller is responsible for presenting the surface texture after all rendering is done
    pub fn render_to_view(&mut self, view: &wgpu::TextureView) -> Result<(), RenderError> {
        let frame_ticket = self.render_state.begin_frame();
        self.maybe_apply_deferred_rebuild();

        // Update view uniform before rendering
        self.update_view_uniform();

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("CAD Render Encoder"),
            });

        {
            // Render pass - render directly to provided view (no MSAA for simplicity in compositing)
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("CAD Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.render_theme.clear_color()),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });

            // Render lines
            let line_count = self.buffer_manager.line_instance_count();
            if let (
                Some(pipeline),
                Some(quad_vertex_buffer),
                Some(quad_index_buffer),
                Some(line_instance_buffer),
            ) = (
                &self.line_pipeline_no_msaa,
                self.buffer_manager.quad_vertex_buffer(),
                self.buffer_manager.quad_index_buffer(),
                self.buffer_manager.line_instance_buffer(),
            ) {
                if line_count > 0 {
                    render_pass.set_pipeline(pipeline);
                    if let Some(bind_group) = &self.view_bind_group {
                        render_pass.set_bind_group(0, bind_group, &[]);
                    }
                    render_pass.set_vertex_buffer(0, quad_vertex_buffer.slice(..));
                    render_pass.set_vertex_buffer(1, line_instance_buffer.slice(..));
                    render_pass
                        .set_index_buffer(quad_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                    render_pass.draw_indexed(0..6, 0, 0..line_count as u32);
                }
            }

            // Render circles
            if let (
                Some(pipeline),
                Some(quad_vertex_buffer),
                Some(quad_index_buffer),
                Some(circle_instance_buffer),
            ) = (
                &self.circle_pipeline_no_msaa,
                self.buffer_manager.quad_vertex_buffer(),
                self.buffer_manager.quad_index_buffer(),
                self.buffer_manager.circle_instance_buffer(),
            ) {
                let circle_count = self.buffer_manager.circle_instance_count();
                if circle_count > 0 {
                    render_pass.set_pipeline(pipeline);
                    if let Some(bind_group) = &self.view_bind_group {
                        render_pass.set_bind_group(0, bind_group, &[]);
                    }
                    render_pass.set_vertex_buffer(0, quad_vertex_buffer.slice(..));
                    render_pass.set_vertex_buffer(1, circle_instance_buffer.slice(..));
                    render_pass
                        .set_index_buffer(quad_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                    render_pass.draw_indexed(0..6, 0, 0..circle_count as u32);
                }
            }

            // Render filled triangles (hatches, arrows)
            if let Some(pipeline) = &self.triangle_pipeline_no_msaa {
                if let Some(triangle_instance_buffer) =
                    self.buffer_manager.triangle_instance_buffer()
                {
                    let triangle_count = self.buffer_manager.triangle_instance_count();
                    if triangle_count > 0 {
                        render_pass.set_pipeline(pipeline);
                        if let Some(bind_group) = &self.view_bind_group {
                            render_pass.set_bind_group(0, bind_group, &[]);
                        }
                        render_pass.set_vertex_buffer(0, triangle_instance_buffer.slice(..));
                        render_pass.draw(0..3, 0..triangle_count as u32);
                    }
                }
            }
        }

        // Render text if available
        let view_bounds = self.calculate_culling_bounds();
        let mut text_cull_bounds = view_bounds;
        let scale = self.view_transform.scale.abs().max(1.0e-5);
        let world_padding = (TEXT_CULL_SCREEN_PADDING_PX / scale) as f64;
        text_cull_bounds.min.x -= world_padding;
        text_cull_bounds.min.y -= world_padding;
        text_cull_bounds.max.x += world_padding;
        text_cull_bounds.max.y += world_padding;
        self.batch_manager
            .cull_texts_to_bounds_into(&text_cull_bounds, &mut self.text_cull_buffer);
        self.apply_text_selection_highlights();
        let (selected_text_ids, dimension_text_ids) =
            self.build_text_priority_sets(&self.text_cull_buffer);

        let text_outcome = self.text_renderer.as_mut().map(|text_renderer| {
            text_renderer.render(
                &self.device,
                &self.queue,
                &mut encoder,
                view,
                self.viewport_width,
                self.viewport_height,
                &self.text_cull_buffer,
                &self.view_transform,
                self.deferred_rebuild.is_some(),
                &selected_text_ids,
                &dimension_text_ids,
            )
        });
        if let Some(outcome) = text_outcome {
            let rebuild_text_gpu = self.render_state.record_text_frame(&outcome);
            if rebuild_text_gpu {
                if let Some(text_renderer) = self.text_renderer.as_mut() {
                    text_renderer.rebuild_gpu_resources(&self.device, &self.queue);
                }
                self.render_state.record_text_gpu_rebuild();
                self.render_state.invalidate_view();
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));

        self.render_state.finish_frame(frame_ticket);

        Ok(())
    }

    /// Render with a specific view transform to a provided texture view (no present)
    pub fn render_to_view_with_transform(
        &mut self,
        view: &wgpu::TextureView,
        view_transform: &hycad_core_types::ViewTransform,
    ) -> Result<(), RenderError> {
        // Convert from core types ViewTransform to renderer ViewTransform
        let renderer_transform = ViewTransform {
            translation: glam::Vec2::new(
                view_transform.translation.x as f32,
                view_transform.translation.y as f32,
            ),
            scale: view_transform.scale as f32,
            rotation: view_transform.rotation as f32,
        };

        self.set_view_transform(renderer_transform);
        self.render_to_view(view)
    }
}

#[cfg(test)]
mod view_uniform_tests {
    use super::*;

    #[test]
    fn p2_view_uniform_data_has_fixed_layout() {
        let transform = ViewTransform::identity();
        let data = CadRenderer::build_view_uniform_data(&transform, 800, 600);

        assert_eq!(data.len(), 40);
        assert_eq!(data[36], 800.0);
        assert_eq!(data[37], 600.0);
        assert_eq!(data[38], 0.0);
        assert_eq!(data[39], 0.0);
    }

    #[test]
    fn renderer_matrix_matches_core_transform_with_rotation_and_pan() {
        let viewport_width = 1280.0;
        let viewport_height = 720.0;
        let renderer_transform = ViewTransform::new(Vec2::new(31.0, -17.0), 2.75, 0.63);
        let core_transform = hycad_core_types::ViewTransform::new(
            hycad_core_types::Point2D::new(31.0, -17.0),
            2.75,
            0.63,
        );
        let point = hycad_core_types::Point2D::new(123.5, -44.25);

        let matrix = renderer_transform.to_matrix(viewport_width, viewport_height);
        let clip = matrix * glam::Vec4::new(point.x as f32, point.y as f32, 0.0, 1.0);
        let ndc = clip / clip.w;
        let matrix_screen_x = (ndc.x as f64 + 1.0) * viewport_width as f64 * 0.5;
        let matrix_screen_y = (1.0 - ndc.y as f64) * viewport_height as f64 * 0.5;
        let (core_screen_x, core_screen_y) =
            core_transform.world_to_screen(point, viewport_width as f64, viewport_height as f64);

        assert!((matrix_screen_x - core_screen_x).abs() < 1.0e-3);
        assert!((matrix_screen_y - core_screen_y).abs() < 1.0e-3);
    }

    #[test]
    fn rotated_view_center_inverts_canonical_camera_transform() {
        let translation = Vec2::new(80.0, -25.0);
        let rotation = 1.17;
        let center = view_center_world(translation, rotation);
        let (sin_r, cos_r) = rotation.sin_cos();
        let view = Vec2::new(
            center.x * cos_r - center.y * sin_r,
            center.x * sin_r + center.y * cos_r,
        ) + translation;

        assert!(view.length() < 1.0e-4);
    }
}

#[cfg(test)]
mod render_state_transaction_tests {
    use super::*;

    fn text_outcome(status: crate::TextFrameStatus, hard_failure: bool) -> crate::TextFrameOutcome {
        crate::TextFrameOutcome {
            status,
            input_text_count: 1,
            candidate_text_count: 1,
            encoded_text_count: if status == crate::TextFrameStatus::Complete {
                1
            } else {
                0
            },
            subpixel_culled_text_count: 0,
            invalid_text_count: 0,
            offscreen_text_count: 0,
            density_culled_text_count: 0,
            atlas_rejected_text_count: 0,
            hard_failure,
            reason: (status != crate::TextFrameStatus::Complete)
                .then(|| "injected text failure".to_string()),
        }
    }

    #[test]
    fn invalidation_raised_during_frame_survives_completion() {
        let mut state = RenderState::default();
        let ticket = state.begin_frame();

        // Models blank-frame recovery or another renderer-side follow-up.
        state.invalidate_view();
        state.finish_frame(ticket);

        assert!(state.needs_render());
        assert!(state.view_dirty);
        assert_eq!(state.frame_count, 1);
    }

    #[test]
    fn frame_completion_consumes_unchanged_dirty_state() {
        let mut state = RenderState::default();
        let ticket = state.begin_frame();

        state.finish_frame(ticket);

        assert!(!state.needs_render());
        assert_eq!(state.frame_count, 1);
    }

    #[test]
    fn recoverable_text_work_survives_frame_completion() {
        let mut state = RenderState::default();
        state.mark_clean();
        let ticket = state.begin_frame();

        let rebuild =
            state.record_text_frame(&text_outcome(crate::TextFrameStatus::Recoverable, true));
        state.finish_frame(ticket);

        assert!(!rebuild);
        assert!(state.text_pending);
        assert!(state.needs_render());
        assert_eq!(state.text_recovery_attempts, 1);
    }

    #[test]
    fn complete_text_frame_stops_recovery_scheduler() {
        let mut state = RenderState::default();
        state.mark_clean();
        state.record_text_frame(&text_outcome(crate::TextFrameStatus::Recoverable, false));

        state.record_text_frame(&text_outcome(crate::TextFrameStatus::Complete, false));

        assert!(!state.text_pending);
        assert_eq!(state.text_recovery_attempts, 0);
        assert_eq!(state.last_text_error, "none");
    }

    #[test]
    fn repeated_hard_text_failures_request_one_gpu_rebuild() {
        let mut state = RenderState::default();
        state.mark_clean();
        let failure = text_outcome(crate::TextFrameStatus::Recoverable, true);

        assert!(!state.record_text_frame(&failure));
        assert!(!state.record_text_frame(&failure));
        assert!(state.record_text_frame(&failure));

        state.record_text_gpu_rebuild();
        assert_eq!(state.text_gpu_rebuilds, 1);
        assert_eq!(state.text_recovery_attempts, 0);
        assert!(state.text_pending);
    }

    #[test]
    fn deferred_rebuild_reschedule_merges_required_work() {
        let mut request = DeferredRebuild::new(false, None);
        request.reschedule(true, Some(8.0));

        assert!(request.clear_geometry_cache);
        assert_eq!(request.tessellation_zoom, Some(8.0));
        assert_eq!(request.remaining_frames, DEFERRED_REBUILD_DELAY_FRAMES);
    }

    #[test]
    fn rotated_view_culling_bounds_cover_visible_corners() {
        let (half_x, half_y) = rotated_view_aabb_half_extents(800, 600, 1.0, 0.0, 0.0);
        assert!((half_x - 400.0).abs() < 1.0e-4);
        assert!((half_y - 300.0).abs() < 1.0e-4);

        let (rotated_x, rotated_y) =
            rotated_view_aabb_half_extents(800, 600, 1.0, std::f32::consts::FRAC_PI_2, 0.0);
        assert!((rotated_x - 300.0).abs() < 1.0e-3);
        assert!((rotated_y - 400.0).abs() < 1.0e-3);

        let (buffered_x, buffered_y) = rotated_view_aabb_half_extents(800, 600, 1.0, 0.0, 0.2);
        assert!((buffered_x - 480.0).abs() < 1.0e-3);
        assert!((buffered_y - 360.0).abs() < 1.0e-3);
    }
}

#[cfg(test)]
mod deferred_rebuild_tests {
    use super::*;

    #[tokio::test]
    async fn deferred_zoom_rebuild_waits_for_stability() {
        let mut renderer = match CadRenderer::new().await {
            Ok(renderer) => renderer,
            Err(err) => {
                eprintln!("Skipping test (renderer init failed): {err}");
                return;
            }
        };

        let mut transform = renderer.view_transform().clone();
        transform.scale *= 2.0;
        renderer.set_view_transform(transform);

        let request = renderer
            .deferred_rebuild
            .as_ref()
            .expect("zoom should schedule deferred rebuild");
        assert_eq!(request.remaining_frames, DEFERRED_REBUILD_DELAY_FRAMES);

        // This is the on-demand scheduler contract: pending internal work must
        // remain visible even after the triggering dirty flags are consumed.
        renderer.render_state.mark_clean();
        assert!(renderer.needs_render());

        renderer.maybe_apply_deferred_rebuild();
        let request = renderer
            .deferred_rebuild
            .as_ref()
            .expect("rebuild should still be stabilizing");
        assert_eq!(
            request.remaining_frames,
            DEFERRED_REBUILD_DELAY_FRAMES.saturating_sub(1)
        );
        assert!(renderer.needs_render());

        renderer.maybe_apply_deferred_rebuild();
        renderer.maybe_apply_deferred_rebuild();

        assert!(renderer.deferred_rebuild.is_none());
        assert!(renderer.needs_render());
        renderer.render_state.mark_clean();
        assert!(!renderer.needs_render());

        // Trackpad-style small deltas must accumulate against the last stable
        // rebuild, rather than comparing only adjacent input events.
        let mut transform = renderer.view_transform().clone();
        for scale in [2.02, 2.10, 2.18] {
            transform.scale = scale;
            renderer.set_view_transform(transform.clone());
            assert!(renderer.deferred_rebuild.is_none());
        }
        transform.scale = 2.24;
        renderer.set_view_transform(transform);
        assert!(renderer.deferred_rebuild.is_some());

        // Continued scale input restarts the finite stabilization window.
        renderer.maybe_apply_deferred_rebuild();
        let mut transform = renderer.view_transform().clone();
        transform.scale = 2.25;
        renderer.set_view_transform(transform);
        let request = renderer
            .deferred_rebuild
            .as_ref()
            .expect("pending rebuild should survive continuous scale input");
        assert_eq!(request.remaining_frames, DEFERRED_REBUILD_DELAY_FRAMES);
    }
}

#[cfg(test)]
mod layer_visibility_delta_tests {
    use super::*;
    use crate::{Entity, Layer, LineStyle, Point2D};
    use uuid::Uuid;

    fn line(index: u128) -> Entity {
        Entity::Line {
            id: Uuid::from_u128(index),
            start: Point2D::new(index as f64, 0.0),
            end: Point2D::new(index as f64 + 1.0, 1.0),
            style: LineStyle::default(),
            layer: "Editable".to_string(),
        }
    }

    fn toggle_to(renderer: &mut CadRenderer, layer: &str, visible: bool) {
        assert_eq!(renderer.toggle_layer_visibility(layer), Some(visible));
    }

    #[tokio::test]
    #[ignore = "requires a native GPU backend; run explicitly with --ignored"]
    async fn layer_visibility_survives_added_geometry_deltas() {
        let mut renderer = CadRenderer::new()
            .await
            .expect("this explicit GPU regression requires a native renderer backend");
        let setters: [(&str, fn(&mut CadRenderer, &str, bool)); 3] = [
            ("set", CadRenderer::set_layer_visibility),
            ("fast", CadRenderer::set_layer_visibility_fast),
            ("toggle", toggle_to),
        ];

        for (name, set_visible) in setters {
            let mut geometry = GeometryData::new();
            geometry
                .layers
                .insert("Editable".to_string(), Layer::new("Editable".to_string()));
            geometry.add_entity(line(1));
            renderer.set_geometry(geometry);

            set_visible(&mut renderer, "Editable", false);
            let mut delta = GeometryDelta::new();
            delta.add_entity(line(2));
            renderer.update_geometry(delta);

            assert!(
                !renderer.is_layer_visible("Editable"),
                "{name}: hidden layer reappeared after adding geometry"
            );
            assert!(
                !renderer.geometry().layers["Editable"].visible,
                "{name}: geometry metadata lost hidden state"
            );
            assert_eq!(
                renderer.buffer_manager.line_instance_count(),
                0,
                "{name}: hidden geometry was uploaded for drawing"
            );

            set_visible(&mut renderer, "Editable", true);
            let mut delta = GeometryDelta::new();
            delta.add_entity(line(3));
            renderer.update_geometry(delta);

            assert!(
                renderer.is_layer_visible("Editable"),
                "{name}: shown layer became hidden after adding geometry"
            );
            assert!(
                renderer.geometry().layers["Editable"].visible,
                "{name}: geometry metadata lost visible state"
            );
            assert_eq!(
                renderer.buffer_manager.line_instance_count(),
                3,
                "{name}: shown geometry was omitted from drawing"
            );
        }
    }
}

#[cfg(test)]
mod selection_mask_tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn selection_mask_tracks_generation_and_priority() {
        let mut mask = SelectionMask::default();
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();

        let mut selected = std::collections::HashSet::new();
        selected.insert(a);
        let mut preselected = std::collections::HashSet::new();
        preselected.insert(a);
        preselected.insert(b);

        mask.sync_from_sets(&selected, &preselected);
        assert_eq!(mask.generation(), 1);
        assert_eq!(mask.classify(&a), SelectionMaskClass::Selected);
        assert_eq!(mask.classify(&b), SelectionMaskClass::Preselected);

        // No changes, generation should remain stable.
        mask.sync_from_sets(&selected, &preselected);
        assert_eq!(mask.generation(), 1);

        selected.clear();
        mask.sync_from_sets(&selected, &preselected);
        assert_eq!(mask.generation(), 2);
        assert_eq!(mask.classify(&a), SelectionMaskClass::Preselected);
    }

    #[test]
    fn injected_surface_error_parser_covers_supported_values() {
        assert!(matches!(
            InjectedSurfaceError::parse("timeout"),
            Some(InjectedSurfaceError::Timeout)
        ));
        assert!(matches!(
            InjectedSurfaceError::parse("lost"),
            Some(InjectedSurfaceError::Lost)
        ));
        assert!(matches!(
            InjectedSurfaceError::parse("outdated"),
            Some(InjectedSurfaceError::Outdated)
        ));
        assert!(matches!(
            InjectedSurfaceError::parse("oom"),
            Some(InjectedSurfaceError::OutOfMemory)
        ));
        assert!(InjectedSurfaceError::parse("unknown").is_none());
    }

    #[test]
    fn degradation_state_machine_is_monotonic_and_non_oscillating() {
        assert_eq!(
            next_degradation_state(RendererDegradationState::WebGpuPrimary),
            RendererDegradationState::GlFallback
        );
        assert_eq!(
            next_degradation_state(RendererDegradationState::GlFallback),
            RendererDegradationState::SafeMode
        );
        assert_eq!(
            next_degradation_state(RendererDegradationState::SafeMode),
            RendererDegradationState::SafeMode
        );
    }

    #[test]
    fn cache_key_hash_is_stable_for_same_key() {
        let key = "LayerA::line";
        assert_eq!(hash_cache_key(key), hash_cache_key(key));
        assert_ne!(
            hash_cache_key("LayerA::line"),
            hash_cache_key("LayerA::circle")
        );
    }

    #[test]
    fn selection_overlay_support_matrix_is_webgpu_only() {
        assert!(backend_supports_selection_overlay(
            RenderBackendProfile::WebGpu
        ));
        assert!(!backend_supports_selection_overlay(
            RenderBackendProfile::Gl
        ));
        assert!(!backend_supports_selection_overlay(
            RenderBackendProfile::Safe
        ));
    }

    #[test]
    fn selection_overlay_composites_on_resolved_surface_when_base_uses_msaa() {
        let mode = selection_overlay_pass_mode(true, 4);

        assert!(!mode.use_msaa_attachment);
        assert_eq!(mode.pipeline_sample_count, 1);
    }

    #[test]
    fn selection_overlay_composites_on_resolved_surface_without_msaa() {
        let mode = selection_overlay_pass_mode(false, 1);

        assert!(!mode.use_msaa_attachment);
        assert_eq!(mode.pipeline_sample_count, 1);
    }

    #[test]
    fn surface_fault_injection_env_contract_is_parsed() {
        const ERROR_KEY: &str = "HYCAD_FAULT_INJECT_SURFACE_ERROR";
        const PERIOD_KEY: &str = "HYCAD_FAULT_INJECT_PERIOD";
        let original_error = std::env::var(ERROR_KEY).ok();
        let original_period = std::env::var(PERIOD_KEY).ok();

        // SAFETY: test process sets and restores env vars deterministically.
        unsafe {
            std::env::set_var(ERROR_KEY, "lost");
            std::env::set_var(PERIOD_KEY, "7");
        }
        let (fault, period) = CadRenderer::resolve_surface_fault_injection();
        assert!(matches!(fault, Some(InjectedSurfaceError::Lost)));
        assert_eq!(period, 7);

        // SAFETY: restore process env to avoid cross-test interference.
        unsafe {
            if let Some(value) = original_error {
                std::env::set_var(ERROR_KEY, value);
            } else {
                std::env::remove_var(ERROR_KEY);
            }

            if let Some(value) = original_period {
                std::env::set_var(PERIOD_KEY, value);
            } else {
                std::env::remove_var(PERIOD_KEY);
            }
        }
    }
}
