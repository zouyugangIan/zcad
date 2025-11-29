use web_sys::{MouseEvent, WheelEvent};
use hycad_core_types::Point2D;

/// Double-click detection timeout in milliseconds (AutoCAD standard: 500ms)
const DOUBLE_CLICK_TIMEOUT_MS: f64 = 500.0;

/// Maximum distance between clicks to be considered a double-click (in pixels)
const DOUBLE_CLICK_DISTANCE: f64 = 5.0;

/// Handles viewport interaction events (pan, zoom, rotate)
pub struct ViewportInteraction {
    /// Is middle mouse button currently pressed
    is_panning: bool,
    
    /// Last mouse position during pan
    last_mouse_pos: Option<(f64, f64)>,
    
    /// Zoom sensitivity (how much to zoom per wheel delta)
    zoom_sensitivity: f64,
    
    /// Pan sensitivity (how much to pan per pixel)
    pan_sensitivity: f64,
    
    /// Last click time for double-click detection (timestamp in ms)
    last_click_time: f64,
    
    /// Last click position for double-click detection
    last_click_pos: Option<(f64, f64)>,
    
    /// Last click button for double-click detection
    last_click_button: Option<i16>,
}

impl ViewportInteraction {
    pub fn new() -> Self {
        Self {
            is_panning: false,
            last_mouse_pos: None,
            zoom_sensitivity: 0.001,
            pan_sensitivity: 1.0,
            last_click_time: 0.0,
            last_click_pos: None,
            last_click_button: None,
        }
    }
    
    /// Get current timestamp in milliseconds
    fn current_time_ms() -> f64 {
        #[cfg(target_arch = "wasm32")]
        {
            js_sys::Date::now()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::time::{SystemTime, UNIX_EPOCH};
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as f64)
                .unwrap_or(0.0)
        }
    }
    
    /// Check if two positions are close enough for double-click
    fn is_close_enough(pos1: (f64, f64), pos2: (f64, f64)) -> bool {
        let dx = pos1.0 - pos2.0;
        let dy = pos1.1 - pos2.1;
        (dx * dx + dy * dy).sqrt() <= DOUBLE_CLICK_DISTANCE
    }

    /// Handle mouse down event
    pub fn handle_mouse_down(&mut self, event: &MouseEvent) -> Option<InteractionEvent> {
        let button = event.button();
        let current_pos = (event.client_x() as f64, event.client_y() as f64);
        let current_time = Self::current_time_ms();
        
        // Check for double-click (left button only, like AutoCAD)
        if button == 0 {
            if let (Some(last_pos), Some(last_button)) = (self.last_click_pos, self.last_click_button) {
                let time_diff = current_time - self.last_click_time;
                
                if last_button == 0 
                    && time_diff <= DOUBLE_CLICK_TIMEOUT_MS 
                    && Self::is_close_enough(current_pos, last_pos) 
                {
                    // Reset double-click state
                    self.last_click_time = 0.0;
                    self.last_click_pos = None;
                    self.last_click_button = None;
                    
                    event.prevent_default();
                    return Some(InteractionEvent::DoubleClick {
                        position: Point2D::new(current_pos.0, current_pos.1),
                    });
                }
            }
            
            // Store this click for potential double-click detection
            self.last_click_time = current_time;
            self.last_click_pos = Some(current_pos);
            self.last_click_button = Some(button);
        }
        
        // Middle mouse button (button 1) starts panning
        if button == 1 {
            self.is_panning = true;
            self.last_mouse_pos = Some(current_pos);
            event.prevent_default();
            return Some(InteractionEvent::PanStart);
        }
        
        None
    }

    /// Handle mouse up event
    pub fn handle_mouse_up(&mut self, event: &MouseEvent) -> Option<InteractionEvent> {
        let button = event.button();
        
        // Middle mouse button released
        if button == 1 && self.is_panning {
            self.is_panning = false;
            self.last_mouse_pos = None;
            return Some(InteractionEvent::PanEnd);
        }
        
        None
    }

    /// Handle mouse move event
    pub fn handle_mouse_move(&mut self, event: &MouseEvent) -> Option<InteractionEvent> {
        if self.is_panning {
            if let Some((last_x, last_y)) = self.last_mouse_pos {
                let current_x = event.client_x() as f64;
                let current_y = event.client_y() as f64;
                
                let dx = (current_x - last_x) * self.pan_sensitivity;
                let dy = (current_y - last_y) * self.pan_sensitivity;
                
                self.last_mouse_pos = Some((current_x, current_y));
                
                return Some(InteractionEvent::Pan { dx, dy });
            }
        }
        
        None
    }

    /// Handle wheel event for zooming
    pub fn handle_wheel(&mut self, event: &WheelEvent) -> Option<InteractionEvent> {
        event.prevent_default();
        
        let delta_y = event.delta_y();
        let zoom_factor = 1.0 - (delta_y * self.zoom_sensitivity);
        
        // Get mouse position for zoom center
        let mouse_x = event.client_x() as f64;
        let mouse_y = event.client_y() as f64;
        
        Some(InteractionEvent::Zoom {
            factor: zoom_factor,
            center: Point2D::new(mouse_x, mouse_y),
        })
    }

    /// Set zoom sensitivity
    pub fn set_zoom_sensitivity(&mut self, sensitivity: f64) {
        self.zoom_sensitivity = sensitivity.clamp(0.0001, 0.01);
    }

    /// Set pan sensitivity
    pub fn set_pan_sensitivity(&mut self, sensitivity: f64) {
        self.pan_sensitivity = sensitivity.clamp(0.1, 10.0);
    }
}

/// Events generated by viewport interaction
#[derive(Debug, Clone)]
pub enum InteractionEvent {
    /// Pan started
    PanStart,
    
    /// Pan ended
    PanEnd,
    
    /// Pan by delta
    Pan { dx: f64, dy: f64 },
    
    /// Zoom by factor at center point
    Zoom { factor: f64, center: Point2D },
    
    /// Double-click event for zoom extents (like AutoCAD)
    DoubleClick { position: Point2D },
}

impl Default for ViewportInteraction {
    fn default() -> Self {
        Self::new()
    }
}
