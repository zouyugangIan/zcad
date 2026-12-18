//! Glyphon provides a simple way to render 2D text with [wgpu], [cosmic-text] and [etagere].
//!
//! [wpgu]: https://github.com/gfx-rs/wgpu
//! [cosmic-text]: https://github.com/pop-os/cosmic-text
//! [etagere]: https://github.com/nical/etagere

mod cache;
mod cad_layout;
mod custom_glyph;
mod error;
mod outline;
mod text_atlas;
mod text_render;
mod viewport;

pub use cache::Cache;
pub use cad_layout::{CadAlignment, CadBuffer, CadSpan};
pub use custom_glyph::{
    ContentType, CustomGlyph, CustomGlyphId, RasterizeCustomGlyphRequest, RasterizedCustomGlyph,
};
pub use error::{PrepareError, RenderError};
pub use outline::layout_ink_bounds;
pub use text_atlas::{ColorMode, TextAtlas};
pub use text_render::{PrepareStats, TextRenderer};
pub use viewport::Viewport;

// Re-export all top-level types from `cosmic-text` for convenience.
#[doc(no_inline)]
pub use cosmic_text::{
    self, fontdb, Action, Affinity, Attrs, AttrsList, AttrsOwned, Buffer, BufferLine, CacheKey,
    Color, Command, Cursor, Edit, Editor, Family, FamilyOwned, Font, FontSystem, LayoutCursor,
    LayoutGlyph, LayoutLine, LayoutRun, LayoutRunIter, Metrics, ShapeGlyph, ShapeLine, ShapeSpan,
    ShapeWord, Shaping, Stretch, Style, SubpixelBin, SwashCache, SwashContent, SwashImage, Weight,
    Wrap,
};

use etagere::AllocId;
use wgpu::{Device, Queue};

pub(crate) enum GpuCacheStatus {
    InAtlas {
        x: u16,
        y: u16,
        content_type: ContentType,
    },
    SkipRasterization,
}

pub(crate) struct GlyphDetails {
    width: u16,
    height: u16,
    gpu_cache: GpuCacheStatus,
    atlas_id: Option<AllocId>,
    top: i16,
    left: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlyphToRender {
    pos: [i32; 2],
    dim: [u16; 2],
    uv: [u16; 2],
    color: u32,
    content_type_with_srgb: [u16; 2],
    depth: f32,
    transform_pivot: [f32; 2],
    transform_rotation: [f32; 2],
}

/// The screen resolution to use when rendering text.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Resolution {
    /// The width of the screen in pixels.
    pub width: u32,
    /// The height of the screen in pixels.
    pub height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Params {
    screen_resolution: Resolution,
    _pad: [u32; 2],
}

/// Controls the visible area of the text. Any text outside of the visible area will be clipped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextBounds {
    /// The position of the left edge of the visible area.
    pub left: i32,
    /// The position of the top edge of the visible area.
    pub top: i32,
    /// The position of the right edge of the visible area.
    pub right: i32,
    /// The position of the bottom edge of the visible area.
    pub bottom: i32,
}

/// The default visible area doesn't clip any text.
impl Default for TextBounds {
    fn default() -> Self {
        Self {
            left: i32::MIN,
            top: i32::MIN,
            right: i32::MAX,
            bottom: i32::MAX,
        }
    }
}

/// A screen-space rotation applied to every glyph in a [`TextArea`].
///
/// `rotation` uses screen coordinates: positive values rotate clockwise because
/// the screen Y axis points down. The transform is applied after text shaping
/// and scaling, around `pivot`, so layout metrics remain reusable across view
/// changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextTransform {
    /// Rotation pivot in physical screen pixels.
    pub pivot: [f32; 2],
    /// Rotation in radians in screen-coordinate direction.
    pub rotation: f32,
}

impl TextTransform {
    /// Creates a transform around a physical-pixel pivot.
    pub fn new(pivot: [f32; 2], rotation: f32) -> Self {
        Self {
            pivot,
            rotation: if rotation.is_finite() { rotation } else { 0.0 },
        }
    }

    pub(crate) fn is_identity(self) -> bool {
        self.rotation.abs() <= 1.0e-6
    }

    pub(crate) fn rotation_components(self) -> [f32; 2] {
        let (sin, cos) = self.rotation.sin_cos();
        [cos, sin]
    }
}

impl Default for TextTransform {
    fn default() -> Self {
        Self {
            pivot: [0.0, 0.0],
            rotation: 0.0,
        }
    }
}

/// A text area containing text to be rendered along with its overflow behavior.
#[derive(Clone)]
pub struct TextArea<'a> {
    /// The buffer containing the text to be rendered.
    pub buffer: &'a CadBuffer,
    /// The left edge of the buffer.
    pub left: f32,
    /// The top edge of the buffer.
    pub top: f32,
    /// The scaling to apply to the buffer.
    pub scale: f32,
    /// The visible bounds of the text area. This is used to clip the text and doesn't have to
    /// match the `left` and `top` values.
    pub bounds: TextBounds,
    /// The default color of the text area.
    pub default_color: Color,
    /// Additional custom glyphs to render.
    pub custom_glyphs: &'a [CustomGlyph],
    /// Optional screen-space transform applied after shaping and scaling.
    pub transform: TextTransform,
}

#[cfg(test)]
mod transform_tests {
    use super::TextTransform;

    #[test]
    fn invalid_rotation_degrades_to_identity() {
        let transform = TextTransform::new([12.0, 30.0], f32::NAN);
        assert!(transform.is_identity());
        assert_eq!(transform.rotation_components(), [1.0, 0.0]);
    }

    #[test]
    fn quarter_turn_has_stable_components() {
        let transform = TextTransform::new([12.0, 30.0], std::f32::consts::FRAC_PI_2);
        let [cos, sin] = transform.rotation_components();
        assert!(cos.abs() < 1.0e-6);
        assert!((sin - 1.0).abs() < 1.0e-6);
    }
}

pub(crate) struct State<'a> {
    pub(crate) device: &'a Device,
    pub(crate) queue: &'a Queue,
}
