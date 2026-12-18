use crate::cad_layout::GlyphTransform;
use crate::outline::{rasterize, OutlineGlyph};
use crate::{
    custom_glyph::CustomGlyphCacheKey, ColorMode, ContentType, FontSystem, GlyphDetails,
    GlyphToRender, GpuCacheStatus, PrepareError, RasterizeCustomGlyphRequest,
    RasterizedCustomGlyph, RenderError, State, SwashCache, SwashContent, TextArea, TextAtlas,
    TextTransform, Viewport,
};
use cosmic_text::{Color, SubpixelBin};
use std::{ops::Range, slice, sync::Arc};
use wgpu::{
    Buffer, BufferDescriptor, BufferUsages, DepthStencilState, Device, Extent3d, MultisampleState,
    Origin3d, Queue, RenderPass, RenderPipeline, TexelCopyBufferLayout, TexelCopyTextureInfo,
    TextureAspect, COPY_BUFFER_ALIGNMENT,
};

/// A text renderer that uses cached glyphs to render text into an existing render pass.
pub struct TextRenderer {
    vertex_buffer: Buffer,
    vertex_buffer_size: u64,
    pipeline: RenderPipeline,
    glyph_vertices: Vec<GlyphToRender>,
    outline: Option<(RenderPipeline, Buffer, u64)>,
    outline_settings: (MultisampleState, Option<DepthStencilState>),
    outline_vertices: Vec<OutlineVertex>,
    batches: Vec<DrawBatch>,
    stats: PrepareStats,
    areas_with_ink: Vec<usize>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PrepareStats {
    pub areas_with_ink: usize,
    pub clipped_areas: usize,
    pub empty_areas: usize,
    pub rejected_areas: usize,
    pub raster_glyphs: usize,
    pub outline_glyphs: usize,
    pub atlas_full_events: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DrawKind {
    Atlas(usize),
    Outline,
}

struct DrawBatch {
    kind: DrawKind,
    range: Range<u32>,
}

#[repr(C)]
struct OutlineVertex {
    position: [f32; 2],
    depth: f32,
    color: u32,
    linear: u32,
}

impl TextRenderer {
    /// Creates a new `TextRenderer`.
    pub fn new(
        atlas: &mut TextAtlas,
        device: &Device,
        multisample: MultisampleState,
        depth_stencil: Option<DepthStencilState>,
    ) -> Self {
        let vertex_buffer_size = next_copy_buffer_size(4096);
        let vertex_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("glyphon vertices"),
            size: vertex_buffer_size,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let pipeline =
            atlas.get_or_create_pipeline(device, multisample, depth_stencil.clone(), false);

        Self {
            vertex_buffer,
            vertex_buffer_size,
            pipeline,
            glyph_vertices: Vec::new(),
            outline: None,
            outline_settings: (multisample, depth_stencil),
            outline_vertices: Vec::new(),
            batches: Vec::new(),
            stats: PrepareStats::default(),
            areas_with_ink: Vec::new(),
        }
    }

    pub fn prepare_stats(&self) -> PrepareStats {
        self.stats
    }

    pub fn areas_with_ink(&self) -> &[usize] {
        &self.areas_with_ink
    }

    fn add_batch(&mut self, kind: DrawKind, start: u32, end: u32) {
        if let Some(last) = self.batches.last_mut() {
            if last.kind == kind && last.range.end == start {
                last.range.end = end;
                return;
            }
        }
        self.batches.push(DrawBatch {
            kind,
            range: start..end,
        });
    }

    /// Prepares all of the provided text areas for rendering.
    pub fn prepare<'a>(
        &mut self,
        device: &Device,
        queue: &Queue,
        font_system: &mut FontSystem,
        atlas: &mut TextAtlas,
        viewport: &Viewport,
        text_areas: impl IntoIterator<Item = TextArea<'a>>,
        cache: &mut SwashCache,
    ) -> Result<(), PrepareError> {
        self.prepare_with_depth_and_custom(
            device,
            queue,
            font_system,
            atlas,
            viewport,
            text_areas,
            cache,
            zero_depth,
            |_| None,
        )
    }

    /// Prepares all of the provided text areas for rendering.
    pub fn prepare_with_depth<'a>(
        &mut self,
        device: &Device,
        queue: &Queue,
        font_system: &mut FontSystem,
        atlas: &mut TextAtlas,
        viewport: &Viewport,
        text_areas: impl IntoIterator<Item = TextArea<'a>>,
        cache: &mut SwashCache,
        metadata_to_depth: impl FnMut(usize) -> f32,
    ) -> Result<(), PrepareError> {
        self.prepare_with_depth_and_custom(
            device,
            queue,
            font_system,
            atlas,
            viewport,
            text_areas,
            cache,
            metadata_to_depth,
            |_| None,
        )
    }

    /// Prepares all of the provided text areas for rendering.
    pub fn prepare_with_custom<'a>(
        &mut self,
        device: &Device,
        queue: &Queue,
        font_system: &mut FontSystem,
        atlas: &mut TextAtlas,
        viewport: &Viewport,
        text_areas: impl IntoIterator<Item = TextArea<'a>>,
        cache: &mut SwashCache,
        rasterize_custom_glyph: impl FnMut(RasterizeCustomGlyphRequest) -> Option<RasterizedCustomGlyph>,
    ) -> Result<(), PrepareError> {
        self.prepare_with_depth_and_custom(
            device,
            queue,
            font_system,
            atlas,
            viewport,
            text_areas,
            cache,
            zero_depth,
            rasterize_custom_glyph,
        )
    }

    /// Prepares all of the provided text areas for rendering.
    pub fn prepare_with_depth_and_custom<'a>(
        &mut self,
        device: &Device,
        queue: &Queue,
        font_system: &mut FontSystem,
        atlas: &mut TextAtlas,
        viewport: &Viewport,
        text_areas: impl IntoIterator<Item = TextArea<'a>>,
        cache: &mut SwashCache,
        mut metadata_to_depth: impl FnMut(usize) -> f32,
        mut rasterize_custom_glyph: impl FnMut(
            RasterizeCustomGlyphRequest,
        ) -> Option<RasterizedCustomGlyph>,
    ) -> Result<(), PrepareError> {
        self.glyph_vertices.clear();
        self.outline_vertices.clear();
        self.batches.clear();
        self.stats = PrepareStats::default();
        self.areas_with_ink.clear();

        let state = State { device, queue };
        let resolution = viewport.resolution();
        let mut active_page = 0;
        let paged = atlas.max_pages > 1;
        if paged {
            atlas.trim();
        }

        for (index, text_area) in text_areas.into_iter().enumerate() {
            let glyphs_before = self.stats.raster_glyphs + self.stats.outline_glyphs;
            let mut area_clipped = false;
            let mut area_rejected = false;
            let bounds = GlyphBounds {
                x: Bounds {
                    min: text_area.bounds.left.max(0),
                    max: text_area.bounds.right.min(resolution.width as i32),
                },
                y: Bounds {
                    min: text_area.bounds.top.max(0),
                    max: text_area.bounds.bottom.min(resolution.height as i32),
                },
            };

            for glyph in text_area.custom_glyphs.iter() {
                let x = text_area.left + (glyph.left * text_area.scale);
                let y = text_area.top + (glyph.top * text_area.scale);
                let width = (glyph.width * text_area.scale).round() as u16;
                let height = (glyph.height * text_area.scale).round() as u16;

                let (x, y, x_bin, y_bin) = if glyph.snap_to_physical_pixel {
                    (
                        x.round() as i32,
                        y.round() as i32,
                        SubpixelBin::Zero,
                        SubpixelBin::Zero,
                    )
                } else {
                    let (x, x_bin) = SubpixelBin::new(x);
                    let (y, y_bin) = SubpixelBin::new(y);
                    (x, y, x_bin, y_bin)
                };

                let cache_key = GlyphonCacheKey::Custom(CustomGlyphCacheKey {
                    glyph_id: glyph.id,
                    width,
                    height,
                    x_bin,
                    y_bin,
                });

                let color = glyph.color.unwrap_or(text_area.default_color);

                if let PreparedGlyph::Raster(glyph_to_render) = prepare_glyph(
                    &state,
                    &mut GlyphSystem {
                        atlas,
                        cache,
                        font_system,
                    },
                    GlyphMetadata {
                        x,
                        y,
                        line_y: 0.0,
                        scale_factor: text_area.scale,
                        color,
                        metadata: glyph.metadata,
                        cache_key,
                        transform: text_area.transform,
                    },
                    bounds,
                    |_system, rasterize_custom_glyph| -> Option<GetGlyphImageResult> {
                        if width == 0 || height == 0 {
                            return None;
                        }

                        let input = RasterizeCustomGlyphRequest {
                            id: glyph.id,
                            width,
                            height,
                            x_bin,
                            y_bin,
                            scale: text_area.scale,
                        };

                        let output = (rasterize_custom_glyph)(input)?;

                        output.validate(&input, None);

                        Some(GetGlyphImageResult {
                            content_type: output.content_type,
                            top: 0,
                            left: 0,
                            width: width.into(),
                            height: height.into(),
                            data: Arc::new(output.data),
                        })
                    },
                    &mut metadata_to_depth,
                    &mut rasterize_custom_glyph,
                )? {
                    self.push_raster(glyph_to_render, 0);
                }
            }

            for run in text_area.buffer.layout_runs() {
                for glyph in run.glyphs {
                    let transform = text_area.buffer.transform(glyph.metadata);
                    let physical = glyph.physical((text_area.left, text_area.top), text_area.scale);
                    let metadata = GlyphMetadata {
                        x: physical.x,
                        y: physical.y,
                        line_y: run.line_y,
                        color: glyph.color_opt.unwrap_or(text_area.default_color),
                        metadata: glyph.metadata,
                        cache_key: GlyphonCacheKey::Text(physical.cache_key, transform),
                        scale_factor: text_area.scale,
                        transform: text_area.transform,
                    };
                    if metadata.color.0 >> 24 == 0 {
                        continue;
                    }
                    let size = f32::from_bits(physical.cache_key.font_size_bits);
                    if !size.is_finite() || !(size > 0.0) {
                        area_rejected = true;
                        continue;
                    }

                    // Estimate large glyph bounds from the same face and weight before
                    // asking Swash to allocate a potentially enormous temporary bitmap.
                    let extent = size * (transform.width() + transform.shear().abs()).max(1.0);
                    if paged && extent > atlas.page_side as f32 * 0.5 {
                        if run
                            .text
                            .get(glyph.start..glyph.end)
                            .is_some_and(|s| s.chars().all(char::is_whitespace))
                        {
                            continue;
                        }
                        let shape =
                            OutlineGlyph::load(cache, font_system, physical.cache_key, transform);
                        if let Some(outline) = &shape {
                            if !metadata.intersects_outline(outline, bounds) {
                                area_clipped = true;
                                continue;
                            }
                        }
                        if shape
                            .as_ref()
                            .is_some_and(|outline| outline.exceeds_page(atlas.page_side))
                            || extent > atlas.page_side as f32 * 2.0
                        {
                            area_rejected |= !shape.as_ref().is_some_and(|outline| {
                                self.push_outline(
                                    outline,
                                    metadata,
                                    bounds,
                                    metadata_to_depth(glyph.metadata),
                                    atlas.color_mode,
                                )
                            });
                            continue;
                        }
                    }

                    let key = metadata.cache_key;
                    let mut page = (0..atlas.page_count())
                        .find(|&index| atlas.page(index).contains(&key))
                        .unwrap_or(active_page);
                    // Reuse the raster if an atlas allocation has to move to another page.
                    let mut image = None;
                    loop {
                        let mut system = GlyphSystem {
                            atlas: atlas.page_mut(page),
                            cache,
                            font_system,
                        };
                        let result = prepare_glyph(
                            &state,
                            &mut system,
                            metadata,
                            bounds,
                            |system, _| {
                                image
                                    .get_or_insert_with(|| {
                                        rasterize(
                                            system.cache,
                                            system.font_system,
                                            physical.cache_key,
                                            transform,
                                        )
                                        .map(GetGlyphImageResult::from_swash)
                                    })
                                    .as_ref()
                                    .cloned()
                            },
                            &mut metadata_to_depth,
                            &mut rasterize_custom_glyph,
                        );
                        match result {
                            Ok(PreparedGlyph::Raster(vertex)) => {
                                self.push_raster(vertex, page);
                                break;
                            }
                            Ok(PreparedGlyph::Clipped) => {
                                area_clipped = true;
                                break;
                            }
                            Ok(PreparedGlyph::Empty) => break,
                            Err(error) if !paged => return Err(error),
                            Err(PrepareError::AtlasFull) => {
                                self.stats.atlas_full_events += 1;
                                let next = active_page + 1;
                                if !atlas.ensure_page(device, queue, next) {
                                    area_rejected = true;
                                    break;
                                }
                                active_page = next;
                                page = next;
                            }
                            Err(PrepareError::GlyphTooLarge) => {
                                area_rejected |= !OutlineGlyph::load(
                                    cache,
                                    font_system,
                                    physical.cache_key,
                                    transform,
                                )
                                .is_some_and(|outline| {
                                    self.push_outline(
                                        &outline,
                                        metadata,
                                        bounds,
                                        metadata_to_depth(glyph.metadata),
                                        atlas.color_mode,
                                    )
                                });
                                break;
                            }
                        }
                    }
                }
            }
            if area_rejected {
                self.stats.rejected_areas += 1;
            }
            if self.stats.raster_glyphs + self.stats.outline_glyphs > glyphs_before {
                self.stats.areas_with_ink += 1;
                self.areas_with_ink.push(index);
            } else if area_clipped {
                self.stats.clipped_areas += 1;
            } else if !area_rejected {
                self.stats.empty_areas += 1;
            }
        }

        if !self.outline_vertices.is_empty() {
            let bytes = unsafe {
                slice::from_raw_parts(
                    self.outline_vertices.as_ptr().cast::<u8>(),
                    std::mem::size_of_val(self.outline_vertices.as_slice()),
                )
            };
            if let Some((_, buffer, size)) = &mut self.outline {
                if (*size as usize) < bytes.len() {
                    (*buffer, *size) = create_oversized_buffer(
                        device,
                        queue,
                        Some("glyphon outlines"),
                        bytes,
                        BufferUsages::VERTEX | BufferUsages::COPY_DST,
                    );
                } else {
                    queue.write_buffer(buffer, 0, bytes);
                }
            } else {
                let (multisample, depth) = &self.outline_settings;
                let pipeline =
                    atlas.get_or_create_pipeline(device, *multisample, depth.clone(), true);
                let (buffer, size) = create_oversized_buffer(
                    device,
                    queue,
                    Some("glyphon outlines"),
                    bytes,
                    BufferUsages::VERTEX | BufferUsages::COPY_DST,
                );
                self.outline = Some((pipeline, buffer, size));
            }
        }
        if self.glyph_vertices.is_empty() {
            return Ok(());
        }

        let vertices = self.glyph_vertices.as_slice();
        let vertices_raw = unsafe {
            slice::from_raw_parts(
                vertices as *const _ as *const u8,
                std::mem::size_of_val(vertices),
            )
        };

        if self.vertex_buffer_size >= vertices_raw.len() as u64 {
            queue.write_buffer(&self.vertex_buffer, 0, vertices_raw);
        } else {
            self.vertex_buffer.destroy();

            let (buffer, buffer_size) = create_oversized_buffer(
                device,
                queue,
                Some("glyphon vertices"),
                vertices_raw,
                BufferUsages::VERTEX | BufferUsages::COPY_DST,
            );

            self.vertex_buffer = buffer;
            self.vertex_buffer_size = buffer_size;
        }

        Ok(())
    }

    /// Renders all layouts that were previously provided to `prepare`.
    pub fn render(
        &self,
        atlas: &TextAtlas,
        viewport: &Viewport,
        pass: &mut RenderPass<'_>,
    ) -> Result<(), RenderError> {
        for batch in &self.batches {
            match batch.kind {
                DrawKind::Atlas(page) => {
                    pass.set_pipeline(&self.pipeline);
                    pass.set_bind_group(0, &atlas.page(page).bind_group, &[]);
                    pass.set_bind_group(1, &viewport.bind_group, &[]);
                    pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
                    pass.draw(0..4, batch.range.clone());
                }
                DrawKind::Outline => {
                    let (pipeline, buffer, _) =
                        self.outline.as_ref().ok_or(RenderError::RemovedFromAtlas)?;
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, &atlas.bind_group, &[]);
                    pass.set_bind_group(1, &viewport.bind_group, &[]);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(batch.range.clone(), 0..1);
                }
            }
        }

        Ok(())
    }

    fn push_raster(&mut self, glyph: GlyphToRender, page: usize) {
        let start = self.glyph_vertices.len() as u32;
        self.glyph_vertices.push(glyph);
        self.add_batch(DrawKind::Atlas(page), start, start + 1);
        self.stats.raster_glyphs += 1;
    }

    fn push_outline(
        &mut self,
        outline: &OutlineGlyph,
        glyph: GlyphMetadata,
        bounds: GlyphBounds,
        depth: f32,
        color_mode: ColorMode,
    ) -> bool {
        let Some(mesh) = outline.tessellate() else {
            return false;
        };
        let start = self.outline_vertices.len() as u32;
        let origin = glyph.baseline();
        let clip = glyph.transform.is_identity().then_some(bounds);
        for triangle in mesh.indices.chunks_exact(3) {
            let triangle = [triangle[0], triangle[1], triangle[2]].map(|index| {
                let p = mesh.vertices[index as usize];
                glyph.transform.apply([
                    origin[0] + p.x * outline.scale,
                    origin[1] - p.y * outline.scale,
                ])
            });
            let polygon = clip.map_or_else(
                || triangle.to_vec(),
                |bounds| bounds.clip_triangle(triangle),
            );
            for i in 1..polygon.len().saturating_sub(1) {
                self.outline_vertices
                    .extend([polygon[0], polygon[i], polygon[i + 1]].map(|position| {
                        OutlineVertex {
                            position,
                            depth,
                            color: glyph.color.0,
                            linear: u32::from(matches!(color_mode, ColorMode::Accurate)),
                        }
                    }));
            }
        }
        let end = self.outline_vertices.len() as u32;
        if start != end {
            self.add_batch(DrawKind::Outline, start, end);
            self.stats.outline_glyphs += 1;
        }
        true
    }
}

#[repr(u16)]
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum TextColorConversion {
    None = 0,
    ConvertToLinear = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum GlyphonCacheKey {
    Text(cosmic_text::CacheKey, GlyphTransform),
    Custom(CustomGlyphCacheKey),
}

fn next_copy_buffer_size(size: u64) -> u64 {
    let align_mask = COPY_BUFFER_ALIGNMENT - 1;
    ((size.next_power_of_two() + align_mask) & !align_mask).max(COPY_BUFFER_ALIGNMENT)
}

fn create_oversized_buffer(
    device: &Device,
    queue: &Queue,
    label: Option<&str>,
    contents: &[u8],
    usage: BufferUsages,
) -> (Buffer, u64) {
    let size = next_copy_buffer_size(contents.len() as u64);
    let buffer = device.create_buffer(&BufferDescriptor {
        label,
        size,
        usage,
        // Browser WebGPU implementations may impose a much smaller limit on
        // buffers created with mappedAtCreation than on regular GPU buffers.
        // Text-area bursts must grow through the queue just like steady-state
        // updates instead of turning a valid large drawing into a device panic.
        mapped_at_creation: false,
    });
    queue.write_buffer(&buffer, 0, contents);
    (buffer, size)
}

fn zero_depth(_: usize) -> f32 {
    0f32
}

#[derive(Clone)]
struct GetGlyphImageResult {
    content_type: ContentType,
    top: i32,
    left: i32,
    width: u32,
    height: u32,
    data: Arc<Vec<u8>>,
}

#[derive(Clone, Copy)]
struct GlyphMetadata {
    x: i32,
    y: i32,
    line_y: f32,
    scale_factor: f32,
    color: Color,
    metadata: usize,
    cache_key: GlyphonCacheKey,
    transform: TextTransform,
}

#[derive(Clone, Copy)]
struct Bounds {
    min: i32,
    max: i32,
}

#[derive(Clone, Copy)]
struct GlyphBounds {
    x: Bounds,
    y: Bounds,
}

struct GlyphSystem<'a> {
    atlas: &'a mut TextAtlas,
    cache: &'a mut SwashCache,
    font_system: &'a mut FontSystem,
}

enum PreparedGlyph {
    Raster(GlyphToRender),
    Clipped,
    Empty,
}

impl GetGlyphImageResult {
    fn from_swash(image: crate::SwashImage) -> Self {
        Self {
            content_type: match image.content {
                SwashContent::Color => ContentType::Color,
                SwashContent::Mask | SwashContent::SubpixelMask => ContentType::Mask,
            },
            top: image.placement.top,
            left: image.placement.left,
            width: image.placement.width,
            height: image.placement.height,
            data: Arc::new(image.data),
        }
    }
}

impl GlyphMetadata {
    fn baseline(self) -> [f32; 2] {
        [
            self.x as f32,
            (self.line_y * self.scale_factor).round() + self.y as f32,
        ]
    }

    fn intersects_outline(self, outline: &OutlineGlyph, clip: GlyphBounds) -> bool {
        let [x, y] = self.baseline();
        let [left, bottom, right, top] = outline.bounds;
        let scale = outline.scale;
        // Hinting can expand raster ink by a couple of physical pixels.
        self.transform.intersects(
            clip,
            [
                x + left * scale - 2.0,
                y - top * scale - 2.0,
                x + right * scale + 2.0,
                y - bottom * scale + 2.0,
            ],
        )
    }
}

impl TextTransform {
    fn apply(self, p: [f32; 2]) -> [f32; 2] {
        if self.is_identity() {
            return p;
        }
        let [cos, sin] = self.rotation_components();
        let [dx, dy] = [p[0] - self.pivot[0], p[1] - self.pivot[1]];
        [
            self.pivot[0] + cos * dx - sin * dy,
            self.pivot[1] + sin * dx + cos * dy,
        ]
    }

    fn intersects(self, clip: GlyphBounds, [left, top, right, bottom]: [f32; 4]) -> bool {
        if self.is_identity() {
            return clip.intersects(left, top, right, bottom);
        }
        let corners =
            [[left, top], [right, top], [left, bottom], [right, bottom]].map(|p| self.apply(p));
        let [mut left, mut top] = corners[0];
        let [mut right, mut bottom] = corners[0];
        for [x, y] in corners.into_iter().skip(1) {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
        }
        clip.intersects(left, top, right, bottom)
    }
}

impl GlyphBounds {
    fn intersects(self, left: f32, top: f32, right: f32, bottom: f32) -> bool {
        left < self.x.max as f32
            && right > self.x.min as f32
            && top < self.y.max as f32
            && bottom > self.y.min as f32
    }

    fn clip_triangle(self, triangle: [[f32; 2]; 3]) -> Vec<[f32; 2]> {
        let mut polygon = triangle.to_vec();
        for (axis, edge, sign) in [
            (0, self.x.min as f32, 1.0),
            (0, self.x.max as f32, -1.0),
            (1, self.y.min as f32, 1.0),
            (1, self.y.max as f32, -1.0),
        ] {
            let previous_polygon = std::mem::take(&mut polygon);
            let Some(&last) = previous_polygon.last() else {
                break;
            };
            let mut previous = last;
            for current in previous_polygon {
                let a = (previous[axis] - edge) * sign;
                let b = (current[axis] - edge) * sign;
                if (a < 0.0) != (b < 0.0) {
                    let t = a / (a - b);
                    let mut point = [0.0; 2];
                    point[axis] = edge;
                    let other = 1 - axis;
                    point[other] = previous[other] + t * (current[other] - previous[other]);
                    polygon.push(point);
                }
                if b >= 0.0 {
                    polygon.push(current);
                }
                previous = current;
            }
        }
        polygon
    }
}

fn prepare_glyph<R>(
    state: &State,
    system: &mut GlyphSystem,
    metadata: GlyphMetadata,
    bounds: GlyphBounds,
    get_glyph_image: impl FnOnce(&mut GlyphSystem, &mut R) -> Option<GetGlyphImageResult>,
    mut metadata_to_depth: impl FnMut(usize) -> f32,
    mut rasterize_custom_glyph: R,
) -> Result<PreparedGlyph, PrepareError>
where
    R: FnMut(RasterizeCustomGlyphRequest) -> Option<RasterizedCustomGlyph>,
{
    let details =
        if let Some(details) = system.atlas.mask_atlas.glyph_cache.get(&metadata.cache_key) {
            system
                .atlas
                .mask_atlas
                .glyphs_in_use
                .insert(metadata.cache_key);
            details
        } else if let Some(details) = system
            .atlas
            .color_atlas
            .glyph_cache
            .get(&metadata.cache_key)
        {
            system
                .atlas
                .color_atlas
                .glyphs_in_use
                .insert(metadata.cache_key);
            details
        } else {
            let Some(image) = (get_glyph_image)(system, &mut rasterize_custom_glyph) else {
                return Ok(PreparedGlyph::Empty);
            };

            let should_rasterize = image.width > 0 && image.height > 0;
            if should_rasterize {
                let [x, y] = metadata.baseline();
                let x = x + image.left as f32;
                let y = y - image.top as f32;
                if !metadata.transform.intersects(
                    bounds,
                    [x, y, x + image.width as f32, y + image.height as f32],
                ) {
                    return Ok(PreparedGlyph::Clipped);
                }
                if image.width > system.atlas.page_side || image.height > system.atlas.page_side {
                    return Err(PrepareError::GlyphTooLarge);
                }
            }

            let (gpu_cache, atlas_id, inner) = if should_rasterize {
                let mut inner = system.atlas.inner_for_content_mut(image.content_type);

                // Find a position in the packer
                let allocation = loop {
                    match inner.try_allocate(image.width as usize, image.height as usize) {
                        Some(a) => break a,
                        None => {
                            if !system.atlas.grow(
                                state,
                                system.font_system,
                                system.cache,
                                image.content_type,
                                metadata.scale_factor,
                                &mut rasterize_custom_glyph,
                            ) {
                                return Err(PrepareError::AtlasFull);
                            }

                            inner = system.atlas.inner_for_content_mut(image.content_type);
                        }
                    }
                };
                let atlas_min = allocation.rectangle.min;

                state.queue.write_texture(
                    TexelCopyTextureInfo {
                        texture: &inner.texture,
                        mip_level: 0,
                        origin: Origin3d {
                            x: atlas_min.x as u32,
                            y: atlas_min.y as u32,
                            z: 0,
                        },
                        aspect: TextureAspect::All,
                    },
                    &image.data,
                    TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(image.width as u32 * inner.num_channels() as u32),
                        rows_per_image: None,
                    },
                    Extent3d {
                        width: image.width as u32,
                        height: image.height as u32,
                        depth_or_array_layers: 1,
                    },
                );

                (
                    GpuCacheStatus::InAtlas {
                        x: atlas_min.x as u16,
                        y: atlas_min.y as u16,
                        content_type: image.content_type,
                    },
                    Some(allocation.id),
                    inner,
                )
            } else {
                let inner = &mut system.atlas.color_atlas;
                (GpuCacheStatus::SkipRasterization, None, inner)
            };

            inner.glyphs_in_use.insert(metadata.cache_key);
            // Insert the glyph into the cache and return the details reference
            inner
                .glyph_cache
                .get_or_insert(metadata.cache_key, || GlyphDetails {
                    width: image.width as u16,
                    height: image.height as u16,
                    gpu_cache,
                    atlas_id,
                    top: image.top as i16,
                    left: image.left as i16,
                })
        };

    let [baseline_x, baseline_y] = metadata.baseline();
    let mut x = (baseline_x + details.left as f32) as i32;
    let mut y = (baseline_y - details.top as f32) as i32;

    let (mut atlas_x, mut atlas_y, content_type) = match details.gpu_cache {
        GpuCacheStatus::InAtlas { x, y, content_type } => (x, y, content_type),
        GpuCacheStatus::SkipRasterization => return Ok(PreparedGlyph::Empty),
    };

    let mut width = details.width as i32;
    let mut height = details.height as i32;

    if !metadata.transform.intersects(
        bounds,
        [
            x as f32,
            y as f32,
            x as f32 + width as f32,
            y as f32 + height as f32,
        ],
    ) {
        return Ok(PreparedGlyph::Clipped);
    }
    if metadata.transform.is_identity() {
        // Starts beyond right edge or ends beyond left edge
        let max_x = x + width;
        if x > bounds.x.max || max_x < bounds.x.min {
            return Ok(PreparedGlyph::Clipped);
        }

        // Starts beyond bottom edge or ends beyond top edge
        let max_y = y + height;
        if y > bounds.y.max || max_y < bounds.y.min {
            return Ok(PreparedGlyph::Clipped);
        }

        // Clip left edge
        if x < bounds.x.min {
            let right_shift = bounds.x.min - x;

            x = bounds.x.min;
            width = max_x - bounds.x.min;
            atlas_x += right_shift as u16;
        }

        // Clip right edge
        if x + width > bounds.x.max {
            width = bounds.x.max - x;
        }

        // Clip top edge
        if y < bounds.y.min {
            let bottom_shift = bounds.y.min - y;

            y = bounds.y.min;
            height = max_y - bounds.y.min;
            atlas_y += bottom_shift as u16;
        }

        // Clip bottom edge
        if y + height > bounds.y.max {
            height = bounds.y.max - y;
        }
    }

    if width <= 0 || height <= 0 {
        return Ok(PreparedGlyph::Clipped);
    }
    let depth = metadata_to_depth(metadata.metadata);

    Ok(PreparedGlyph::Raster(GlyphToRender {
        pos: [x, y],
        dim: [width as u16, height as u16],
        uv: [atlas_x, atlas_y],
        color: metadata.color.0,
        content_type_with_srgb: [
            content_type as u16,
            match system.atlas.color_mode {
                ColorMode::Accurate => TextColorConversion::ConvertToLinear,
                ColorMode::Web => TextColorConversion::None,
            } as u16,
        ],
        depth,
        transform_pivot: metadata.transform.pivot,
        transform_rotation: metadata.transform.rotation_components(),
    }))
}
