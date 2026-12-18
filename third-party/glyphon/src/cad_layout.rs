//! Model-space layout. Apply per-span advances *before* cosmic-text chooses
//! line breaks, while retaining the original em for ascent, descent and ink.
use cosmic_text::{
    Align, Attrs, AttrsList, BidiParagraphs, FontSystem, Hinting, LayoutLine, LayoutRun, Metrics,
    ShapeLine, ShapeSpan, ShapeWord, Shaping, Wrap,
};
use std::ops::Range;

#[derive(Clone, Copy, Debug)]
pub enum CadAlignment {
    Left,
    Center,
    Right,
    Fit(f32),
    Aligned(f32),
}

pub struct CadSpan<'a> {
    pub text: &'a str,
    pub attrs: Attrs<'a>,
    pub width_factor: f32,
    pub oblique_degrees: f32,
    /// Advance multiplier, independent of the shape of the glyph.
    pub tracking: f32,
}

/// The atlas must distinguish even adjacent width factors. Store the exact
/// bits, including on wasm32, without packing floats into cosmic-text metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct GlyphTransform {
    width_bits: u32,
    shear_bits: u32,
}

impl GlyphTransform {
    fn new(width: f32, shear: f32) -> Self {
        Self {
            width_bits: width.to_bits(),
            shear_bits: shear.to_bits(),
        }
    }

    pub(crate) fn width(self) -> f32 {
        f32::from_bits(self.width_bits)
    }

    pub(crate) fn shear(self) -> f32 {
        f32::from_bits(self.shear_bits)
    }

    pub(crate) fn x(self, x: f32, y: f32) -> f32 {
        x * self.width() + y * self.shear()
    }
}

struct Line {
    paragraph: usize,
    text: Range<usize>,
    rtl: bool,
    layout: LayoutLine,
    top: f32,
    baseline: f32,
    height: f32,
}

pub struct CadBuffer {
    text: String,
    lines: Vec<Line>,
    transforms: Vec<GlyphTransform>,
}

impl CadBuffer {
    pub fn shape(
        fonts: &mut FontSystem,
        metrics: Metrics,
        spans: &[CadSpan<'_>],
        wrap_width: Option<f32>,
        alignment: CadAlignment,
    ) -> Self {
        let mut text = String::new();
        let mut ranges = Vec::with_capacity(spans.len());
        let mut transforms = Vec::with_capacity(spans.len());
        for span in spans {
            let start = text.len();
            text.push_str(span.text);
            ranges.push(start..text.len());
            transforms.push(GlyphTransform::new(
                span.width_factor,
                span.oblique_degrees.to_radians().tan(),
            ));
        }

        let mut lines = Vec::new();
        let mut first = 0;
        let mut top = 0.0;
        let mut longest = 0.0_f32;
        for (paragraph, part) in BidiParagraphs::new(&text).enumerate() {
            // BidiParagraphs returns subslices and strips the paragraph separator.
            let start = part.as_ptr() as usize - text.as_ptr() as usize;
            let end = start + part.len();
            while first < ranges.len() && ranges[first].end <= start {
                first += 1;
            }
            let mut attrs = AttrsList::new(&Attrs::new());
            for (i, range) in ranges.iter().enumerate().skip(first) {
                if range.start >= end {
                    break;
                }
                attrs.add_span(
                    range.start.saturating_sub(start)..range.end.min(end) - start,
                    &spans[i].attrs.clone().metadata(i),
                );
            }

            let mut shape = ShapeLine::new(fonts, part, &attrs, Shaping::Advanced, 8);
            for span in &mut shape.spans {
                if ranges.len() > 1 && !span.level.is_rtl() {
                    split_ascii_ligatures(fonts, part, &attrs, &ranges, start, shape.rtl, span);
                }
                for word in &mut span.words {
                    for glyph in &mut word.glyphs {
                        let transform = transforms[glyph.metadata];
                        glyph.x_advance *= transform.width() * spans[glyph.metadata].tracking;
                        glyph.x_offset = transform.x(glyph.x_offset, glyph.y_offset);
                    }
                }
            }

            let wrap = if wrap_width.is_some() {
                Wrap::WordOrGlyph
            } else {
                Wrap::None
            };
            for layout in shape.layout(
                metrics.font_size,
                wrap_width,
                wrap,
                Some(Align::Left),
                None,
                Hinting::Disabled,
            ) {
                // Leading belongs between lines. Changing DXF 44 must not
                // move a one-line note away from its attachment point.
                let advance = layout.line_height_opt.unwrap_or(metrics.line_height);
                let height = layout
                    .glyphs
                    .iter()
                    .map(|glyph| glyph.font_size)
                    .reduce(f32::max)
                    .unwrap_or(metrics.font_size);
                let baseline = top + (height + layout.max_ascent - layout.max_descent) * 0.5;
                longest = longest.max(layout.w);
                lines.push(Line {
                    paragraph,
                    text: start..end,
                    rtl: shape.rtl,
                    layout,
                    top,
                    baseline,
                    height,
                });
                top += advance;
            }
        }

        // Two-point TEXT fixes the advance between its endpoints. FIT keeps
        // height, ALIGNED scales both axes. Neither is an MTEXT wrap limit.
        let mut sx = 1.0;
        let mut sy = 1.0;
        if let CadAlignment::Fit(target) | CadAlignment::Aligned(target) = alignment {
            let ratio = target / longest;
            if ratio.is_finite() && ratio > 0.0 {
                sx = ratio;
                if matches!(alignment, CadAlignment::Aligned(_)) {
                    sy = ratio;
                } else {
                    for transform in &mut transforms {
                        *transform =
                            GlyphTransform::new(transform.width() * sx, transform.shear() * sx);
                    }
                }
            }
        }
        for line in &mut lines {
            let free = wrap_width.unwrap_or(longest) - line.layout.w;
            let shift = match alignment {
                CadAlignment::Right => free,
                CadAlignment::Center => free * 0.5,
                _ => 0.0,
            };
            line.top *= sy;
            line.height *= sy;
            line.baseline *= sy;
            line.layout.w *= sx;
            for glyph in &mut line.layout.glyphs {
                glyph.x = glyph.x * sx + shift;
                glyph.w *= sx;
                glyph.x_offset *= sx / sy;
                glyph.y *= sy;
                glyph.font_size *= sy;
            }
        }
        Self {
            text,
            lines,
            transforms,
        }
    }

    pub fn layout_runs(&self) -> impl Iterator<Item = LayoutRun<'_>> {
        self.lines.iter().map(|line| LayoutRun {
            line_i: line.paragraph,
            text: &self.text[line.text.clone()],
            rtl: line.rtl,
            glyphs: &line.layout.glyphs,
            line_y: line.baseline,
            line_top: line.top,
            line_height: line.height,
            line_w: line.layout.w,
        })
    }

    pub(crate) fn transform(&self, metadata: usize) -> GlyphTransform {
        self.transforms[metadata]
    }
}

// cosmic-text allows ligatures to cross metadata changes. A single glyph
// cannot carry two CAD transforms (e.g. f{\W0.7;i}). Reshape only affected
// words in pieces, keeping the original wrap unit and Unicode clusters.
fn split_ascii_ligatures(
    fonts: &mut FontSystem,
    part: &str,
    attrs: &AttrsList,
    ranges: &[Range<usize>],
    start: usize,
    rtl: bool,
    span: &mut ShapeSpan,
) {
    for word in &mut span.words {
        let (Some(a), Some(b)) = (word.glyphs.first(), word.glyphs.last()) else {
            continue;
        };
        let (lo, hi) = if rtl { (b, a) } else { (a, b) };
        let mut cursor = lo.start;
        let to = hi.end;
        let run = lo.metadata;
        if ranges[run].end >= start + to || !part.get(cursor..to).is_some_and(str::is_ascii) {
            continue;
        }
        word.glyphs.clear();
        for range in &ranges[run..] {
            let next = range.end.saturating_sub(start).min(to);
            if cursor < next {
                word.glyphs.extend(
                    ShapeWord::new(
                        fonts,
                        part,
                        attrs,
                        cursor..next,
                        span.level,
                        word.blank,
                        Shaping::Advanced,
                    )
                    .glyphs,
                );
                cursor = next;
            }
            if cursor == to {
                break;
            }
        }
        if rtl {
            word.glyphs.reverse();
        }
    }
}
