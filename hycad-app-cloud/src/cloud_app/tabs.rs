use crate::CloudApp;
use wasm_bindgen::prelude::*;

fn error(e: hycad_runtime::RuntimeError) -> JsValue {
    JsValue::from_str(&e.to_string())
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
        let mut next = self
            .inactive_tabs
            .remove(&id)
            .ok_or_else(|| JsValue::from_str("Drawing is not open"))?;
        next.resume_tab(&self.runtime);
        self.park_and_activate(id, next);
        self.finish_tab_change(filename)
    }

    pub fn release_tab(&mut self, id: u32) {
        self.inactive_tabs.remove(&id);
    }

    pub fn drawing_dirty(&self) -> bool {
        self.runtime.is_dirty()
    }

    pub fn drawing_revision(&self) -> u64 {
        self.runtime.revision()
    }

    pub fn dxf_bytes(&self) -> Result<Vec<u8>, JsValue> {
        self.runtime.export_dxf().map_err(error)
    }

    pub fn mark_saved(&mut self, id: u32, revision: u64) {
        if id == self.active_tab {
            self.runtime.mark_saved(revision);
        }
    }
}

impl CloudApp {
    fn park_and_activate(&mut self, id: u32, next: hycad_runtime::CadRuntime) {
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
