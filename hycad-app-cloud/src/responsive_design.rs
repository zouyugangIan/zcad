use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use web_sys::MediaQueryList;

/// Responsive design manager for different screen sizes and orientations
pub struct ResponsiveDesignManager {
    pub breakpoints: HashMap<String, u32>,
    pub current_breakpoint: String,
    pub media_queries: HashMap<String, MediaQueryList>,
    pub orientation: String,
}

impl ResponsiveDesignManager {
    pub fn new() -> Result<Self, JsValue> {
        let mut breakpoints = HashMap::new();
        breakpoints.insert("mobile".to_string(), 768);
        breakpoints.insert("tablet".to_string(), 1024);
        breakpoints.insert("desktop".to_string(), 1440);
        breakpoints.insert("large".to_string(), 1920);

        let mut manager = Self {
            breakpoints,
            current_breakpoint: "desktop".to_string(),
            media_queries: HashMap::new(),
            orientation: "landscape".to_string(),
        };

        manager.setup_media_queries()?;
        manager.detect_current_breakpoint()?;
        manager.detect_orientation()?;

        Ok(manager)
    }

    fn setup_media_queries(&mut self) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;

        // Create media queries for each breakpoint
        for (name, width) in &self.breakpoints {
            let query = if name == "mobile" {
                format!("(max-width: {}px)", width)
            } else {
                format!("(min-width: {}px)", width)
            };

            let media_query = window
                .match_media(&query)?
                .ok_or("Failed to create media query")?;

            self.media_queries.insert(name.clone(), media_query);
        }

        // Orientation queries
        let portrait_query = window
            .match_media("(orientation: portrait)")?
            .ok_or("Failed to create orientation query")?;
        let landscape_query = window
            .match_media("(orientation: landscape)")?
            .ok_or("Failed to create orientation query")?;

        self.media_queries
            .insert("portrait".to_string(), portrait_query);
        self.media_queries
            .insert("landscape".to_string(), landscape_query);

        Ok(())
    }

    fn detect_current_breakpoint(&mut self) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;
        let width = window.inner_width()?.as_f64().unwrap_or(1024.0) as u32;

        self.current_breakpoint = if width < 768 {
            "mobile".to_string()
        } else if width < 1024 {
            "tablet".to_string()
        } else if width < 1440 {
            "desktop".to_string()
        } else {
            "large".to_string()
        };

        Ok(())
    }

    fn detect_orientation(&mut self) -> Result<(), JsValue> {
        if let Some(portrait_query) = self.media_queries.get("portrait") {
            self.orientation = if portrait_query.matches() {
                "portrait".to_string()
            } else {
                "landscape".to_string()
            };
        }
        Ok(())
    }

    /// Get the current breakpoint
    pub fn get_current_breakpoint(&self) -> &str {
        &self.current_breakpoint
    }

    /// Get the current orientation
    pub fn get_orientation(&self) -> &str {
        &self.orientation
    }

    /// Check if the current screen is mobile
    pub fn is_mobile(&self) -> bool {
        self.current_breakpoint == "mobile"
    }

    /// Check if the current screen is tablet
    pub fn is_tablet(&self) -> bool {
        self.current_breakpoint == "tablet"
    }

    /// Check if the current screen is desktop or larger
    pub fn is_desktop(&self) -> bool {
        matches!(self.current_breakpoint.as_str(), "desktop" | "large")
    }

    /// Check if the screen is in portrait mode
    pub fn is_portrait(&self) -> bool {
        self.orientation == "portrait"
    }

    /// Get recommended UI layout for current screen
    pub fn get_recommended_layout(&self) -> UILayout {
        match (self.current_breakpoint.as_str(), self.orientation.as_str()) {
            ("mobile", "portrait") => UILayout::MobilePortrait,
            ("mobile", "landscape") => UILayout::MobileLandscape,
            ("tablet", "portrait") => UILayout::TabletPortrait,
            ("tablet", "landscape") => UILayout::TabletLandscape,
            ("desktop", _) => UILayout::Desktop,
            ("large", _) => UILayout::LargeDesktop,
            _ => UILayout::Desktop,
        }
    }

    /// Get canvas dimensions optimized for current screen
    pub fn get_optimal_canvas_size(&self) -> Result<(u32, u32), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;
        let width = window.inner_width()?.as_f64().unwrap_or(800.0) as u32;
        let height = window.inner_height()?.as_f64().unwrap_or(600.0) as u32;

        // Adjust for UI elements based on layout
        let layout = self.get_recommended_layout();
        let (canvas_width, canvas_height) = match layout {
            UILayout::MobilePortrait => {
                // Full width, leave space for toolbar and status
                (width, height.saturating_sub(120))
            }
            UILayout::MobileLandscape => {
                // Leave space for compact toolbar
                (width.saturating_sub(60), height.saturating_sub(80))
            }
            UILayout::TabletPortrait => {
                // Side panel layout
                (width.saturating_sub(300), height.saturating_sub(100))
            }
            UILayout::TabletLandscape | UILayout::Desktop | UILayout::LargeDesktop => {
                // Traditional desktop layout
                (width.saturating_sub(350), height.saturating_sub(120))
            }
        };

        Ok((canvas_width.max(400), canvas_height.max(300)))
    }

    /// Get UI scaling factor for current screen
    pub fn get_ui_scale_factor(&self) -> f32 {
        let window = web_sys::window().unwrap();
        let device_pixel_ratio = window.device_pixel_ratio() as f32;

        match self.current_breakpoint.as_str() {
            "mobile" => (device_pixel_ratio * 1.2).min(2.0),
            "tablet" => (device_pixel_ratio * 1.1).min(1.8),
            _ => device_pixel_ratio.min(1.5),
        }
    }

    /// Get touch-friendly sizes for UI elements
    pub fn get_touch_target_size(&self) -> u32 {
        match self.current_breakpoint.as_str() {
            "mobile" => 48, // 48px minimum for touch targets
            "tablet" => 44,
            _ => 32, // Desktop can use smaller targets
        }
    }

    /// Setup responsive event listeners
    pub fn setup_responsive_listeners(&self) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;

        // Resize listener
        let resize_callback = Closure::wrap(Box::new(move |_event: web_sys::Event| {
            // Dispatch custom resize event
            if let Some(window) = web_sys::window() {
                let custom_event = web_sys::CustomEvent::new("hycad-responsive-change").unwrap();
                let _ = window.dispatch_event(&custom_event);
            }
        }) as Box<dyn FnMut(_)>);

        window
            .add_event_listener_with_callback("resize", resize_callback.as_ref().unchecked_ref())?;
        resize_callback.forget();

        // Orientation change listener
        let orientation_callback = Closure::wrap(Box::new(move |_event: web_sys::Event| {
            // Dispatch custom orientation change event
            if let Some(window) = web_sys::window() {
                let custom_event = web_sys::CustomEvent::new("hycad-orientation-change").unwrap();
                let _ = window.dispatch_event(&custom_event);
            }
        }) as Box<dyn FnMut(_)>);

        window.add_event_listener_with_callback(
            "orientationchange",
            orientation_callback.as_ref().unchecked_ref(),
        )?;
        orientation_callback.forget();

        Ok(())
    }

    /// Apply responsive styles to the application
    pub fn apply_responsive_styles(&self) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;
        let document = window.document().ok_or("No document found")?;
        let body = document.body().ok_or("No body element")?;

        // Remove existing responsive classes
        let class_list = body.class_list();
        class_list.remove_4(
            "mobile-layout",
            "tablet-layout",
            "desktop-layout",
            "large-layout",
        )?;
        class_list.remove_2("portrait-layout", "landscape-layout")?;

        // Add current layout classes
        let layout_class = match self.current_breakpoint.as_str() {
            "mobile" => "mobile-layout",
            "tablet" => "tablet-layout",
            "desktop" => "desktop-layout",
            "large" => "large-layout",
            _ => "desktop-layout",
        };

        class_list.add_1(layout_class)?;
        class_list.add_1(&format!("{}-layout", self.orientation))?;

        // Apply touch-friendly styles for mobile
        if self.is_mobile() {
            class_list.add_1("touch-friendly")?;
        } else {
            class_list.remove_1("touch-friendly")?;
        }

        Ok(())
    }

    /// Get CSS media query string for current breakpoint
    pub fn get_media_query(&self, breakpoint: &str) -> Option<String> {
        self.breakpoints.get(breakpoint).map(|width| {
            if breakpoint == "mobile" {
                format!("(max-width: {}px)", width)
            } else {
                format!("(min-width: {}px)", width)
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum UILayout {
    MobilePortrait,
    MobileLandscape,
    TabletPortrait,
    TabletLandscape,
    Desktop,
    LargeDesktop,
}

impl UILayout {
    /// Get the toolbar configuration for this layout
    pub fn get_toolbar_config(&self) -> ToolbarConfig {
        match self {
            UILayout::MobilePortrait => ToolbarConfig {
                position: ToolbarPosition::Bottom,
                size: ToolbarSize::Compact,
                show_labels: false,
                collapsible: true,
            },
            UILayout::MobileLandscape => ToolbarConfig {
                position: ToolbarPosition::Left,
                size: ToolbarSize::Small,
                show_labels: false,
                collapsible: true,
            },
            UILayout::TabletPortrait => ToolbarConfig {
                position: ToolbarPosition::Top,
                size: ToolbarSize::Medium,
                show_labels: true,
                collapsible: false,
            },
            UILayout::TabletLandscape | UILayout::Desktop => ToolbarConfig {
                position: ToolbarPosition::Top,
                size: ToolbarSize::Large,
                show_labels: true,
                collapsible: false,
            },
            UILayout::LargeDesktop => ToolbarConfig {
                position: ToolbarPosition::Top,
                size: ToolbarSize::ExtraLarge,
                show_labels: true,
                collapsible: false,
            },
        }
    }

    /// Get the panel configuration for this layout
    pub fn get_panel_config(&self) -> PanelConfig {
        match self {
            UILayout::MobilePortrait | UILayout::MobileLandscape => PanelConfig {
                show_layer_panel: false,
                show_property_panel: false,
                panels_collapsible: true,
                panel_position: PanelPosition::Overlay,
            },
            UILayout::TabletPortrait => PanelConfig {
                show_layer_panel: true,
                show_property_panel: false,
                panels_collapsible: true,
                panel_position: PanelPosition::Bottom,
            },
            UILayout::TabletLandscape | UILayout::Desktop | UILayout::LargeDesktop => PanelConfig {
                show_layer_panel: true,
                show_property_panel: true,
                panels_collapsible: true,
                panel_position: PanelPosition::Right,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct ToolbarConfig {
    pub position: ToolbarPosition,
    pub size: ToolbarSize,
    pub show_labels: bool,
    pub collapsible: bool,
}

#[derive(Debug, Clone)]
pub enum ToolbarPosition {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone)]
pub enum ToolbarSize {
    Compact,
    Small,
    Medium,
    Large,
    ExtraLarge,
}

#[derive(Debug, Clone)]
pub struct PanelConfig {
    pub show_layer_panel: bool,
    pub show_property_panel: bool,
    pub panels_collapsible: bool,
    pub panel_position: PanelPosition,
}

#[derive(Debug, Clone)]
pub enum PanelPosition {
    Left,
    Right,
    Bottom,
    Overlay,
}
