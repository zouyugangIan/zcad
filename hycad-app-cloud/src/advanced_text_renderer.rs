use hycad_core_types::{Color, Entity, Point2D, TextStyle, ViewTransform};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, FontFace, HtmlCanvasElement};

/// 高级文字渲染器 - 兼容AutoCAD文字系统
pub struct AdvancedTextRenderer {
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
    font_cache: HashMap<String, bool>,
    shx_font_cache: HashMap<String, Vec<Vec<Point2D>>>, // SHX字体缓存
}

impl AdvancedTextRenderer {
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let context = canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("Failed to get 2d context"))?
            .dyn_into::<CanvasRenderingContext2d>()?;

        // 设置高质量渲染
        context.set_text_rendering_optimization("optimizeQuality");
        context.set_font_kerning("normal");

        Ok(Self {
            canvas,
            context,
            font_cache: HashMap::new(),
            shx_font_cache: HashMap::new(),
        })
    }

    /// 渲染文字实体 - 支持AutoCAD兼容性
    pub fn render_text_entities(
        &mut self,
        entities: &[Entity],
        view_transform: &ViewTransform,
    ) -> Result<(), JsValue> {
        let viewport_width = self.canvas.width() as f64;
        let viewport_height = self.canvas.height() as f64;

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
                self.render_single_text(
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
            }
        }
        Ok(())
    }

    /// 渲染单个文字
    fn render_single_text(
        &mut self,
        position: &Point2D,
        content: &str,
        height: f64,
        rotation: f64,
        text_style: Option<&TextStyle>,
        color: &Color,
        view_transform: &ViewTransform,
        viewport_width: f64,
        viewport_height: f64,
    ) -> Result<(), JsValue> {
        // 转换坐标
        let (screen_x, screen_y) =
            view_transform.world_to_screen(*position, viewport_width, viewport_height);
        let font_size = (height * view_transform.scale).max(1.0);

        // 跳过过小的文字
        if font_size < 0.5 {
            return Ok(());
        }

        // 检查是否为SHX字体或特殊字符
        if self.is_shx_font(text_style) || self.contains_special_chars(content) {
            self.render_as_vectors(screen_x, screen_y, content, font_size, rotation, color)?;
        } else {
            self.render_as_text(
                screen_x, screen_y, content, font_size, rotation, text_style, color,
            )?;
        }

        Ok(())
    }

    /// 使用矢量方式渲染（用于SHX字体和特殊字符）
    fn render_as_vectors(
        &mut self,
        x: f64,
        y: f64,
        content: &str,
        font_size: f64,
        rotation: f64,
        color: &Color,
    ) -> Result<(), JsValue> {
        self.context.save();

        // 设置颜色
        let color_str = self.color_to_string(color);
        let color_js: JsValue = color_str.into();
        self.context.set_stroke_style(&color_js);
        self.context.set_line_width(font_size * 0.05);

        // 变换
        self.context.translate(x, y)?;
        if rotation.abs() > 0.001 {
            self.context.rotate(rotation)?;
        }

        // 渲染每个字符
        let mut char_x = 0.0;
        for ch in content.chars() {
            if let Some(strokes) = self.get_char_strokes(ch, font_size) {
                self.draw_strokes(&strokes, char_x, 0.0)?;
            }
            char_x += font_size * 0.6; // 字符间距
        }

        self.context.restore();
        Ok(())
    }

    /// 使用文本方式渲染（用于标准字体）
    fn render_as_text(
        &mut self,
        x: f64,
        y: f64,
        content: &str,
        font_size: f64,
        rotation: f64,
        text_style: Option<&TextStyle>,
        color: &Color,
    ) -> Result<(), JsValue> {
        self.context.save();

        // 设置字体
        let font_string = self.build_font_string(text_style, font_size);
        self.context.set_font(&font_string);

        // 设置颜色
        let color_str = self.color_to_string(color);
        let color_js: JsValue = color_str.into();
        self.context.set_fill_style(&color_js);

        // 变换
        self.context.translate(x, y)?;
        if rotation.abs() > 0.001 {
            self.context.rotate(rotation)?;
        }

        // 设置对齐
        if let Some(style) = text_style {
            self.apply_text_alignment(style)?;
        }

        // 渲染文字
        self.context.fill_text(content, 0.0, 0.0)?;

        self.context.restore();
        Ok(())
    }

    /// 构建字体字符串
    fn build_font_string(&self, text_style: Option<&TextStyle>, font_size: f64) -> String {
        let style = text_style.cloned().unwrap_or_default();

        let mut parts = Vec::new();

        if style.italic {
            parts.push("italic".to_string());
        }

        parts.push(style.font_weight.to_string());
        parts.push(format!("{}px", font_size.max(1.0)));

        // AutoCAD兼容字体映射
        let font_family = self.map_autocad_font(&style.font_family);
        parts.push(font_family);

        parts.join(" ")
    }

    /// AutoCAD字体映射
    fn map_autocad_font(&self, font_name: &str) -> String {
        match font_name.to_lowercase().as_str() {
            "txt" | "simplex" => "Arial, sans-serif".to_string(),
            "romans" | "roman" => "'Times New Roman', serif".to_string(),
            "italics" | "italic" => "'Times New Roman', serif".to_string(),
            "complex" => "'Arial Black', sans-serif".to_string(),
            "monotxt" => "'Courier New', monospace".to_string(),
            "simsun" | "宋体" => "'SimSun', '宋体', serif".to_string(),
            "simhei" | "黑体" => "'SimHei', '黑体', sans-serif".to_string(),
            "kaiti" | "楷体" => "'KaiTi', '楷体', serif".to_string(),
            "fangsong" | "仿宋" => "'FangSong', '仿宋', serif".to_string(),
            _ => format!("'{}', Arial, sans-serif", font_name),
        }
    }

    /// 获取字符笔画数据
    fn get_char_strokes(&mut self, ch: char, size: f64) -> Option<Vec<Vec<Point2D>>> {
        // 简化的字符笔画数据
        match ch {
            'A' | 'a' => Some(self.create_char_a(size)),
            'B' | 'b' => Some(self.create_char_b(size)),
            'C' | 'c' => Some(self.create_char_c(size)),
            '0' => Some(self.create_char_0(size)),
            '1' => Some(self.create_char_1(size)),
            '2' => Some(self.create_char_2(size)),
            _ => Some(self.create_char_default(size)),
        }
    }

    /// 创建字符A的笔画
    fn create_char_a(&self, size: f64) -> Vec<Vec<Point2D>> {
        vec![
            vec![
                Point2D::new(0.0, size),
                Point2D::new(size * 0.5, 0.0),
                Point2D::new(size, size),
            ],
            vec![
                Point2D::new(size * 0.25, size * 0.6),
                Point2D::new(size * 0.75, size * 0.6),
            ],
        ]
    }

    /// 创建字符B的笔画
    fn create_char_b(&self, size: f64) -> Vec<Vec<Point2D>> {
        vec![
            vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(0.0, size),
                Point2D::new(size * 0.6, size),
                Point2D::new(size * 0.8, size * 0.8),
                Point2D::new(size * 0.8, size * 0.6),
                Point2D::new(size * 0.6, size * 0.5),
                Point2D::new(0.0, size * 0.5),
            ],
            vec![
                Point2D::new(size * 0.6, size * 0.5),
                Point2D::new(size * 0.9, size * 0.3),
                Point2D::new(size * 0.9, size * 0.1),
                Point2D::new(size * 0.7, 0.0),
                Point2D::new(0.0, 0.0),
            ],
        ]
    }

    /// 创建字符C的笔画
    fn create_char_c(&self, size: f64) -> Vec<Vec<Point2D>> {
        vec![vec![
            Point2D::new(size, size * 0.2),
            Point2D::new(size * 0.8, 0.0),
            Point2D::new(size * 0.2, 0.0),
            Point2D::new(0.0, size * 0.2),
            Point2D::new(0.0, size * 0.8),
            Point2D::new(size * 0.2, size),
            Point2D::new(size * 0.8, size),
            Point2D::new(size, size * 0.8),
        ]]
    }

    /// 创建数字0的笔画
    fn create_char_0(&self, size: f64) -> Vec<Vec<Point2D>> {
        vec![vec![
            Point2D::new(size * 0.2, 0.0),
            Point2D::new(size * 0.8, 0.0),
            Point2D::new(size, size * 0.2),
            Point2D::new(size, size * 0.8),
            Point2D::new(size * 0.8, size),
            Point2D::new(size * 0.2, size),
            Point2D::new(0.0, size * 0.8),
            Point2D::new(0.0, size * 0.2),
            Point2D::new(size * 0.2, 0.0),
        ]]
    }

    /// 创建数字1的笔画
    fn create_char_1(&self, size: f64) -> Vec<Vec<Point2D>> {
        vec![
            vec![
                Point2D::new(size * 0.3, size * 0.2),
                Point2D::new(size * 0.5, 0.0),
                Point2D::new(size * 0.5, size),
            ],
            vec![
                Point2D::new(size * 0.2, size),
                Point2D::new(size * 0.8, size),
            ],
        ]
    }

    /// 创建数字2的笔画
    fn create_char_2(&self, size: f64) -> Vec<Vec<Point2D>> {
        vec![vec![
            Point2D::new(0.0, size * 0.2),
            Point2D::new(size * 0.2, 0.0),
            Point2D::new(size * 0.8, 0.0),
            Point2D::new(size, size * 0.2),
            Point2D::new(size, size * 0.4),
            Point2D::new(0.0, size),
            Point2D::new(size, size),
        ]]
    }

    /// 创建默认字符的笔画
    fn create_char_default(&self, size: f64) -> Vec<Vec<Point2D>> {
        vec![vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(size, 0.0),
            Point2D::new(size, size),
            Point2D::new(0.0, size),
            Point2D::new(0.0, 0.0),
        ]]
    }

    /// 绘制笔画
    fn draw_strokes(
        &self,
        strokes: &[Vec<Point2D>],
        offset_x: f64,
        offset_y: f64,
    ) -> Result<(), JsValue> {
        for stroke in strokes {
            if stroke.is_empty() {
                continue;
            }

            self.context.begin_path();
            let first = &stroke[0];
            self.context.move_to(first.x + offset_x, first.y + offset_y);

            for point in &stroke[1..] {
                self.context.line_to(point.x + offset_x, point.y + offset_y);
            }

            self.context.stroke();
        }
        Ok(())
    }

    /// 检查是否为SHX字体
    fn is_shx_font(&self, text_style: Option<&TextStyle>) -> bool {
        if let Some(style) = text_style {
            let font_name = style.font_family.to_lowercase();
            font_name.contains("shx")
                || font_name == "txt"
                || font_name == "simplex"
                || font_name == "romans"
                || font_name == "complex"
        } else {
            false
        }
    }

    /// 检查是否包含特殊字符
    fn contains_special_chars(&self, content: &str) -> bool {
        content.chars().any(|c| {
            c as u32 > 127 || // 非ASCII字符
            "°±²³µ¼½¾×÷".contains(c) // 特殊符号
        })
    }

    /// 颜色转换
    fn color_to_string(&self, color: &Color) -> String {
        match color {
            Color::Rgba(r, g, b, a) => format!("rgba({}, {}, {}, {})", r, g, b, *a as f64 / 255.0),
            Color::Rgb(r, g, b) => format!("rgb({}, {}, {})", r, g, b),
            Color::Index(idx) => {
                let (r, g, b) = Color::aci_to_rgb(*idx);
                format!("rgb({}, {}, {})", r, g, b)
            }
            _ => "rgb(255, 255, 255)".to_string(),
        }
    }

    /// 应用文字对齐
    fn apply_text_alignment(&self, style: &TextStyle) -> Result<(), JsValue> {
        let h_align = match style.alignment {
            hycad_core_types::TextAlignment::Left => "left",
            hycad_core_types::TextAlignment::Center => "center",
            hycad_core_types::TextAlignment::Right => "right",
            hycad_core_types::TextAlignment::Aligned => "left",
            hycad_core_types::TextAlignment::Middle => "center",
            hycad_core_types::TextAlignment::Fit => "left",
        };
        self.context.set_text_align(h_align);

        let v_align = match style.vertical_alignment {
            hycad_core_types::VerticalAlignment::Top => "top",
            hycad_core_types::VerticalAlignment::Middle => "middle",
            hycad_core_types::VerticalAlignment::Baseline => "alphabetic",
            hycad_core_types::VerticalAlignment::Bottom => "bottom",
        };
        self.context.set_text_baseline(v_align);

        Ok(())
    }

    /// 清除画布
    pub fn clear(&self) -> Result<(), JsValue> {
        let width = self.canvas.width() as f64;
        let height = self.canvas.height() as f64;
        self.context.clear_rect(0.0, 0.0, width, height);
        Ok(())
    }

    /// 调整画布大小
    pub fn resize(&mut self, width: u32, height: u32) {
        self.canvas.set_width(width);
        self.canvas.set_height(height);
    }
}
