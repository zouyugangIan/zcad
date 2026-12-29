//! Short-lived dimension geometry. These buffers never enter the drawing's
//! entity map, render bundles, selection ranges, export or undo history.

use super::{CadRenderer, LineInstance, TriangleInstance};
use crate::{Entity, EntityId, batch_manager::{append_solid, world_point}};
use std::collections::HashSet;

struct Instances<T> {
    values: Vec<T>,
    buffer: Option<wgpu::Buffer>,
}

impl<T> Default for Instances<T> {
    fn default() -> Self {
        Self { values: Vec::new(), buffer: None }
    }
}

impl<T: bytemuck::Pod> Instances<T> {
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let bytes = bytemuck::cast_slice(&self.values);
        if bytes.is_empty() { return; }
        let size = bytes.len() as u64;
        if self.buffer.as_ref().is_none_or(|b| b.size() < size) {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("dimension preview"),
                size: size.next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.buffer { queue.write_buffer(buffer, 0, bytes); }
    }
}

#[derive(Default)]
pub(super) struct Draft {
    lines: Instances<LineInstance>,
    triangles: Instances<TriangleInstance>,
    pub(super) labels: Vec<Entity>,
    pub(super) replaced: HashSet<EntityId>,
}

impl Draft {
    pub(super) fn empty(&self) -> bool {
        self.lines.values.is_empty() && self.triangles.values.is_empty() && self.labels.is_empty()
    }

    fn clear(&mut self) {
        self.lines.values.clear();
        self.triangles.values.clear();
        self.labels.clear();
        self.replaced.clear();
    }
}

impl CadRenderer {
    pub fn clear_dimension_preview(&mut self) {
        if !self.draft.empty() || !self.draft.replaced.is_empty() {
            self.draft.clear();
            self.render_state.invalidate_view();
        }
    }

    pub fn set_dimension_preview(&mut self, parts: Vec<Entity>, replaced: &[EntityId]) {
        let color = if self.render_theme.background_is_dark() {
            [0.28, 0.88, 1.0, 1.0]
        } else {
            [0.0, 0.25, 0.72, 1.0]
        };
        let draft = &mut self.draft;
        draft.clear();
        draft.replaced.extend(replaced.iter().copied());
        let mut line = |a: &crate::Point2D, b: &crate::Point2D| {
            draft.lines.values.push(LineInstance::new_world(world_point(a), world_point(b), color, 1.0));
        };
        for mut part in parts {
            match &mut part {
                Entity::Line { start, end, .. } => line(start, end),
                Entity::Polyline { points, .. } => {
                    for segment in points.windows(2) { line(&segment[0], &segment[1]); }
                }
                Entity::Solid { point1, point2, point3, point4, .. } => {
                    let corners = [point1, point2, point3, point4].map(|p| world_point(p));
                    append_solid(&mut draft.triangles.values, corners, color);
                }
                Entity::Text { id, style, .. } => {
                    // Stable slots for a multi-label preview. A live label never
                    // overwrites the text cache entry for its source object.
                    *id = EntityId::from_u128((0x4859_4452_u128 << 96) | draft.labels.len() as u128);
                    style.color = Self::rgba_f32_to_color(color);
                    draft.labels.push(part);
                }
                _ => {}
            }
        }
        draft.lines.upload(&self.device, &self.queue);
        draft.triangles.upload(&self.device, &self.queue);
        self.render_state.invalidate_view();
    }

    pub(super) fn draw_dimension_preview(&self, pass: &mut wgpu::RenderPass<'_>) -> u64 {
        let mut draws = 0;
        let draft = &self.draft;
        let Some(group) = &self.view_bind_group else { return 0 };
        if !draft.lines.values.is_empty()
            && let (Some(pipeline), Some(quad), Some(indices), Some(instances)) = (
                self.line_pipeline_no_msaa.as_ref(),
                self.buffer_manager.quad_vertex_buffer(),
                self.buffer_manager.quad_index_buffer(),
                draft.lines.buffer.as_ref(),
            )
        {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.set_vertex_buffer(0, quad.slice(..));
            pass.set_vertex_buffer(1, instances.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..6, 0, 0..draft.lines.values.len() as u32);
            draws += 1;
        }
        if !draft.triangles.values.is_empty()
            && let (Some(pipeline), Some(instances)) = (&self.triangle_pipeline_no_msaa, &draft.triangles.buffer)
        {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.set_vertex_buffer(0, instances.slice(..));
            pass.draw(0..3, 0..draft.triangles.values.len() as u32);
            draws += 1;
        }
        draws
    }
}
