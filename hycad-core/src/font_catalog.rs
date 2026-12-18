//! Declarative, integrity-checked font bundle for the CAD renderer.
//!
//! The source of truth is `assets/fonts/CAD_Compat_2026.json`. `build.rs`
//! validates every asset and generates this registry, so adding a font no
//! longer requires editing renderer code or copying files into web public dirs.

use glyphon::{FontSystem, fontdb};
use std::sync::Arc;

#[derive(Debug, Clone, Copy)]
pub struct BundledFontAsset {
    pub family: &'static str,
    pub role: &'static str,
    pub license: &'static str,
    pub sha256: &'static str,
    pub bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/font_bundle_generated.rs"));

/// Build the single shared font system used by the renderer.
///
/// `FontSystem::new_with_fonts` scans native system fonts once and appends the
/// deterministic bundle. On WASM the system scan is a no-op, leaving the same
/// verified baseline on every browser.
pub fn create_font_system() -> FontSystem {
    FontSystem::new_with_fonts(bundled_sources())
}

/// A browser-equivalent font database for reproducible glyph coverage probes.
pub fn create_bundled_font_system() -> FontSystem {
    let mut db = fontdb::Database::new();
    for source in bundled_sources() {
        db.load_font_source(source);
    }
    db.set_sans_serif_family(hycad_core_types::CAD_LATIN_FONT_FAMILY);
    FontSystem::new_with_locale_and_db("zh-CN".into(), db)
}

fn bundled_sources() -> impl Iterator<Item = fontdb::Source> {
    BUNDLED_FONT_ASSETS.iter().map(|asset| {
        let bytes: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(asset.bytes);
        fontdb::Source::Binary(bytes)
    })
}

pub fn normalize_family_name(name: &str) -> String {
    name.chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-' && *ch != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn family_is_loaded(font_system: &FontSystem, family: &str) -> bool {
    let expected = normalize_family_name(family);
    font_system.db().faces().any(|face| {
        face.families
            .iter()
            .any(|(name, _)| normalize_family_name(name) == expected)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_bundle_has_integrity_metadata() {
        assert!(!BUNDLED_FONT_ASSETS.is_empty());
        for asset in BUNDLED_FONT_ASSETS {
            assert!(!asset.family.is_empty());
            assert!(!asset.role.is_empty());
            assert_eq!(asset.license, "OFL-1.1");
            assert!(!asset.bytes.is_empty());
            assert_eq!(asset.sha256.len(), 64);
            assert!(asset.sha256.chars().all(|ch| ch.is_ascii_hexdigit()));
        }
    }

    #[test]
    fn required_families_are_available_from_bundle() {
        let font_system = create_font_system();
        let missing = REQUIRED_FONT_FAMILIES
            .iter()
            .copied()
            .filter(|family| !family_is_loaded(&font_system, family))
            .collect::<Vec<_>>();
        assert!(missing.is_empty(), "missing required fonts: {missing:?}");
    }
}
