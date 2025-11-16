use crate::{Command, CommandError, GeometryDelta, Point2D};
use serde::{Deserialize, Serialize};
use std::any::Any;

/// Paper size enumeration for standard paper sizes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaperSize {
    A4,
    A3,
    A2,
    A1,
    A0,
    Letter,
    Legal,
    Tabloid,
    Custom { width_mm: u32, height_mm: u32 },
}

impl PaperSize {
    /// Get paper dimensions in millimeters
    pub fn dimensions_mm(&self) -> (f64, f64) {
        match self {
            PaperSize::A4 => (210.0, 297.0),
            PaperSize::A3 => (297.0, 420.0),
            PaperSize::A2 => (420.0, 594.0),
            PaperSize::A1 => (594.0, 841.0),
            PaperSize::A0 => (841.0, 1189.0),
            PaperSize::Letter => (215.9, 279.4),
            PaperSize::Legal => (215.9, 355.6),
            PaperSize::Tabloid => (279.4, 431.8),
            PaperSize::Custom { width_mm, height_mm } => (*width_mm as f64, *height_mm as f64),
        }
    }
}

/// Paper orientation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaperOrientation {
    Portrait,
    Landscape,
}

/// Plot scale type
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum PlotScale {
    /// Fit to page
    FitToPage,
    /// Custom scale (e.g., 1:100 means 1 unit on paper = 100 units in drawing)
    Custom { paper_units: f64, drawing_units: f64 },
    /// Actual size (1:1)
    ActualSize,
}

/// Plot style table type
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlotStyleTable {
    /// Color-dependent plot style table (.ctb)
    ColorDependent(String),
    /// Named plot style table (.stb)
    Named(String),
    /// No plot style table
    None,
}

/// Space type for plotting
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpaceType {
    ModelSpace,
    PaperSpace,
}

/// Viewport configuration for paper space
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Viewport {
    pub id: String,
    pub position: Point2D,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    pub center: Point2D,
    pub visible: bool,
}

impl Viewport {
    pub fn new(id: String, position: Point2D, width: f64, height: f64) -> Self {
        Self {
            id,
            position,
            width,
            height,
            scale: 1.0,
            center: Point2D::new(0.0, 0.0),
            visible: true,
        }
    }
}

/// Page setup configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageSetup {
    pub name: String,
    pub paper_size: PaperSize,
    pub orientation: PaperOrientation,
    pub plot_area: PlotArea,
    pub plot_scale: PlotScale,
    pub plot_style_table: PlotStyleTable,
    pub plot_offset: Point2D,
    pub center_plot: bool,
}

impl PageSetup {
    pub fn new(name: String) -> Self {
        Self {
            name,
            paper_size: PaperSize::A4,
            orientation: PaperOrientation::Landscape,
            plot_area: PlotArea::Extents,
            plot_scale: PlotScale::FitToPage,
            plot_style_table: PlotStyleTable::None,
            plot_offset: Point2D::new(0.0, 0.0),
            center_plot: true,
        }
    }
}

/// Plot area specification
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PlotArea {
    /// Plot everything visible
    Display,
    /// Plot all geometry extents
    Extents,
    /// Plot a specific window
    Window { min: Point2D, max: Point2D },
    /// Plot current view
    View,
}

/// Layout configuration (paper space layout)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub page_setup: PageSetup,
    pub viewports: Vec<Viewport>,
    pub active: bool,
}

impl Layout {
    pub fn new(name: String) -> Self {
        Self {
            name: name.clone(),
            page_setup: PageSetup::new(format!("{}_setup", name)),
            viewports: Vec::new(),
            active: false,
        }
    }
    
    pub fn add_viewport(&mut self, viewport: Viewport) {
        self.viewports.push(viewport);
    }
}

/// Page setup manager command
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageSetupCommand {
    pub setup: PageSetup,
    pub previous_setup: Option<PageSetup>,
}

impl PageSetupCommand {
    pub fn new(setup: PageSetup) -> Self {
        Self {
            setup,
            previous_setup: None,
        }
    }
    
    pub fn with_previous(mut self, previous: PageSetup) -> Self {
        self.previous_setup = Some(previous);
        self
    }
}

impl Command for PageSetupCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Page setup doesn't modify geometry, returns empty delta
        // The actual page setup is stored in the command for retrieval
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        if self.previous_setup.is_some() {
            Ok(GeometryDelta::default())
        } else {
            Err(CommandError::UndoNotAvailable)
        }
    }
    
    fn description(&self) -> String {
        format!("Page Setup: {}", self.setup.name)
    }
    
    fn command_type(&self) -> &'static str {
        "page_setup"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Create viewport command
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateViewportCommand {
    pub viewport: Viewport,
    pub layout_name: String,
}

impl CreateViewportCommand {
    pub fn new(viewport: Viewport, layout_name: String) -> Self {
        Self {
            viewport,
            layout_name,
        }
    }
}

impl Command for CreateViewportCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Viewport creation doesn't modify geometry directly
        // The viewport is stored in the layout configuration
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::default())
    }
    
    fn description(&self) -> String {
        format!("Create Viewport: {}", self.viewport.id)
    }
    
    fn command_type(&self) -> &'static str {
        "create_viewport"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Create layout command
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateLayoutCommand {
    pub layout: Layout,
}

impl CreateLayoutCommand {
    pub fn new(layout: Layout) -> Self {
        Self { layout }
    }
}

impl Command for CreateLayoutCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Layout creation doesn't modify geometry
        // The layout is stored in the document configuration
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::default())
    }
    
    fn description(&self) -> String {
        format!("Create Layout: {}", self.layout.name)
    }
    
    fn command_type(&self) -> &'static str {
        "create_layout"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Plot output format
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlotOutputFormat {
    PDF,
    PNG,
    SVG,
    Printer,
}

/// Plot configuration for output
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlotConfiguration {
    pub page_setup: PageSetup,
    pub output_format: PlotOutputFormat,
    pub output_path: Option<String>,
    pub quality: PlotQuality,
    pub plot_stamp: Option<PlotStamp>,
}

impl PlotConfiguration {
    pub fn new(page_setup: PageSetup, output_format: PlotOutputFormat) -> Self {
        Self {
            page_setup,
            output_format,
            output_path: None,
            quality: PlotQuality::Normal,
            plot_stamp: None,
        }
    }
    
    pub fn with_output_path(mut self, path: String) -> Self {
        self.output_path = Some(path);
        self
    }
    
    pub fn with_quality(mut self, quality: PlotQuality) -> Self {
        self.quality = quality;
        self
    }
    
    pub fn with_stamp(mut self, stamp: PlotStamp) -> Self {
        self.plot_stamp = Some(stamp);
        self
    }
}

/// Plot quality settings
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlotQuality {
    Draft,
    Normal,
    High,
    Maximum,
}

impl PlotQuality {
    pub fn dpi(&self) -> u32 {
        match self {
            PlotQuality::Draft => 150,
            PlotQuality::Normal => 300,
            PlotQuality::High => 600,
            PlotQuality::Maximum => 1200,
        }
    }
}

/// Plot stamp configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlotStamp {
    pub show_date: bool,
    pub show_time: bool,
    pub show_filename: bool,
    pub show_layout_name: bool,
    pub custom_text: Option<String>,
    pub position: StampPosition,
}

impl PlotStamp {
    pub fn new() -> Self {
        Self {
            show_date: true,
            show_time: false,
            show_filename: true,
            show_layout_name: false,
            custom_text: None,
            position: StampPosition::BottomLeft,
        }
    }
}

impl Default for PlotStamp {
    fn default() -> Self {
        Self::new()
    }
}

/// Position for plot stamp
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StampPosition {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Plot command - generates output
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlotCommand {
    pub configuration: PlotConfiguration,
    pub layout_name: Option<String>,
}

impl PlotCommand {
    pub fn new(configuration: PlotConfiguration) -> Self {
        Self {
            configuration,
            layout_name: None,
        }
    }
    
    pub fn with_layout(mut self, layout_name: String) -> Self {
        self.layout_name = Some(layout_name);
        self
    }
}

impl Command for PlotCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Plot execution triggers the actual plotting process
        // This doesn't modify geometry, so returns empty delta
        // The application layer handles the actual plot output
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Plotting cannot be undone
        Err(CommandError::UndoNotAvailable)
    }
    
    fn description(&self) -> String {
        format!("Plot to {:?}", self.configuration.output_format)
    }
    
    fn command_type(&self) -> &'static str {
        "plot"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Batch plot command - plots multiple layouts
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchPlotCommand {
    pub configurations: Vec<(String, PlotConfiguration)>, // (layout_name, config)
}

impl BatchPlotCommand {
    pub fn new() -> Self {
        Self {
            configurations: Vec::new(),
        }
    }
    
    pub fn add_plot(mut self, layout_name: String, config: PlotConfiguration) -> Self {
        self.configurations.push((layout_name, config));
        self
    }
}

impl Default for BatchPlotCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl Command for BatchPlotCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Batch plot triggers multiple plot operations
        // Doesn't modify geometry
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Err(CommandError::UndoNotAvailable)
    }
    
    fn description(&self) -> String {
        format!("Batch Plot: {} layouts", self.configurations.len())
    }
    
    fn command_type(&self) -> &'static str {
        "batch_plot"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Plot preview command
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlotPreviewCommand {
    pub configuration: PlotConfiguration,
    pub layout_name: Option<String>,
}

impl PlotPreviewCommand {
    pub fn new(configuration: PlotConfiguration) -> Self {
        Self {
            configuration,
            layout_name: None,
        }
    }
    
    pub fn with_layout(mut self, layout_name: String) -> Self {
        self.layout_name = Some(layout_name);
        self
    }
}

impl Command for PlotPreviewCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Plot preview shows a preview without modifying geometry
        Ok(GeometryDelta::default())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Err(CommandError::UndoNotAvailable)
    }
    
    fn description(&self) -> String {
        "Plot Preview".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "plot_preview"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_paper_size_dimensions() {
        let a4 = PaperSize::A4;
        assert_eq!(a4.dimensions_mm(), (210.0, 297.0));
        
        let custom = PaperSize::Custom { width_mm: 500, height_mm: 700 };
        assert_eq!(custom.dimensions_mm(), (500.0, 700.0));
    }

    #[test]
    fn test_plot_quality_dpi() {
        assert_eq!(PlotQuality::Draft.dpi(), 150);
        assert_eq!(PlotQuality::Normal.dpi(), 300);
        assert_eq!(PlotQuality::High.dpi(), 600);
        assert_eq!(PlotQuality::Maximum.dpi(), 1200);
    }

    #[test]
    fn test_page_setup_creation() {
        let setup = PageSetup::new("Test Setup".to_string());
        assert_eq!(setup.name, "Test Setup");
        assert_eq!(setup.paper_size, PaperSize::A4);
        assert_eq!(setup.orientation, PaperOrientation::Landscape);
    }

    #[test]
    fn test_viewport_creation() {
        let viewport = Viewport::new(
            "VP1".to_string(),
            Point2D::new(10.0, 10.0),
            200.0,
            150.0,
        );
        assert_eq!(viewport.id, "VP1");
        assert_eq!(viewport.width, 200.0);
        assert_eq!(viewport.height, 150.0);
        assert!(viewport.visible);
    }

    #[test]
    fn test_layout_creation() {
        let mut layout = Layout::new("Layout1".to_string());
        assert_eq!(layout.name, "Layout1");
        assert_eq!(layout.viewports.len(), 0);
        
        let viewport = Viewport::new(
            "VP1".to_string(),
            Point2D::new(0.0, 0.0),
            100.0,
            100.0,
        );
        layout.add_viewport(viewport);
        assert_eq!(layout.viewports.len(), 1);
    }

    #[test]
    fn test_plot_configuration() {
        let setup = PageSetup::new("Test".to_string());
        let config = PlotConfiguration::new(setup, PlotOutputFormat::PDF)
            .with_output_path("/tmp/output.pdf".to_string())
            .with_quality(PlotQuality::High);
        
        assert_eq!(config.output_format, PlotOutputFormat::PDF);
        assert_eq!(config.output_path, Some("/tmp/output.pdf".to_string()));
        assert_eq!(config.quality, PlotQuality::High);
    }
}
