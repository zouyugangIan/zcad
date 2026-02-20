pub use hycad_core_types::*;

mod collaboration_panel;
mod color_picker;
mod command_line;
mod file_dialog;
mod file_tabs;
mod layer_panel;
mod main_window;
mod property_panel;
mod quick_access_toolbar;
mod ribbon_toolbar;
mod status_bar;
mod theme;
mod toolbar;
mod version_control_panel;
mod viewport_controls;
mod viewport_overlay;

pub use collaboration_panel::{
    CollaborationEvent, CollaborationPanel, ConnectionStatus, RemoteUserInfo,
};
pub use color_picker::{ColorLegend, ColorPicker, ColorSwatch};
pub use command_line::{CommandHistoryItem, CommandLine, HistoryItemType};
pub use file_dialog::FileDialog;
pub use file_tabs::{FileTab, FileTabs};
pub use layer_panel::{LayerInfo, LayerPanel};
pub use main_window::MainWindow;
pub use property_panel::PropertyPanel;
pub use quick_access_toolbar::QuickAccessToolbar;
pub use ribbon_toolbar::{ButtonSize, RibbonToolbar};
pub use status_bar::{SnapMode, StatusBar};
pub use theme::{current_theme, set_theme, Theme};
pub use toolbar::Toolbar;
pub use version_control_panel::{BranchInfo, CommitInfo, VersionControlEvent, VersionControlPanel};
pub use viewport_controls::ViewportControls;
pub use viewport_overlay::ViewportOverlay;

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum UIEvent {
    // File operations
    FileOpen(PathBuf),
    FileSave(PathBuf),
    FileOpenDialog,
    FileSaveDialog,
    FileSaveAsDialog,
    FileNew,

    // Tool selection
    ToolSelected(Tool),

    // Layer operations
    LayerToggle(String),
    LayerColorChanged(String, [u8; 4]),
    /// Layer lineweight changed (layer_name, dxf_enum_value)
    LayerLineweightChanged(String, i16),
    LayerSetCurrent(String),
    LayerLockToggle(String),

    // Entity selection
    EntitySelected(Vec<EntityId>),
    EntityClicked(EntityId, Point2D),
    SelectionRectangle(Point2D, Point2D),
    SelectionClear,
    SelectAllRequested,
    DeleteRequested(Vec<EntityId>),

    // Viewport operations
    ViewportPan(f32, f32),
    ViewportZoom(f32),
    ViewportReset,
    ViewportFit,

    // Command operations
    CommandExecute(String),
    CommandCancel,

    // Property changes
    PropertyChanged(EntityId, PropertyChange),

    // Undo/Redo
    UndoRequested,
    RedoRequested,

    // Snap mode
    SnapModeToggle(status_bar::SnapMode),

    // Plugin
    ShowPluginManager,

    // Web-specific events
    MouseDown {
        x: f64,
        y: f64,
        button: u32,
    },
    MouseUp {
        x: f64,
        y: f64,
        button: u32,
    },
    MouseMove {
        x: f64,
        y: f64,
    },
    KeyDown {
        key: String,
    },
    KeyUp {
        key: String,
    },
    Wheel {
        x: f64,
        y: f64,
        delta: f64,
    },
}

/// Property change types for entity modification
#[derive(Debug, Clone)]
pub enum PropertyChange {
    Position(Point2D),
    Radius(f64),
    Color(Color),
    Layer(String),
    Lineweight(Lineweight),
    StartPoint(Point2D),
    EndPoint(Point2D),
    Angle(f64),
}

#[derive(Debug, Clone)]
pub enum Tool {
    Select,
    DrawLine,
    DrawCircle,
    Move,
    Delete,
}

pub struct CadUI {
    pub main_window: MainWindow,
    pub toolbar: Toolbar,
    pub ribbon_toolbar: RibbonToolbar,
    pub quick_access_toolbar: QuickAccessToolbar,
    pub file_tabs: FileTabs,
    pub command_line: CommandLine,
    pub status_bar: StatusBar,
    pub layer_panel: LayerPanel,
    pub property_panel: PropertyPanel,
    pub file_dialog: FileDialog,
    pub collaboration_panel: CollaborationPanel,
    pub viewport_overlay: ViewportOverlay,
    pub events: Vec<UIEvent>,
    use_ribbon: bool,
    cursor_pos: Option<egui::Pos2>,
}

impl CadUI {
    pub fn new() -> Self {
        Self {
            main_window: MainWindow::new(),
            toolbar: Toolbar::new(),
            ribbon_toolbar: RibbonToolbar::new(),
            quick_access_toolbar: QuickAccessToolbar::new(),
            file_tabs: FileTabs::new(),
            command_line: CommandLine::new(),
            status_bar: StatusBar::new(),
            layer_panel: LayerPanel::new(),
            property_panel: PropertyPanel::new(),
            file_dialog: FileDialog::new(),
            collaboration_panel: CollaborationPanel::new(),
            viewport_overlay: ViewportOverlay::new(),
            events: Vec::new(),
            use_ribbon: true,
            cursor_pos: None,
        }
    }

    /// Create with ribbon interface (AutoCAD-style)
    pub fn with_ribbon() -> Self {
        let mut ui = Self::new();
        ui.use_ribbon = true;
        ui
    }

    /// Create with classic toolbar interface
    pub fn with_classic_toolbar() -> Self {
        let mut ui = Self::new();
        ui.use_ribbon = false;
        ui
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        self.events.clear();

        // Apply theme
        current_theme().apply(ctx);

        // Track cursor position
        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
            self.cursor_pos = Some(pos);
        }

        // Quick access toolbar at very top
        self.quick_access_toolbar.show(ctx, &mut self.events);

        // Show ribbon or classic toolbar
        if self.use_ribbon {
            self.ribbon_toolbar.show(ctx, &mut self.events);
        } else {
            self.main_window.show(ctx, &mut self.events);
            self.toolbar.show(ctx, &mut self.events);
        }

        // File tabs (below ribbon/toolbar)
        self.file_tabs.show(ctx, &mut self.events);

        // Side panels
        self.layer_panel.show(ctx, &mut self.events);
        self.property_panel.show(ctx, &mut self.events);

        // Bottom panels - status bar first (will be at very bottom)
        self.status_bar.show(ctx);
        self.command_line.show(ctx, &mut self.events);

        // Central panel with viewport overlay (crosshair, grid, UCS icon)
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                self.viewport_overlay.set_viewport_rect(rect);
                self.viewport_overlay.set_cursor_pos(self.cursor_pos);
                self.viewport_overlay.paint(ui.painter());
            });

        // Dialogs and side panels
        self.file_dialog.show(ctx, &mut self.events);
        self.collaboration_panel.show(ctx);
    }

    /// Show only the ribbon toolbar (for custom layouts)
    pub fn show_ribbon(&mut self, ctx: &egui::Context) {
        self.ribbon_toolbar.show(ctx, &mut self.events);
    }

    /// Show only the command line (for custom layouts)
    pub fn show_command_line(&mut self, ctx: &egui::Context) {
        self.command_line.show(ctx, &mut self.events);
    }

    /// Show only the status bar (for custom layouts)
    pub fn show_status_bar(&mut self, ctx: &egui::Context) {
        self.status_bar.show(ctx);
    }

    /// Update status bar with mouse position
    pub fn update_mouse_position(&mut self, pos: Point2D) {
        self.status_bar.set_mouse_position(pos);
    }

    /// Update status bar with file info
    pub fn update_file_info(&mut self, filename: &str, entity_count: usize) {
        self.status_bar.set_file_info(filename, entity_count);
    }

    /// Set active command
    pub fn set_active_command(&mut self, cmd: Option<&str>) {
        self.ribbon_toolbar.set_active_command(cmd);
        self.status_bar.set_active_command(cmd);
    }

    /// Record command result in command line
    pub fn record_command_result(&mut self, success: bool, message: &str) {
        self.command_line.record_result(success, message);
    }

    pub fn take_events(&mut self) -> Vec<UIEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn handle_entity_selection(&mut self, entity_id: EntityId, entity: Entity, layer: String) {
        self.property_panel.add_selection(entity_id, entity, layer);
    }

    pub fn clear_selection(&mut self) {
        self.property_panel.clear_selection();
    }

    pub fn get_selected_entities(&self) -> Vec<EntityId> {
        self.property_panel.get_selected_ids()
    }

    pub fn is_entity_selected(&self, entity_id: EntityId) -> bool {
        self.property_panel.is_entity_selected(entity_id)
    }

    /// Handle a single UI event and return any resulting commands
    pub fn handle_event(&mut self, event: UIEvent) -> Vec<hycad_commands::WebCommand> {
        use hycad_commands::*;

        match event {
            UIEvent::MouseDown { x, y, button } => {
                // Left click starts point-pick selection flow for host adapters.
                if button == 0 {
                    self.events.push(UIEvent::CommandExecute(format!(
                        "SELECT_AT_POINT:{:.6},{:.6}",
                        x, y
                    )));
                    vec![]
                } else {
                    vec![]
                }
            }
            UIEvent::MouseUp {
                x: _,
                y: _,
                button: _,
            } => {
                // Handle mouse up events
                vec![]
            }
            UIEvent::MouseMove { x: _, y: _ } => {
                // Handle mouse move events
                vec![]
            }
            UIEvent::KeyDown { key } => {
                // Handle keyboard shortcuts
                match key.as_str() {
                    "Delete" => {
                        let selected = self.get_selected_entities();
                        if !selected.is_empty() {
                            vec![WebCommand::Delete {
                                entity_ids: selected,
                            }]
                        } else {
                            vec![]
                        }
                    }
                    "Escape" => {
                        self.clear_selection();
                        vec![]
                    }
                    _ => vec![],
                }
            }
            UIEvent::DeleteRequested(entity_ids) => {
                if entity_ids.is_empty() {
                    vec![]
                } else {
                    vec![WebCommand::Delete { entity_ids }]
                }
            }
            UIEvent::SelectAllRequested => {
                self.events
                    .push(UIEvent::CommandExecute("SELECTALL".to_string()));
                vec![]
            }
            UIEvent::KeyUp { .. } => vec![],
            UIEvent::Wheel { x, y, delta } => {
                // Handle zoom
                let zoom_factor = if delta > 0.0 { 1.1 } else { 0.9 };
                vec![WebCommand::Zoom {
                    factor: zoom_factor,
                    center_x: x,
                    center_y: y,
                }]
            }
            _ => {
                // Handle other events through the existing event system
                self.events.push(event);
                vec![]
            }
        }
    }
}
