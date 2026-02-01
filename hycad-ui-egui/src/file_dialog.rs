use crate::UIEvent;
use egui::Context;
use std::path::PathBuf;

pub struct FileDialog {
    // File dialog state is handled by rfd, so this is mostly a placeholder
    // for future custom file dialog implementation if needed
}

impl FileDialog {
    pub fn new() -> Self {
        Self {}
    }

    pub fn show(&mut self, _ctx: &Context, _events: &mut Vec<UIEvent>) {
        // File dialog functionality is handled in main_window.rs using rfd
        // This module exists for future custom file dialog implementation
    }

    pub fn open_file_dialog() -> Option<PathBuf> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            rfd::FileDialog::new()
                .add_filter("DXF Files", &["dxf"])
                .add_filter("DWG Files", &["dwg"])
                .add_filter("All Files", &["*"])
                .set_title("Open CAD File")
                .pick_file()
        }
        #[cfg(target_arch = "wasm32")]
        {
            // File dialog not available in WebAssembly
            None
        }
    }

    pub fn save_file_dialog() -> Option<PathBuf> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            rfd::FileDialog::new()
                .add_filter("DXF Files", &["dxf"])
                .set_title("Save CAD File")
                .save_file()
        }
        #[cfg(target_arch = "wasm32")]
        {
            // File dialog not available in WebAssembly
            None
        }
    }
}
