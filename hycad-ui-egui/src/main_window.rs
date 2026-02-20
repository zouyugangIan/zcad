use crate::{Tool, UIEvent};
use egui::{CentralPanel, Context, TopBottomPanel};

pub struct MainWindow {
    show_file_dialog: bool,
    show_about: bool,
    drag_start_world: Option<crate::Point2D>,
}

impl MainWindow {
    pub fn new() -> Self {
        Self {
            show_file_dialog: false,
            show_about: false,
            drag_start_world: None,
        }
    }

    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        // Menu bar
        TopBottomPanel::top("menu_bar").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open...").clicked() {
                        self.show_file_dialog = true;
                        ui.close();
                    }

                    if ui.button("Save").clicked() {
                        events.push(UIEvent::FileSaveDialog);
                        ui.close();
                    }

                    if ui.button("Save As...").clicked() {
                        events.push(UIEvent::FileSaveAsDialog);
                        ui.close();
                    }

                    ui.separator();

                    if ui.button("Exit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.menu_button("Edit", |ui| {
                    if ui.button("Undo").clicked() {
                        events.push(UIEvent::UndoRequested);
                        ui.close();
                    }

                    if ui.button("Redo").clicked() {
                        events.push(UIEvent::RedoRequested);
                        ui.close();
                    }

                    ui.separator();

                    if ui.button("Select All").clicked() {
                        events.push(UIEvent::SelectAllRequested);
                        ui.close();
                    }
                });

                ui.menu_button("View", |ui| {
                    if ui.button("Zoom Fit").clicked() {
                        events.push(UIEvent::ViewportReset);
                        ui.close();
                    }

                    if ui.button("Zoom In").clicked() {
                        events.push(UIEvent::ViewportZoom(1.2));
                        ui.close();
                    }

                    if ui.button("Zoom Out").clicked() {
                        events.push(UIEvent::ViewportZoom(0.8));
                        ui.close();
                    }
                });

                ui.menu_button("Tools", |ui| {
                    if ui.button("Select").clicked() {
                        events.push(UIEvent::ToolSelected(Tool::Select));
                        ui.close();
                    }

                    if ui.button("Line").clicked() {
                        events.push(UIEvent::ToolSelected(Tool::DrawLine));
                        ui.close();
                    }

                    if ui.button("Circle").clicked() {
                        events.push(UIEvent::ToolSelected(Tool::DrawCircle));
                        ui.close();
                    }
                });

                ui.menu_button("Plugins", |ui| {
                    if ui.button("Plugin Manager...").clicked() {
                        events.push(UIEvent::ShowPluginManager);
                        ui.close();
                    }
                });

                ui.menu_button("Help", |ui| {
                    if ui.button("About").clicked() {
                        self.show_about = true;
                        ui.close();
                    }
                });
            });
        });

        // Central viewport area
        CentralPanel::default().show(ctx, |ui| {
            ui.label("CAD Viewport");
            ui.label("(Rendering will be integrated with hycad-core)");

            // Handle mouse interactions for selection
            let response = ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag());

            if response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    // Convert screen coordinates to world coordinates (placeholder)
                    let world_pos = crate::Point2D {
                        x: pos.x as f64,
                        y: pos.y as f64,
                    };
                    events.push(UIEvent::MouseDown {
                        x: world_pos.x,
                        y: world_pos.y,
                        button: 0,
                    });

                    // For now, we'll simulate entity clicking
                    // In a real implementation, this would query the renderer for entities at this position
                    ui.label(format!(
                        "Clicked at: ({:.1}, {:.1})",
                        world_pos.x, world_pos.y
                    ));
                }
            }

            // Handle selection rectangle
            if response.drag_started() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let world_pos = crate::Point2D {
                        x: pos.x as f64,
                        y: pos.y as f64,
                    };
                    self.drag_start_world = Some(world_pos);
                    // Start selection rectangle
                    ui.label(format!(
                        "Selection started at: ({:.1}, {:.1})",
                        world_pos.x, world_pos.y
                    ));
                }
            }

            if response.dragged() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let world_pos = crate::Point2D {
                        x: pos.x as f64,
                        y: pos.y as f64,
                    };
                    // Update selection rectangle
                    ui.label(format!(
                        "Dragging to: ({:.1}, {:.1})",
                        world_pos.x, world_pos.y
                    ));
                }
            }

            if response.drag_stopped() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let world_pos = crate::Point2D {
                        x: pos.x as f64,
                        y: pos.y as f64,
                    };
                    if let Some(start) = self.drag_start_world.take() {
                        events.push(UIEvent::SelectionRectangle(start, world_pos));
                    }
                    // Complete selection rectangle
                    ui.label(format!(
                        "Selection ended at: ({:.1}, {:.1})",
                        world_pos.x, world_pos.y
                    ));
                }
            }

            // Handle drag and drop
            if ui.input(|i| i.raw.dropped_files.len() > 0) {
                let dropped_files = ui.input(|i| i.raw.dropped_files.clone());
                for file in dropped_files {
                    if let Some(path) = file.path {
                        events.push(UIEvent::FileOpen(path));
                    }
                }
            }

            // Show selection feedback
            ui.separator();
            ui.label("Selection Tools:");
            ui.label("• Click to select entities");
            ui.label("• Drag to create selection rectangle");
            ui.label("• Use Ctrl+Click for multiple selection");
        });

        // File dialog
        if self.show_file_dialog {
            #[cfg(not(target_arch = "wasm32"))]
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("DXF Files", &["dxf"])
                    .add_filter("All Files", &["*"])
                    .pick_file()
                {
                    events.push(UIEvent::FileOpen(path));
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                // File dialog not available in WebAssembly - show a modal instead
                egui::Window::new("File Open")
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.label("The native file dialog is not available in the web version.");
                        ui.label("Please drag and drop your file onto the viewport to open it.");
                        ui.separator();
                        if ui.button("OK").clicked() {
                            self.show_file_dialog = false;
                        }
                    });
            }
            // For non-wasm, we close the dialog immediately after picking.
            // For wasm, the user has to click the "OK" button.
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.show_file_dialog = false;
            }
        }

        // About dialog
        if self.show_about {
            egui::Window::new("About Hy-CAD")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Hy-CAD System v0.1.0");
                    ui.label("Hybrid Cloud/Desktop CAD Application");
                    ui.separator();
                    ui.label("Built with Rust and egui");

                    if ui.button("Close").clicked() {
                        self.show_about = false;
                    }
                });
        }
    }
}
