//! The shared native/WASM document and command runtime.
#![forbid(unsafe_code)]

pub use cadcraft_engine::{doc, geom};

mod clipboard;
mod cycling;
pub use cycling::PickList;
mod dimension;
pub use dimension::{DimensionPreview, DimensionReadout};
mod drafting;
pub use drafting::SelectionRegion;
mod import;
mod plot;
mod projection;
mod snapshot;
mod viewport;
pub use import::{DrawingImport, TagStream};
pub use plot::{ModelPlot, PlotArea, SheetPlot, register_font};
pub use projection::{entity_id, handle};
pub use snapshot::{parse_dwg_intermediate_snapshot, parse_snapshot};

use cadcraft_engine::{DisplayRefresh, EngineError, Input, Session, View};
use hycad_core_types::{Entity, EntityId, GeometryData, GeometryDelta};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error("{0}")]
    Engine(#[from] EngineError),
    #[error("{0}")]
    Dxf(#[from] cadcraft_io::IoError),
    #[error("{0}")]
    Invalid(String),
}
pub type Result<T> = std::result::Result<T, RuntimeError>;

fn read_dxf(bytes: &[u8]) -> Result<doc::Drawing> {
    if bytes.len() > hycad_core_types::MAX_EXTERNAL_RKYV_BYTES {
        return Err(RuntimeError::Invalid(
            "Drawing exceeds the document size limit".into(),
        ));
    }
    Ok(cadcraft_io::read_dxf(bytes)?)
}

const HOST_ALIASES: &[(&str, &str)] = &[
    ("polyline", "pline"),
    ("rectangle", "rectang"),
    ("distance", "dist"),
    ("zoomextents", "zoom.extents"),
    ("ze", "zoom.extents"),
    ("zoomwindow", "zoom.window"),
    ("zw", "zoom.window"),
    ("zoomprevious", "zoom.previous"),
    ("zp", "zoom.previous"),
    ("idpoint", "id"),
    ("le", "leader"),
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OutcomeKind {
    AwaitingInput,
    Committed,
    StateChanged,
    NoChange,
    Cancelled,
    Failed,
}

#[derive(Debug, Serialize)]
pub struct CommandOutcome {
    pub success: bool,
    pub kind: OutcomeKind,
    pub command: Option<String>,
    pub prompt: String,
    pub active: bool,
    pub selection_prompt: bool,
    pub revision: u64,
    pub regenerated: bool,
    pub logs: Vec<String>,
    pub result: Value,
    pub input: Option<cadcraft_engine::Prompt>,
    pub message: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SavePurpose {
    Save,
    Export,
}

/// A one-use receipt bound to the exact document version chosen before the picker.
pub struct PreparedSave {
    uid: u64,
    revision: u64,
    drawing: Arc<doc::Drawing>,
    view: Option<View>,
    purpose: SavePurpose,
}

impl PreparedSave {
    pub fn bytes(&self) -> Vec<u8> {
        let mut drawing = self.drawing.as_ref().clone();
        if let Some(view) = self.view {
            drawing.header.set_saved_view(view.center, view.height);
        }
        cadcraft_io::write_dxf(&drawing)
    }
}

pub enum ProjectionUpdate {
    Replace(GeometryData),
    Layers(Vec<(String, bool, bool)>),
    Delta(GeometryDelta),
    Redraw,
}

/// One authoritative drawing, one command session and one history. All host
/// entry points use this runtime; it has no DOM, window or GPU dependencies.
pub struct CadRuntime {
    session: Session,
    projected: Option<Arc<doc::Drawing>>,
    projected_space: (doc::Space, doc::Space, Option<doc::Handle>),
    detail: Option<projection::Detail>,
    hatches: Vec<doc::Handle>,
    display_refresh: DisplayRefresh,
    navigation_group: Option<u32>,
    parked_paste: Option<u64>,
    recovery_pending: bool,
    revision: u64,
}

impl Default for CadRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl CadRuntime {
    pub fn new() -> Self {
        let mut session = Session::empty();
        session.new_drawing(true);
        Self {
            session,
            projected: None,
            projected_space: Default::default(),
            detail: None,
            hatches: vec![],
            display_refresh: DisplayRefresh::None,
            navigation_group: None,
            parked_paste: None,
            recovery_pending: false,
            revision: 0,
        }
    }

    /// Only the active tab owns a display projection. Each tab retains the
    /// original document, command history and view without a DXF round trip.
    pub fn new_tab(&self) -> Self {
        let mut next = Self::new();
        next.session.viewport_px = self.session.viewport_px;
        next.session.settings.clone_from(&self.session.settings);
        next
    }

    /// Called only at activation, never during a cancellable import. Move the
    /// CAD clipboard (including its definitions) once, without cloning objects
    /// into every tab or handing drawing data to the OS clipboard.
    pub fn resume_tab(&mut self, previous: &mut Self) {
        self.session.viewport_px = previous.session.viewport_px;
        self.session.settings.clone_from(&previous.session.settings);
        self.navigation_group = None;
        previous.projected = None;
        self.session.tracking.clear();
        previous.parked_paste = match previous.command() {
            Some("pasteclip" | "pasteblock") => {
                previous.session.clipboard_source.as_ref().map(|c| c.serial)
            }
            _ => None,
        };
        self.session.clipboard = std::mem::take(&mut previous.session.clipboard);
        self.session.clipboard_base = previous.session.clipboard_base;
        self.session.clipboard_source = previous.session.clipboard_source.take();
        // Never insert a different set of objects at a suspended paste prompt.
        if let Some(serial) = self.parked_paste.take()
            && self.session.clipboard_source.as_ref().map(|c| c.serial) != Some(serial)
        {
            self.session.cancel();
        }
        cadcraft_engine::spatial::clear_cache();
    }

    pub fn clipboard_info(&self) -> Value {
        let count = self.session.clipboard.len();
        json!({
            "count": count,
            "selected": self.session.state().map_or(0, |st| st.selection.len()),
            "serial": self.session.clipboard_source.as_ref().map(|c| c.serial),
            "canPasteOriginal": count > 0 && !cadcraft_engine::cmd::clipboard::from_active(&self.session),
        })
    }

    pub fn is_dirty(&self) -> bool {
        self.recovery_pending || self.session.state().is_ok_and(|state| state.is_dirty())
    }

    /// A reopened local draft has no acknowledged save destination. Even
    /// undoing back to the recovered revision must still prompt on close.
    pub fn mark_recovered(&mut self) {
        self.recovery_pending = true;
    }

    /// Use the same authoritative command boundary as Save. Never overwrite
    /// a good recovery copy with a temporary block drawing or a partial line.
    pub fn recovery_bytes(&self) -> Result<Option<Vec<u8>>> {
        if self.block_edit().is_some() {
            return Ok(None);
        }
        let save = self.prepare_save(SavePurpose::Export)?;
        if !self.recovery_pending && Arc::ptr_eq(&save.drawing, &self.session.state()?.saved) {
            return Ok(None);
        }
        let bytes = save.bytes();
        if bytes.len() > hycad_core_types::MAX_EXTERNAL_RKYV_BYTES {
            return Err(RuntimeError::Invalid(
                "Recovery copy exceeds the DXF open limit".into(),
            ));
        }
        Ok(Some(bytes))
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn block_edit(&self) -> Option<(&str, &str)> {
        let state = self.session.state().ok()?;
        state
            .block_editor()
            .map(|name| ("bclose", name))
            .or_else(|| {
                state
                    .doc
                    .refedit
                    .as_ref()
                    .map(|r| ("refclose", r.block.as_str()))
            })
    }

    pub fn prepare_save(&self, purpose: SavePurpose) -> Result<PreparedSave> {
        if let Some((close, name)) = self.block_edit() {
            return Err(RuntimeError::Invalid(format!(
                "Finish editing block {name} with {close} before saving."
            )));
        }
        let state = self.session.state()?;
        Ok(PreparedSave {
            uid: state.uid,
            revision: self.revision,
            purpose,
            // A running command may already have placed temporary segments in doc.
            // Its undo boundary is the last fully committed version.
            drawing: self
                .session
                .suspended
                .as_ref()
                .or(self.session.running.as_ref())
                .map_or_else(|| state.drawing().clone(), |run| run.before.clone()),
            view: state
                .views
                .iter()
                .find(|(space, _)| space == &doc::Space::Model)
                .map(|(_, view)| *view),
        })
    }

    pub fn finish_save(&mut self, ticket: PreparedSave, written: bool) -> bool {
        if written
            && ticket.purpose == SavePurpose::Save
            && self.revision == ticket.revision
            && self.block_edit().is_none()
            && let Ok(state) = self.session.state_mut()
            && state.uid == ticket.uid
            && Arc::ptr_eq(state.drawing(), &ticket.drawing)
        {
            state.saved = ticket.drawing;
            self.recovery_pending = false;
            return true;
        }
        false
    }

    pub fn open_dxf(&mut self, bytes: &[u8], filename: &str) -> Result<()> {
        // Read completely before replacing the active document. A failed open
        // leaves the current drawing, command and history intact.
        let drawing = read_dxf(bytes)?;
        self.replace_drawing(drawing, filename);
        Ok(())
    }

    fn replace_drawing(&mut self, drawing: doc::Drawing, filename: &str) {
        self.session.cancel();
        let opened = self.session.open_drawing(drawing, filename, None);
        self.session.docs.drain(..opened);
        self.session.active = 0;
        self.projected = None;
        self.display_refresh = DisplayRefresh::None;
        self.navigation_group = None;
        self.recovery_pending = false;
        self.revision = 0;
        self.projected_space = Default::default();
        self.detail = None;
        self.index_hatches();
    }

    pub fn drawing(&self) -> Result<&doc::Drawing> {
        Ok(self.session.doc()?)
    }
    pub fn geometry(&self) -> Result<GeometryData> {
        Ok(projection::full_in(
            self.drawing()?,
            &self.display_space(),
            self.active_viewport(),
            Some(self.view_detail()?),
        ))
    }
    pub fn export_dxf(&self) -> Result<Vec<u8>> {
        Ok(self.prepare_save(SavePurpose::Export)?.bytes())
    }

    /// A legacy projection is an import format for diagnostics, never a second
    /// editing document. Normal file opens retain the original DXF records.
    pub fn import_geometry(&mut self, geometry: &GeometryData, filename: &str) -> Result<()> {
        let bytes = hycad_parser::DxfExporter::new()
            .export_bytes(geometry)
            .map_err(|e| RuntimeError::Invalid(e.to_string()))?;
        self.open_dxf(&bytes, filename)
    }

    pub fn open_snapshot(&mut self, bytes: &[u8], filename: &str) -> Result<GeometryData> {
        if let Some((snapshot, reuse_projection)) = snapshot::decode(bytes)? {
            let drawing = read_dxf(&snapshot.source)?;
            let geometry = if reuse_projection {
                snapshot.geometry
            } else {
                projection::full(&drawing)
            };
            self.replace_drawing(drawing, filename);
            self.projected = Some(self.session.state()?.doc.clone());
            Ok(geometry)
        } else {
            let geometry = GeometryData::deserialize_snapshot(bytes)
                .map_err(|e| RuntimeError::Invalid(e.to_string()))?;
            self.import_geometry(&geometry, filename)?;
            let geometry = self.geometry()?;
            self.projected = Some(self.session.state()?.doc.clone());
            Ok(geometry)
        }
    }

    pub fn invalidate_projection(&mut self) {
        self.projected = None;
        cadcraft_engine::spatial::clear_cache();
    }

    pub fn display_space(&self) -> doc::Space {
        self.session.layout_space()
    }
    pub fn edit_space(&self) -> doc::Space {
        self.session.space()
    }

    fn view_detail(&self) -> Result<projection::Detail> {
        let view = self.view()?;
        let (w, h) = self.session.viewport_px;
        let pixel = view.height / h.max(1.);
        let bounds = geom::Bounds2::new(geom::Vec2::ZERO, geom::Vec2::new(w, h));
        let area = geom::Bounds2::from_points(
            bounds
                .corners()
                .into_iter()
                .map(|p| view.world_at_pixel(p, (w, h))),
        )
        .expand(view.height * 0.15);
        Ok(projection::Detail { pixel, area })
    }

    fn index_hatches(&mut self) {
        self.hatches.clear();
        if let Ok(d) = self.session.doc() {
            self.hatches.extend(d.model.iter().filter_map(|e| {
                let doc::EntityKind::Hatch(h) = &e.kind else {
                    return None;
                };
                (!h.solid || h.loops.iter().any(|l| l.edges.is_some())).then_some(e.handle)
            }));
        }
    }

    pub fn take_projection(&mut self) -> Result<Option<ProjectionUpdate>> {
        let current = self.session.state()?.doc.clone();
        let key = (
            self.display_space(),
            self.edit_space(),
            self.active_viewport(),
        );
        if self.projected_space != key {
            self.projected = None;
            self.projected_space = key;
        }
        let model = self.projected_space.0 == doc::Space::Model;
        let detail = self.view_detail()?;
        let refresh = std::mem::take(&mut self.display_refresh);
        if refresh == DisplayRefresh::Regenerate {
            cadcraft_engine::spatial::clear_cache();
            self.projected = None;
        }
        if self
            .projected
            .as_ref()
            .is_some_and(|old| Arc::ptr_eq(old, &current))
        {
            if model && !self.hatches.is_empty() && self.detail != Some(detail) {
                let delta = projection::hatch_delta(&current, &self.hatches, self.detail, detail);
                self.detail = Some(detail);
                if !delta.added.is_empty()
                    || !delta.modified.is_empty()
                    || !delta.removed.is_empty()
                {
                    return Ok(Some(ProjectionUpdate::Delta(delta)));
                }
            }
            return Ok((refresh == DisplayRefresh::Redraw).then_some(ProjectionUpdate::Redraw));
        }
        let update = match &self.projected {
            Some(old) if let Some(changes) = projection::layer_changes(old, &current, model) => {
                ProjectionUpdate::Layers(changes)
            }
            Some(old)
                if model
                    && !projection::metadata_changed(old, &current)
                    && (self.hatches.is_empty() || self.detail == Some(detail)) =>
            {
                let delta = projection::delta(old, &current, Some(detail));
                if !old.model.same_as(&current.model) {
                    self.hatches.retain(|h| current.model.contains(*h));
                    for part in &delta.added {
                        if let Some(h) = handle(part.id())
                            && entity_id(h) == part.id()
                            && current
                                .model
                                .get(h)
                                .is_some_and(|e| matches!(e.kind, doc::EntityKind::Hatch(_)))
                        {
                            self.hatches.push(h);
                        }
                    }
                }
                self.detail = Some(detail);
                ProjectionUpdate::Delta(delta)
            }
            _ => {
                self.index_hatches();
                self.detail = Some(detail);
                let geometry = projection::full_in(
                    &current,
                    &self.projected_space.0,
                    self.projected_space.2,
                    self.detail,
                );
                let state = self.session.state_mut()?;
                if self.projected_space.2.is_none() && state.mspace.take().is_some() {
                    state.selection.clear();
                }
                state
                    .set_viewport_contents(geometry.entities.iter().filter_map(|e| handle(e.id())));
                ProjectionUpdate::Replace(geometry)
            }
        };
        self.projected = Some(current);
        Ok(Some(update))
    }

    /// Keep the host's camera and the engine's picking/snap apertures in the same
    /// backing-store pixel coordinate system. Quiet updates add no view history.
    pub fn set_viewport(
        &mut self,
        width: f64,
        height: f64,
        center: geom::Vec2,
        visible_height: f64,
        twist: f64,
    ) -> Result<()> {
        if !center.is_finite()
            || !visible_height.is_finite()
            || visible_height <= 0.0
            || !twist.is_finite()
        {
            return Ok(());
        }
        self.resize_viewport(width, height);
        self.session.state_mut()?.set_view_quiet(View {
            center,
            height: visible_height,
            twist,
        });
        Ok(())
    }

    pub fn view(&self) -> Result<View> {
        Ok(self.session.state()?.view())
    }

    pub fn screen_to_world(&self, screen: geom::Vec2) -> Result<geom::Vec2> {
        Ok(self
            .view()?
            .world_at_pixel(screen, self.session.viewport_px))
    }

    pub fn world_to_screen(&self, world: geom::Vec2) -> Result<geom::Vec2> {
        Ok(self.view()?.pixel_at_world(world, self.session.viewport_px))
    }

    pub fn resize_viewport(&mut self, width: f64, height: f64) {
        if width.is_finite() && height.is_finite() {
            self.session.viewport_px = (width.max(1.0), height.max(1.0));
        }
    }

    pub fn zoom_about(&mut self, factor: f64, about: geom::Vec2) -> Result<()> {
        if !factor.is_finite() || factor <= 0.0 || !about.is_finite() {
            return Err(RuntimeError::Invalid(
                "Invalid zoom factor or anchor".into(),
            ));
        }
        self.navigate(self.view()?.zoomed_about(factor, about), None)
    }

    pub fn pan_pixels(&mut self, dx: f64, dy: f64, group: Option<u32>) -> Result<()> {
        let view = self.view()?;
        let offset = geom::Vec2::new(-dx, dy) * (view.height / self.session.viewport_px.1);
        self.navigate(
            View {
                center: view.center + offset.rotate(-view.twist),
                ..view
            },
            group,
        )
    }

    /// Wheel samples are (x, y, delta) in event order. The anchor may move during a burst.
    pub fn wheel_zoom(&mut self, samples: &[[f64; 3]], group: Option<u32>) -> Result<()> {
        let mut view = self.view()?;
        let viewport = self.session.viewport_px;
        for &[x, y, delta] in samples {
            if !(x.is_finite() && y.is_finite() && delta.is_finite()) || delta == 0.0 {
                continue;
            }
            let factor = self
                .session
                .wheel_zoom_factor(-delta.clamp(-1000.0, 1000.0));
            let next =
                view.zoomed_about(factor, view.world_at_pixel(geom::Vec2::new(x, y), viewport));
            if next.center.is_finite() {
                view = next;
            }
        }
        self.navigate(view, group)
    }

    fn navigate(&mut self, view: View, group: Option<u32>) -> Result<()> {
        let editing = self.is_active();
        let state = self.session.state_mut()?;
        let before = state.view();
        if view != before {
            let continuing = group.is_some() && self.navigation_group == group;
            let sheet = state.zoom_viewport().map(|_| state.doc.clone());
            if continuing {
                state.set_view_quiet(view);
            } else {
                state.set_view(view);
            }
            if state.view() != before {
                self.navigation_group = group;
                if let Some(doc) = sheet
                    && !Arc::ptr_eq(&doc, &state.doc)
                {
                    self.revision = self.revision.wrapping_add(1);
                    if !continuing && !editing {
                        state.push_undo(cadcraft_engine::Snapshot {
                            label: "Viewport view".into(),
                            doc,
                            selection: state.selection.clone(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn realtime_zoom_active(&self) -> bool {
        self.session.realtime_zoom_active()
    }

    /// The core owns the drag scale and the single view-history entry created
    /// when ZOOM enters Realtime. Each sample only updates that active gesture.
    pub fn realtime_zoom(&mut self, dy: f64) -> Result<()> {
        self.session.realtime_zoom(dy)?;
        Ok(())
    }

    pub fn prompt(&self) -> String {
        match (self.command(), self.session.current_prompt()) {
            (Some(command), Some(prompt)) => {
                format!("{}: {}", command.to_ascii_uppercase(), prompt.display())
            }
            _ => "Command:".into(),
        }
    }
    pub fn is_active(&self) -> bool {
        self.session.running.is_some()
    }
    pub fn command(&self) -> Option<&str> {
        self.session.running.as_ref().map(|r| r.id.as_str())
    }
    pub fn selection_prompt(&self) -> bool {
        self.session.current_prompt().is_some_and(|p| {
            p.accept.select
                || (matches!(self.command(), Some("stretch" | "trim" | "extend"))
                    && p.picks_objects())
        })
    }
    pub fn input_prompt(&self) -> Option<cadcraft_engine::Prompt> {
        self.session.current_prompt()
    }
    pub fn can_undo(&self) -> bool {
        self.session.state().is_ok_and(|s| !s.undo.is_empty())
    }
    pub fn can_redo(&self) -> bool {
        self.session.state().is_ok_and(|s| !s.redo.is_empty())
    }
    pub fn undo_description(&self) -> Option<String> {
        self.session
            .state()
            .ok()?
            .undo
            .last()
            .map(|s| s.label.clone())
    }
    pub fn redo_description(&self) -> Option<String> {
        self.session
            .state()
            .ok()?
            .redo
            .last()
            .map(|s| s.label.clone())
    }
    pub fn selection(&self) -> Vec<EntityId> {
        self.session
            .selection()
            .into_iter()
            .map(entity_id)
            .collect()
    }
    pub fn set_selection(&mut self, ids: impl IntoIterator<Item = EntityId>) {
        let mut handles: Vec<_> = ids.into_iter().filter_map(handle).collect();
        handles.sort_unstable();
        handles.dedup();
        if let Ok(state) = self.session.state() {
            let d = state.query_doc();
            let space = self.edit_space();
            handles.retain(|h| {
                d.space(&space)
                    .and_then(|store| store.get(*h))
                    .is_some_and(|e| {
                        d.is_visible(e) && !d.layer(&e.common.layer).is_some_and(|l| l.locked)
                    })
            });
        }
        self.session.set_selection(handles);
    }

    pub fn set_layer(&mut self, name: &str) -> Result<()> {
        self.execute("layer.current", &json!({"name":name}))?;
        Ok(())
    }
    pub fn layer(&self) -> String {
        self.session
            .doc()
            .map_or_else(|_| "0".into(), |d| d.header.str("CLAYER", "0"))
    }

    /// A small host vocabulary retained for existing buttons/API names. The
    /// command implementations and all option/coordinate parsing live upstream.
    fn name(name: &str) -> &str {
        HOST_ALIASES
            .iter()
            .find(|(alias, _)| alias.eq_ignore_ascii_case(name))
            .map_or(name, |(_, command)| command)
    }

    pub fn catalog(&self) -> Value {
        Value::Array(cadcraft_engine::command_specs().iter().map(|spec| {
            let mut aliases = spec.aliases.to_vec();
            aliases.extend(HOST_ALIASES.iter().filter(|(_, command)| *command == spec.id).map(|(alias, _)| *alias));
            json!({
            "id": spec.id, "label": spec.label, "aliases": aliases,
            "interactive": spec.interactive.is_some(), "enabled": (spec.enabled)(&self.session).is_ok(),
            "parameters": spec.params,
        })}).collect())
    }

    fn apply(
        &mut self,
        cancelled: bool,
        action: impl FnOnce(&mut Session) -> cadcraft_engine::Result<Value>,
    ) -> Result<CommandOutcome> {
        self.navigation_group = None;
        let before = self.session.state()?.clone();
        let logs_start = self.session.log.len();
        self.session.last_input_error = None;
        let result = match action(&mut self.session) {
            Ok(value) => value,
            Err(error) => {
                // Result::Err needs rollback too; a panic guard alone does not
                // provide failure atomicity. End the failed input session.
                self.session.cancel();
                self.session.take_display_refresh();
                if let Ok(state) = self.session.state_mut() {
                    *state = before;
                }
                return Err(error.into());
            }
        };
        let state = self.session.state_mut()?;
        let changed =
            !Arc::ptr_eq(&before.doc, &state.doc) && before.doc.as_ref() != state.doc.as_ref();
        if !changed && !Arc::ptr_eq(&before.doc, &state.doc) {
            // Calling make_mut is not a document edit. Preserve redo and dirty
            // state when a valid command produces identical geometry/metadata.
            state.doc = before.doc.clone();
            state.undo = before.undo.clone();
            state.redo = before.redo.clone();
            state.revision = before.revision;
        }
        let space_changed = state.mspace != before.mspace || state.space != before.space;
        if changed && !state.selection.is_empty() && state.doc.layers != before.doc.layers {
            let d = &state.doc;
            state.selection.retain(|h| {
                d.entity(*h).is_some_and(|e| {
                    d.is_visible(e) && !d.layer(&e.common.layer).is_some_and(|l| l.locked)
                })
            });
        }
        let state_changed =
            space_changed || state.selection != before.selection || state.view() != before.view();
        if space_changed || changed || cancelled {
            self.session.tracking.clear();
        }
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        let active = self.is_active();
        let input_error = self.session.last_input_error.take();
        let refresh = self.session.take_display_refresh();
        if input_error.is_none() {
            self.display_refresh = self.display_refresh.max(refresh);
        }
        let kind = if input_error.is_some() {
            OutcomeKind::Failed
        } else if changed {
            OutcomeKind::Committed
        } else if cancelled {
            OutcomeKind::Cancelled
        } else if active {
            OutcomeKind::AwaitingInput
        } else if state_changed || refresh != DisplayRefresh::None {
            OutcomeKind::StateChanged
        } else {
            OutcomeKind::NoChange
        };
        Ok(CommandOutcome {
            success: input_error.is_none(),
            kind,
            command: self.command().map(str::to_owned),
            prompt: self.prompt(),
            active,
            selection_prompt: self.selection_prompt(),
            revision: self.revision,
            regenerated: refresh == DisplayRefresh::Regenerate,
            logs: self
                .session
                .log
                .get(logs_start..)
                .unwrap_or(&self.session.log)
                .to_vec(),
            result,
            input: self.input_prompt(),
            message: input_error,
        })
    }

    pub fn start(&mut self, name: &str) -> Result<CommandOutcome> {
        let lower = name.trim().to_ascii_lowercase();
        let name = Self::name(&lower);
        self.apply(false, |s| s.start(name).map(|()| Value::Null))
    }
    pub fn text(&mut self, text: &str) -> Result<CommandOutcome> {
        if text.len() > 65_536 {
            return Err(RuntimeError::Invalid("Command input is too long".into()));
        }
        let mapped;
        let text = if self.is_active() {
            text
        } else {
            let trimmed = text.trim();
            let (name, args) = trimmed
                .split_once(char::is_whitespace)
                .unwrap_or((trimmed, ""));
            mapped = format!("{} {}", Self::name(name), args);
            mapped.trim()
        };
        self.apply(false, |s| s.cmdline(text).map(|()| Value::Null))
    }
    pub fn execute(&mut self, name: &str, params: &Value) -> Result<CommandOutcome> {
        let lower = name.trim().to_ascii_lowercase();
        let name = Self::name(&lower);
        if let Some(expected) = params.get("expectedRevision")
            && expected.as_u64() != Some(self.revision)
        {
            return Err(RuntimeError::Invalid(
                "Drawing changed. Refresh the preview.".into(),
            ));
        }
        if name == "geometrycleanup"
            && params.get("fixes").is_some() && params.get("expectedRevision").is_none()
        {
            return Err(RuntimeError::Invalid("Scan the drawing before applying repairs.".into()));
        }
        if name == "grip.stretch"
            && let Some(p) = params.get("to")
        {
            let point = p
                .get(0)
                .and_then(Value::as_f64)
                .zip(p.get(1).and_then(Value::as_f64));
            if let Some((x, y)) = point
                && !self.contains_edit_point(geom::Vec2::new(x, y))
            {
                return Err(RuntimeError::Invalid(
                    "Grip target is outside the viewport.".into(),
                ));
            }
        }
        let outcome = self.apply(false, |s| s.execute(name, params))?;
        if matches!(
            name,
            "properties.set" | "pasteclip" | "pasteorig" | "pasteblock"
        ) {
            self.set_selection(self.selection());
        }
        if matches!(name, "osnap" | "otrack" | "ortho" | "polar" | "snap") {
            self.session.tracking.clear();
        }
        Ok(outcome)
    }
    pub fn point(&mut self, p: geom::Vec2, shift: bool) -> Result<CommandOutcome> {
        self.point_at(p, shift, 0.)
    }
    pub fn point_at(&mut self, p: geom::Vec2, shift: bool, now: f64) -> Result<CommandOutcome> {
        if !p.is_finite() {
            return Err(RuntimeError::Invalid("Point must be finite".into()));
        }
        if !self.contains_edit_point(p) {
            return Err(RuntimeError::Invalid(
                "Pick inside the active viewport or return to paper space.".into(),
            ));
        }
        let snapped = self.cursor(p, now, shift);
        if !self.contains_edit_point(snapped.point) {
            return Err(RuntimeError::Invalid(
                "Snap target is outside the viewport.".into(),
            ));
        }
        self.apply(false, |s| {
            s.shift_down = shift;
            s.cursor = snapped.point;
            if s.running.is_some() {
                if let Some(hit) = snapped.snap {
                    s.input_snapped(hit)?;
                } else {
                    s.input(Input::Point(snapped.point))?;
                }
            } else {
                s.idle_click(p, shift)?;
            }
            Ok(Value::Null)
        })
    }
    pub fn window(
        &mut self,
        a: geom::Vec2,
        b: geom::Vec2,
        crossing: bool,
    ) -> Result<CommandOutcome> {
        if !a.is_finite() || !b.is_finite() {
            return Err(RuntimeError::Invalid(
                "Selection corners must be finite".into(),
            ));
        }
        let region = self.selection_region(self.world_to_screen(a)?, self.world_to_screen(b)?)?;
        let (a, b) = (region.corners[0], region.corners[2]);
        self.apply(false, |s| {
            // Feed the same selection grammar as typed C/W. STRETCH must see
            // the region, not only IDs, to distinguish vertices from whole objects.
            let trim_target = s
                .running
                .as_ref()
                .is_some_and(|r| matches!(r.id.as_str(), "trim" | "extend"))
                && s.current_prompt().is_some_and(|p| !p.accept.select);
            if region.rotated && !trim_target {
                s.input(Input::Text(if crossing { "CP" } else { "WP" }.into()))?;
                for corner in region.corners {
                    s.input(Input::Point(corner))?;
                }
                s.input(Input::Enter)?;
                return Ok(Value::Null);
            }
            s.input(Input::Text(
                if crossing || trim_target { "C" } else { "W" }.into(),
            ))?;
            s.input(Input::Point(a))?;
            s.input(Input::Point(b))?;
            Ok(Value::Null)
        })
    }
    pub fn cancel(&mut self) -> Result<CommandOutcome> {
        self.apply(true, |s| {
            s.cancel();
            Ok(Value::Null)
        })
    }
    pub fn undo(&mut self) -> Result<bool> {
        let before = self.can_undo();
        self.apply(false, |s| s.undo().map(|label| json!(label)))?;
        Ok(before)
    }
    pub fn redo(&mut self) -> Result<bool> {
        let before = self.can_redo();
        self.apply(false, |s| s.redo().map(|label| json!(label)))?;
        Ok(before)
    }
    pub fn preview(&self, cursor: geom::Vec2) -> Result<Vec<Entity>> {
        if !cursor.is_finite() {
            return Ok(Vec::new());
        }
        let doc = self.drawing()?;
        Ok(self
            .session
            .preview(cursor)
            .iter()
            .flat_map(|e| projection::entity(doc, e))
            .collect())
    }

    pub fn edit_layer(
        &mut self,
        name: &str,
        update: impl FnOnce(&mut doc::Layer),
    ) -> Result<CommandOutcome> {
        let mut update = Some(update);
        self.edit_layers(self.revision, &[name.to_owned()], |l| {
            if let Some(f) = update.take() {
                f(l)
            }
        })
    }

    pub fn edit_layers(
        &mut self,
        revision: u64,
        names: &[String],
        mut update: impl FnMut(&mut doc::Layer),
    ) -> Result<CommandOutcome> {
        if revision != self.revision {
            return Err(RuntimeError::Invalid(
                "Drawing changed. Refresh the layer list.".into(),
            ));
        }
        let mut names: std::collections::HashSet<_> =
            names.iter().map(|n| n.to_ascii_lowercase()).collect();
        let mut changes = Vec::new();
        for (i, l) in self.drawing()?.layers.iter().enumerate() {
            if names.remove(&l.name.to_ascii_lowercase()) {
                let mut edited = l.clone();
                update(&mut edited);
                if edited != *l {
                    changes.push((i, edited));
                }
            }
        }
        if let Some(name) = names.iter().next() {
            return Err(RuntimeError::Invalid(format!("No layer named {name}")));
        }
        self.apply(false, |s| {
            if changes.is_empty() {
                return Ok(Value::Null);
            }
            let before = s.state()?.doc.clone();
            let selection = s.selection();
            let doc = s.doc_mut()?;
            for (i, l) in changes {
                doc.layers[i] = l;
            }
            let active = selection
                .iter()
                .copied()
                .filter(|h| {
                    doc.entity(*h).is_some_and(|e| {
                        doc.is_visible(e) && !doc.layer(&e.common.layer).is_some_and(|l| l.locked)
                    })
                })
                .collect();
            s.state_mut()?.push_undo(cadcraft_engine::Snapshot {
                label: "Layer properties".into(),
                doc: before,
                selection,
            });
            s.set_selection(active);
            Ok(Value::Null)
        })
    }

    pub fn insert_hatch(
        &mut self,
        points: &[geom::Vec2],
        pattern: &str,
        layer: Option<&str>,
    ) -> Result<CommandOutcome> {
        if points.len() < 3 || points.iter().any(|p| !p.is_finite()) {
            return Err(RuntimeError::Invalid(
                "Hatch needs at least three finite boundary vertices".into(),
            ));
        }
        self.apply(false, |s| {
            let before = s.state()?.doc.clone();
            let selection = s.selection();
            let kind = doc::EntityKind::Hatch(doc::Hatch {
                pattern: pattern.to_owned(),
                solid: pattern.eq_ignore_ascii_case("SOLID"),
                loops: vec![doc::HatchLoop {
                    edges: None,
                    vertices: points.iter().copied().map(geom::PolyVertex::new).collect(),
                    outer: true,
                    sources: Vec::new(),
                }],
                scale: 1.0,
                angle: 0.0,
                associative: false,
                style: 0,
                elevation: 0.0,
                gradient: None,
                origin: geom::Vec2::ZERO,
                background: None,
                pattern_lines: Vec::new(),
            });
            let handle = s.add_entity(kind)?;
            if let Some(layer) = layer {
                s.doc_mut()?
                    .modify_entity(handle, |e| e.common.layer = layer.into())?;
            }
            s.state_mut()?.push_undo(cadcraft_engine::Snapshot {
                label: "Hatch".into(),
                doc: before,
                selection,
            });
            Ok(json!({"handles":[handle.hex()]}))
        })
    }
}

#[cfg(test)]
mod projection_refresh_tests {
    use super::*;

    #[test]
    fn realtime_camera_touch_keeps_the_geometry_projection() {
        let mut runtime = CadRuntime::new();
        runtime
            .execute("line", &json!({"points":[[0.,0.],[10.,0.]]}))
            .unwrap();
        runtime.take_projection().unwrap();
        runtime.start("zoom").unwrap();
        runtime.text("").unwrap();
        assert!(runtime.session.realtime_zoom_active());
        let before = runtime.view().unwrap();

        // Exercise the same engine operation a host's drag bridge calls. Its
        // touch() is a camera redraw request, not a geometry regeneration.
        let outcome = runtime
            .apply(false, |session| {
                session.realtime_zoom(-80.)?;
                Ok(Value::Null)
            })
            .unwrap();
        assert!(outcome.success);
        assert!(runtime.view().unwrap().height < before.height);
        assert!(runtime.take_projection().unwrap().is_none());
    }
}
