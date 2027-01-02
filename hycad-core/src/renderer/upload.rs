//! Candidate resources for a file open. Only install() touches the live
//! renderer, so dropping an unfinished import leaves the current tab intact.
use super::LineweightResolver;
use super::{BatchManager, BufferManager, CadRenderer, GeometryData, RenderTheme};
use crate::gl_lines::GlLines;

const ENTITY_BATCH: usize = 2048;
const UPLOAD_BATCH: usize = crate::gl_lines::PAGE;
const _: () = assert!(ENTITY_BATCH.is_multiple_of(super::visibility::CHUNK));

pub struct GeometryUpload {
    visibility: super::visibility::Visibility,
    device: wgpu::Device,
    geometry: GeometryData,
    batches: BatchManager,
    buffers: Option<BufferManager>,
    gl_lines: Option<GlLines>,
    theme: RenderTheme,
    weights: LineweightResolver,
    initial_view: Option<crate::BoundingBox>,
    entities: usize,
    uploaded: usize,
    total: usize,
    ready: bool,
}

impl CadRenderer {
    pub fn begin_upload(&self, geometry: GeometryData, scale: f64) -> GeometryUpload {
        let mut batches = BatchManager::new();
        batches.set_background_is_dark(self.render_theme.background_is_dark());
        batches.set_curve_scale(scale);
        batches.prepare_update_state(&geometry);
        GeometryUpload {
            visibility: Default::default(),
            device: self.device.clone(),
            geometry,
            batches,
            buffers: None,
            gl_lines: self.gl_lines.as_ref().map(GlLines::empty),
            theme: self.render_theme,
            weights: self.lineweight_resolver.clone(),
            initial_view: None,
            entities: 0,
            uploaded: 0,
            total: 0,
            ready: false,
        }
    }

    pub fn install_upload(&mut self, job: GeometryUpload) -> Result<(), &'static str> {
        if !job.ready
            || job.device != self.device
            || job.theme != self.render_theme
            || job.weights.display_scale() != self.lineweight_scale()
            || job.weights.is_display_enabled() != self.is_lineweight_display_enabled()
        {
            return Err("Drawing is incomplete or display settings changed during open");
        }
        let mut buffers = job.buffers.ok_or("No drawing buffers")?;
        buffers.advance_from(&self.buffer_manager);
        self.buffer_manager = buffers;
        self.batch_manager = job.batches;
        self.geometry = job.geometry;
        self.gl_lines = job.gl_lines;
        self.visibility_bind_group = None;
        let disabled = self.visibility.disabled;
        self.visibility = job.visibility;
        self.visibility.disabled = disabled;
        self.invalidate_all_bundles();
        self.invalidate_culling_cache();
        self.analyze_geometry_precision();
        self.spatial_index.clear();
        // Picking, snapping and selection use the document index. Large scenes
        // need the renderer's additional index only for an explicit culling query.
        if self.geometry.entities.len() < ENTITY_BATCH {
            self.spatial_index
                .build_from_entities(&self.geometry.entities);
        }
        self.deferred_rebuild = None;
        self.incremental_renderer.clear();
        self.geometry_processor.clear_cache();
        self.tessellation_cache.clear();
        if let Some(text) = &mut self.text_renderer {
            text.clear_document_layouts();
        }
        self.highlighted_entities.clear();
        self.prehighlighted_entities.clear();
        self.sync_selection_mask();
        self.selection_overlay_dirty = true;
        self.entity_line_offsets.clear();
        self.entity_circle_offsets.clear();
        if self.use_persistent_buffers {
            self.update_buffers();
        }
        self.render_state.invalidate_geometry();
        Ok(())
    }
}

impl GeometryUpload {
    /// Prioritise texture pages in the saved view. Even if the window is
    /// resized during loading, the complete direct-draw VBO is available.
    pub fn with_initial_view(
        mut self,
        center: glam::DVec2,
        scale: f64,
        rotation: f64,
        viewport: (u32, u32),
    ) -> Self {
        let half =
            super::rotated_view_aabb_half_extents(viewport.0, viewport.1, scale, rotation, 0.0)
                + glam::DVec2::splat(38. / scale);
        self.initial_view = Some(crate::BoundingBox::new(
            crate::Point2D::new(center.x - half.x, center.y - half.y),
            crate::Point2D::new(center.x + half.x, center.y + half.y),
        ));
        self
    }

    pub fn progress(&self) -> (usize, usize) {
        if self.buffers.is_none() {
            (self.entities, self.geometry.entities.len())
        } else {
            (self.uploaded, self.total)
        }
    }

    pub fn is_uploading(&self) -> bool {
        self.buffers.is_some()
    }

    pub fn step(&mut self, renderer: &CadRenderer) -> Result<bool, &'static str> {
        if self.device != renderer.device {
            return Err("Graphics device changed during open");
        }
        if self.ready {
            return Ok(true);
        }
        if self.entities < self.geometry.entities.len() {
            let end = (self.entities + ENTITY_BATCH).min(self.geometry.entities.len());
            self.batches
                .append_geometry(&self.geometry, self.entities..end);
            self.visibility
                .sources
                .append(&self.geometry.entities[self.entities..end]);
            self.entities = end;
            return Ok(false);
        }
        let (lines, circles, triangles) = self.batches.get_all_combined_instances_ref();
        let Some(buffers) = &self.buffers else {
            self.total = lines.len() + circles.len() + triangles.len();
            self.buffers = Some(renderer.buffer_manager.staging(
                &renderer.device,
                lines.len(),
                circles.len(),
                triangles.len(),
            )?);
            if let Some(stream) = &mut self.gl_lines {
                stream.prepare(&renderer.device, lines.len());
            }
            return Ok(false);
        };

        let end = (self.uploaded + UPLOAD_BATCH).min(self.total);
        let mut range_start = 0;
        let mut range = |len: usize| {
            let from = self.uploaded.saturating_sub(range_start).min(len);
            let to = end.saturating_sub(range_start).min(len);
            range_start += len;
            from..to
        };
        let queue = &renderer.queue;
        let line_range = range(lines.len());
        let circle_range = range(circles.len());
        let triangle_range = range(triangles.len());
        // A batch may straddle two primitive types. Build envelopes on
        // per-type chunk boundaries rather than on transfer boundaries.
        let chunks = |range: std::ops::Range<usize>, len: usize| {
            let align = |i: usize| {
                if i == len {
                    i
                } else {
                    i - i % super::visibility::CHUNK
                }
            };
            align(range.start)..align(range.end)
        };
        self.visibility.append(
            &lines[chunks(line_range.clone(), lines.len())],
            &circles[chunks(circle_range.clone(), circles.len())],
            &triangles[chunks(triangle_range.clone(), triangles.len())],
        );
        self.visibility.uploaded += (line_range.len() * size_of::<crate::LineInstance>()
            + circle_range.len() * size_of::<crate::CircleInstance>()
            + triangle_range.len() * size_of::<crate::TriangleInstance>())
            as u64;
        if !line_range.is_empty() {
            let mut batch = lines[line_range.clone()].to_vec();
            for line in &mut batch {
                line.width = self.weights.display_width(line.width);
            }
            let buffer = buffers.line_instance_buffer().ok_or("No line buffer")?;
            queue.write_buffer(
                buffer,
                (line_range.start * size_of::<crate::LineInstance>()) as u64,
                bytemuck::cast_slice(&batch),
            );
            if let Some(stream) = &mut self.gl_lines
                && self
                    .initial_view
                    .clone()
                    .is_none_or(|view| self.visibility.lines_intersect(line_range.start, view))
            {
                self.visibility.uploaded += stream.load(
                    &renderer.device,
                    queue,
                    line_range.start / UPLOAD_BATCH,
                    &batch,
                ) as u64;
            }
        }
        if !circle_range.is_empty() {
            let mut batch = circles[circle_range.clone()].to_vec();
            for circle in &mut batch {
                circle.width = self.weights.display_width(circle.width);
            }
            let buffer = buffers.circle_instance_buffer().ok_or("No circle buffer")?;
            queue.write_buffer(
                buffer,
                (circle_range.start * size_of::<crate::CircleInstance>()) as u64,
                bytemuck::cast_slice(&batch),
            );
        }
        if !triangle_range.is_empty() {
            let buffer = buffers
                .triangle_instance_buffer()
                .ok_or("No triangle buffer")?;
            queue.write_buffer(
                buffer,
                (triangle_range.start * size_of::<crate::TriangleInstance>()) as u64,
                bytemuck::cast_slice(&triangles[triangle_range]),
            );
        }
        self.uploaded = end;
        self.ready = end == self.total;
        Ok(self.ready)
    }
}
