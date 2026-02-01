use egui::{Color32, Ui};
use hycad_core_types::Color;

/// AutoCAD-style color picker widget with ACI palette
pub struct ColorPicker {
    color: Color,
    show_palette: bool,
}

impl ColorPicker {
    pub fn new(color: Color) -> Self {
        Self {
            color,
            show_palette: false,
        }
    }

    /// Show the color picker widget
    pub fn show(&mut self, ui: &mut Ui) -> Option<Color> {
        let mut changed_color = None;

        ui.horizontal(|ui| {
            // Show current color
            let color_preview = self.color_to_egui_color(&self.color);
            let color_button = egui::Button::new("")
                .fill(color_preview)
                .min_size(egui::vec2(40.0, 20.0));

            if ui.add(color_button).clicked() {
                self.show_palette = !self.show_palette;
            }

            // Show color description
            match &self.color {
                Color::Index(idx) => {
                    ui.label(format!("ACI {}", idx));
                }
                Color::Rgb(r, g, b) => {
                    ui.label(format!("RGB({}, {}, {})", r, g, b));
                }
                Color::Rgba(r, g, b, a) => {
                    ui.label(format!("RGBA({}, {}, {}, {})", r, g, b, a));
                }
                Color::ByLayer => {
                    ui.label("ByLayer");
                }
                Color::ByBlock => {
                    ui.label("ByBlock");
                }
            }
        });

        // Show ACI palette if requested
        if self.show_palette {
            ui.separator();
            ui.label("AutoCAD Color Index (ACI):");

            // Special colors
            ui.horizontal(|ui| {
                if ui.button("ByLayer").clicked() {
                    changed_color = Some(Color::ByLayer);
                    self.show_palette = false;
                }
                if ui.button("ByBlock").clicked() {
                    changed_color = Some(Color::ByBlock);
                    self.show_palette = false;
                }
            });

            ui.separator();

            // Standard colors (1-9)
            ui.label("Standard Colors:");
            egui::Grid::new("standard_colors")
                .spacing([2.0, 2.0])
                .show(ui, |ui| {
                    for i in 1..=9 {
                        let (r, g, b) = Color::aci_to_rgb(i);
                        let color = Color32::from_rgb(r, g, b);
                        let button = egui::Button::new("")
                            .fill(color)
                            .min_size(egui::vec2(24.0, 24.0));

                        if ui.add(button).on_hover_text(format!("ACI {}", i)).clicked() {
                            changed_color = Some(Color::Index(i));
                            self.show_palette = false;
                        }

                        if i % 3 == 0 {
                            ui.end_row();
                        }
                    }
                });

            ui.separator();

            // Extended colors (10-249) - show a subset
            ui.label("Extended Colors (sample):");
            egui::ScrollArea::vertical()
                .max_height(200.0)
                .show(ui, |ui| {
                    egui::Grid::new("extended_colors")
                        .spacing([2.0, 2.0])
                        .show(ui, |ui| {
                            // Show colors in rows of 10
                            for row in 0..24 {
                                for col in 0..10 {
                                    let idx = 10 + row * 10 + col;
                                    if idx > 249 {
                                        break;
                                    }

                                    let (r, g, b) = Color::aci_to_rgb(idx);
                                    let color = Color32::from_rgb(r, g, b);
                                    let button = egui::Button::new("")
                                        .fill(color)
                                        .min_size(egui::vec2(20.0, 20.0));

                                    if ui
                                        .add(button)
                                        .on_hover_text(format!("ACI {}", idx))
                                        .clicked()
                                    {
                                        changed_color = Some(Color::Index(idx));
                                        self.show_palette = false;
                                    }
                                }
                                ui.end_row();
                            }
                        });
                });

            ui.separator();

            // Grayscale colors (250-255)
            ui.label("Grayscale:");
            ui.horizontal(|ui| {
                for i in 250..=255 {
                    let (r, g, b) = Color::aci_to_rgb(i);
                    let color = Color32::from_rgb(r, g, b);
                    let button = egui::Button::new("")
                        .fill(color)
                        .min_size(egui::vec2(24.0, 24.0));

                    if ui.add(button).on_hover_text(format!("ACI {}", i)).clicked() {
                        changed_color = Some(Color::Index(i));
                        self.show_palette = false;
                    }
                }
            });

            ui.separator();

            // RGB color editor
            ui.label("Custom RGB:");
            let mut rgb_color = match self.color {
                Color::Rgb(r, g, b) | Color::Rgba(r, g, b, _) => Color32::from_rgb(r, g, b),
                Color::Index(idx) => {
                    let (r, g, b) = Color::aci_to_rgb(idx);
                    Color32::from_rgb(r, g, b)
                }
                _ => Color32::WHITE,
            };

            if ui.color_edit_button_srgba(&mut rgb_color).changed() {
                let [r, g, b, _] = rgb_color.to_srgba_unmultiplied();
                changed_color = Some(Color::Rgb(r, g, b));
            }

            if ui.button("Close").clicked() {
                self.show_palette = false;
            }
        }

        if let Some(new_color) = changed_color {
            self.color = new_color;
        }

        changed_color
    }

    /// Convert Color to egui Color32
    fn color_to_egui_color(&self, color: &Color) -> Color32 {
        match color {
            Color::Index(idx) => {
                let (r, g, b) = Color::aci_to_rgb(*idx);
                Color32::from_rgb(r, g, b)
            }
            Color::Rgb(r, g, b) => Color32::from_rgb(*r, *g, *b),
            Color::Rgba(r, g, b, a) => Color32::from_rgba_unmultiplied(*r, *g, *b, *a),
            Color::ByLayer => Color32::from_gray(200), // Light gray indicator
            Color::ByBlock => Color32::from_gray(150), // Darker gray indicator
        }
    }
}

/// Compact color swatch widget for displaying colors
pub struct ColorSwatch {
    color: Color,
    size: egui::Vec2,
}

impl ColorSwatch {
    pub fn new(color: Color) -> Self {
        Self {
            color,
            size: egui::vec2(16.0, 16.0),
        }
    }

    pub fn with_size(mut self, size: egui::Vec2) -> Self {
        self.size = size;
        self
    }

    pub fn show(&self, ui: &mut Ui) {
        let color = self.color_to_egui_color(&self.color);
        let (rect, _response) = ui.allocate_exact_size(self.size, egui::Sense::hover());
        ui.painter().rect_filled(rect, 2.0, color);

        // Add border
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0, Color32::DARK_GRAY),
            egui::epaint::StrokeKind::Outside,
        );
    }

    fn color_to_egui_color(&self, color: &Color) -> Color32 {
        match color {
            Color::Index(idx) => {
                let (r, g, b) = Color::aci_to_rgb(*idx);
                Color32::from_rgb(r, g, b)
            }
            Color::Rgb(r, g, b) => Color32::from_rgb(*r, *g, *b),
            Color::Rgba(r, g, b, a) => Color32::from_rgba_unmultiplied(*r, *g, *b, *a),
            Color::ByLayer => Color32::from_gray(200),
            Color::ByBlock => Color32::from_gray(150),
        }
    }
}

/// Color legend widget showing all layers and their colors
pub struct ColorLegend {
    layers: Vec<(String, Color)>,
}

impl ColorLegend {
    pub fn new(layers: Vec<(String, Color)>) -> Self {
        Self { layers }
    }

    pub fn show(&self, ui: &mut Ui) {
        ui.group(|ui| {
            ui.label("Color Legend:");
            ui.separator();

            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    for (layer_name, color) in &self.layers {
                        ui.horizontal(|ui| {
                            ColorSwatch::new(*color).show(ui);
                            ui.label(layer_name);

                            // Show color description
                            match color {
                                Color::Index(idx) => {
                                    ui.label(format!("(ACI {})", idx));
                                }
                                Color::Rgb(r, g, b) => {
                                    ui.label(format!("(RGB {},{},{})", r, g, b));
                                }
                                _ => {}
                            }
                        });
                    }
                });
        });
    }
}
