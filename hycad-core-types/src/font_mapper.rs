use crate::TextScript;
use std::collections::HashMap;

/// Canonical font families shipped with the CAD renderer.
///
/// Font resolution must only return these names. Returning an installed-only
/// family makes the same DXF render differently between browsers and operating
/// systems, and was the main cause of tofu boxes in SHX-heavy drawings.
pub const CAD_LATIN_FONT_FAMILY: &str = "Roboto";
pub const CAD_CJK_FONT_FAMILY: &str = "Noto Sans SC";
pub const CAD_SYMBOL_FONT_FAMILY: &str = "Noto Sans Symbols2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedFontChain {
    pub primary: String,
    pub fallbacks: Vec<String>,
    pub script_hint: Option<TextScript>,
    pub is_shx: bool,
}

/// Maps historical CAD font names to modern web fonts and fallback chains.
#[derive(Clone)]
pub struct FontMapper {
    font_map: HashMap<String, String>,
}

impl FontMapper {
    /// Create a new FontMapper with default mappings.
    pub fn new() -> Self {
        let mut font_map = HashMap::new();

        // Western fonts
        font_map.insert("txt".to_string(), CAD_LATIN_FONT_FAMILY.to_string());
        font_map.insert("romans".to_string(), CAD_LATIN_FONT_FAMILY.to_string());
        font_map.insert("simplex".to_string(), CAD_LATIN_FONT_FAMILY.to_string());
        font_map.insert("arial".to_string(), CAD_LATIN_FONT_FAMILY.to_string());
        font_map.insert("times".to_string(), CAD_LATIN_FONT_FAMILY.to_string());
        font_map.insert("courier".to_string(), CAD_LATIN_FONT_FAMILY.to_string());
        font_map.insert("helvetica".to_string(), CAD_LATIN_FONT_FAMILY.to_string());

        // Chinese fonts
        font_map.insert("宋体".to_string(), CAD_CJK_FONT_FAMILY.to_string());
        font_map.insert("黑体".to_string(), CAD_CJK_FONT_FAMILY.to_string());
        font_map.insert("楷体".to_string(), CAD_CJK_FONT_FAMILY.to_string());
        font_map.insert("仿宋".to_string(), CAD_CJK_FONT_FAMILY.to_string());
        font_map.insert("simsun".to_string(), CAD_CJK_FONT_FAMILY.to_string());
        font_map.insert("simhei".to_string(), CAD_CJK_FONT_FAMILY.to_string());

        // Japanese fonts
        font_map.insert("gothic".to_string(), CAD_CJK_FONT_FAMILY.to_string());
        font_map.insert("mincho".to_string(), CAD_CJK_FONT_FAMILY.to_string());
        font_map.insert("msmincho".to_string(), CAD_CJK_FONT_FAMILY.to_string());
        font_map.insert("msgothic".to_string(), CAD_CJK_FONT_FAMILY.to_string());

        Self { font_map }
    }

    /// Map a CAD font name to a modern primary web font.
    /// Returns `Roboto` as compatibility fallback if the font is not found.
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
        CAD_LATIN_FONT_FAMILY
    }

    /// Resolve primary font, script hint, SHX marker and fallback chain.
    pub fn resolve_font_chain(&self, cad_font: &str) -> ResolvedFontChain {
        let normalized = cad_font.trim();
        let lower = normalized.to_lowercase();
        let is_shx = Self::is_shx_font_name(&lower);
        let script_hint = Self::detect_script_hint(normalized, &lower, is_shx);
        let primary = match script_hint {
            Some(TextScript::Cjk) => CAD_CJK_FONT_FAMILY,
            Some(TextScript::Symbol) => CAD_SYMBOL_FONT_FAMILY,
            _ => self.map_font(normalized),
        }
        .to_string();

        let mut fallbacks = Self::default_fallback_chain(script_hint, is_shx);
        fallbacks.retain(|font| font != &primary);

        ResolvedFontChain {
            primary,
            fallbacks,
            script_hint,
            is_shx,
        }
    }

    fn is_shx_font_name(lower: &str) -> bool {
        lower.ends_with(".shx")
            || lower.contains("shx")
            || matches!(
                lower,
                "txt" | "simplex" | "romans" | "complex" | "iso" | "isocp"
            )
    }

    fn detect_script_hint(original: &str, lower: &str, is_shx: bool) -> Option<TextScript> {
        if original.chars().any(Self::is_cjk_char)
            || lower.contains("cjk")
            || lower.contains("han")
            || lower.contains("song")
            || lower.contains("hei")
            || lower.contains("kai")
            || lower.contains("fang")
            || lower.contains("simsun")
            || lower.contains("simhei")
            || lower.contains("hirag")
            || lower.contains("katakana")
            || lower.contains("kana")
            || lower.contains("mincho")
            || lower.contains("gothic")
            || lower.contains("hangul")
            || lower.contains("gulim")
            || lower.contains("batang")
        {
            return Some(TextScript::Cjk);
        }

        if is_shx
            && (lower.contains("hz")
                || lower.contains("gb")
                || lower.contains("china")
                || lower.contains("chinese")
                || lower.contains("hans")
                || lower.contains("hant"))
        {
            return Some(TextScript::Cjk);
        }

        if lower.contains("symbol")
            || lower.contains("wingdings")
            || lower.contains("emoji")
            || lower.contains("dingbat")
        {
            return Some(TextScript::Symbol);
        }

        if is_shx {
            return Some(TextScript::Latin);
        }

        Some(TextScript::Latin)
    }

    fn default_fallback_chain(script_hint: Option<TextScript>, is_shx: bool) -> Vec<String> {
        let mut chain = Vec::<String>::new();

        let mut push_unique = |font: &str| {
            if !chain.iter().any(|existing| existing == font) {
                chain.push(font.to_string());
            }
        };

        match script_hint {
            Some(TextScript::Cjk) => {
                push_unique(CAD_CJK_FONT_FAMILY);
                push_unique(CAD_LATIN_FONT_FAMILY);
                push_unique(CAD_SYMBOL_FONT_FAMILY);
            }
            Some(TextScript::Symbol) => {
                push_unique(CAD_SYMBOL_FONT_FAMILY);
                push_unique(CAD_CJK_FONT_FAMILY);
                push_unique(CAD_LATIN_FONT_FAMILY);
            }
            _ => {
                push_unique(CAD_LATIN_FONT_FAMILY);
                push_unique(CAD_CJK_FONT_FAMILY);
                push_unique(CAD_SYMBOL_FONT_FAMILY);
            }
        }

        // `is_shx` is retained as source metadata. Until a real SHX interpreter
        // is installed, SHX text is rendered through this same deterministic
        // OpenType chain instead of a box-producing synthetic stroke alphabet.
        let _ = is_shx;

        chain
    }

    fn is_cjk_char(ch: char) -> bool {
        matches!(ch as u32,
            0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xF900..=0xFAFF
                | 0x20000..=0x2A6DF
                | 0x2A700..=0x2B73F
                | 0x2B740..=0x2B81F
                | 0x2F800..=0x2FA1F
                | 0x3000..=0x303F
                | 0x3040..=0x309F
                | 0x30A0..=0x30FF
                | 0xAC00..=0xD7AF
                | 0xFF00..=0xFFEF)
    }

    /// Add a custom font mapping.
    pub fn add_mapping(&mut self, cad_font: String, web_font: String) {
        self.font_map.insert(cad_font, web_font);
    }

    /// Get all available primary mappings.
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

        assert_eq!(mapper.map_font("txt"), CAD_LATIN_FONT_FAMILY);
        assert_eq!(mapper.map_font("romans"), CAD_LATIN_FONT_FAMILY);
        assert_eq!(mapper.map_font("simplex"), CAD_LATIN_FONT_FAMILY);
        assert_eq!(mapper.map_font("arial"), CAD_LATIN_FONT_FAMILY);
        assert_eq!(mapper.map_font("courier"), CAD_LATIN_FONT_FAMILY);
    }

    #[test]
    fn test_chinese_font_mapping() {
        let mapper = FontMapper::new();

        assert_eq!(mapper.map_font("宋体"), CAD_CJK_FONT_FAMILY);
        assert_eq!(mapper.map_font("黑体"), CAD_CJK_FONT_FAMILY);
        assert_eq!(mapper.map_font("楷体"), CAD_CJK_FONT_FAMILY);
        assert_eq!(mapper.map_font("simsun"), CAD_CJK_FONT_FAMILY);
        assert_eq!(mapper.map_font("simhei"), CAD_CJK_FONT_FAMILY);
    }

    #[test]
    fn test_japanese_font_mapping() {
        let mapper = FontMapper::new();

        assert_eq!(mapper.map_font("gothic"), CAD_CJK_FONT_FAMILY);
        assert_eq!(mapper.map_font("mincho"), CAD_CJK_FONT_FAMILY);
        assert_eq!(mapper.map_font("msmincho"), CAD_CJK_FONT_FAMILY);
        assert_eq!(mapper.map_font("msgothic"), CAD_CJK_FONT_FAMILY);
    }

    #[test]
    fn test_fallback_font() {
        let mapper = FontMapper::new();

        // Unknown font should return Roboto for compatibility.
        assert_eq!(mapper.map_font("unknown_font"), "Roboto");
        assert_eq!(mapper.map_font(""), "Roboto");
    }

    #[test]
    fn test_case_insensitive_mapping() {
        let mapper = FontMapper::new();

        // Test case variations
        assert_eq!(mapper.map_font("TXT"), CAD_LATIN_FONT_FAMILY);
        assert_eq!(mapper.map_font("ROMANS"), CAD_LATIN_FONT_FAMILY);
        assert_eq!(mapper.map_font("Arial"), CAD_LATIN_FONT_FAMILY);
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

    #[test]
    fn test_resolve_font_chain_for_shx() {
        let mapper = FontMapper::new();
        let resolved = mapper.resolve_font_chain("simplex.shx");

        assert!(resolved.is_shx);
        assert_eq!(resolved.script_hint, Some(TextScript::Latin));
        assert_eq!(resolved.primary, CAD_LATIN_FONT_FAMILY);
        assert!(
            resolved
                .fallbacks
                .iter()
                .any(|font| font == CAD_CJK_FONT_FAMILY)
        );
        assert!(
            resolved
                .fallbacks
                .iter()
                .all(|font| matches!(font.as_str(), CAD_CJK_FONT_FAMILY | CAD_SYMBOL_FONT_FAMILY))
        );
    }

    #[test]
    fn test_resolve_font_chain_for_cjk() {
        let mapper = FontMapper::new();
        let resolved = mapper.resolve_font_chain("宋体");

        assert_eq!(resolved.script_hint, Some(TextScript::Cjk));
        assert_eq!(resolved.primary, CAD_CJK_FONT_FAMILY);
        assert!(
            resolved
                .fallbacks
                .iter()
                .any(|font| font == CAD_LATIN_FONT_FAMILY)
        );
        assert!(
            resolved
                .fallbacks
                .iter()
                .any(|font| font == CAD_SYMBOL_FONT_FAMILY)
        );
    }

    #[test]
    fn test_detect_script_hint_covers_extended_ranges() {
        let mapper = FontMapper::new();

        let ext_b = mapper.resolve_font_chain("\u{20000}text");
        let hira = mapper.resolve_font_chain("ひらがな");
        let hangul = mapper.resolve_font_chain("한글");

        assert_eq!(ext_b.script_hint, Some(TextScript::Cjk));
        assert_eq!(hira.script_hint, Some(TextScript::Cjk));
        assert_eq!(hangul.script_hint, Some(TextScript::Cjk));
    }

    #[test]
    fn test_resolve_font_chain_for_hz_shx_prefers_cjk_fallbacks() {
        let mapper = FontMapper::new();
        let resolved = mapper.resolve_font_chain("hztxt.shx");

        assert!(resolved.is_shx);
        assert_eq!(resolved.script_hint, Some(TextScript::Cjk));
        assert_eq!(resolved.primary, CAD_CJK_FONT_FAMILY);
        assert!(
            resolved
                .fallbacks
                .iter()
                .any(|font| font == CAD_LATIN_FONT_FAMILY)
        );
    }
}
