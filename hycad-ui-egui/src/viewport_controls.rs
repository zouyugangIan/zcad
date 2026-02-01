use crate::UIEvent;
use egui::{Context, DragValue, SidePanel};

pub struct ViewportControls {
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
    show_grid: bool,
    snap_to_grid: bool,
}

impl ViewportControls {
    pub fn new() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            show_grid: true,
            snap_to_grid: false,
        }
    }

    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        SidePanel::right("viewport_controls")
            .resizable(true)
            .default_width(200.0)
            .show(ctx, |ui| {
                ui.heading("Viewport Controls");

                ui.separator();

                // Pan controls
                ui.group(|ui| {
                    ui.label("Pan:");
                    ui.horizontal(|ui| {
                        ui.label("X:");
                        if ui.add(DragValue::new(&mut self.pan_x).speed(1.0)).changed() {
                            events.push(UIEvent::ViewportPan(self.pan_x, self.pan_y));
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Y:");
                        if ui.add(DragValue::new(&mut self.pan_y).speed(1.0)).changed() {
                            events.push(UIEvent::ViewportPan(self.pan_x, self.pan_y));
                        }
                    });
                });

                ui.separator();

                // Zoom controls
                ui.group(|ui| {
                    ui.label("Zoom:");
                    ui.horizontal(|ui| {
                        if ui
                            .add(DragValue::new(&mut self.zoom).speed(0.01).range(0.1..=10.0))
                            .changed()
                        {
                            events.push(UIEvent::ViewportZoom(self.zoom));
                        }
                        if ui.button("Reset").clicked() {
                            self.zoom = 1.0;
                            self.pan_x = 0.0;
                            self.pan_y = 0.0;
                            events.push(UIEvent::ViewportReset);
                        }
                    });
                });

                ui.separator();

                // Grid controls
                ui.group(|ui| {
                    ui.label("Grid:");
                    ui.checkbox(&mut self.show_grid, "Show Grid");
                    ui.checkbox(&mut self.snap_to_grid, "Snap to Grid");
                });

                ui.separator();

                // Quick zoom buttons
                ui.group(|ui| {
                    ui.label("Quick Zoom:");
                    ui.horizontal(|ui| {
                        if ui.button("25%").clicked() {
                            self.zoom = 0.25;
                            events.push(UIEvent::ViewportZoom(self.zoom));
                        }
                        if ui.button("50%").clicked() {
                            self.zoom = 0.5;
                            events.push(UIEvent::ViewportZoom(self.zoom));
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("100%").clicked() {
                            self.zoom = 1.0;
                            events.push(UIEvent::ViewportZoom(self.zoom));
                        }
                        if ui.button("200%").clicked() {
                            self.zoom = 2.0;
                            events.push(UIEvent::ViewportZoom(self.zoom));
                        }
                    });
                });

                ui.separator();

                // View information
                ui.group(|ui| {
                    ui.label("View Info:");
                    ui.label(format!("Pan: ({:.1}, {:.1})", self.pan_x, self.pan_y));
                    ui.label(format!("Zoom: {:.0}%", self.zoom * 100.0));
                });
            });
    }
}
