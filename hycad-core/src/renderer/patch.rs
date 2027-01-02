//! Local edits and compatibility selection tint share the same authoritative
//! per-layer batches. Patch the resident buffers, including the GL texture.
use super::{
    CadRenderer, CircleInstance, EntityId, LineInstance, SelectionMaskClass, TriangleInstance,
};

impl CadRenderer {
    pub(super) fn patch_instances(&mut self, ids: &[EntityId], geometry_changed: bool) -> bool {
        if self.use_persistent_buffers || ids.len() > 256 {
            return false;
        }
        let mut lines = Vec::new();
        let mut circles = Vec::new();
        let mut triangles = Vec::new();
        for id in ids {
            let color = if self.selection_overlay_enabled {
                None
            } else {
                match self.selection_mask.classify(id) {
                    SelectionMaskClass::Selected => Some(self.highlight_color),
                    SelectionMaskClass::Preselected => Some(self.prehighlight_color),
                    SelectionMaskClass::None => None,
                }
            };
            if let Some((i, n)) = self.batch_manager.combined_line_range_for_entity(id) {
                if lines.len() + n > 1024 {
                    return false;
                }
                lines.extend((i..i + n).map(|i| (i, color)));
            }
            if let Some(i) = self.batch_manager.combined_circle_index_for_entity(id) {
                circles.push((i, color));
            }
            if let Some((i, n)) = self.batch_manager.combined_triangle_range_for_entity(id) {
                if triangles.len() + n > 1024 {
                    return false;
                }
                triangles.extend((i..i + n).map(|i| (i, color)));
            }
        }
        let (base_lines, base_circles, base_triangles) =
            self.batch_manager.get_all_combined_instances_ref();
        let b = &self.buffer_manager;
        if b.line_instance_count() != base_lines.len()
            || b.circle_instance_count() != base_circles.len()
            || b.triangle_instance_count() != base_triangles.len()
        {
            return false;
        }
        if geometry_changed {
            self.visibility.refresh(
                base_lines,
                base_circles,
                lines.iter().map(|e| e.0).collect(),
                circles.iter().map(|e| e.0).collect(),
            );
        }
        let weights = &self.lineweight_resolver;
        let queue = &self.queue;
        let mut uploaded = 0;
        // Decide on a full upload before writing anything. Otherwise a
        // partially changed buffer could still have its old digest.
        let mut writes = 0;
        for edits in [&mut lines, &mut circles, &mut triangles] {
            edits.sort_unstable_by_key(|entry| entry.0);
            edits.dedup_by_key(|entry| entry.0);
            writes += edits.chunk_by(|a, b| a.0 + 1 == b.0).count();
        }
        if writes > 64
            || (!lines.is_empty() && b.line_instance_buffer().is_none())
            || (!circles.is_empty() && b.circle_instance_buffer().is_none())
            || (!triangles.is_empty() && b.triangle_instance_buffer().is_none())
        {
            return false;
        }

        if geometry_changed
            && self.visibility_bind_group.is_some()
            && let Some(culling) = &self.gpu_culling_system
        {
            for &(index, _) in &lines {
                culling.patch_bound(
                    queue,
                    index,
                    super::indirect::line_bound(&base_lines[index]),
                );
            }
            for &(index, _) in &circles {
                culling.patch_bound(
                    queue,
                    index + base_lines.len(),
                    super::indirect::circle_bound(&base_circles[index]),
                );
            }
            uploaded += ((lines.len() + circles.len()) * size_of::<super::AABB>()) as u64;
        }
        macro_rules! patch {
            ($edits:ident, $instances:ident, $buffer:expr, $kind:ty, $adjust:expr, $stream:expr) => {
                if !$edits.is_empty() {
                    let Some(buffer) = $buffer else {
                        return false;
                    };
                    for span in $edits.chunk_by(|a, b| a.0 + 1 == b.0) {
                        let start = span[0].0;
                        let mut values = Vec::with_capacity(span.len());
                        for &(index, color) in span {
                            let mut instance = $instances[index];
                            ($adjust)(&mut instance);
                            if let Some(tint) = color {
                                instance.color = tint;
                            }
                            values.push(instance);
                        }
                        let data = bytemuck::cast_slice(&values);
                        queue.write_buffer(buffer, (start * size_of::<$kind>()) as u64, data);
                        uploaded += data.len() as u64;
                        uploaded += ($stream)(start, &values[..]) as u64;
                    }
                }
            };
        }
        patch!(
            lines,
            base_lines,
            b.line_instance_buffer(),
            LineInstance,
            |line: &mut LineInstance| line.width = weights.display_width(line.width),
            |start, values: &[LineInstance]| self
                .gl_lines
                .as_ref()
                .map_or(0, |stream| stream.write_rows(queue, start, values))
        );
        patch!(
            circles,
            base_circles,
            b.circle_instance_buffer(),
            CircleInstance,
            |circle: &mut CircleInstance| circle.width = weights.display_width(circle.width),
            |_, _: &[CircleInstance]| 0usize
        );
        patch!(
            triangles,
            base_triangles,
            b.triangle_instance_buffer(),
            TriangleInstance,
            |_: &mut TriangleInstance| {},
            |_, _: &[TriangleInstance]| 0usize
        );
        self.buffer_manager.patched(
            !lines.is_empty(),
            !circles.is_empty(),
            !triangles.is_empty(),
        );
        self.visibility.uploaded += uploaded;
        self.selection_overlay_dirty = true;
        true
    }
}
