use crate::{
    cad_layout::GlyphTransform, CadBuffer, FontSystem, SubpixelBin, SwashCache, SwashImage,
};
use lyon_tessellation::{
    geometry_builder::{BuffersBuilder, VertexBuffers},
    math::point,
    path::Path,
    FillOptions, FillTessellator, FillVertex,
};

const OUTLINE_SIZE: f32 = 64.0;

fn outline_key(mut key: cosmic_text::CacheKey) -> cosmic_text::CacheKey {
    key.font_size_bits = OUTLINE_SIZE.to_bits();
    key.flags
        .insert(cosmic_text::CacheKeyFlags::DISABLE_HINTING);
    key.x_bin = SubpixelBin::Zero;
    key.y_bin = SubpixelBin::Zero;
    key
}

fn outline_commands<'a>(
    cache: &'a mut SwashCache,
    fonts: &mut FontSystem,
    key: cosmic_text::CacheKey,
) -> Option<&'a [cosmic_text::Command]> {
    if cache.outline_command_cache.len() >= 4096 && !cache.outline_command_cache.contains_key(&key)
    {
        cache.outline_command_cache.clear();
    }
    cache.get_outline_commands(fonts, key)
}

// Rasterize the transformed vector path, not a stretched low-resolution bitmap.
// Reuse the same unhinted, weight-aware outline as measurement and tessellation.
pub(crate) fn rasterize(
    cache: &mut SwashCache,
    fonts: &mut FontSystem,
    key: cosmic_text::CacheKey,
    transform: GlyphTransform,
) -> Option<SwashImage> {
    if transform.width() == 1.0 && transform.shear() == 0.0 {
        return cache.get_image_uncached(fonts, key);
    }
    let scale = f32::from_bits(key.font_size_bits) / OUTLINE_SIZE;
    let offset = zeno::Vector::new(key.x_bin.as_float(), key.y_bin.as_float());
    let Some(commands) = outline_commands(cache, fonts, outline_key(key)) else {
        // Bitmap-only faces have no vector outline.
        return cache.get_image_uncached(fonts, key);
    };
    if commands.is_empty() {
        return None;
    }
    let matrix = zeno::Transform::new(
        scale * transform.width(),
        0.0,
        scale * transform.shear(),
        scale,
        0.0,
        0.0,
    );
    let mut mask = zeno::Mask::new(commands);
    mask.origin(zeno::Origin::BottomLeft)
        .transform(Some(matrix))
        .offset(offset)
        .render_offset(offset);
    let mut image = SwashImage::default();
    mask.inspect(|format, w, h| image.data.resize(format.buffer_size(w, h), 0));
    image.placement = mask.render_into(&mut image.data, None);
    Some(image)
}

/// Ink bounds in layout coordinates from the resolved outlines. An unknown
/// bound delegates visibility to the individual raster's actual dimensions.
pub fn layout_ink_bounds(
    buffer: &CadBuffer,
    fonts: &mut FontSystem,
    cache: &mut SwashCache,
) -> Option<[f32; 4]> {
    use cosmic_text::Command;
    let mut bounds = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            if run
                .text
                .get(glyph.start..glyph.end)
                .is_some_and(|s| s.chars().all(char::is_whitespace))
            {
                continue;
            }
            let physical = glyph.physical((0.0, 0.0), 1.0);
            let font = fonts.get_font(glyph.font_id, glyph.font_weight)?;
            let face = font.as_swash();
            if [*b"COLR", *b"CBDT", *b"EBDT", *b"sbix", *b"SVG "]
                .into_iter()
                .any(|tag| face.table(u32::from_be_bytes(tag)).is_some())
            {
                return None;
            }
            let key = outline_key(physical.cache_key);
            let commands = outline_commands(cache, fonts, key)?;
            let transform = buffer.transform(glyph.metadata);
            let x = glyph.x + glyph.x_offset * glyph.font_size;
            let y = run.line_y + glyph.y - glyph.y_offset * glyph.font_size;
            let scale = glyph.font_size / OUTLINE_SIZE;
            let mut add = |px: f32, py: f32| {
                let px = x + transform.x(px, py) * scale;
                let py = y - py * scale;
                bounds[0] = bounds[0].min(px);
                bounds[1] = bounds[1].min(py);
                bounds[2] = bounds[2].max(px);
                bounds[3] = bounds[3].max(py);
            };
            for command in commands {
                match *command {
                    Command::MoveTo(p) | Command::LineTo(p) => add(p.x, p.y),
                    Command::QuadTo(a, p) => {
                        add(a.x, a.y);
                        add(p.x, p.y);
                    }
                    Command::CurveTo(a, b, p) => {
                        add(a.x, a.y);
                        add(b.x, b.y);
                        add(p.x, p.y);
                    }
                    Command::Close => {}
                }
            }
        }
    }
    bounds.iter().all(|v| v.is_finite()).then_some(bounds)
}

pub(crate) struct OutlineGlyph {
    path: Path,
    pub(crate) bounds: [f32; 4],
    pub(crate) scale: f32,
}

impl OutlineGlyph {
    pub(crate) fn load(
        cache: &mut SwashCache,
        fonts: &mut FontSystem,
        mut key: cosmic_text::CacheKey,
        transform: GlyphTransform,
    ) -> Option<Self> {
        let scale = f32::from_bits(key.font_size_bits) / OUTLINE_SIZE;
        key = outline_key(key);
        let commands = outline_commands(cache, fonts, key)?;
        if commands.is_empty() || commands.len() > 16_384 {
            return None;
        }
        use cosmic_text::Command;
        let mut path = Path::builder();
        let mut bounds = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        let mut track = |x: f32, y: f32| {
            let x = transform.x(x, y);
            bounds[0] = bounds[0].min(x);
            bounds[1] = bounds[1].min(y);
            bounds[2] = bounds[2].max(x);
            bounds[3] = bounds[3].max(y);
            point(x, y)
        };
        let mut open = false;
        for command in commands {
            match *command {
                Command::MoveTo(p) => {
                    if open {
                        path.end(true);
                    }
                    path.begin(track(p.x, p.y));
                    open = true;
                }
                Command::LineTo(p) if open => {
                    path.line_to(track(p.x, p.y));
                }
                Command::QuadTo(a, p) if open => {
                    path.quadratic_bezier_to(track(a.x, a.y), track(p.x, p.y));
                }
                Command::CurveTo(a, b, p) if open => {
                    path.cubic_bezier_to(track(a.x, a.y), track(b.x, b.y), track(p.x, p.y));
                }
                Command::Close if open => {
                    path.end(true);
                    open = false;
                }
                _ => {}
            }
        }
        if open {
            path.end(true);
        }
        bounds.iter().all(|v| v.is_finite()).then(|| Self {
            path: path.build(),
            bounds,
            scale,
        })
    }

    pub(crate) fn exceeds_page(&self, side: u32) -> bool {
        let [left, bottom, right, top] = self.bounds;
        (right - left).max(top - bottom) * self.scale + 2.0 > side as f32
    }

    pub(crate) fn tessellate(&self) -> Option<VertexBuffers<lyon_tessellation::math::Point, u32>> {
        let mut mesh = VertexBuffers::new();
        let options = FillOptions::tolerance((0.25 / self.scale).clamp(0.01, 0.25))
            .with_fill_rule(lyon_tessellation::FillRule::NonZero);
        FillTessellator::new()
            .tessellate_path(
                &self.path,
                &options,
                &mut BuffersBuilder::new(&mut mesh, |v: FillVertex| v.position()),
            )
            .ok()?;
        Some(mesh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Attrs, CadAlignment, CadSpan, Family, Metrics};

    #[test]
    fn raster_and_oversized_outlines_share_the_same_horizontal_transform() {
        let mut db = crate::fontdb::Database::new();
        db.load_font_data(
            include_bytes!("../../../hycad-core/assets/fonts/Roboto-Regular.ttf").to_vec(),
        );
        let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let mut cache = SwashCache::new();
        let mut reference = None;
        for factor in [1.0, 0.68, 0.7, 0.75, 0.8, 0.82, 1.4] {
            let buffer = CadBuffer::shape(
                &mut fonts,
                Metrics::new(256.0, 256.0),
                &[CadSpan {
                    text: "H",
                    attrs: Attrs::new().family(Family::Name("Roboto")),
                    width_factor: factor,
                    oblique_degrees: 0.0,
                    tracking: 1.0,
                }],
                None,
                CadAlignment::Left,
            );
            let run = buffer.layout_runs().next().unwrap();
            let glyph = &run.glyphs[0];
            let key = glyph.physical((0.0, 0.0), 1.0).cache_key;
            let transform = buffer.transform(glyph.metadata);
            let image = rasterize(&mut cache, &mut fonts, key, transform).unwrap();
            let mask = image.placement;
            assert!(image.data.iter().any(|&alpha| alpha == 255));
            let outline = OutlineGlyph::load(&mut cache, &mut fonts, key, transform).unwrap();
            let [left, bottom, right, top] = outline.bounds.map(|n| n * outline.scale);
            assert!((mask.left as f32 - left).abs() <= 1.1);
            assert!((mask.top as f32 - top).abs() <= 1.1);
            assert!((mask.width as f32 - (right - left)).abs() <= 2.);
            assert!((mask.height as f32 - (top - bottom)).abs() <= 2.);
            let (w, h) = *reference.get_or_insert((right - left, top - bottom));
            assert!((right - left - w * factor).abs() < 0.001);
            assert_eq!(top - bottom, h);
            assert!(!outline.tessellate().unwrap().indices.is_empty());
        }
    }
}
