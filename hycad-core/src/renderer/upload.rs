//! Candidate resources for a file open. Only install() touches the live
//! renderer, so dropping an unfinished import leaves the current tab intact.
use super::LineweightResolver;
use super::{BatchManager, BufferManager, CadRenderer, GeometryData, RenderTheme};
use crate::gl_lines::GlLines;

const ENTITY_BATCH: usize = 2048;
const UPLOAD_BATCH: usize = 8192;

pub struct GeometryUpload {
    device: wgpu::Device,
    geometry: GeometryData,
    batches: BatchManager,
    buffers: Option<BufferManager>,
    gl_lines: Option<GlLines>,
    theme: RenderTheme,
    weights: LineweightResolver,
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
            device: self.device.clone(),
            geometry,
            batches,
            buffers: None,
            gl_lines: self.gl_lines.as_ref().map(GlLines::empty),
            theme: self.render_theme,
            weights: self.lineweight_resolver.clone(),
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
            if let Some(stream) = &self.gl_lines {
                stream.write_rows(queue, line_range.start, &batch);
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
