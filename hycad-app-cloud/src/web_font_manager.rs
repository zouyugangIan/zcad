use hycad_core_types::FontMapper;
use std::collections::HashSet;
use wasm_bindgen::prelude::*;
use web_sys::{Document, HtmlLinkElement};

/// Manages dynamic loading of Google Fonts for text rendering
#[derive(Clone)]
pub struct WebFontManager {
    loaded_fonts: HashSet<String>,
    font_mapper: FontMapper,
    document: Document,
}

impl WebFontManager {
    /// Create a new WebFontManager
    pub fn new() -> Result<Self, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("No window object"))?;
        let document = window
            .document()
            .ok_or_else(|| JsValue::from_str("No document object"))?;

        Ok(Self {
            loaded_fonts: HashSet::new(),
            font_mapper: FontMapper::new(),
            document,
        })
    }

    /// Load a Google Font by injecting a CSS link into the document head
    pub async fn load_font(&mut self, font_family: &str) -> Result<(), JsValue> {
        // Check if font is already loaded
        if self.is_font_loaded(font_family) {
            return Ok(());
        }

        // Generate Google Fonts URL
        let font_url = self.generate_google_fonts_url(font_family);

        // Inject link element into document head
        self.inject_font_link(&font_url)?;

        // Mark font as loaded
        self.loaded_fonts.insert(font_family.to_string());

        // Wait for font to load (simple delay, could be improved with FontFaceObserver)
        let promise = js_sys::Promise::new(&mut |resolve, _reject| {
            let window = web_sys::window().unwrap();
            window
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 100)
                .unwrap();
        });

        wasm_bindgen_futures::JsFuture::from(promise).await?;

        Ok(())
    }

    /// Check if a font is already loaded
    pub fn is_font_loaded(&self, font_family: &str) -> bool {
        self.loaded_fonts.contains(font_family)
    }

    /// Map a CAD font name to a modern web font
    pub fn map_cad_font(&self, cad_font: &str) -> &str {
        self.font_mapper.map_font(cad_font)
    }

    /// Load a font by CAD font name (with automatic mapping)
    pub async fn load_cad_font(&mut self, cad_font: &str) -> Result<(), JsValue> {
        let web_font = self.map_cad_font(cad_font).to_string();
        self.load_font(&web_font).await
    }

    /// Generate Google Fonts API URL for a font family
    fn generate_google_fonts_url(&self, font_family: &str) -> String {
        // Replace spaces with + for URL encoding
        let encoded_family = font_family.replace(' ', "+");

        // Include multiple weights for flexibility
        format!(
            "https://fonts.googleapis.com/css2?family={}:ital,wght@0,100;0,300;0,400;0,500;0,700;0,900;1,100;1,300;1,400;1,500;1,700;1,900&display=swap",
            encoded_family
        )
    }

    /// Inject a font link element into the document head
    fn inject_font_link(&self, font_url: &str) -> Result<(), JsValue> {
        let head = self
            .document
            .head()
            .ok_or_else(|| JsValue::from_str("No head element"))?;

        // Create link element
        let link: HtmlLinkElement = self
            .document
            .create_element("link")?
            .dyn_into::<HtmlLinkElement>()?;

        link.set_rel("stylesheet");
        link.set_href(font_url);

        // Append to head
        head.append_child(&link)?;

        Ok(())
    }

    /// Preload common fonts used in CAD drawings
    pub async fn preload_common_fonts(&mut self) -> Result<(), JsValue> {
        let common_fonts = vec![
            "Roboto",
            "Noto Serif",
            "Inter",
            "Noto Sans SC",
            "Noto Serif SC",
            "Noto Sans JP",
            "Noto Serif JP",
        ];

        for font in common_fonts {
            // Load fonts in parallel (fire and forget)
            let _ = self.load_font(font).await;
        }

        Ok(())
    }

    /// Get list of loaded fonts
    pub fn get_loaded_fonts(&self) -> Vec<String> {
        self.loaded_fonts.iter().cloned().collect()
    }

    /// Clear loaded fonts cache (for testing)
    pub fn clear_cache(&mut self) {
        self.loaded_fonts.clear();
    }
}

impl Default for WebFontManager {
    fn default() -> Self {
        Self::new().expect("Failed to create WebFontManager")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Note: These tests require a browser environment with wasm-bindgen-test
    // They won't run in standard cargo test

    #[test]
    fn test_generate_google_fonts_url() {
        let manager = WebFontManager::new().unwrap();
        let url = manager.generate_google_fonts_url("Roboto");
        assert!(url.contains("Roboto"));
        assert!(url.contains("fonts.googleapis.com"));
    }

    #[test]
    fn test_generate_google_fonts_url_with_spaces() {
        let manager = WebFontManager::new().unwrap();
        let url = manager.generate_google_fonts_url("Noto Sans SC");
        assert!(url.contains("Noto+Sans+SC"));
    }

    #[test]
    fn test_font_mapper_integration() {
        let manager = WebFontManager::new().unwrap();
        assert_eq!(manager.map_cad_font("txt"), "Roboto");
        assert_eq!(manager.map_cad_font("宋体"), "Noto Serif SC");
        assert_eq!(manager.map_cad_font("gothic"), "Noto Sans JP");
    }

    #[test]
    fn test_is_font_loaded() {
        let mut manager = WebFontManager::new().unwrap();
        assert!(!manager.is_font_loaded("Roboto"));

        manager.loaded_fonts.insert("Roboto".to_string());
        assert!(manager.is_font_loaded("Roboto"));
    }

    #[test]
    fn test_clear_cache() {
        let mut manager = WebFontManager::new().unwrap();
        manager.loaded_fonts.insert("Roboto".to_string());
        assert_eq!(manager.get_loaded_fonts().len(), 1);

        manager.clear_cache();
        assert_eq!(manager.get_loaded_fonts().len(), 0);
    }
}
