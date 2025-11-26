use crate::Point2D;

/// Grid display mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridMode {
    /// Rectangular grid (standard)
    Rectangular,
    /// Isometric grid (for isometric drawings)
    Isometric,
}

/// Grid snap settings
#[derive(Debug, Clone)]
pub struct GridSnap {
    /// Whether grid snap is enabled
    pub enabled: bool,
    /// Snap spacing in X direction
    pub spacing_x: f64,
    /// Snap spacing in Y direction
    pub spacing_y: f64,
}

impl GridSnap {
    pub fn new(spacing: f64) -> Self {
        Self {
            enabled: false,
            spacing_x: spacing,
            spacing_y: spacing,
        }
    }
    
    pub fn with_spacing(spacing_x: f64, spacing_y: f64) -> Self {
        Self {
            enabled: false,
            spacing_x,
            spacing_y,
        }
    }
    
    /// Snap a point to the grid
    pub fn snap_point(&self, point: Point2D) -> Point2D {
        if !self.enabled {
            return point;
        }
        
        let snapped_x = (point.x / self.spacing_x).round() * self.spacing_x;
        let snapped_y = (point.y / self.spacing_y).round() * self.spacing_y;
        
        Point2D::new(snapped_x, snapped_y)
    }
    
    /// Check if a point is close to a grid point
    pub fn is_near_grid_point(&self, point: Point2D, tolerance: f64) -> bool {
        if !self.enabled {
            return false;
        }
        
        let snapped = self.snap_point(point);
        point.distance_to(&snapped) <= tolerance
    }
}

impl Default for GridSnap {
    fn default() -> Self {
        Self::new(1.0)
    }
}

/// Grid display system
#[derive(Debug, Clone)]
pub struct GridDisplay {
    /// Whether grid is visible
    pub visible: bool,
    /// Grid mode (rectangular or isometric)
    pub mode: GridMode,
    /// Grid spacing in X direction
    pub spacing_x: f64,
    /// Grid spacing in Y direction
    pub spacing_y: f64,
    /// Major grid line interval (every N lines)
    pub major_interval: u32,
    /// Grid color (RGB)
    pub color: (u8, u8, u8),
    /// Major grid line color (RGB)
    pub major_color: (u8, u8, u8),
    /// Grid line width
    pub line_width: f32,
    /// Adaptive grid (adjust spacing based on zoom)
    pub adaptive: bool,
}

impl GridDisplay {
    pub fn new(spacing: f64) -> Self {
        Self {
            visible: true,
            mode: GridMode::Rectangular,
            spacing_x: spacing,
            spacing_y: spacing,
            major_interval: 5,
            color: (128, 128, 128),
            major_color: (96, 96, 96),
            line_width: 1.0,
            adaptive: true,
        }
    }
    
    pub fn with_spacing(spacing_x: f64, spacing_y: f64) -> Self {
        Self {
            visible: true,
            mode: GridMode::Rectangular,
            spacing_x,
            spacing_y,
            major_interval: 5,
            color: (128, 128, 128),
            major_color: (96, 96, 96),
            line_width: 1.0,
            adaptive: true,
        }
    }
    
    /// Set grid mode
    pub fn set_mode(&mut self, mode: GridMode) {
        self.mode = mode;
    }
    
    /// Set grid spacing
    pub fn set_spacing(&mut self, spacing_x: f64, spacing_y: f64) {
        self.spacing_x = spacing_x.max(0.001);
        self.spacing_y = spacing_y.max(0.001);
    }
    
    /// Get adaptive spacing based on zoom level
    pub fn get_adaptive_spacing(&self, zoom: f64) -> (f64, f64) {
        if !self.adaptive {
            return (self.spacing_x, self.spacing_y);
        }
        
        // Adjust grid spacing based on zoom to maintain visual density
        let base_spacing_x = self.spacing_x;
        let base_spacing_y = self.spacing_y;
        
        // Find appropriate multiplier (1, 2, 5, 10, 20, 50, 100, etc.)
        let target_screen_spacing = 50.0; // Target pixels between grid lines
        let current_screen_spacing = base_spacing_x * zoom;
        
        let mut multiplier = 1.0;
        if current_screen_spacing < target_screen_spacing / 2.0 {
            // Grid too dense, increase spacing
            while base_spacing_x * multiplier * zoom < target_screen_spacing {
                if multiplier == 1.0 {
                    multiplier = 2.0;
                } else if multiplier == 2.0 {
                    multiplier = 5.0;
                } else {
                    multiplier *= 2.0;
                }
            }
        } else if current_screen_spacing > target_screen_spacing * 2.0 {
            // Grid too sparse, decrease spacing
            while base_spacing_x * multiplier * zoom > target_screen_spacing && multiplier > 0.1 {
                if multiplier == 1.0 {
                    multiplier = 0.5;
                } else if multiplier == 0.5 {
                    multiplier = 0.2;
                } else {
                    multiplier /= 2.0;
                }
            }
        }
        
        (base_spacing_x * multiplier, base_spacing_y * multiplier)
    }
    
    /// Generate grid lines for a given viewport
    pub fn generate_grid_lines(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        zoom: f64,
    ) -> Vec<GridLine> {
        if !self.visible {
            return vec![];
        }
        
        let (spacing_x, spacing_y) = self.get_adaptive_spacing(zoom);
        
        match self.mode {
            GridMode::Rectangular => {
                self.generate_rectangular_grid(min_x, max_x, min_y, max_y, spacing_x, spacing_y)
            }
            GridMode::Isometric => {
                self.generate_isometric_grid(min_x, max_x, min_y, max_y, spacing_x, spacing_y)
            }
        }
    }
    
    fn generate_rectangular_grid(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        spacing_x: f64,
        spacing_y: f64,
    ) -> Vec<GridLine> {
        let mut lines = Vec::new();
        
        // Vertical lines
        let start_x = (min_x / spacing_x).floor() * spacing_x;
        let mut x = start_x;
        let mut index = 0;
        while x <= max_x {
            let is_major = index % self.major_interval == 0;
            lines.push(GridLine {
                start: Point2D::new(x, min_y),
                end: Point2D::new(x, max_y),
                is_major,
            });
            x += spacing_x;
            index += 1;
        }
        
        // Horizontal lines
        let start_y = (min_y / spacing_y).floor() * spacing_y;
        let mut y = start_y;
        let mut index = 0;
        while y <= max_y {
            let is_major = index % self.major_interval == 0;
            lines.push(GridLine {
                start: Point2D::new(min_x, y),
                end: Point2D::new(max_x, y),
                is_major,
            });
            y += spacing_y;
            index += 1;
        }
        
        lines
    }
    
    fn generate_isometric_grid(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        spacing_x: f64,
        _spacing_y: f64,
    ) -> Vec<GridLine> {
        let mut lines = Vec::new();
        
        // Isometric grid has three sets of parallel lines at 30°, 90°, and 150°
        let angle1 = 30.0_f64.to_radians();
        let _angle2 = 90.0_f64.to_radians();
        let angle3 = 150.0_f64.to_radians();
        
        // For simplicity, we'll create a basic isometric grid
        // In a full implementation, this would be more sophisticated
        
        // Vertical lines (90°)
        let start_x = (min_x / spacing_x).floor() * spacing_x;
        let mut x = start_x;
        while x <= max_x {
            lines.push(GridLine {
                start: Point2D::new(x, min_y),
                end: Point2D::new(x, max_y),
                is_major: false,
            });
            x += spacing_x;
        }
        
        // Lines at 30° (right-leaning)
        let dx1 = spacing_x;
        let dy1 = spacing_x * angle1.tan();
        let mut start = Point2D::new(min_x, min_y);
        while start.x <= max_x || start.y <= max_y {
            let end = Point2D::new(
                start.x + (max_y - start.y) / angle1.tan(),
                max_y,
            );
            lines.push(GridLine {
                start,
                end,
                is_major: false,
            });
            start.x += dx1;
            start.y += dy1;
        }
        
        // Lines at 150° (left-leaning)
        let dx3 = spacing_x;
        let dy3 = spacing_x * angle3.tan().abs();
        let mut start = Point2D::new(min_x, min_y);
        while start.x <= max_x || start.y <= max_y {
            let end = Point2D::new(
                start.x + (max_y - start.y) / angle3.tan().abs(),
                max_y,
            );
            lines.push(GridLine {
                start,
                end,
                is_major: false,
            });
            start.x += dx3;
            start.y += dy3;
        }
        
        lines
    }
}

impl Default for GridDisplay {
    fn default() -> Self {
        Self::new(1.0)
    }
}

/// Represents a single grid line
#[derive(Debug, Clone)]
pub struct GridLine {
    pub start: Point2D,
    pub end: Point2D,
    pub is_major: bool,
}

/// Complete grid system combining display and snap
#[derive(Debug, Clone)]
pub struct GridSystem {
    pub display: GridDisplay,
    pub snap: GridSnap,
}

impl GridSystem {
    pub fn new(spacing: f64) -> Self {
        Self {
            display: GridDisplay::new(spacing),
            snap: GridSnap::new(spacing),
        }
    }
    
    pub fn with_spacing(spacing_x: f64, spacing_y: f64) -> Self {
        Self {
            display: GridDisplay::with_spacing(spacing_x, spacing_y),
            snap: GridSnap::with_spacing(spacing_x, spacing_y),
        }
    }
    
    /// Set grid spacing for both display and snap
    pub fn set_spacing(&mut self, spacing_x: f64, spacing_y: f64) {
        self.display.set_spacing(spacing_x, spacing_y);
        self.snap.spacing_x = spacing_x;
        self.snap.spacing_y = spacing_y;
    }
    
    /// Toggle grid visibility
    pub fn toggle_display(&mut self) {
        self.display.visible = !self.display.visible;
    }
    
    /// Toggle grid snap
    pub fn toggle_snap(&mut self) {
        self.snap.enabled = !self.snap.enabled;
    }
    
    /// Set grid mode (rectangular or isometric)
    pub fn set_mode(&mut self, mode: GridMode) {
        self.display.set_mode(mode);
        
        // Adjust snap spacing for isometric mode
        if mode == GridMode::Isometric {
            // In isometric mode, snap spacing might need adjustment
            // For now, keep it the same
        }
    }
    
    /// Snap a point to grid if snap is enabled
    pub fn snap_point(&self, point: Point2D) -> Point2D {
        self.snap.snap_point(point)
    }
    
    /// Get grid lines for rendering
    pub fn get_grid_lines(
        &self,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
        zoom: f64,
    ) -> Vec<GridLine> {
        self.display.generate_grid_lines(min_x, max_x, min_y, max_y, zoom)
    }
}

impl Default for GridSystem {
    fn default() -> Self {
        Self::new(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_snap() {
        let mut snap = GridSnap::new(1.0);
        snap.enabled = true;
        
        let point = Point2D::new(1.3, 2.7);
        let snapped = snap.snap_point(point);
        
        assert!((snapped.x - 1.0).abs() < 1e-6);
        assert!((snapped.y - 3.0).abs() < 1e-6);
    }

    #[test]
    fn test_grid_snap_disabled() {
        let snap = GridSnap::new(1.0);
        // snap.enabled is false by default
        
        let point = Point2D::new(1.3, 2.7);
        let snapped = snap.snap_point(point);
        
        assert!((snapped.x - 1.3).abs() < 1e-6);
        assert!((snapped.y - 2.7).abs() < 1e-6);
    }

    #[test]
    fn test_grid_snap_different_spacing() {
        let mut snap = GridSnap::with_spacing(0.5, 0.25);
        snap.enabled = true;
        
        let point = Point2D::new(1.3, 2.7);
        let snapped = snap.snap_point(point);
        
        assert!((snapped.x - 1.5).abs() < 1e-6);
        assert!((snapped.y - 2.75).abs() < 1e-6);
    }

    #[test]
    fn test_grid_display_creation() {
        let grid = GridDisplay::new(1.0);
        assert!(grid.visible);
        assert_eq!(grid.mode, GridMode::Rectangular);
        assert!((grid.spacing_x - 1.0).abs() < 1e-6);
        assert!((grid.spacing_y - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_grid_system() {
        let mut grid = GridSystem::new(1.0);
        
        // Test snap
        grid.snap.enabled = true;
        let point = Point2D::new(1.3, 2.7);
        let snapped = grid.snap_point(point);
        assert!((snapped.x - 1.0).abs() < 1e-6);
        assert!((snapped.y - 3.0).abs() < 1e-6);
        
        // Test toggle
        grid.toggle_snap();
        assert!(!grid.snap.enabled);
        
        grid.toggle_display();
        assert!(!grid.display.visible);
    }

    #[test]
    fn test_adaptive_spacing() {
        let grid = GridDisplay::new(1.0);
        
        // At high zoom, spacing should be positive
        let (sx, sy) = grid.get_adaptive_spacing(100.0);
        assert!(sx > 0.0);
        assert!(sy > 0.0);
        
        // At low zoom, spacing should also be positive
        let (sx, sy) = grid.get_adaptive_spacing(0.1);
        assert!(sx > 0.0);
        assert!(sy > 0.0);
        
        // Spacing at low zoom should be >= spacing at high zoom
        // (grid becomes sparser when zoomed out)
        let (sx_high, _) = grid.get_adaptive_spacing(100.0);
        let (sx_low, _) = grid.get_adaptive_spacing(0.1);
        assert!(sx_low >= sx_high);
    }

    #[test]
    fn test_rectangular_grid_generation() {
        let grid = GridDisplay::new(1.0);
        let lines = grid.generate_grid_lines(-5.0, 5.0, -5.0, 5.0, 1.0);
        
        // Should have both vertical and horizontal lines
        assert!(!lines.is_empty());
        
        // Check that we have lines in both directions
        let has_vertical = lines.iter().any(|l| (l.start.x - l.end.x).abs() < 1e-6);
        let has_horizontal = lines.iter().any(|l| (l.start.y - l.end.y).abs() < 1e-6);
        assert!(has_vertical);
        assert!(has_horizontal);
    }

    #[test]
    fn test_isometric_mode() {
        let mut grid = GridSystem::new(1.0);
        grid.set_mode(GridMode::Isometric);
        
        assert_eq!(grid.display.mode, GridMode::Isometric);
    }
}
