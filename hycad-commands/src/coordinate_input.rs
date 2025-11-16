use crate::Point2D;
use std::f64::consts::PI;

/// Coordinate input mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinateMode {
    /// Absolute coordinates (X,Y)
    Absolute,
    /// Relative coordinates (@X,Y)
    Relative,
    /// Polar coordinates (distance<angle)
    Polar,
}

/// Ortho mode constraint
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrthoMode {
    /// No constraint
    Off,
    /// Constrain to horizontal/vertical
    On,
}

/// Polar tracking settings
#[derive(Debug, Clone)]
pub struct PolarTracking {
    /// Whether polar tracking is enabled
    pub enabled: bool,
    /// Tracking angles in degrees (e.g., [0, 45, 90, 135, 180, 225, 270, 315])
    pub angles: Vec<f64>,
    /// Snap tolerance in degrees
    pub tolerance: f64,
}

impl PolarTracking {
    /// Create new polar tracking with default angles (every 45 degrees)
    pub fn new() -> Self {
        Self {
            enabled: true,
            angles: vec![0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0],
            tolerance: 5.0,
        }
    }
    
    /// Create polar tracking with custom angle increment
    pub fn with_increment(increment: f64) -> Self {
        let mut angles = Vec::new();
        let mut angle = 0.0;
        while angle < 360.0 {
            angles.push(angle);
            angle += increment;
        }
        Self {
            enabled: true,
            angles,
            tolerance: 5.0,
        }
    }
    
    /// Find the nearest tracking angle to the given angle
    pub fn snap_angle(&self, angle_deg: f64) -> Option<f64> {
        if !self.enabled {
            return None;
        }
        
        let normalized = Self::normalize_angle(angle_deg);
        let mut closest_angle = None;
        let mut min_diff = f64::MAX;
        
        for &tracking_angle in &self.angles {
            let diff = (normalized - tracking_angle).abs();
            let diff = diff.min(360.0 - diff); // Handle wrap-around
            
            if diff < self.tolerance && diff < min_diff {
                min_diff = diff;
                closest_angle = Some(tracking_angle);
            }
        }
        
        closest_angle
    }
    
    fn normalize_angle(angle: f64) -> f64 {
        let mut a = angle % 360.0;
        if a < 0.0 {
            a += 360.0;
        }
        a
    }
}

impl Default for PolarTracking {
    fn default() -> Self {
        Self::new()
    }
}

/// Dynamic input system for on-screen coordinate display
#[derive(Debug, Clone)]
pub struct DynamicInput {
    /// Whether dynamic input is enabled
    pub enabled: bool,
    /// Current input mode
    pub mode: CoordinateMode,
    /// Base point for relative/polar input
    pub base_point: Option<Point2D>,
    /// Current input text
    pub input_text: String,
}

impl DynamicInput {
    pub fn new() -> Self {
        Self {
            enabled: true,
            mode: CoordinateMode::Absolute,
            base_point: None,
            input_text: String::new(),
        }
    }
    
    /// Set the base point for relative/polar input
    pub fn set_base_point(&mut self, point: Point2D) {
        self.base_point = Some(point);
    }
    
    /// Clear the base point
    pub fn clear_base_point(&mut self) {
        self.base_point = None;
    }
    
    /// Update input text
    pub fn set_input(&mut self, text: String) {
        self.input_text = text;
    }
    
    /// Get formatted display text for current cursor position
    pub fn get_display_text(&self, cursor: Point2D) -> String {
        if !self.enabled {
            return String::new();
        }
        
        match self.mode {
            CoordinateMode::Absolute => {
                format!("X: {:.4}, Y: {:.4}", cursor.x, cursor.y)
            }
            CoordinateMode::Relative => {
                if let Some(base) = self.base_point {
                    let dx = cursor.x - base.x;
                    let dy = cursor.y - base.y;
                    format!("@{:.4},{:.4}", dx, dy)
                } else {
                    format!("X: {:.4}, Y: {:.4}", cursor.x, cursor.y)
                }
            }
            CoordinateMode::Polar => {
                if let Some(base) = self.base_point {
                    let dx = cursor.x - base.x;
                    let dy = cursor.y - base.y;
                    let distance = (dx * dx + dy * dy).sqrt();
                    let angle = dy.atan2(dx).to_degrees();
                    format!("{:.4}<{:.2}°", distance, angle)
                } else {
                    format!("X: {:.4}, Y: {:.4}", cursor.x, cursor.y)
                }
            }
        }
    }
}

impl Default for DynamicInput {
    fn default() -> Self {
        Self::new()
    }
}

/// Coordinate input parser and processor
pub struct CoordinateInput {
    /// Ortho mode state
    pub ortho_mode: OrthoMode,
    /// Polar tracking settings
    pub polar_tracking: PolarTracking,
    /// Dynamic input system
    pub dynamic_input: DynamicInput,
}

impl CoordinateInput {
    pub fn new() -> Self {
        Self {
            ortho_mode: OrthoMode::Off,
            polar_tracking: PolarTracking::new(),
            dynamic_input: DynamicInput::new(),
        }
    }
    
    /// Parse absolute coordinate input (X,Y)
    pub fn parse_absolute(&self, input: &str) -> Result<Point2D, String> {
        let parts: Vec<&str> = input.split(',').collect();
        if parts.len() != 2 {
            return Err("Invalid absolute coordinate format. Use: X,Y".to_string());
        }
        
        let x = parts[0].trim().parse::<f64>()
            .map_err(|_| "Invalid X coordinate".to_string())?;
        let y = parts[1].trim().parse::<f64>()
            .map_err(|_| "Invalid Y coordinate".to_string())?;
        
        Ok(Point2D::new(x, y))
    }
    
    /// Parse relative coordinate input (@X,Y)
    pub fn parse_relative(&self, input: &str, base_point: Point2D) -> Result<Point2D, String> {
        let input = input.trim_start_matches('@');
        let parts: Vec<&str> = input.split(',').collect();
        if parts.len() != 2 {
            return Err("Invalid relative coordinate format. Use: @X,Y".to_string());
        }
        
        let dx = parts[0].trim().parse::<f64>()
            .map_err(|_| "Invalid X offset".to_string())?;
        let dy = parts[1].trim().parse::<f64>()
            .map_err(|_| "Invalid Y offset".to_string())?;
        
        Ok(Point2D::new(base_point.x + dx, base_point.y + dy))
    }
    
    /// Parse polar coordinate input (distance<angle)
    pub fn parse_polar(&self, input: &str, base_point: Point2D) -> Result<Point2D, String> {
        let parts: Vec<&str> = input.split('<').collect();
        if parts.len() != 2 {
            return Err("Invalid polar coordinate format. Use: distance<angle".to_string());
        }
        
        let distance = parts[0].trim().parse::<f64>()
            .map_err(|_| "Invalid distance".to_string())?;
        let angle_deg = parts[1].trim().parse::<f64>()
            .map_err(|_| "Invalid angle".to_string())?;
        
        let angle_rad = angle_deg * PI / 180.0;
        let x = base_point.x + distance * angle_rad.cos();
        let y = base_point.y + distance * angle_rad.sin();
        
        Ok(Point2D::new(x, y))
    }
    
    /// Parse any coordinate input format
    pub fn parse(&self, input: &str, base_point: Option<Point2D>) -> Result<Point2D, String> {
        let input = input.trim();
        
        if input.is_empty() {
            return Err("Empty input".to_string());
        }
        
        // Check for relative coordinate (@X,Y)
        if input.starts_with('@') {
            let base = base_point.ok_or("No base point for relative coordinate")?;
            return self.parse_relative(input, base);
        }
        
        // Check for polar coordinate (distance<angle)
        if input.contains('<') {
            let base = base_point.ok_or("No base point for polar coordinate")?;
            return self.parse_polar(input, base);
        }
        
        // Default to absolute coordinate
        self.parse_absolute(input)
    }
    
    /// Apply ortho mode constraint to a point
    pub fn apply_ortho(&self, point: Point2D, base_point: Point2D) -> Point2D {
        if self.ortho_mode == OrthoMode::Off {
            return point;
        }
        
        let dx = point.x - base_point.x;
        let dy = point.y - base_point.y;
        
        // Constrain to horizontal or vertical based on which is closer
        if dx.abs() > dy.abs() {
            // Horizontal
            Point2D::new(point.x, base_point.y)
        } else {
            // Vertical
            Point2D::new(base_point.x, point.y)
        }
    }
    
    /// Apply polar tracking to a point
    pub fn apply_polar_tracking(&self, point: Point2D, base_point: Point2D) -> Point2D {
        if !self.polar_tracking.enabled {
            return point;
        }
        
        let dx = point.x - base_point.x;
        let dy = point.y - base_point.y;
        let distance = (dx * dx + dy * dy).sqrt();
        
        if distance < 1e-10 {
            return point;
        }
        
        let angle_rad = dy.atan2(dx);
        let angle_deg = angle_rad.to_degrees();
        
        if let Some(snapped_angle) = self.polar_tracking.snap_angle(angle_deg) {
            let snapped_rad = snapped_angle * PI / 180.0;
            Point2D::new(
                base_point.x + distance * snapped_rad.cos(),
                base_point.y + distance * snapped_rad.sin(),
            )
        } else {
            point
        }
    }
    
    /// Apply all constraints (ortho and polar tracking)
    pub fn apply_constraints(&self, point: Point2D, base_point: Point2D) -> Point2D {
        // Ortho mode takes precedence over polar tracking
        if self.ortho_mode == OrthoMode::On {
            self.apply_ortho(point, base_point)
        } else {
            self.apply_polar_tracking(point, base_point)
        }
    }
    
    /// Toggle ortho mode
    pub fn toggle_ortho(&mut self) {
        self.ortho_mode = match self.ortho_mode {
            OrthoMode::Off => OrthoMode::On,
            OrthoMode::On => OrthoMode::Off,
        };
    }
    
    /// Set ortho mode
    pub fn set_ortho(&mut self, enabled: bool) {
        self.ortho_mode = if enabled {
            OrthoMode::On
        } else {
            OrthoMode::Off
        };
    }
    
    /// Check if ortho mode is enabled
    pub fn is_ortho_enabled(&self) -> bool {
        self.ortho_mode == OrthoMode::On
    }
}

impl Default for CoordinateInput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_absolute() {
        let coord_input = CoordinateInput::new();
        let result = coord_input.parse_absolute("10.5,20.3");
        assert!(result.is_ok());
        let point = result.unwrap();
        assert!((point.x - 10.5).abs() < 1e-6);
        assert!((point.y - 20.3).abs() < 1e-6);
    }

    #[test]
    fn test_parse_relative() {
        let coord_input = CoordinateInput::new();
        let base = Point2D::new(5.0, 10.0);
        let result = coord_input.parse_relative("@3,4", base);
        assert!(result.is_ok());
        let point = result.unwrap();
        assert!((point.x - 8.0).abs() < 1e-6);
        assert!((point.y - 14.0).abs() < 1e-6);
    }

    #[test]
    fn test_parse_polar() {
        let coord_input = CoordinateInput::new();
        let base = Point2D::new(0.0, 0.0);
        let result = coord_input.parse_polar("10<0", base);
        assert!(result.is_ok());
        let point = result.unwrap();
        assert!((point.x - 10.0).abs() < 1e-6);
        assert!((point.y - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_parse_polar_45_degrees() {
        let coord_input = CoordinateInput::new();
        let base = Point2D::new(0.0, 0.0);
        let result = coord_input.parse_polar("10<45", base);
        assert!(result.is_ok());
        let point = result.unwrap();
        let expected_x = 10.0 * (45.0_f64.to_radians()).cos();
        let expected_y = 10.0 * (45.0_f64.to_radians()).sin();
        assert!((point.x - expected_x).abs() < 1e-6);
        assert!((point.y - expected_y).abs() < 1e-6);
    }

    #[test]
    fn test_ortho_mode_horizontal() {
        let mut coord_input = CoordinateInput::new();
        coord_input.set_ortho(true);
        
        let base = Point2D::new(0.0, 0.0);
        let point = Point2D::new(10.0, 2.0);
        let constrained = coord_input.apply_ortho(point, base);
        
        assert!((constrained.x - 10.0).abs() < 1e-6);
        assert!((constrained.y - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_ortho_mode_vertical() {
        let mut coord_input = CoordinateInput::new();
        coord_input.set_ortho(true);
        
        let base = Point2D::new(0.0, 0.0);
        let point = Point2D::new(2.0, 10.0);
        let constrained = coord_input.apply_ortho(point, base);
        
        assert!((constrained.x - 0.0).abs() < 1e-6);
        assert!((constrained.y - 10.0).abs() < 1e-6);
    }

    #[test]
    fn test_polar_tracking() {
        let coord_input = CoordinateInput::new();
        let base = Point2D::new(0.0, 0.0);
        
        // Point close to 45 degrees should snap to 45
        let point = Point2D::new(10.0, 10.2);
        let snapped = coord_input.apply_polar_tracking(point, base);
        
        // Should be snapped to exactly 45 degrees
        let angle = (snapped.y - base.y).atan2(snapped.x - base.x).to_degrees();
        assert!((angle - 45.0).abs() < 1.0);
    }

    #[test]
    fn test_dynamic_input_display() {
        let mut dynamic_input = DynamicInput::new();
        dynamic_input.mode = CoordinateMode::Absolute;
        
        let cursor = Point2D::new(10.5, 20.3);
        let display = dynamic_input.get_display_text(cursor);
        
        assert!(display.contains("10.5"));
        assert!(display.contains("20.3"));
    }

    #[test]
    fn test_dynamic_input_relative() {
        let mut dynamic_input = DynamicInput::new();
        dynamic_input.mode = CoordinateMode::Relative;
        dynamic_input.set_base_point(Point2D::new(5.0, 10.0));
        
        let cursor = Point2D::new(8.0, 14.0);
        let display = dynamic_input.get_display_text(cursor);
        
        assert!(display.contains("@"));
        assert!(display.contains("3.0"));
        assert!(display.contains("4.0"));
    }

    #[test]
    fn test_parse_with_auto_detection() {
        let coord_input = CoordinateInput::new();
        let base = Point2D::new(5.0, 10.0);
        
        // Absolute
        let result = coord_input.parse("10,20", None);
        assert!(result.is_ok());
        
        // Relative
        let result = coord_input.parse("@3,4", Some(base));
        assert!(result.is_ok());
        
        // Polar
        let result = coord_input.parse("10<45", Some(base));
        assert!(result.is_ok());
    }
}
