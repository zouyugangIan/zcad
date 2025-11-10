use std::collections::HashMap;

/// Maps legacy CAD font names to modern web fonts
#[derive(Clone)]
pub struct FontMapper {
    font_map: HashMap<String, String>,
}

impl FontMapper {
    /// Create a new FontMapper with default mappings
    pub fn new() -> Self {
        let mut font_map = HashMap::new();
        
        // Western fonts
        font_map.insert("txt".to_string(), "Roboto".to_string());
        font_map.insert("romans".to_string(), "Noto Serif".to_string());
        font_map.insert("simplex".to_string(), "Inter".to_string());
        font_map.insert("arial".to_string(), "Inter".to_string());
        font_map.insert("times".to_string(), "Noto Serif".to_string());
        font_map.insert("courier".to_string(), "Roboto Mono".to_string());
        font_map.insert("helvetica".to_string(), "Inter".to_string());
        
        // Chinese fonts
        font_map.insert("宋体".to_string(), "Noto Serif SC".to_string());
        font_map.insert("黑体".to_string(), "Noto Sans SC".to_string());
        font_map.insert("楷体".to_string(), "ZCOOL KaiTi".to_string());
        font_map.insert("仿宋".to_string(), "Noto Serif SC".to_string());
        font_map.insert("simsun".to_string(), "Noto Serif SC".to_string());
        font_map.insert("simhei".to_string(), "Noto Sans SC".to_string());
        
        // Japanese fonts
        font_map.insert("gothic".to_string(), "Noto Sans JP".to_string());
        font_map.insert("mincho".to_string(), "Noto Serif JP".to_string());
        font_map.insert("msmincho".to_string(), "Noto Serif JP".to_string());
        font_map.insert("msgothic".to_string(), "Noto Sans JP".to_string());
        
        Self { font_map }
    }
    
    /// Map a CAD font name to a modern web font
    /// Returns "Roboto" as fallback if the font is not found
    pub fn map_font(&self, cad_font: &str) -> &str {
        // Try exact match first
        if let Some(mapped) = self.font_map.get(cad_font) {
            return mapped.as_str();
        }
        
        // Try case-insensitive match
        let lowercase = cad_font.to_lowercase();
        if let Some(mapped) = self.font_map.get(&lowercase) {
            return mapped.as_str();
        }
        
        // Default fallback
        "Roboto"
    }
    
    /// Add a custom font mapping
    pub fn add_mapping(&mut self, cad_font: String, web_font: String) {
        self.font_map.insert(cad_font, web_font);
    }
    
    /// Get all available mappings
    pub fn get_mappings(&self) -> &HashMap<String, String> {
        &self.font_map
    }
}

impl Default for FontMapper {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_western_font_mapping() {
        let mapper = FontMapper::new();
        
        assert_eq!(mapper.map_font("txt"), "Roboto");
        assert_eq!(mapper.map_font("romans"), "Noto Serif");
        assert_eq!(mapper.map_font("simplex"), "Inter");
        assert_eq!(mapper.map_font("arial"), "Inter");
        assert_eq!(mapper.map_font("courier"), "Roboto Mono");
    }

    #[test]
    fn test_chinese_font_mapping() {
        let mapper = FontMapper::new();
        
        assert_eq!(mapper.map_font("宋体"), "Noto Serif SC");
        assert_eq!(mapper.map_font("黑体"), "Noto Sans SC");
        assert_eq!(mapper.map_font("楷体"), "ZCOOL KaiTi");
        assert_eq!(mapper.map_font("simsun"), "Noto Serif SC");
        assert_eq!(mapper.map_font("simhei"), "Noto Sans SC");
    }

    #[test]
    fn test_japanese_font_mapping() {
        let mapper = FontMapper::new();
        
        assert_eq!(mapper.map_font("gothic"), "Noto Sans JP");
        assert_eq!(mapper.map_font("mincho"), "Noto Serif JP");
        assert_eq!(mapper.map_font("msmincho"), "Noto Serif JP");
        assert_eq!(mapper.map_font("msgothic"), "Noto Sans JP");
    }

    #[test]
    fn test_fallback_font() {
        let mapper = FontMapper::new();
        
        // Unknown font should return Roboto
        assert_eq!(mapper.map_font("unknown_font"), "Roboto");
        assert_eq!(mapper.map_font(""), "Roboto");
    }

    #[test]
    fn test_case_insensitive_mapping() {
        let mapper = FontMapper::new();
        
        // Test case variations
        assert_eq!(mapper.map_font("TXT"), "Roboto");
        assert_eq!(mapper.map_font("ROMANS"), "Noto Serif");
        assert_eq!(mapper.map_font("Arial"), "Inter");
    }

    #[test]
    fn test_custom_mapping() {
        let mut mapper = FontMapper::new();
        
        mapper.add_mapping("custom_font".to_string(), "Custom Web Font".to_string());
        assert_eq!(mapper.map_font("custom_font"), "Custom Web Font");
    }

    #[test]
    fn test_get_mappings() {
        let mapper = FontMapper::new();
        let mappings = mapper.get_mappings();
        
        assert!(mappings.contains_key("txt"));
        assert!(mappings.contains_key("宋体"));
        assert!(mappings.contains_key("gothic"));
    }
}
