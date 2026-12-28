//! A layout has a paper camera for the renderer and a model camera for input
//! while an unlocked or locked viewport is active.
use crate::{CadRuntime, Result, View, doc, geom};
use cadcraft_engine::render;
use serde_json::{Value, json};

impl CadRuntime {
    pub fn display_view(&self) -> Result<View> {
        Ok(self.session.state()?.paper_view())
    }

    pub fn active_viewport(&self) -> Option<doc::Handle> {
        self.session.state().ok()?.active_viewport().map(|(h, _)| h)
    }

    pub fn contains_edit_point(&self, point: geom::Vec2) -> bool {
        point.is_finite() && self.session.state().is_ok_and(|s| s.in_viewport(point))
    }

    fn viewports(&self) -> impl DoubleEndedIterator<Item = (doc::Handle, &doc::Viewport)> {
        let state = self.session.state().ok();
        let layout = state.filter(|s| matches!(s.space, doc::Space::Paper(_)));
        layout
            .into_iter()
            .flat_map(|s| {
                s.doc
                    .space(&s.space)
                    .into_iter()
                    .flat_map(|store| store.iter())
            })
            .filter_map(|e| match &e.kind {
                doc::EntityKind::Viewport(v) => Some((e, v)),
                _ => None,
            })
            .take(render::MAX_VIEWPORTS)
            .filter(|(e, v)| layout.is_some_and(|s| render::viewport_enabled(&s.doc, e, v)))
            .map(|(e, v)| (e.handle, v))
            .collect::<Vec<_>>()
            .into_iter()
    }

    /// Hit testing always starts in paper coordinates, even when switching
    /// directly between two viewports with different rotations and scales.
    pub fn viewport_at_pixel(&self, pixel: geom::Vec2) -> Option<doc::Handle> {
        let at = self
            .display_view()
            .ok()?
            .world_at_pixel(pixel, self.session.viewport_px);
        let d = self.drawing().ok()?;
        self.viewports()
            .rev()
            .find(|(h, vp)| render::viewport_contains(d, *h, vp, at))
            .map(|(h, _)| h)
    }

    pub fn viewport_info(&self) -> Value {
        let active = self.active_viewport();
        let views = self
            .viewports()
            .map(|(h, v)| {
                json!({
                    "handle": h.hex(), "id": v.id, "scale": v.scale(), "locked": v.locked,
                    "frozen": v.frozen_layers, "center": [v.center.x, v.center.y],
                })
            })
            .collect::<Vec<_>>();
        json!({"active":active.map(|h| h.hex()), "views":views})
    }
}

impl CadRuntime {
    pub(crate) fn clip_selection(
        &self,
        a: geom::Vec2,
        b: geom::Vec2,
    ) -> Result<(geom::Vec2, geom::Vec2)> {
        let state = self.session.state()?;
        let Some((h, vp)) = state.active_viewport() else {
            return Ok((a, b));
        };
        let view = state.paper_view();
        let px = self.session.viewport_px;
        let invalid = || {
            crate::RuntimeError::Invalid("Keep the selection inside the active viewport.".into())
        };
        if vp.clip.is_some() || view.twist.abs() > 1e-12 {
            // A rectangular gesture cannot express the intersection with a
            // concave clip. Reject corners outside it instead of picking there.
            let bounds = geom::Bounds2::new(a, b);
            return bounds
                .corners()
                .into_iter()
                .all(|p| render::viewport_contains(&state.doc, h, &vp, view.world_at_pixel(p, px)))
                .then_some((a, b))
                .ok_or_else(invalid);
        }
        let half = geom::Vec2::new(vp.width, vp.height) * 0.5;
        let corner = |p| view.pixel_at_world(p, px);
        let rect = geom::Bounds2::new(corner(vp.center.xy() - half), corner(vp.center.xy() + half));
        if !rect.intersects(&geom::Bounds2::new(a, b)) {
            return Err(invalid());
        }
        let clamp = |p: geom::Vec2| p.max(rect.min).min(rect.max);
        Ok((clamp(a), clamp(b)))
    }
}
