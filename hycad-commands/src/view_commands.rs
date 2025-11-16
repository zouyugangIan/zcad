use crate::{Command, CommandError, GeometryDelta, Point2D, ViewTransform, BoundingBox};
use serde::{Deserialize, Serialize};
use std::any::Any;

/// Zoom Extents command - fits all geometry in the viewport
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoomExtentsCommand {
    bounds: BoundingBox,
    viewport_width: f64,
    viewport_height: f64,
    previous_transform: Option<ViewTransform>,
}

impl ZoomExtentsCommand {
    pub fn new(bounds: BoundingBox, viewport_width: f64, viewport_height: f64) -> Self {
        Self {
            bounds,
            viewport_width,
            viewport_height,
            previous_transform: None,
        }
    }
    
    pub fn with_previous_transform(mut self, transform: ViewTransform) -> Self {
        self.previous_transform = Some(transform);
        self
    }
}

impl Command for ZoomExtentsCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut new_transform = ViewTransform::identity();
        new_transform.fit_to_bounds(
            self.bounds.min,
            self.bounds.max,
            self.viewport_width,
            self.viewport_height,
        );
        
        Ok(GeometryDelta::view_changed(new_transform))
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(prev_transform) = &self.previous_transform {
            Ok(GeometryDelta::view_changed(prev_transform.clone()))
        } else {
            Ok(GeometryDelta::view_changed(ViewTransform::identity()))
        }
    }
    
    fn description(&self) -> String {
        "Zoom Extents".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "zoom_extents"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Zoom Window command - zooms to a rectangular region
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoomWindowCommand {
    corner1: Point2D,
    corner2: Point2D,
    viewport_width: f64,
    viewport_height: f64,
    previous_transform: Option<ViewTransform>,
}

impl ZoomWindowCommand {
    pub fn new(corner1: Point2D, corner2: Point2D, viewport_width: f64, viewport_height: f64) -> Self {
        Self {
            corner1,
            corner2,
            viewport_width,
            viewport_height,
            previous_transform: None,
        }
    }
    
    pub fn with_previous_transform(mut self, transform: ViewTransform) -> Self {
        self.previous_transform = Some(transform);
        self
    }
}

impl Command for ZoomWindowCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let min_x = self.corner1.x.min(self.corner2.x);
        let max_x = self.corner1.x.max(self.corner2.x);
        let min_y = self.corner1.y.min(self.corner2.y);
        let max_y = self.corner1.y.max(self.corner2.y);
        
        let mut new_transform = ViewTransform::identity();
        new_transform.fit_to_bounds(
            Point2D::new(min_x, min_y),
            Point2D::new(max_x, max_y),
            self.viewport_width,
            self.viewport_height,
        );
        
        Ok(GeometryDelta::view_changed(new_transform))
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(prev_transform) = &self.previous_transform {
            Ok(GeometryDelta::view_changed(prev_transform.clone()))
        } else {
            Ok(GeometryDelta::view_changed(ViewTransform::identity()))
        }
    }
    
    fn description(&self) -> String {
        "Zoom Window".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "zoom_window"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Zoom command - zooms by a specific factor at a point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoomCommand {
    factor: f64,
    center: Point2D,
    previous_transform: Option<ViewTransform>,
}

impl ZoomCommand {
    pub fn new(factor: f64, center: Point2D) -> Self {
        Self {
            factor,
            center,
            previous_transform: None,
        }
    }
    
    pub fn with_previous_transform(mut self, transform: ViewTransform) -> Self {
        self.previous_transform = Some(transform);
        self
    }
}

impl Command for ZoomCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut new_transform = self.previous_transform.clone()
            .unwrap_or_else(ViewTransform::identity);
        new_transform.zoom_at_point(self.factor, self.center);
        
        Ok(GeometryDelta::view_changed(new_transform))
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(prev_transform) = &self.previous_transform {
            Ok(GeometryDelta::view_changed(prev_transform.clone()))
        } else {
            Ok(GeometryDelta::view_changed(ViewTransform::identity()))
        }
    }
    
    fn description(&self) -> String {
        format!("Zoom {:.2}x", self.factor)
    }
    
    fn command_type(&self) -> &'static str {
        "zoom"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Pan command - translates the view
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanCommand {
    dx: f64,
    dy: f64,
    previous_transform: Option<ViewTransform>,
}

impl PanCommand {
    pub fn new(dx: f64, dy: f64) -> Self {
        Self {
            dx,
            dy,
            previous_transform: None,
        }
    }
    
    pub fn with_previous_transform(mut self, transform: ViewTransform) -> Self {
        self.previous_transform = Some(transform);
        self
    }
}

impl Command for PanCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut new_transform = self.previous_transform.clone()
            .unwrap_or_else(ViewTransform::identity);
        new_transform.translate(self.dx, self.dy);
        
        Ok(GeometryDelta::view_changed(new_transform))
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(prev_transform) = &self.previous_transform {
            Ok(GeometryDelta::view_changed(prev_transform.clone()))
        } else {
            Ok(GeometryDelta::view_changed(ViewTransform::identity()))
        }
    }
    
    fn description(&self) -> String {
        format!("Pan ({:.2}, {:.2})", self.dx, self.dy)
    }
    
    fn command_type(&self) -> &'static str {
        "pan"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// View history manager for Previous/Next navigation
#[derive(Debug, Clone)]
pub struct ViewHistory {
    history: Vec<ViewTransform>,
    current_index: usize,
    max_history: usize,
}

impl ViewHistory {
    pub fn new() -> Self {
        Self::with_max_history(20)
    }
    
    pub fn with_max_history(max_history: usize) -> Self {
        Self {
            history: vec![ViewTransform::identity()],
            current_index: 0,
            max_history,
        }
    }
    
    /// Add a new view to history
    pub fn push(&mut self, transform: ViewTransform) {
        // Remove any views after current index (when navigating back then making new view)
        self.history.truncate(self.current_index + 1);
        
        // Add new view
        self.history.push(transform);
        
        // Maintain max history size
        if self.history.len() > self.max_history {
            self.history.remove(0);
        } else {
            self.current_index += 1;
        }
    }
    
    /// Go to previous view
    pub fn previous(&mut self) -> Option<ViewTransform> {
        if self.current_index > 0 {
            self.current_index -= 1;
            Some(self.history[self.current_index].clone())
        } else {
            None
        }
    }
    
    /// Go to next view
    pub fn next(&mut self) -> Option<ViewTransform> {
        if self.current_index < self.history.len() - 1 {
            self.current_index += 1;
            Some(self.history[self.current_index].clone())
        } else {
            None
        }
    }
    
    /// Get current view
    pub fn current(&self) -> ViewTransform {
        self.history[self.current_index].clone()
    }
    
    /// Check if previous is available
    pub fn can_go_previous(&self) -> bool {
        self.current_index > 0
    }
    
    /// Check if next is available
    pub fn can_go_next(&self) -> bool {
        self.current_index < self.history.len() - 1
    }
}

impl Default for ViewHistory {
    fn default() -> Self {
        Self::new()
    }
}

/// Zoom Previous command - goes to previous view in history
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoomPreviousCommand {
    #[serde(skip)]
    view_history: Option<ViewHistory>,
}

impl ZoomPreviousCommand {
    pub fn new(view_history: ViewHistory) -> Self {
        Self {
            view_history: Some(view_history),
        }
    }
}

impl Command for ZoomPreviousCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(mut history) = self.view_history.clone() {
            if let Some(transform) = history.previous() {
                return Ok(GeometryDelta::view_changed(transform));
            }
        }
        Err(CommandError::ExecutionFailed("No previous view available".to_string()))
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(mut history) = self.view_history.clone() {
            if let Some(transform) = history.next() {
                return Ok(GeometryDelta::view_changed(transform));
            }
        }
        Err(CommandError::UndoFailed("No next view available".to_string()))
    }
    
    fn description(&self) -> String {
        "Zoom Previous".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "zoom_previous"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Zoom Next command - goes to next view in history
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoomNextCommand {
    #[serde(skip)]
    view_history: Option<ViewHistory>,
}

impl ZoomNextCommand {
    pub fn new(view_history: ViewHistory) -> Self {
        Self {
            view_history: Some(view_history),
        }
    }
}

impl Command for ZoomNextCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(mut history) = self.view_history.clone() {
            if let Some(transform) = history.next() {
                return Ok(GeometryDelta::view_changed(transform));
            }
        }
        Err(CommandError::ExecutionFailed("No next view available".to_string()))
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(mut history) = self.view_history.clone() {
            if let Some(transform) = history.previous() {
                return Ok(GeometryDelta::view_changed(transform));
            }
        }
        Err(CommandError::UndoFailed("No previous view available".to_string()))
    }
    
    fn description(&self) -> String {
        "Zoom Next".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "zoom_next"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Named view storage
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedView {
    pub name: String,
    pub transform: ViewTransform,
    pub description: Option<String>,
}

impl NamedView {
    pub fn new(name: String, transform: ViewTransform) -> Self {
        Self {
            name,
            transform,
            description: None,
        }
    }
    
    pub fn with_description(mut self, description: String) -> Self {
        self.description = Some(description);
        self
    }
}

/// Save View command - saves current view with a name
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveViewCommand {
    view: NamedView,
}

impl SaveViewCommand {
    pub fn new(name: String, transform: ViewTransform) -> Self {
        Self {
            view: NamedView::new(name, transform),
        }
    }
    
    pub fn with_description(mut self, description: String) -> Self {
        self.view = self.view.with_description(description);
        self
    }
}

impl Command for SaveViewCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // In a real implementation, this would save to a view manager
        // For now, we just return success
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would remove the saved view
        Ok(GeometryDelta::default())
    }
    
    fn description(&self) -> String {
        format!("Save View: {}", self.view.name)
    }
    
    fn command_type(&self) -> &'static str {
        "save_view"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Restore View command - restores a named view
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreViewCommand {
    view: NamedView,
    previous_transform: Option<ViewTransform>,
}

impl RestoreViewCommand {
    pub fn new(view: NamedView) -> Self {
        Self {
            view,
            previous_transform: None,
        }
    }
    
    pub fn with_previous_transform(mut self, transform: ViewTransform) -> Self {
        self.previous_transform = Some(transform);
        self
    }
}

impl Command for RestoreViewCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::view_changed(self.view.transform.clone()))
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(prev_transform) = &self.previous_transform {
            Ok(GeometryDelta::view_changed(prev_transform.clone()))
        } else {
            Ok(GeometryDelta::view_changed(ViewTransform::identity()))
        }
    }
    
    fn description(&self) -> String {
        format!("Restore View: {}", self.view.name)
    }
    
    fn command_type(&self) -> &'static str {
        "restore_view"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Pan Realtime command - interactive panning
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanRealtimeCommand {
    start_transform: ViewTransform,
    current_offset: Point2D,
}

impl PanRealtimeCommand {
    pub fn new(start_transform: ViewTransform) -> Self {
        Self {
            start_transform,
            current_offset: Point2D::origin(),
        }
    }
    
    pub fn update_offset(&mut self, dx: f64, dy: f64) {
        self.current_offset = Point2D::new(dx, dy);
    }
}

impl Command for PanRealtimeCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut new_transform = self.start_transform.clone();
        new_transform.translate(self.current_offset.x, self.current_offset.y);
        
        Ok(GeometryDelta::view_changed(new_transform))
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::view_changed(self.start_transform.clone()))
    }
    
    fn description(&self) -> String {
        "Pan Realtime".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "pan_realtime"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Zoom Realtime command - interactive zooming
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoomRealtimeCommand {
    start_transform: ViewTransform,
    current_factor: f64,
    center: Point2D,
}

impl ZoomRealtimeCommand {
    pub fn new(start_transform: ViewTransform, center: Point2D) -> Self {
        Self {
            start_transform,
            current_factor: 1.0,
            center,
        }
    }
    
    pub fn update_factor(&mut self, factor: f64) {
        self.current_factor = factor;
    }
}

impl Command for ZoomRealtimeCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut new_transform = self.start_transform.clone();
        new_transform.zoom_at_point(self.current_factor, self.center);
        
        Ok(GeometryDelta::view_changed(new_transform))
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::view_changed(self.start_transform.clone()))
    }
    
    fn description(&self) -> String {
        "Zoom Realtime".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "zoom_realtime"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}
