//! Collaboration panel for real-time collaboration UI
//!
//! Displays online users, connection status, and room controls.

use egui::{Color32, RichText, Ui};
use hycad_core_types::Color;

/// Connection status for the collaboration panel
#[derive(Debug, Clone, PartialEq)]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Connected { room_id: String },
    Reconnecting { attempt: u32 },
}

/// Remote user information for display
#[derive(Debug, Clone)]
pub struct RemoteUserInfo {
    pub user_id: String,
    pub user_name: String,
    pub color: Color,
    pub is_active: bool,
}

/// Collaboration panel for displaying online users and connection status
pub struct CollaborationPanel {
    /// Current connection status
    connection_status: ConnectionStatus,
    /// List of remote users
    remote_users: Vec<RemoteUserInfo>,
    /// Room ID input for joining
    room_id_input: String,
    /// Whether the panel is expanded
    #[allow(dead_code)]
    expanded: bool,
}

impl CollaborationPanel {
    /// Create a new collaboration panel
    pub fn new() -> Self {
        Self {
            connection_status: ConnectionStatus::Disconnected,
            remote_users: Vec::new(),
            room_id_input: String::new(),
            expanded: true,
        }
    }

    /// Update connection status
    pub fn set_connection_status(&mut self, status: ConnectionStatus) {
        self.connection_status = status;
    }

    /// Update remote users list
    pub fn set_remote_users(&mut self, users: Vec<RemoteUserInfo>) {
        self.remote_users = users;
    }

    /// Add a remote user
    pub fn add_remote_user(&mut self, user: RemoteUserInfo) {
        // Remove existing user with same ID if present
        self.remote_users.retain(|u| u.user_id != user.user_id);
        self.remote_users.push(user);
    }

    /// Remove a remote user
    pub fn remove_remote_user(&mut self, user_id: &str) {
        self.remote_users.retain(|u| u.user_id != user_id);
    }

    /// Get the number of online users (including self)
    pub fn online_user_count(&self) -> usize {
        self.remote_users.len() + 1 // +1 for local user
    }

    /// Show the collaboration panel
    pub fn show(&mut self, ctx: &egui::Context) -> Option<CollaborationEvent> {
        let mut event = None;

        egui::Window::new("👥 Collaboration")
            .default_width(200.0)
            .resizable(true)
            .collapsible(true)
            .show(ctx, |ui| {
                event = self.show_content(ui);
            });

        event
    }

    /// Show panel content
    fn show_content(&mut self, ui: &mut Ui) -> Option<CollaborationEvent> {
        let mut event = None;

        // Connection status indicator
        ui.horizontal(|ui| {
            let (status_color, status_text) = match &self.connection_status {
                ConnectionStatus::Disconnected => (Color32::RED, "Disconnected"),
                ConnectionStatus::Connecting => (Color32::YELLOW, "Connecting..."),
                ConnectionStatus::Connected { .. } => (Color32::GREEN, "Connected"),
                ConnectionStatus::Reconnecting { attempt: _ } => {
                    (Color32::YELLOW, "Reconnecting...")
                }
            };

            // Status dot
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().circle_filled(rect.center(), 5.0, status_color);

            ui.label(status_text);
        });

        ui.separator();

        // Room controls
        match &self.connection_status {
            ConnectionStatus::Disconnected => {
                ui.horizontal(|ui| {
                    ui.label("Room ID:");
                    ui.text_edit_singleline(&mut self.room_id_input);
                });

                if ui.button("Join Room").clicked() && !self.room_id_input.is_empty() {
                    event = Some(CollaborationEvent::JoinRoom(self.room_id_input.clone()));
                }
            }
            ConnectionStatus::Connected { room_id } => {
                ui.horizontal(|ui| {
                    ui.label("Room:");
                    ui.label(RichText::new(room_id).strong());
                });

                if ui.button("Leave Room").clicked() {
                    event = Some(CollaborationEvent::LeaveRoom);
                }
            }
            ConnectionStatus::Connecting | ConnectionStatus::Reconnecting { .. } => {
                ui.spinner();
            }
        }

        ui.separator();

        // Online users list
        ui.heading("Online Users");
        ui.label(format!("{} users", self.online_user_count()));

        egui::ScrollArea::vertical()
            .max_height(200.0)
            .show(ui, |ui| {
                // Local user (always first)
                ui.horizontal(|ui| {
                    let color = Color32::from_rgb(100, 100, 255);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 6.0, color);
                    ui.label(RichText::new("You").strong());
                });

                // Remote users
                for user in &self.remote_users {
                    ui.horizontal(|ui| {
                        let color = color_to_egui(&user.color);
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 6.0, color);

                        let text = if user.is_active {
                            RichText::new(&user.user_name)
                        } else {
                            RichText::new(&user.user_name).weak()
                        };
                        ui.label(text);
                    });
                }
            });

        event
    }
}

impl Default for CollaborationPanel {
    fn default() -> Self {
        Self::new()
    }
}

/// Events emitted by the collaboration panel
#[derive(Debug, Clone)]
pub enum CollaborationEvent {
    JoinRoom(String),
    LeaveRoom,
}

/// Convert hycad Color to egui Color32
fn color_to_egui(color: &Color) -> Color32 {
    match color {
        Color::Rgb(r, g, b) => Color32::from_rgb(*r, *g, *b),
        Color::Rgba(r, g, b, a) => Color32::from_rgba_unmultiplied(*r, *g, *b, *a),
        Color::Index(idx) => {
            // Simple palette
            let colors = [
                Color32::RED,
                Color32::GREEN,
                Color32::BLUE,
                Color32::YELLOW,
                Color32::from_rgb(255, 0, 255), // Magenta
                Color32::from_rgb(0, 255, 255), // Cyan
            ];
            colors[(*idx as usize) % colors.len()]
        }
        Color::ByLayer | Color::ByBlock => Color32::GRAY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_panel() {
        let panel = CollaborationPanel::new();
        assert_eq!(panel.connection_status, ConnectionStatus::Disconnected);
        assert!(panel.remote_users.is_empty());
    }

    #[test]
    fn test_add_remove_user() {
        let mut panel = CollaborationPanel::new();

        let user = RemoteUserInfo {
            user_id: "user1".to_string(),
            user_name: "Alice".to_string(),
            color: Color::Rgb(255, 0, 0),
            is_active: true,
        };

        panel.add_remote_user(user);
        assert_eq!(panel.remote_users.len(), 1);
        assert_eq!(panel.online_user_count(), 2); // +1 for local user

        panel.remove_remote_user("user1");
        assert!(panel.remote_users.is_empty());
    }

    #[test]
    fn test_connection_status() {
        let mut panel = CollaborationPanel::new();

        panel.set_connection_status(ConnectionStatus::Connected {
            room_id: "room-123".to_string(),
        });

        assert!(matches!(
            panel.connection_status,
            ConnectionStatus::Connected { .. }
        ));
    }
}
