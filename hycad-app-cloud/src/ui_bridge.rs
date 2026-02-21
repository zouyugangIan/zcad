use hycad_commands::WebCommand;
use hycad_core_types::EntityId;

/// UI input events consumed by the cloud app.
#[derive(Debug, Clone)]
pub enum UIEvent {
    MouseDown { x: f64, y: f64, button: u32 },
    MouseUp { x: f64, y: f64, button: u32 },
    MouseMove { x: f64, y: f64 },
    KeyDown { key: String },
    KeyUp { key: String },
    CommandExecute(String),
}

/// Lightweight UI bridge for cloud runtime that stays independent of egui.
pub struct CloudUiBridge {
    events: Vec<UIEvent>,
}

impl CloudUiBridge {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    pub fn take_events(&mut self) -> Vec<UIEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn handle_event(
        &mut self,
        event: UIEvent,
        selected_entities: &[EntityId],
    ) -> Vec<WebCommand> {
        match event {
            UIEvent::MouseDown { x, y, button } => {
                if button == 0 {
                    self.events.push(UIEvent::CommandExecute(format!(
                        "SELECT_AT_POINT:{x:.6},{y:.6}"
                    )));
                }
                Vec::new()
            }
            UIEvent::MouseUp { x, y, button } => {
                let _ = (x, y, button);
                Vec::new()
            }
            UIEvent::MouseMove { x, y } => {
                let _ = (x, y);
                Vec::new()
            }
            UIEvent::KeyUp { key } => {
                let _ = key;
                Vec::new()
            }
            UIEvent::KeyDown { key } => {
                if key == "Delete" && !selected_entities.is_empty() {
                    vec![WebCommand::Delete {
                        entity_ids: selected_entities.to_vec(),
                    }]
                } else {
                    Vec::new()
                }
            }
            UIEvent::CommandExecute(cmd) => {
                self.events.push(UIEvent::CommandExecute(cmd));
                Vec::new()
            }
        }
    }
}
