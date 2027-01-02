use crate::CloudApp;
use wasm_bindgen::prelude::*;

fn error(e: hycad_runtime::RuntimeError) -> JsValue {
    JsValue::from_str(&e.to_string())
}

#[wasm_bindgen]
pub struct SaveTicket {
    tab: u32,
    prepared: hycad_runtime::PreparedSave,
}

#[wasm_bindgen]
impl SaveTicket {
    pub fn bytes(&self) -> Vec<u8> {
        self.prepared.bytes()
    }
}

#[wasm_bindgen]
impl CloudApp {
    /// Decode before swapping so errors leave even an in-progress command intact.
    /// An absent file creates a fresh empty drawing.
    pub fn open_tab(
        &mut self,
        id: u32,
        filename: &str,
        data: Option<Vec<u8>>,
        snapshot: bool,
    ) -> Result<(), JsValue> {
        if self.active_tab == id || self.inactive_tabs.contains_key(&id) {
            return Err(JsValue::from_str("Drawing is already open"));
        }
        let mut next = self.runtime.new_tab();
        let geometry = match data {
            Some(bytes) if snapshot => Some(next.open_snapshot(&bytes, filename).map_err(error)?),
            Some(bytes) => {
                next.open_dxf(&bytes, filename).map_err(error)?;
                None
            }
            None => None,
        };
        self.park_and_activate(id, next);
        if let Some(geometry) = geometry {
            super::runtime::apply_view(self);
            self.set_geometry(geometry);
        }
        self.finish_tab_change(filename)
    }

    pub fn switch_tab(&mut self, id: u32, filename: &str) -> Result<(), JsValue> {
        if id == self.active_tab {
            return Ok(());
        }
        let next = self
            .inactive_tabs
            .remove(&id)
            .ok_or_else(|| JsValue::from_str("Drawing is not open"))?;
        self.park_and_activate(id, next);
        self.finish_tab_change(filename)
    }

    pub fn release_tab(&mut self, id: u32) {
        self.inactive_tabs.remove(&id);
    }

    pub fn drawing_dirty(&self) -> bool {
        self.runtime.is_dirty()
    }

    pub fn clipboard_info(&self) -> JsValue {
        super::runtime::js(&self.runtime.clipboard_info())
    }

    pub fn clipboard_preview(&self) -> Result<JsValue, JsValue> {
        self.runtime
            .clipboard_preview()
            .map(|value| super::runtime::js(&value))
            .map_err(error)
    }

    pub fn mark_recovered(&mut self) {
        self.runtime.mark_recovered();
    }

    pub fn recovery_bytes(&self) -> Result<Option<Vec<u8>>, JsValue> {
        self.runtime.recovery_bytes().map_err(error)
    }

    pub fn drawing_revision(&self) -> u64 {
        self.runtime.revision()
    }

    pub fn dxf_bytes(&self) -> Result<Vec<u8>, JsValue> {
        self.runtime.export_dxf().map_err(error)
    }

    pub fn block_edit(&self) -> JsValue {
        super::runtime::js(&self.runtime.block_edit())
    }

    pub fn prepare_save(&self, export: bool) -> Result<SaveTicket, JsValue> {
        use hycad_runtime::SavePurpose;
        let purpose = if export {
            SavePurpose::Export
        } else {
            SavePurpose::Save
        };
        Ok(SaveTicket {
            tab: self.active_tab,
            prepared: self.runtime.prepare_save(purpose).map_err(error)?,
        })
    }

    pub fn finish_save(&mut self, ticket: SaveTicket, written: bool) -> bool {
        ticket.tab == self.active_tab && self.runtime.finish_save(ticket.prepared, written)
    }
}

impl CloudApp {
    fn park_and_activate(&mut self, id: u32, mut next: hycad_runtime::CadRuntime) {
        next.resume_tab(&mut self.runtime);
        let previous = std::mem::replace(&mut self.runtime, next);
        self.inactive_tabs.insert(self.active_tab, previous);
        self.active_tab = id;
    }

    fn finish_tab_change(&mut self, filename: &str) -> Result<(), JsValue> {
        self.app_state.clear_selection();
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_selection_highlights();
            renderer.clear_preselect_highlights();
        }
        self.app_state.set_file_loaded(filename.to_owned());
        super::runtime::sync(self)
    }
}

#[wasm_bindgen]
pub struct WorkerTags(hycad_runtime::TagStream);

#[wasm_bindgen]
impl WorkerTags {
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: &[u8], dwg: bool) -> Result<WorkerTags, JsValue> {
        hycad_runtime::TagStream::new(bytes, dwg)
            .map(Self)
            .map_err(error)
    }
    pub fn remaining_chunks(&self) -> usize {
        self.0.remaining_chunks()
    }

    pub fn next_chunk(&mut self) -> Option<Vec<u8>> {
        self.0.next_chunk()
    }
}

/// The candidate owns the document and GPU buffers until the last cancel check.
#[wasm_bindgen]
#[derive(Default)]
pub struct OpenDrawing {
    import: hycad_runtime::DrawingImport,
    prepared: Option<(hycad_runtime::CadRuntime, hycad_core::GeometryUpload)>,
}

#[wasm_bindgen]
impl OpenDrawing {
    pub fn push(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        self.import.push(bytes).map_err(error)
    }
    pub fn map_batch(&mut self) -> Result<bool, JsValue> {
        self.import.map_batch().map_err(error)
    }
    pub fn project_batch(&mut self) -> Result<bool, JsValue> {
        self.import.project_batch().map_err(error)
    }
    pub fn progress(&self) -> JsValue {
        let counters = if let Some((_, upload)) = &self.prepared {
            let (done, total) = upload.progress();
            (
                if upload.is_uploading() {
                    "upload"
                } else {
                    "batch"
                },
                done,
                total,
            )
        } else {
            self.import.progress()
        };
        super::runtime::js(&counters)
    }
    pub fn display_issues(&self) -> Vec<String> {
        self.import.issues().to_vec()
    }
    pub fn mapping_report(&self) -> Result<JsValue, JsValue> {
        Ok(super::runtime::js(&self.import.report().map_err(error)?))
    }
}

#[wasm_bindgen]
impl CloudApp {
    pub fn begin_open(&self) -> OpenDrawing {
        OpenDrawing::default()
    }

    pub fn prepare_tab_batch(
        &self,
        job: &mut OpenDrawing,
        filename: &str,
    ) -> Result<bool, JsValue> {
        let renderer = self.renderer.as_ref().ok_or("Canvas unavailable")?;
        if let Some((_, upload)) = &mut job.prepared {
            return upload.step(renderer).map_err(JsValue::from_str);
        }
        let mut next = self.runtime.new_tab();
        let geometry = std::mem::take(&mut job.import)
            .install(&mut next, filename)
            .map_err(error)?;
        let viewport = self.app_state.get_viewport_size();
        let view = next.display_view().map_err(error)?;
        let scale = f64::from(viewport.1.max(1)) / view.height;
        let center = glam::DVec2::new(view.center.x, view.center.y);
        let upload = renderer
            .begin_upload(geometry, scale)
            .with_initial_view(center, scale, view.twist, viewport);
        job.prepared = Some((next, upload));
        Ok(false)
    }

    pub fn install_tab(
        &mut self,
        id: u32,
        filename: &str,
        job: &mut OpenDrawing,
    ) -> Result<(), JsValue> {
        if self.active_tab == id || self.inactive_tabs.contains_key(&id) {
            return Err(JsValue::from_str("Drawing already open"));
        }
        if let Some((mut next, upload)) = job.prepared.take() {
            let renderer = self.renderer.as_mut().ok_or("Canvas unavailable")?;
            renderer.install_upload(upload).map_err(JsValue::from_str)?;
            let (w, h) = self.app_state.get_viewport_size();
            next.resize_viewport(f64::from(w), f64::from(h));
            self.park_and_activate(id, next);
            self.index_parts();
        } else {
            // Preserve the direct import API for hosts without a canvas.
            let mut next = self.runtime.new_tab();
            let geometry = std::mem::take(&mut job.import)
                .install(&mut next, filename)
                .map_err(error)?;
            self.park_and_activate(id, next);
            super::runtime::apply_view(self);
            self.set_geometry(geometry);
        }
        self.finish_tab_change(filename)
    }
}
