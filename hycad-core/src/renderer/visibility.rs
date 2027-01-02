//! Conservative ranges in original draw order. A camera move touches only
//! chunk envelopes. No sorting, instance copies or GPU writes are needed.
use super::{
    BoundingBox, CadRenderer, CircleInstance, DVec2, EntityId, LineInstance, TriangleInstance,
};
use crate::{Entity, GeometryData, GeometryDelta, Point2D};
use std::ops::Range;

pub(super) const CHUNK: usize = 128;
const MIN_COUNT: usize = 4096;
const MAX_DRAWS: usize = 128;

#[derive(Clone, Copy)]
struct Rect(DVec2, DVec2);

impl Rect {
    fn union(self, other: Self) -> Self {
        Self(self.0.min(other.0), self.1.max(other.1))
    }

    fn intersects(self, view: Self) -> bool {
        self.1.cmpge(view.0).all() && self.0.cmple(view.1).all()
    }

    fn bounds(self) -> BoundingBox {
        BoundingBox::new(
            Point2D::new(self.0.x, self.0.y),
            Point2D::new(self.1.x, self.1.y),
        )
    }
}

impl From<BoundingBox> for Rect {
    fn from(b: BoundingBox) -> Self {
        Self(DVec2::new(b.min.x, b.min.y), DVec2::new(b.max.x, b.max.y))
    }
}

trait Envelope {
    fn envelope(&self) -> Rect;
}

impl Envelope for LineInstance {
    fn envelope(&self) -> Rect {
        let (a, b) = (self.world_start(), self.world_end());
        Rect(a.min(b), a.max(b))
    }
}

impl Envelope for CircleInstance {
    fn envelope(&self) -> Rect {
        let c = self.world_center();
        let r = DVec2::splat(self.radius.abs() as f64);
        Rect(c - r, c + r)
    }
}

impl Envelope for TriangleInstance {
    fn envelope(&self) -> Rect {
        let point = |p: [f32; 2], l: [f32; 2]| {
            glam::Vec2::from_array(p).as_dvec2() + glam::Vec2::from_array(l).as_dvec2()
        };
        let a = point(self.v0, self.v0_low);
        let b = point(self.v1, self.v1_low);
        let c = point(self.v2, self.v2_low);
        Rect(a.min(b).min(c), a.max(b).max(c))
    }
}

#[derive(Default)]
struct Chunks(Vec<Rect>);

impl Chunks {
    fn add(&mut self, batch: &[impl Envelope]) {
        self.0.extend(batch.chunks(CHUNK).map(|chunk| {
            chunk
                .iter()
                .map(Envelope::envelope)
                .reduce(Rect::union)
                .unwrap()
        }));
    }

    fn refresh(&mut self, batch: &[impl Envelope], indices: &[usize]) {
        for &index in indices {
            let start = index * CHUNK;
            self.0[index] = batch[start..batch.len().min(start + CHUNK)]
                .iter()
                .map(Envelope::envelope)
                .reduce(Rect::union)
                .unwrap();
        }
    }

    fn visible(&self, count: usize, view: Rect, enabled: bool) -> Vec<Range<u32>> {
        if count == 0 {
            return vec![];
        }
        let full = || std::iter::once(0..count as u32).collect();
        if !enabled || count < MIN_COUNT || self.0.len() != count.div_ceil(CHUNK) {
            return full();
        }
        let mut ranges: Vec<Range<u32>> = vec![];
        for (i, r) in self.0.iter().enumerate() {
            if !r.intersects(view) {
                continue;
            }
            let start = (i * CHUNK) as u32;
            let end = ((i + 1) * CHUNK).min(count) as u32;
            if let Some(last) = ranges.last_mut()
                && last.end == start
            {
                last.end = end;
            } else {
                // Spatially disordered input must not turn into thousands of draws.
                if ranges.len() == MAX_DRAWS {
                    return full();
                }
                ranges.push(start..end);
            }
        }
        ranges
    }
}

// Source order differs from the per-layer draw order. Keep only one ID
// interval and one exact envelope per chunk, not a second per-entity map.
struct SourceChunk {
    lo: EntityId,
    hi: EntityId,
    bounds: Rect,
}

impl SourceChunk {
    fn new(chunk: &[Entity]) -> Self {
        let first = &chunk[0];
        let mut span = Self {
            lo: first.id(),
            hi: first.id(),
            bounds: first.bounding_box().into(),
        };
        for e in &chunk[1..] {
            span.lo = span.lo.min(e.id());
            span.hi = span.hi.max(e.id());
            span.bounds = span.bounds.union(e.bounding_box().into());
        }
        span
    }
}

#[derive(Default)]
pub(super) struct Sources(Vec<SourceChunk>);

impl Sources {
    pub(super) fn append(&mut self, batch: &[Entity]) {
        self.0.extend(batch.chunks(CHUNK).map(SourceChunk::new));
    }

    pub(super) fn rebuild(&mut self, geometry: &GeometryData) {
        self.0.clear();
        self.append(&geometry.entities);
    }

    // Validate all identities and primitive types first. A type change, a
    // split, or movement between layers can change the instance layout.
    pub(super) fn patch(&mut self, geometry: &mut GeometryData, delta: &GeometryDelta) -> bool {
        if !delta.added.is_empty()
            || !delta.removed.is_empty()
            || delta.view_transform.is_some()
            || delta.modified.is_empty()
            || delta.modified.len() > 256
            || self.0.len() != geometry.entities.len().div_ceil(CHUNK)
        {
            return false;
        }
        let mut indices = Vec::with_capacity(delta.modified.len());
        for (id, part) in &delta.modified {
            let Some(index) = self
                .0
                .iter()
                .enumerate()
                .filter(|(_, s)| s.lo <= *id && *id <= s.hi)
                .find_map(|(i, _)| {
                    let start = i * CHUNK;
                    geometry.entities[start..geometry.entities.len().min(start + CHUNK)]
                        .iter()
                        .position(|e| e.id() == *id)
                        .map(|j| start + j)
                })
            else {
                return false;
            };
            let old = &geometry.entities[index];
            if part.id() != *id
                || old.layer() != part.layer()
                || !matches!(
                    (old, part),
                    (Entity::Line { .. }, Entity::Line { .. })
                        | (Entity::Circle { .. }, Entity::Circle { .. })
                )
            {
                return false;
            }
            indices.push(index);
        }
        for (&index, (_, part)) in indices.iter().zip(&delta.modified) {
            geometry.entities[index].clone_from(part);
        }
        for i in changed_chunks(indices) {
            let start = i * CHUNK;
            self.0[i] = SourceChunk::new(
                &geometry.entities[start..geometry.entities.len().min(start + CHUNK)],
            );
        }
        geometry.bounds = self
            .0
            .iter()
            .map(|s| s.bounds)
            .reduce(Rect::union)
            .unwrap()
            .bounds();
        true
    }
}

fn changed_chunks(mut indices: Vec<usize>) -> Vec<usize> {
    for i in &mut indices {
        *i /= CHUNK;
    }
    indices.sort_unstable();
    indices.dedup();
    indices
}

#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct SubmissionStats {
    pub total: usize,
    /// Conservative broad-phase count, including any merged spans.
    pub candidates: usize,
    /// GPU indirect counts are unknown without a readback.
    pub submitted: Option<usize>,
    pub draws: usize,
    pub uploaded_bytes: u64,
    pub dirty_chunks: usize,
    pub indirect: bool,
    pub texture_pages: usize,
    pub resident_pages: usize,
    pub evictions: usize,
    pub hydration_backlog: usize,
}

#[derive(Default)]
pub(super) struct Visibility {
    lines: Chunks,
    circles: Chunks,
    triangles: Chunks,
    pub(super) sources: Sources,
    pub(super) uploaded: u64,
    pub(super) dirty: usize,
    pub(super) stats: SubmissionStats,
    pub(super) disabled: bool,
}

impl Visibility {
    pub(super) fn lines_intersect(&self, start: usize, view: BoundingBox) -> bool {
        let rect = view.into();
        self.lines.0[start / CHUNK..]
            .iter()
            .any(|c| c.intersects(rect))
    }
    pub(super) fn append(
        &mut self,
        lines: &[LineInstance],
        circles: &[CircleInstance],
        triangles: &[TriangleInstance],
    ) {
        self.lines.add(lines);
        self.circles.add(circles);
        self.triangles.add(triangles);
        self.dirty += lines.len().div_ceil(CHUNK)
            + circles.len().div_ceil(CHUNK)
            + triangles.len().div_ceil(CHUNK);
    }

    pub(super) fn rebuild(
        &mut self,
        lines: &[LineInstance],
        circles: &[CircleInstance],
        triangles: &[TriangleInstance],
    ) {
        self.lines.0.clear();
        self.circles.0.clear();
        self.triangles.0.clear();
        self.append(lines, circles, triangles);
    }

    pub(super) fn refresh(
        &mut self,
        lines: &[LineInstance],
        circles: &[CircleInstance],
        line_indices: Vec<usize>,
        circle_indices: Vec<usize>,
    ) {
        let lines_dirty = changed_chunks(line_indices);
        let circles_dirty = changed_chunks(circle_indices);
        self.lines.refresh(lines, &lines_dirty);
        self.circles.refresh(circles, &circles_dirty);
        self.dirty += lines_dirty.len() + circles_dirty.len();
    }
}

pub(super) struct Ranges {
    pub lines: Vec<Range<u32>>,
    pub circles: Vec<Range<u32>>,
    pub triangles: Vec<Range<u32>>,
}

impl CadRenderer {
    // Missing pages are generated from the same raw instances and tint
    // rules as a full upload. A change of drawing drops this entire cache.
    fn prepare_line_pages(&mut self, ranges: &[Range<u32>]) {
        let Some(stream) = &mut self.gl_lines else {
            return;
        };
        let (pending, range) = stream.pending(ranges);
        if let Some(range) = range {
            let tint = if self.selection_overlay_enabled {
                vec![]
            } else {
                self.build_selection_tint_plan()
            };
            let mut values = self.batch_manager.get_line_instances_ref()[range.clone()].to_vec();
            for line in &mut values {
                line.width = self.lineweight_resolver.display_width(line.width);
            }
            for entry in tint {
                if let Some((start, n)) = entry.line_range {
                    let a = range.start.max(start);
                    let b = range.end.min(start + n);
                    if a < b {
                        for line in &mut values[a - range.start..b - range.start] {
                            line.color = entry.color;
                        }
                    }
                }
            }
            self.visibility.stats.uploaded_bytes += self.gl_lines.as_mut().unwrap().load(
                &self.device,
                &self.queue,
                range.start / crate::gl_lines::PAGE,
                &values,
            ) as u64;
            if pending > 0 {
                self.render_state.invalidate_view();
            }
        }
        let (resident, total, evictions) = self.gl_lines.as_ref().unwrap().stats();
        self.visibility.stats.texture_pages = total;
        self.visibility.stats.resident_pages = resident;
        self.visibility.stats.evictions = evictions;
        self.visibility.stats.hydration_backlog = pending;
    }

    pub(super) fn visible_ranges(&mut self, indirect: bool) -> Ranges {
        let Rect(min, max) = self.calculate_culling_bounds().into();
        // Stroke radius is capped at 25 backing pixels. Include AA, end caps,
        // rotation and relative f32 projection error at the boundary.
        let pad = DVec2::splat(38. / self.camera.scale);
        let view = Rect(min - pad, max + pad);
        let v = &mut self.visibility;
        let b = &self.buffer_manager;
        let counts = (
            b.line_instance_count(),
            b.circle_instance_count(),
            b.triangle_instance_count(),
        );
        let enabled = !v.disabled;
        let ranges = Ranges {
            lines: v.lines.visible(counts.0, view, enabled && !indirect),
            circles: v.circles.visible(counts.1, view, enabled && !indirect),
            triangles: v.triangles.visible(counts.2, view, enabled),
        };
        let candidates = ranges
            .lines
            .iter()
            .chain(&ranges.circles)
            .chain(&ranges.triangles)
            .map(|r| r.len())
            .sum();
        v.stats = SubmissionStats {
            total: counts.0 + counts.1 + counts.2,
            candidates,
            submitted: (!indirect).then_some(candidates),
            draws: ranges.lines.len() + ranges.circles.len() + ranges.triangles.len(),
            uploaded_bytes: std::mem::take(&mut v.uploaded),
            dirty_chunks: std::mem::take(&mut v.dirty),
            indirect,
            ..SubmissionStats::default()
        };
        if !indirect && !self.use_persistent_buffers {
            self.prepare_line_pages(&ranges.lines);
        }
        ranges
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_visible_runs_cover_partial_tail_boundary_and_large_world() {
        let p = DVec2::splat(1e9);
        let mut lines = vec![LineInstance::new_world(p + 100., p + 120., [1.; 4], 1.); 100_003];
        for i in [129, 256, 100_002] {
            lines[i] = LineInstance::new_world(p - 2., p, [1.; 4], 1.);
        }
        let mut chunks = Chunks::default();
        chunks.add(&lines);
        let view = Rect(p, p + 1.);
        assert_eq!(
            chunks.visible(lines.len(), view, true),
            [128..384, 99_968..100_003]
        );
        assert!(
            chunks
                .visible(lines.len(), Rect(p - 9., p - 8.), true)
                .is_empty()
        );
        assert_eq!(chunks.visible(lines.len(), view, false)[0], 0..100_003);
        lines[129] = lines[0];
        chunks.refresh(&lines, &[1]);
        assert_eq!(
            chunks.visible(lines.len(), view, true),
            [256..384, 99_968..100_003]
        );
    }
}

impl CadRenderer {
    pub(super) fn draw_fills(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        msaa: bool,
        ranges: &Ranges,
    ) -> u64 {
        let pipeline = if msaa {
            &self.triangle_pipeline_msaa
        } else {
            &self.triangle_pipeline_no_msaa
        };
        let (Some(pipeline), Some(buffer), Some(view)) = (
            pipeline,
            self.buffer_manager.triangle_instance_buffer(),
            &self.view_bind_group,
        ) else {
            return 0;
        };
        if ranges.triangles.is_empty() {
            return 0;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, view, &[]);
        for range in &ranges.triangles {
            let offset = range.start as u64 * size_of::<TriangleInstance>() as u64;
            pass.set_vertex_buffer(0, buffer.slice(offset..));
            pass.draw(0..3, 0..range.len() as u32);
        }
        ranges.triangles.len() as u64
    }

    // Surface presentation and off-screen composition use identical indexing.
    pub(super) fn draw_strokes(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        msaa: bool,
        ranges: &Ranges,
    ) -> u64 {
        let buffers = &self.buffer_manager;
        let (Some(quad), Some(indices), Some(view)) = (
            buffers.quad_vertex_buffer(),
            buffers.quad_index_buffer(),
            &self.view_bind_group,
        ) else {
            return 0;
        };
        let indirect = self.visibility.stats.indirect;
        let (line, circle) = match (msaa, indirect) {
            (true, true) => (&self.line_pipeline_msaa_gpu, &self.circle_pipeline_msaa_gpu),
            (true, false) => (&self.line_pipeline_msaa, &self.circle_pipeline_msaa),
            (false, true) => (
                &self.line_pipeline_no_msaa_gpu,
                &self.circle_pipeline_no_msaa_gpu,
            ),
            (false, false) => (&self.line_pipeline_no_msaa, &self.circle_pipeline_no_msaa),
        };
        let mut draws = 0;
        let mut lines = buffers.line_instance_buffer();
        let mut circles = buffers.circle_instance_buffer();
        if self.use_persistent_buffers {
            lines = self.persistent_line_buffer().or(lines);
            circles = self.persistent_circle_buffer().or(circles);
        }
        for (kind, (pipeline, buffer, spans, stride)) in [
            (line, lines, &ranges.lines, size_of::<LineInstance>()),
            (
                circle,
                circles,
                &ranges.circles,
                size_of::<CircleInstance>(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if spans.is_empty() {
                continue;
            }
            if kind == 0
                && !msaa
                && !indirect
                && !self.use_persistent_buffers
                && let Some(n) = self
                    .gl_lines
                    .as_ref()
                    .and_then(|s| s.draw(pass, view, spans))
            {
                draws += n;
                continue;
            }
            let (Some(pipeline), Some(buffer)) = (pipeline, buffer) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, view, &[]);
            pass.set_vertex_buffer(0, quad.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
            if indirect {
                let groups = self.visibility_bind_group.as_ref().unwrap();
                let args = self.indirect_draw_system().unwrap();
                pass.set_bind_group(1, &groups[kind], &[]);
                pass.draw_indexed_indirect(args.indirect_buffer(), args.buffer_offset(kind as u32));
                draws += 1;
            } else {
                // GL does not support a nonzero first_instance. Shift the
                // buffer binding instead, keeping the draw's base at zero.
                for span in spans {
                    pass.set_vertex_buffer(1, buffer.slice(span.start as u64 * stride as u64..));
                    pass.draw_indexed(0..6, 0, 0..span.len() as u32);
                    draws += 1;
                }
            }
        }
        draws
    }
}
