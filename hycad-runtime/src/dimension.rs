//! Transient dimension previews. Keep the snapped point, object being edited
//! and formatted label together until the host prepares the drawing frame.

use crate::{CadRuntime, Entity, EntityId, Result, RuntimeError, doc, entity_id, geom, projection};
use hycad_core_types::Point2D;
use serde::Serialize;

#[derive(Serialize)]
pub struct DimensionReadout {
    pub kind: &'static str,
    pub value: String,
    pub count: usize,
    pub layer: String,
}

pub struct DimensionPreview {
    pub parts: Vec<Entity>,
    pub replaced: Vec<EntityId>,
    pub readout: DimensionReadout,
}

fn kind_name(kind: doc::DimKind) -> &'static str {
    use doc::DimKind::*;
    match kind {
        Linear { rotation } if rotation.sin().abs() < 1e-9 => "Horizontal",
        Linear { rotation } if rotation.cos().abs() < 1e-9 => "Vertical",
        Linear { .. } => "Rotated",
        Aligned => "Aligned",
        Diameter => "Diameter",
        Radius => "Radius",
        Angular | Angular3P => "Angular",
        Ordinate { .. } => "Ordinate",
        ArcLength => "Arc length",
    }
}

impl CadRuntime {
    pub fn dimension_command(&self) -> bool {
        self.command().is_some_and(|cmd| cmd.starts_with("dim") || cmd == "qdim")
    }

    pub fn dimension_preview(&self, at: geom::Vec2) -> Result<Option<DimensionPreview>> {
        if !self.dimension_command() || !self.contains_edit_point(at) {
            return Ok(None);
        }
        self.project_dimensions(self.session.preview(at))
    }

    pub fn dimension_grip_preview(
        &self, handle: &str, index: usize, at: geom::Vec2,
    ) -> Result<Option<DimensionPreview>> {
        if self.is_active() || !self.contains_edit_point(at) {
            return Ok(None);
        }
        let d = self.drawing()?;
        let h = doc::Handle::parse_hex(handle).ok_or_else(|| RuntimeError::Invalid("Invalid grip handle".into()))?;
        let Some(e) = d.space(&self.edit_space()).and_then(|s| s.get(h)) else { return Ok(None) };
        if !matches!(e.kind, doc::EntityKind::Dimension(_)) || !d.is_visible(e)
            || d.layer(&e.common.layer).is_some_and(|l| l.locked) {
            return Ok(None);
        }
        let Some(kind) = cadcraft_engine::grips::stretch_in(d, &e.kind, index, at) else { return Ok(None) };
        self.project_dimensions(vec![doc::Entity { handle: h, common: e.common.clone(), kind }])
    }

    fn project_dimensions(&self, sources: Vec<doc::Entity>) -> Result<Option<DimensionPreview>> {
        let Some(first) = sources.first() else { return Ok(None) };
        let doc::EntityKind::Dimension(dm) = &first.kind else { return Ok(None) };
        let mut preview = DimensionPreview {
            parts: Vec::new(),
            replaced: Vec::new(),
            readout: DimensionReadout {
                kind: kind_name(dm.kind),
                count: sources.len(),
                layer: first.common.layer.clone(),
                value: String::new(),
            },
        };
        let d = self.drawing()?;
        for source in &sources {
            if source.handle.0 != 0 {
                preview.replaced.push(entity_id(source.handle));
            }
            preview.parts.extend(projection::entity(d, source));
        }
        if preview.readout.count == 1 {
            if let Some(label) = preview.parts.iter().find_map(|part| match part {
                Entity::Text { content, .. } => Some(content),
                _ => None,
            }) {
                preview.readout.value = label.chars().take(96).collect();
            }
        }
        if let Some((_, vp)) = self.session.state()?.active_viewport() {
            for part in &mut preview.parts {
                project_through_viewport(part, &vp);
            }
        }
        Ok(Some(preview))
    }
}

// The renderer looks through the paper camera while commands work in MSPACE.
fn project_through_viewport(part: &mut Entity, vp: &doc::Viewport) {
    let project = |p: &mut Point2D| {
        let q = vp.model_to_paper(geom::Vec2::new(p.x, p.y));
        *p = Point2D::new(q.x, q.y);
    };
    match part {
        Entity::Line { start, end, .. } => { project(start); project(end); }
        Entity::Polyline { points, .. } => points.iter_mut().for_each(project),
        Entity::Solid { point1, point2, point3, point4, .. } => {
            [point1, point2, point3, point4].into_iter().for_each(project);
        }
        Entity::Text { position, height, rotation, .. } => {
            project(position);
            *height *= vp.scale();
            *rotation += vp.view_twist();
        }
        _ => {}
    }
}
