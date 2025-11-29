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

        // Log view transform info
        static mut LAST_LOG_COUNT: usize = 0;
        unsafe {
            if text_count != LAST_LOG_COUNT {
                web_sys::console::log_1(
                    &format!("🔤 TextRenderer: {} text entities, viewport={}x{}, scale={:.6}, trans=({:.1},{:.1})", 
                        text_count, viewport_width, viewport_height,
                        view_transform.scale,
                        view_transform.translation.x, view_transform.translation.y
                    ).into(),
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
                // Debug first few text entities with transform info
                if rendered_count < 3 {
                    // Calculate screen position for debugging
                    let translated_x = position.x + view_transform.translation.x;
                    let translated_y = position.y + view_transform.translation.y;
                    let view_x = translated_x * view_transform.scale;
                    let view_y = translated_y * view_transform.scale;
                    let screen_x = view_x + viewport_width * 0.5;
                    let screen_y = viewport_height * 0.5 - view_y;
                    let font_size = height * view_transform.scale;
                    
                    web_sys::console::log_1(&format!(
                        "[TEXT-{}] '{}' world=({:.1},{:.1}) screen=({:.1},{:.1}) size={:.1}px scale={:.6}",
                        rendered_count, content, position.x, position.y, 
                        screen_x, screen_y, font_size, view_transform.scale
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

        // Removed verbose performance logging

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
        // ═══════════════════════════════════════════════════════════════════════════
        // CANONICAL TRANSFORM ORDER (must match line.wgsl, renderer.rs, text_renderer_gpu.rs)
        // ═══════════════════════════════════════════════════════════════════════════
        // P_clip = Projection * Rotation * (P_world + Translation)
        // 
        // Step 1: P_translated = P_world + Translation  (pan)
        // Step 2: P_rotated = Rotation * P_translated   (view rotation)
        // Step 3: P_screen = Projection(P_rotated)      (orthographic + flip Y)
        // ═══════════════════════════════════════════════════════════════════════════
        let translated_x = position.x + view_transform.translation.x as f64;
        let translated_y = position.y + view_transform.translation.y as f64;
        
        // Apply rotation if needed (around origin after translation)
        let (rotated_x, rotated_y) = if view_transform.rotation.abs() > 0.001 {
            let cos_r = (view_transform.rotation as f64).cos();
            let sin_r = (view_transform.rotation as f64).sin();
            (
                translated_x * cos_r - translated_y * sin_r,
                translated_x * sin_r + translated_y * cos_r,
            )
        } else {
            (translated_x, translated_y)
        };
        
        // Step 2: Apply orthographic projection (same as GPU renderer)
        // GPU uses: half_width_world = viewport_width / scale * 0.5
        // NDC_x = world_x / half_width_world = world_x * scale / (viewport_width * 0.5)
        // Screen_x = (NDC_x + 1) * viewport_width * 0.5 = NDC_x * viewport_width * 0.5 + viewport_width * 0.5
        // Simplifying: Screen_x = world_x * scale + viewport_width * 0.5
        let screen_x = rotated_x * view_transform.scale as f64 + viewport_width * 0.5;
        let screen_y = viewport_height * 0.5 - rotated_y * view_transform.scale as f64; // Flip Y for screen space (Canvas Y-down)
        
        // Calculate font size in screen space (world height * scale)
        let font_size = height * view_transform.scale;
        
        // Debug: Log first text position calculation
        static mut DEBUG_COUNT: u32 = 0;
        unsafe {
            if DEBUG_COUNT < 1 {
                web_sys::console::log_1(&format!(
                    "[TEXT-CALC] world=({:.1},{:.1}) trans=({:.1},{:.1}) scale={:.6} -> screen=({:.1},{:.1}) size={:.1}px",
                    position.x, position.y,
                    view_transform.translation.x, view_transform.translation.y,
                    view_transform.scale,
                    screen_x, screen_y, font_size
                ).into());
                DEBUG_COUNT += 1;
            }
        }

        // Skip rendering if text is too small or off-screen
        if font_size < 0.1 {
            return Ok(());
        }
        
        // Check if text is roughly within viewport (with generous margin)
        let margin = 1000.0; // pixels
        if screen_x < -margin || screen_x > viewport_width + margin ||
           screen_y < -margin || screen_y > viewport_height + margin {
            return Ok(());
        }
        
        // Ensure minimum readable size
        let effective_font_size = font_size.max(8.0);
        
        // CRITICAL: Canvas 2D font property must use CSS font shorthand syntax
        // Correct format: [font-style] [font-weight] font-size font-family
        // WRONG: "italic 400 12px Roboto, Arial" (quotes around family break it)
        // RIGHT: "italic 400 12px Roboto, Arial, sans-serif" (no quotes)
        
        // Use text style if provided (from DXF parsing with font mapping)
        let default_style = TextStyle::default();
        let style = text_style.unwrap_or(&default_style);
        
        // Build font string components
        let font_style_str = if style.italic { "italic " } else { "" };
        let font_weight_str = format!("{} ", style.font_weight);
        let font_size_str = format!("{}px ", effective_font_size);
        
        // CRITICAL: Use ONLY system fonts that are guaranteed to exist
        // Don't use web fonts like "Noto Sans SC" without preloading
        // Font names with spaces MUST be quoted in CSS
        let font_family_str = "\"Microsoft YaHei\", SimHei, SimSun, Arial, sans-serif";
        
        let font_string = format!("{}{}{}{}", 
            font_style_str, 
            font_weight_str, 
            font_size_str, 
            font_family_str
        );
        
        self.context.set_font(&font_string);

        // Set text color with proper conversion
        let color_str = match color {
            hycad_core_types::Color::Rgba(r, g, b, a) => {
                format!("rgba({}, {}, {}, {})", r, g, b, *a as f64 / 255.0)
            }
            hycad_core_types::Color::ByLayer => "rgba(255, 255, 255, 1.0)".to_string(),
            hycad_core_types::Color::ByBlock => "rgba(255, 255, 255, 1.0)".to_string(),
            _ => "rgba(255, 255, 255, 1.0)".to_string(),
        };
        
        // Use proper non-deprecated methods
        self.context.set_fill_style_str(&color_str);
        self.context.set_stroke_style_str(&color_str);
        self.context.set_line_width(1.0);

        // Save context state
        self.context.save();

        // Translate to text position
        self.context.translate(screen_x, screen_y)?;

        // Apply text rotation (entity rotation, not view rotation)
        // Note: Canvas rotation is in radians, positive = clockwise
        if rotation.abs() > 0.001 {
            // DXF rotation is counter-clockwise, Canvas is clockwise, so negate
            self.context.rotate(-rotation)?;
        }

        // Apply text alignment (style was already extracted above)
        let default_style = TextStyle::default();
        let style = text_style.unwrap_or(&default_style);
        self.apply_text_alignment(&style.alignment, &style.vertical_alignment)?;

        // Skip empty or whitespace-only text
        if content.trim().is_empty() {
            self.context.restore();
            return Ok(());
        }
        
        // Render the text with fill only (no stroke/outline)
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

        // Add font weight (ensure it's valid)
        let weight = if style.font_weight > 0 { style.font_weight } else { 400 };
        font_parts.push(weight.to_string());

        // Add font size (ensure minimum readable size)
        let size = font_size.max(8.0);
        font_parts.push(format!("{}px", size));

        // This method is now bypassed - font is set directly in render_text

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
