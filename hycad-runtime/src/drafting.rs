use crate::{CadRuntime, EntityId, doc, entity_id, geom, handle};
use cadcraft_engine::{select, snap};
use serde_json::{Value, json};

pub struct EntityInfo {
    pub id: EntityId,
    pub kind: &'static str,
    pub layer: String,
    pub bounds: hycad_core_types::BoundingBox,
}

impl CadRuntime {
    pub fn entity_info(&self, id: EntityId) -> Option<EntityInfo> {
        let drawing = self.session.doc().ok()?;
        let e = drawing.entity(handle(id)?)?;
        let bounds = doc::entity_bounds(drawing, e, 0);
        Some(EntityInfo {
            id: entity_id(e.handle),
            kind: e.kind.type_name(),
            layer: e.common.layer.clone(),
            bounds: hycad_core_types::BoundingBox::new(
                hycad_core_types::Point2D::new(bounds.min.x, bounds.min.y),
                hycad_core_types::Point2D::new(bounds.max.x, bounds.max.y),
            ),
        })
    }

    pub fn selectable_entities(&self) -> Vec<EntityInfo> {
        let Ok(st) = self.session.state() else {
            return Vec::new();
        };
        let d = st.query_doc();
        let Some(store) = d.space(&self.edit_space()) else {
            return Vec::new();
        };
        store
            .iter()
            .filter(|e| d.is_visible(e) && !d.layer(&e.common.layer).is_some_and(|l| l.locked))
            .filter_map(|e| self.entity_info(entity_id(e.handle)))
            .collect()
    }

    pub fn locked_hit(&self, point: geom::Vec2, aperture: f64) -> bool {
        let Ok(st) = self.session.state() else {
            return false;
        };
        if !st.in_viewport(point) {
            return false;
        }
        let d = st.query_doc();
        select::pick_all(&d, &self.session.space(), point, aperture)
            .iter()
            .any(|h| {
                d.entity(*h)
                    .is_some_and(|e| d.layer(&e.common.layer).is_some_and(|l| l.locked))
            })
    }
    pub fn cursor(&mut self, raw: geom::Vec2, now: f64, shift: bool) -> snap::tracking::CursorSnap {
        let prompt = self.session.current_prompt();
        if prompt
            .as_ref()
            .is_none_or(|p| !p.accept.point || p.picks_objects())
        {
            self.session.cursor = raw;
            return snap::tracking::CursorSnap {
                point: raw,
                ..Default::default()
            };
        }
        let prompt = prompt.unwrap_or_default();
        let pixel = self.session.pixel_size();
        let result = self.session.snap_cursor(
            raw,
            &snap::tracking::CursorQuery {
                base: prompt.base,
                deferred: prompt.deferred,
                corner: prompt.corner,
                aperture: self.session.settings.aperture * pixel,
                tol: 6.0 * pixel,
                now,
                shift,
            },
        );
        self.session.cursor = result.point;
        self.session.cursor_deferred = result.snap.as_ref().and_then(|h| h.deferred);
        result
    }

    /// Both the live preview and the final grip target use the command
    /// snapper. A grip supplies its own base and accepts no deferred snaps.
    pub fn drafting_cursor(
        &mut self,
        raw: geom::Vec2,
        now: f64,
        shift: bool,
        grip: Option<geom::Vec2>,
    ) -> Value {
        let result = if let Some(base) = grip {
            let pixel = self.session.pixel_size();
            self.session.snap_cursor(
                raw,
                &snap::tracking::CursorQuery {
                    base: Some(base),
                    deferred: false,
                    corner: false,
                    aperture: self.session.settings.aperture * pixel,
                    tol: 6.0 * pixel,
                    now,
                    shift,
                },
            )
        } else {
            self.cursor(raw, now, shift)
        };
        let name = result.snap.as_ref().map(|hit| hit.name);
        let acquired: Vec<_> = self
            .session
            .tracking
            .acquired
            .iter()
            .map(|p| p.at())
            .collect();
        json!({
            "found":name.is_some(), "snap_type":name, "type":name,
            "x":result.point.x, "y":result.point.y, "distance":result.point.dist(raw),
            "constrained":result.point != raw, "track":result.track,
            "acquired":acquired, "waitMs":if result.wait { (snap::tracking::DWELL*1000.).ceil() as u32 + 5 } else { 0 },
        })
    }

    pub fn reset_tracking(&mut self) {
        self.session.tracking.clear();
    }

    pub fn snap_enabled(&self) -> bool {
        self.session.settings.osmode & snap::mode::OFF == 0
    }
    pub fn toggle_snap(&mut self) -> bool {
        self.reset_tracking();
        self.session.settings.osmode ^= snap::mode::OFF;
        self.snap_enabled()
    }
    pub fn toggle_snap_mode(&mut self, mode: &str) -> bool {
        let Some((bit, _)) = snap::mode::ALL
            .iter()
            .find(|(_, name)| name.eq_ignore_ascii_case(mode))
        else {
            return false;
        };
        self.session.settings.osmode ^= bit;
        self.session.settings.osmode & bit != 0
    }
    pub fn all_snaps(&mut self, enabled: bool) {
        self.session.settings.osmode = if enabled {
            snap::mode::ALL.iter().fold(0, |bits, (bit, _)| bits | bit)
        } else {
            snap::mode::OFF
        };
    }
    pub fn set_snap_aperture(&mut self, pixels: f64) {
        if pixels.is_finite() {
            self.session.settings.aperture = pixels.clamp(3.0, 50.0);
        }
    }
    pub fn snap_settings(&self) -> Value {
        let st = self.session.drafting_settings();
        let modes: serde_json::Map<String, Value> = snap::mode::ALL
            .iter()
            .map(|(bit, name)| {
                (
                    name.to_ascii_lowercase().replace(' ', ""),
                    json!(self.session.settings.osmode & bit != 0),
                )
            })
            .collect();
        json!({"enabled":self.snap_enabled(), "aperture":st.aperture, "modes":modes,
            "choices":snap::mode::ALL, "osmode":st.osmode, "offBit":snap::mode::OFF,
            "selectioncycling": self.cycling_mode() > 0, "ortho":st.orthomode, "polar":st.polarmode, "tracking":st.otrack,
            "polarang":st.polarang.to_degrees(), "hatch":st.osnaphatch, "snap":st.snapmode,
            "snapunit":[st.snapunit.x,st.snapunit.y]})
    }

    pub fn pick_first(&self, point: geom::Vec2, aperture: f64) -> Option<EntityId> {
        self.pick_limit(point, aperture, 1).into_iter().next()
    }
    pub fn pick(&self, point: geom::Vec2, aperture: f64) -> Vec<EntityId> {
        self.pick_limit(point, aperture, usize::MAX)
    }
    pub(crate) fn pick_limit(
        &self,
        point: geom::Vec2,
        aperture: f64,
        limit: usize,
    ) -> Vec<EntityId> {
        if !point.is_finite() || !aperture.is_finite() || aperture <= 0.0 {
            return Vec::new();
        }
        let Ok(st) = self.session.state() else {
            return Vec::new();
        };
        if !st.in_viewport(point) {
            return Vec::new();
        }
        let d = st.query_doc();
        select::pick_filtered(&d, &self.session.space(), point, aperture, limit, |e| {
            !d.layer(&e.common.layer).is_some_and(|l| l.locked)
        })
        .into_iter()
        .map(entity_id)
        .collect()
    }
    pub fn select_window(&self, a: geom::Vec2, b: geom::Vec2, crossing: bool) -> Vec<EntityId> {
        if !a.is_finite() || !b.is_finite() {
            return Vec::new();
        }
        let Ok(view) = self.view() else { return vec![] };
        let screen = |p| view.pixel_at_world(p, self.session.viewport_px);
        let Ok(mut region) = self.selection_region(screen(a), screen(b)) else {
            return vec![];
        };
        region.crossing = crossing;
        self.select_region(&region)
    }
}

/// A drag belongs to a single camera, drawing revision and edit space.
#[derive(Clone, Debug)]
pub struct SelectionRegion {
    pub corners: [geom::Vec2; 4],
    pub crossing: bool,
    pub(crate) rotated: bool,
    view: cadcraft_engine::View,
    viewport: (f64, f64),
    space: doc::Space,
    active_viewport: Option<doc::Handle>,
    uid: u64,
    revision: u64,
}

impl CadRuntime {
    pub fn selection_region(
        &self,
        start: geom::Vec2,
        end: geom::Vec2,
    ) -> crate::Result<SelectionRegion> {
        if !start.is_finite() || !end.is_finite() {
            return Err(crate::RuntimeError::Invalid("Non-finite selection".into()));
        }
        let view = self.view()?;
        let viewport = self.session.viewport_px;
        let (start, end) = self.clip_selection(start, end)?;
        let corners = [
            start,
            geom::Vec2::new(end.x, start.y),
            end,
            geom::Vec2::new(start.x, end.y),
        ]
        .map(|p| view.world_at_pixel(p, viewport));
        Ok(SelectionRegion {
            corners,
            crossing: end.x <= start.x,
            rotated: view.twist.abs() > 1e-12,
            space: self.edit_space(),
            active_viewport: self.active_viewport(),
            view,
            viewport,
            uid: self.session.state()?.uid,
            revision: self.revision(),
        })
    }

    pub fn select_region(&self, r: &SelectionRegion) -> Vec<EntityId> {
        let Ok(state) = self.session.state() else {
            return vec![];
        };
        if r.uid != state.uid
            || r.revision != self.revision()
            || r.space != self.edit_space()
            || r.active_viewport != self.active_viewport()
            || r.view != state.view()
            || r.viewport != self.session.viewport_px
        {
            return vec![];
        }
        let d = &state.query_doc();
        let hits = if r.rotated {
            select::select_polygon(d, &r.space, &r.corners, r.crossing)
        } else {
            select::select_window(
                d,
                &r.space,
                geom::Bounds2::new(r.corners[0], r.corners[2]),
                r.crossing,
            )
        };
        hits.into_iter()
            .filter(|h| {
                d.entity(*h)
                    .is_some_and(|e| !d.layer(&e.common.layer).is_some_and(|l| l.locked))
            })
            .map(entity_id)
            .collect()
    }
}

impl CadRuntime {
    /// Screen-space controls are ephemeral. The core command receives the
    /// original model handle and grip index, never a projected part ID.
    pub fn selection_grips(&self) -> Value {
        let Ok(state) = self.session.state() else {
            return json!([]);
        };
        if self.is_active() || state.selection.is_empty() || state.selection.len() > 64 {
            return json!([]);
        }
        let d = state.query_doc();
        let space = self.edit_space();
        let Some(store) = d.space(&space) else {
            return json!([]);
        };
        let mut result = Vec::new();
        let view = state.view();
        let (width, height) = self.session.viewport_px;
        for h in &state.selection {
            let Some(e) = store.get(*h) else { continue };
            if !d.is_visible(e) || d.layer(&e.common.layer).is_some_and(|l| l.locked) {
                continue;
            }
            for (index, p) in e.kind.grips().into_iter().enumerate() {
                if !p.is_finite() || !state.in_viewport(p) {
                    continue;
                }
                let screen = view.pixel_at_world(p, (width, height));
                if (0.0..=width).contains(&screen.x) && (0.0..=height).contains(&screen.y) {
                    let role = match &e.kind {
                        doc::EntityKind::Dimension(dm) if index == dm.text_grip() => "text",
                        doc::EntityKind::Dimension(dm)
                            if matches!(index, 2 | 4) && dm.linear_frame().is_some() =>
                        {
                            "line"
                        }
                        doc::EntityKind::Dimension(_) => "point",
                        _ => "",
                    };
                    result.push(
                        json!({"handle":h.hex(), "index":index,"x":screen.x,"y":screen.y,
                        "world":[p.x,p.y], "kind":e.kind.type_name(), "role":role}),
                    );
                }
                if result.len() >= 256 {
                    return Value::Array(result);
                }
            }
        }
        Value::Array(result)
    }
}
