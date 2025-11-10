use hycad_core_types::{
    Entity, Point2D, TextAlignment, TextStyle, VerticalAlignment, ViewTransform,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

/// Renders text entities using Canvas 2D API
pub struct TextRenderer {
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
}

impl TextRenderer {
    /// Create a new TextRenderer with a canvas element
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let context = canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("Failed to get 2d context"))?
            .dyn_into::<CanvasRenderingContext2d>()?;

        Ok(Self { canvas, context })
    }

    /// Render all text entities from the geometry data
    pub fn render_text_entities(
        &self,
        entities: &[Entity],
        view_transform: &ViewTransform,
    ) -> Result<(), JsValue> {
        // Get viewport dimensions
        let viewport_width = self.canvas.width() as f64;
        let viewport_height = self.canvas.height() as f64;

        // Count text entities
        let text_count = entities.iter().filter(|e| matches!(e, Entity::Text { .. })).count();
        
        if text_count == 0 {
            return Ok(());
        }

        // Log only once per batch
        static mut LAST_LOG_COUNT: usize = 0;
        unsafe {
            if text_count != LAST_LOG_COUNT {
                web_sys::console::log_1(
                    &format!("TextRenderer: {} text entities found", text_count).into(),
                );
                LAST_LOG_COUNT = text_count;
            }
        }

        // Render text entities
        let mut rendered_count = 0;
        for entity in entities {
            if let Entity::Text {
                position,
                content,
                height,
                rotation,
                style,
                text_style,
                ..
            } = entity
            {
                // Debug first text entity
                if rendered_count == 0 {
                    web_sys::console::log_1(&format!(
                        "First text: '{}' at ({}, {}) height={} rotation={}",
                        content, position.x, position.y, height, rotation
                    ).into());
                }
                
                self.render_text(
                    position,
                    content,
                    *height,
                    *rotation,
                    text_style.as_ref(),
                    &style.color,
                    view_transform,
                    viewport_width,
                    viewport_height,
                )?;

                rendered_count += 1;
            }
        }

        Ok(())
    }

    /// Render a single text entity
    fn render_text(
        &self,
        position: &Point2D,
        content: &str,
        height: f64,
        rotation: f64,
        text_style: Option<&TextStyle>,
        color: &hycad_core_types::Color,
        view_transform: &ViewTransform,
        viewport_width: f64,
        viewport_height: f64,
    ) -> Result<(), JsValue> {
        // Convert world coordinates to screen coordinates
        let (screen_x, screen_y) =
            view_transform.world_to_screen(*position, viewport_width, viewport_height);

        // Calculate font size in screen space
        let font_size = height * view_transform.scale;

        // Skip rendering if text is too small (but use a lower threshold)
        if font_size < 0.5 {
            return Ok(());
        }
        
        // Ensure minimum readable size
        let font_size = font_size.max(8.0);

        // Apply text style with Chinese font support
        let default_style = TextStyle::new("Arial, 'Microsoft YaHei', 'SimHei', sans-serif".to_string());
        let style = text_style.unwrap_or(&default_style);
        self.apply_text_style(style, font_size)?;

        // Set text color - force white for visibility
        let color_str = "rgba(255, 255, 255, 1.0)";
        self.context.set_fill_style(&color_str.into());

        // Save context state
        self.context.save();

        // Translate to text position
        self.context.translate(screen_x, screen_y)?;

        // Apply rotation
        if rotation.abs() > 0.001 {
            self.context.rotate(rotation)?;
        }

        // Apply text alignment
        self.apply_text_alignment(&style.alignment, &style.vertical_alignment)?;

        // Render the text
        self.context.fill_text(content, 0.0, 0.0)?;

        // Restore context state
        self.context.restore();

        Ok(())
    }

    /// Apply text style to the canvas context
    fn apply_text_style(&self, style: &TextStyle, font_size: f64) -> Result<(), JsValue> {
        // Build font string: [italic] [weight] size family
        let mut font_parts = Vec::new();

        // Add italic if needed
        if style.italic {
            font_parts.push("italic".to_string());
        }

        // Add font weight
        font_parts.push(style.font_weight.to_string());

        // Add font size (in pixels)
        font_parts.push(format!("{}px", font_size.max(1.0)));

        // Add font family (with fallback)
        font_parts.push(format!("'{}', sans-serif", style.font_family));

        let font_string = font_parts.join(" ");
        self.context.set_font(&font_string);

        Ok(())
    }

    /// Apply text alignment settings
    fn apply_text_alignment(
        &self,
        alignment: &TextAlignment,
        vertical_alignment: &VerticalAlignment,
    ) -> Result<(), JsValue> {
        // Set horizontal alignment
        let h_align = match alignment {
            TextAlignment::Left => "left",
            TextAlignment::Center => "center",
            TextAlignment::Right => "right",
        };
        self.context.set_text_align(h_align);

        // Set vertical alignment (baseline)
        let v_align = match vertical_alignment {
            VerticalAlignment::Top => "top",
            VerticalAlignment::Middle => "middle",
            VerticalAlignment::Baseline => "alphabetic",
            VerticalAlignment::Bottom => "bottom",
        };
        self.context.set_text_baseline(v_align);

        Ok(())
    }

    /// Measure text width using Canvas measureText API
    pub fn measure_text(
        &self,
        text: &str,
        text_style: &TextStyle,
        height: f64,
    ) -> Result<f64, JsValue> {
        // Apply text style
        self.apply_text_style(text_style, height)?;

        // Measure text
        let metrics = self.context.measure_text(text)?;
        Ok(metrics.width())
    }

    /// Calculate text bounding box
    pub fn calculate_bounding_box(
        &self,
        position: &Point2D,
        text: &str,
        height: f64,
        rotation: f64,
        text_style: Option<&TextStyle>,
    ) -> Result<(Point2D, Point2D), JsValue> {
        let default_style = TextStyle::default();
        let style = text_style.unwrap_or(&default_style);

        // Measure text width
        let width = self.measure_text(text, style, height)?;

        // Calculate bounding box based on alignment
        let (x_offset, y_offset) = match (&style.alignment, &style.vertical_alignment) {
            (TextAlignment::Left, VerticalAlignment::Baseline) => (0.0, 0.0),
            (TextAlignment::Center, VerticalAlignment::Baseline) => (-width / 2.0, 0.0),
            (TextAlignment::Right, VerticalAlignment::Baseline) => (-width, 0.0),
            (TextAlignment::Left, VerticalAlignment::Top) => (0.0, height),
            (TextAlignment::Center, VerticalAlignment::Top) => (-width / 2.0, height),
            (TextAlignment::Right, VerticalAlignment::Top) => (-width, height),
            (TextAlignment::Left, VerticalAlignment::Middle) => (0.0, height / 2.0),
            (TextAlignment::Center, VerticalAlignment::Middle) => (-width / 2.0, height / 2.0),
            (TextAlignment::Right, VerticalAlignment::Middle) => (-width, height / 2.0),
            (TextAlignment::Left, VerticalAlignment::Bottom) => (0.0, -height),
            (TextAlignment::Center, VerticalAlignment::Bottom) => (-width / 2.0, -height),
            (TextAlignment::Right, VerticalAlignment::Bottom) => (-width, -height),
        };

        // Calculate corners without rotation
        let min_x = position.x + x_offset;
        let min_y = position.y + y_offset - height;
        let max_x = min_x + width;
        let max_y = min_y + height;

        // If rotated, we need to transform the corners
        if rotation.abs() > 0.001 {
            let cos_r = rotation.cos();
            let sin_r = rotation.sin();

            // Transform all four corners
            let corners = [
                (min_x, min_y),
                (max_x, min_y),
                (max_x, max_y),
                (min_x, max_y),
            ];

            let mut transformed_corners = Vec::new();
            for (x, y) in corners.iter() {
                let dx = x - position.x;
                let dy = y - position.y;
                let rotated_x = position.x + dx * cos_r - dy * sin_r;
                let rotated_y = position.y + dx * sin_r + dy * cos_r;
                transformed_corners.push((rotated_x, rotated_y));
            }

            // Find min/max of transformed corners
            let min_x = transformed_corners
                .iter()
                .map(|(x, _)| *x)
                .fold(f64::INFINITY, f64::min);
            let min_y = transformed_corners
                .iter()
                .map(|(_, y)| *y)
                .fold(f64::INFINITY, f64::min);
            let max_x = transformed_corners
                .iter()
                .map(|(x, _)| *x)
                .fold(f64::NEG_INFINITY, f64::max);
            let max_y = transformed_corners
                .iter()
                .map(|(_, y)| *y)
                .fold(f64::NEG_INFINITY, f64::max);

            Ok((Point2D::new(min_x, min_y), Point2D::new(max_x, max_y)))
        } else {
            Ok((Point2D::new(min_x, min_y), Point2D::new(max_x, max_y)))
        }
    }

    /// Clear the canvas
    pub fn clear(&self) -> Result<(), JsValue> {
        let width = self.canvas.width() as f64;
        let height = self.canvas.height() as f64;
        self.context.clear_rect(0.0, 0.0, width, height);
        Ok(())
    }

    /// Resize the canvas
    pub fn resize(&mut self, width: u32, height: u32) {
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        
        // Also update CSS size to match
        let style = self.canvas.style();
        let _ = style.set_property("width", &format!("{}px", width));
        let _ = style.set_property("height", &format!("{}px", height));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Note: These tests require a browser environment with wasm-bindgen-test
    // They won't run in standard cargo test

    #[test]
    fn test_text_alignment_offset() {
        // Test that different alignments produce different offsets
        // This is a placeholder - actual tests would need a canvas context
    }

    #[test]
    fn test_font_string_generation() {
        // Test font string formatting
        // This is a placeholder - actual tests would need a canvas context
    }
}
