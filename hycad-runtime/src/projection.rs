//! Disposable WGPU projection of the authoritative CADCraft drawing.
use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::sync::Arc;

use cadcraft_engine::{doc, geom, render};
use hycad_core_types as gpu;

const ID_PREFIX: u128 = 0x4859_4344_0000_0000;
const REFERENCE_VIEW_HEIGHT_PX: f64 = 1024.0;
const MAX_HATCH_PREVIEW_RUNS: NonZeroUsize = NonZeroUsize::new(8192).unwrap();

pub fn entity_id(handle: doc::Handle) -> gpu::EntityId {
    part_id(handle, 0)
}

fn part_id(handle: doc::Handle, part: u32) -> gpu::EntityId {
    uuid::Uuid::from_u128(((ID_PREFIX | u128::from(part)) << 64) | u128::from(handle.0))
}

pub fn handle(id: gpu::EntityId) -> Option<doc::Handle> {
    let value = id.as_u128();
    ((value >> 96) == (ID_PREFIX >> 32)).then_some(doc::Handle(value as u64))
}

fn point(p: geom::Vec2) -> gpu::Point2D {
    gpu::Point2D::new(p.x, p.y)
}

pub fn color(c: doc::color::Color) -> gpu::Color {
    match c {
        doc::color::Color::ByLayer => gpu::Color::ByLayer,
        doc::color::Color::ByBlock => gpu::Color::ByBlock,
        doc::color::Color::Index(i) => gpu::Color::Index(i),
        doc::color::Color::True(doc::color::Rgb(r, g, b)) => gpu::Color::Rgb(r, g, b),
    }
}

pub fn lineweight(w: doc::Lineweight) -> gpu::Lineweight {
    match w {
        doc::Lineweight::ByLayer => gpu::Lineweight::ByLayer,
        doc::Lineweight::ByBlock => gpu::Lineweight::ByBlock,
        doc::Lineweight::Default => gpu::Lineweight::Default,
        doc::Lineweight::Mm100(v) => gpu::Lineweight::Millimeters(f32::from(v) / 100.0),
    }
}

fn style(common: &doc::Common) -> gpu::LineStyle {
    gpu::LineStyle {
        color: color(common.color),
        linetype_name: Some(common.linetype.clone()),
        ..gpu::LineStyle::default().with_lineweight(lineweight(common.lineweight))
    }
}

fn text_style(d: &doc::Drawing, name: &str) -> gpu::TextStyle {
    let definition = d
        .text_styles
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(name));
    let source = definition.map_or(name, |s| s.font.as_str());
    let resolved = gpu::FontMapper::new().resolve_font_chain(source);
    let mut out = gpu::TextStyle::new(resolved.primary)
        .with_fallback_chain(resolved.fallbacks)
        .with_script_hint(resolved.script_hint)
        .with_shx(resolved.is_shx)
        .with_style_name(Some(name.to_owned()));
    if let Some(s) = definition {
        out = out
            .with_source_font(&s.font)
            .with_width_factor(s.width_factor as f32)
            .with_oblique_angle(s.oblique.to_degrees() as f32);
    }
    out
}

fn uses_linetype(d: &doc::Drawing, e: &doc::Entity) -> bool {
    let name = &e.common.linetype;
    let name = if name.eq_ignore_ascii_case("ByLayer") {
        d.layer(&e.common.layer)
            .map_or("Continuous", |l| l.linetype.as_str())
    } else {
        name
    };
    !name.eq_ignore_ascii_case("Continuous")
        && !name.eq_ignore_ascii_case("ByBlock")
        && d.linetype(name).is_some_and(|lt| !lt.pattern.is_empty())
}

/// A projected part keeps its source handle, even when display geometry is expanded.
pub fn entity(d: &doc::Drawing, e: &doc::Entity) -> Vec<gpu::Entity> {
    project(d, e, &mut Vec::new())
}

pub(crate) fn project(
    d: &doc::Drawing,
    e: &doc::Entity,
    issues: &mut Vec<String>,
) -> Vec<gpu::Entity> {
    use doc::EntityKind as K;
    use gpu::Entity as E;
    if !e.common.visible || d.hidden_objects.contains(&e.handle) {
        return Vec::new();
    }
    if matches!(
        e.kind,
        K::Line(_)
            | K::Arc(_)
            | K::Circle(_)
            | K::Ellipse(_)
            | K::Spline(_)
            | K::LwPolyline(_)
            | K::Polyline3d(_)
    ) && uses_linetype(d, e)
    {
        let bounds = doc::entity_bounds(d, e, 0);
        // Even at a very tight saved zoom, the projection covers the entire
        // source stroke. Bound detail along strokes much larger than that view.
        let min_pattern = bounds.width().max(bounds.height()) / (2.0 * REFERENCE_VIEW_HEIGHT_PX);
        return display_at(d, e, min_pattern, None, issues);
    }
    let id = entity_id(e.handle);
    let style = style(&e.common);
    let layer = e.common.layer.clone();
    let out = match &e.kind {
        K::Line(l) => E::Line {
            id,
            start: point(l.a.xy()),
            end: point(l.b.xy()),
            style,
            layer,
        },
        K::Circle(c) => E::Circle {
            id,
            center: point(c.center.xy()),
            radius: c.radius,
            style,
            layer,
        },
        K::Arc(a) => E::Arc {
            id,
            center: point(a.center.xy()),
            radius: a.radius,
            start_angle: a.start,
            end_angle: a.end,
            style,
            layer,
        },
        K::Ellipse(a) => E::Ellipse {
            id,
            center: point(a.center.xy()),
            major_axis: point(a.major.xy()),
            minor_axis_ratio: a.ratio,
            start_angle: a.start,
            end_angle: a.end,
            style,
            layer,
        },
        K::LwPolyline(p)
            if p.const_width == 0.0
                && p.vertices
                    .iter()
                    .all(|v| v.start_width == 0.0 && v.end_width == 0.0) =>
        {
            E::Polyline {
                id,
                points: p.vertices.iter().map(|v| point(v.p)).collect(),
                bulges: p.vertices.iter().map(|v| v.bulge).collect(),
                closed: p.closed,
                style,
                layer,
            }
        }
        K::Polyline3d(p) => E::Polyline {
            id,
            points: p.points.iter().map(|v| point(v.xy())).collect(),
            bulges: Vec::new(),
            closed: p.closed,
            style,
            layer,
        },
        K::Spline(s) => E::Spline {
            id,
            control_points: s.control.iter().copied().map(point).collect(),
            degree: s.degree as i32,
            closed: s.closed,
            knots: s.knots.clone(),
            weights: s.weights.clone(),
            style,
            layer,
        },
        K::Point(p) => E::Point {
            id,
            position: point(p.p.xy()),
            style,
            layer,
        },
        K::Text(t) => {
            let mut ts = text_style(d, &t.style);
            // TEXT carries the effective values. Multiplying STYLE again
            // would turn a 0.8-wide label into 0.64.
            ts = ts
                .with_width_factor(t.width_factor as f32)
                .with_oblique_angle(t.oblique.to_degrees() as f32);
            ts.alignment = match t.halign {
                doc::HAlign::Left => gpu::TextAlignment::Left,
                doc::HAlign::Center => gpu::TextAlignment::Center,
                doc::HAlign::Right => gpu::TextAlignment::Right,
                doc::HAlign::Aligned => gpu::TextAlignment::Aligned,
                doc::HAlign::Middle => gpu::TextAlignment::Middle,
                doc::HAlign::Fit => gpu::TextAlignment::Fit,
            };
            ts.vertical_alignment = match t.valign {
                doc::VAlign::Baseline => gpu::VerticalAlignment::Baseline,
                doc::VAlign::Bottom => gpu::VerticalAlignment::Bottom,
                doc::VAlign::Middle => gpu::VerticalAlignment::Middle,
                doc::VAlign::Top => gpu::VerticalAlignment::Top,
            };
            if t.halign == doc::HAlign::Middle {
                ts.vertical_alignment = gpu::VerticalAlignment::Middle;
            }
            let mut rotation = t.rotation;
            if matches!(t.halign, doc::HAlign::Aligned | doc::HAlign::Fit)
                && let Some(end) = t.align_pt
            {
                let delta = end.xy() - t.insert.xy();
                if delta.x.hypot(delta.y) > 1.0e-12 {
                    ts = ts.with_reference_width(Some(delta.x.hypot(delta.y) as f32));
                    rotation = delta.y.atan2(delta.x);
                }
            }
            E::Text {
                id,
                position: point(t.justify_point()),
                content: hycad_parser::DxfParser::new()
                    .decode_text_with_font(&t.value, &ts.font_family),
                height: t.height,
                rotation,
                style,
                layer,
                text_style: Some(ts),
            }
        }
        K::MText(t) => {
            let mut ts = text_style(d, &t.style);
            ts.is_mtext = true;
            ts.reference_width = (t.width > 0.0).then_some(t.width as f32);
            ts = ts.with_line_spacing_factor(t.line_spacing as f32);
            ts.alignment = match (t.attach.saturating_sub(1)) % 3 {
                1 => gpu::TextAlignment::Center,
                2 => gpu::TextAlignment::Right,
                _ => gpu::TextAlignment::Left,
            };
            ts.vertical_alignment = match (t.attach.saturating_sub(1)) / 3 {
                1 => gpu::VerticalAlignment::Middle,
                2 => gpu::VerticalAlignment::Bottom,
                _ => gpu::VerticalAlignment::Top,
            };
            let (content, ts) = hycad_parser::DxfParser::new().project_mtext_at_height(
                &t.contents,
                ts,
                t.height as f32,
            );
            E::Text {
                id,
                position: point(t.insert.xy()),
                content,
                height: t.height,
                rotation: t.rotation,
                style,
                layer,
                text_style: Some(ts),
            }
        }
        K::Insert(i)
            if i.rows <= 1
                && i.cols <= 1
                && i.clip.as_ref().is_none_or(|clip| !clip.enabled)
                && d.block(&i.block).is_some_and(|block| {
                    block.entities.iter().all(|child| {
                        matches!(
                            child.kind,
                            K::Line(_)
                                | K::Circle(_)
                                | K::Arc(_)
                                | K::Ellipse(_)
                                | K::LwPolyline(_)
                                | K::Polyline3d(_)
                                | K::Spline(_)
                                | K::Solid(_)
                                | K::Trace(_)
                                | K::Text(_)
                                | K::MText(_)
                                | K::AttDef(_)
                        ) && child.common.visible
                            && d.layer(&child.common.layer).is_none_or(|l| l.visible())
                    })
                }) =>
        {
            E::Insert {
                id,
                block_name: i.block.clone(),
                position: point(i.insert.xy()),
                scale: point(i.scale.xy()),
                rotation: i.rotation,
                attributes: i
                    .attribs
                    .iter()
                    .map(|a| gpu::BlockAttributeInstance {
                        tag: a.tag.clone(),
                        value: a.text.value.clone(),
                    })
                    .collect(),
                style,
                layer,
            }
        }
        K::Solid(s) | K::Trace(s) => E::Solid {
            id,
            point1: point(s.corners[0].xy()),
            point2: point(s.corners[1].xy()),
            point3: point(s.corners[2].xy()),
            point4: point(s.corners[3].xy()),
            style,
            layer,
        },
        K::Ray(r) => E::Ray {
            id,
            start: point(r.base.xy()),
            direction: point(r.dir.xy()),
            style,
            layer,
        },
        K::XLine(r) => E::ConstructionLine {
            id,
            position: point(r.base.xy()),
            direction: point(r.dir.xy()),
            style,
            layer,
        },
        // Keep the compact GPU block path only for plain display pictures.
        // CADCraft applies group 12 (not the block base) and expands nested
        // arrow INSERTs with the dimension's inherited colour and lineweight.
        K::Dimension(dm)
            if dm.insertion_point.xy() == geom::Vec2::ZERO
                && d.dimension_block(e.handle, dm)
                    .and_then(|name| d.block(name))
                    .is_some_and(|block| {
                        block.base.xy() == geom::Vec2::ZERO
                            && !block
                                .entities
                                .iter()
                                .any(|child| matches!(child.kind, K::Insert(_) | K::Dimension(_)))
                    }) =>
        {
            E::Dimension {
                id,
                dimension_type: match dm.kind {
                    doc::DimKind::Linear { .. } => gpu::DimensionType::Linear,
                    doc::DimKind::Aligned => gpu::DimensionType::Aligned,
                    doc::DimKind::Angular | doc::DimKind::Angular3P => gpu::DimensionType::Angular,
                    doc::DimKind::Radius => gpu::DimensionType::Radial,
                    doc::DimKind::Diameter => gpu::DimensionType::Diameter,
                    doc::DimKind::Ordinate { .. } => gpu::DimensionType::Ordinate,
                    doc::DimKind::ArcLength => gpu::DimensionType::ArcLength,
                },
                geometry_block: d
                    .dimension_block(e.handle, dm)
                    .and_then(|n| d.block(n))
                    .map(|b| b.name.clone()),
                definition_point: point(dm.defpt.xy()),
                text_midpoint: point(dm.text_mid.xy()),
                definition_point_1: Some(point(dm.p13.xy())),
                definition_point_2: Some(point(dm.p14.xy())),
                definition_point_3: Some(point(dm.p15.xy())),
                text: dm.text.clone(),
                text_rotation: dm.text_rotation,
                dimension_style: dm.style.clone(),
                measurement: dm.measurement,
                style,
                layer,
            }
        }
        // Dimension and compound geometry use the core's display semantics. The
        // original entity, association and block remain intact in the document.
        _ => return display_at(d, e, 0., None, issues),
    };
    let mut parts = vec![out];
    if let K::Insert(insert) = &e.kind {
        append_insert_attributes(&mut parts, d, e, insert);
    }
    parts
}

fn append_insert_attributes(
    parts: &mut Vec<gpu::Entity>,
    drawing: &doc::Drawing,
    source: &doc::Entity,
    insert: &doc::Insert,
) {
    let mode = drawing.header.i64("ATTMODE", 1);
    if insert.attribs.is_empty()
        || mode == 0
        || drawing
            .layer(&source.common.layer)
            .is_some_and(|layer| !layer.visible())
    {
        return;
    }
    let mut definitions = HashMap::new();
    if let Some(block) = drawing.block(&insert.block) {
        for entity in block.entities.iter() {
            if let doc::EntityKind::AttDef(def) = &entity.kind {
                definitions
                    .entry(def.tag.to_ascii_lowercase())
                    .or_insert((def, &entity.common));
            }
        }
    }
    let default = doc::Common {
        color: doc::color::Color::ByBlock,
        ..Default::default()
    };
    for (index, attr) in insert.attribs.iter().enumerate() {
        if attr.invisible && mode != 2 {
            continue;
        }
        let definition = definitions.get(&attr.tag.to_ascii_lowercase());
        if definition.is_some_and(|(def, _)| def.constant) {
            continue;
        }
        let base = definition.map_or(&default, |(_, common)| *common);
        let mut common = attr.props.over(base);
        if common.layer == "0" {
            common.layer.clone_from(&source.common.layer);
        }
        if common.color == doc::color::Color::ByBlock {
            common.color = match source.common.color {
                doc::color::Color::ByLayer if common.layer != source.common.layer => drawing
                    .layer(&source.common.layer)
                    .map_or(doc::color::Color::Index(7), |layer| layer.color),
                color => color,
            };
        }
        // ATTRIB insertion is already in the reference's containing space.
        let label = doc::Entity {
            handle: source.handle,
            common,
            kind: attr.multiline_text().map_or_else(
                || doc::EntityKind::Text(attr.text.clone()),
                doc::EntityKind::MText,
            ),
        };
        for mut part in entity(drawing, &label) {
            if let gpu::Entity::Text { id, .. } = &mut part {
                *id = part_id(source.handle, (index + 1) as u32);
            }
            parts.push(part);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Detail {
    pub pixel: f64,
    pub area: geom::Bounds2,
}

fn display_at(
    d: &doc::Drawing,
    e: &doc::Entity,
    min_pattern: f64,
    detail: Option<Detail>,
    issues: &mut Vec<String>,
) -> Vec<gpu::Entity> {
    // This cached display serves the whole drawing. Use half-pixel chord
    // tolerance and merge subpixel patterns at the saved view's reference scale.
    // The source curves and patterns remain in the editable document.
    let pixel = detail.map(|v| v.pixel).unwrap_or_else(|| {
        d.header
            .saved_view()
            .map_or(0.0, |(_, height)| height / REFERENCE_VIEW_HEIGHT_PX)
    });
    let defaults = render::Options::default();
    let display = render::build_entities(
        d,
        [e],
        &render::Options {
            view: detail.map(|v| v.area),
            tolerance: if detail.is_some() {
                (pixel * 0.25).max(1e-9)
            } else {
                defaults.tolerance.max(pixel * 0.5)
            },
            min_dash: min_pattern.max(pixel * 2.0),
            hatch_run_limit: Some(MAX_HATCH_PREVIEW_RUNS),
            lineweights: true,
            text: !matches!(
                e.kind,
                doc::EntityKind::Dimension(_)
                    | doc::EntityKind::MLeader(_)
                    | doc::EntityKind::Table(_)
            ),
            ..defaults
        },
    );
    let mut out = Vec::new();
    if display.truncated && issues.len() < 32 {
        issues.push(format!(
            "{} #{}: cyclic block or expansion limit.",
            e.kind.type_name(),
            e.handle.hex()
        ));
    }
    out.extend(display_entities(d, &display, Some(e)));
    // Standard annotation labels remain text in the WGPU projection and use
    // HyCAD's existing glyphon path, rather than a second canvas text renderer.
    match &e.kind {
        doc::EntityKind::Dimension(dm) => {
            if let Some(block) = d
                .dimension_block(e.handle, dm)
                .and_then(|name| d.block(name))
            {
                // The stored label may have a manual position, measurement
                // override or inline formatting. Never recompute it from p13/14.
                for child in block.entities.iter() {
                    if !matches!(
                        child.kind,
                        doc::EntityKind::MText(_) | doc::EntityKind::Text(_)
                    ) {
                        continue;
                    }
                    let mut label = child.as_ref().clone();
                    if label.common.layer == "0" {
                        label.common.layer.clone_from(&e.common.layer);
                    }
                    if label.common.color == doc::color::Color::ByBlock {
                        label.common.color = e.common.color;
                    }
                    if d.layer(&label.common.layer)
                        .is_some_and(|layer| !layer.visible())
                    {
                        continue;
                    }
                    for mut part in entity(d, &label) {
                        if let gpu::Entity::Text {
                            id,
                            position,
                            layer,
                            ..
                        } = &mut part
                        {
                            *id = part_id(e.handle, out.len() as u32);
                            position.x += dm.insertion_point.x;
                            position.y += dm.insertion_point.y;
                            layer.clone_from(&e.common.layer);
                        }
                        out.push(part);
                    }
                }
                return out;
            }
            let geometry = render::dimension_in(d, dm);
            let dim_style = d
                .dim_style(&dm.style)
                .cloned()
                .unwrap_or_default()
                .with_overrides(&dm.overrides);
            let text = doc::MText {
                insert: geometry.text_pos.to3(0.0),
                height: geometry.text_height,
                width: 0.0,
                attach: 5,
                rotation: geometry.text_angle,
                style: dim_style.text_style,
                contents: geometry.mtext,
                line_spacing: 1.0,
                line_spacing_exact: false,
                columns: None,
            };
            append_label(&mut out, d, e, text, dim_style.text_color);
        }
        doc::EntityKind::MLeader(leader) => {
            if let Some(text) = &leader.text {
                append_label(&mut out, d, e, text.clone(), e.common.color);
            }
        }
        doc::EntityKind::Table(table) => {
            for text in render::table_geometry(d, table).texts {
                let label = doc::MText {
                    insert: text.at.to3(0.0),
                    height: text.height,
                    width: 0.0,
                    attach: text.attach,
                    rotation: 0.0,
                    style: text.style,
                    contents: text.text,
                    line_spacing: 1.0,
                    line_spacing_exact: false,
                    columns: None,
                };
                append_label(&mut out, d, e, label, text.color);
            }
        }
        _ => {}
    }
    out
}

fn append_label(
    out: &mut Vec<gpu::Entity>,
    d: &doc::Drawing,
    source: &doc::Entity,
    text: doc::MText,
    label_color: doc::color::Color,
) {
    if text.contents.is_empty() {
        return;
    }
    let mut common = source.common.clone();
    common.color = if label_color == doc::color::Color::ByBlock {
        source.common.color
    } else {
        label_color
    };
    let label = doc::Entity {
        handle: source.handle,
        common,
        kind: doc::EntityKind::MText(text),
    };
    for mut part in entity(d, &label) {
        if let gpu::Entity::Text { id, .. } = &mut part {
            *id = part_id(source.handle, out.len() as u32);
        }
        out.push(part);
    }
}

// Paper guides and inactive viewport contents never resolve to an editable handle.
fn background_id(part: u32) -> gpu::EntityId {
    uuid::Uuid::from_u128((1u128 << 96) | u128::from(part))
}

fn display_entities(
    d: &doc::Drawing,
    display: &render::DisplayList,
    source: Option<&doc::Entity>,
) -> Vec<gpu::Entity> {
    use render::Kind;
    let mut counts = HashMap::<doc::Handle, u32>::new();
    let mut out = Vec::new();
    for prim in &display.prims {
        let counter = counts.entry(prim.handle).or_default();
        let mut id = || {
            let id = if prim.handle == render::VIEWPORT_CONTENT {
                background_id(*counter)
            } else {
                part_id(prim.handle, *counter)
            };
            *counter += 1;
            id
        };
        let rgb = prim.color;
        let style = gpu::LineStyle {
            color: if prim.aci7 {
                gpu::Color::Index(7)
            } else {
                gpu::Color::Rgb(rgb.0, rgb.1, rgb.2)
            },
            ..gpu::LineStyle::default().with_lineweight(gpu::Lineweight::Millimeters(prim.lw))
        };
        let layer = source
            .map(|e| e.common.layer.clone())
            .or_else(|| d.entity(prim.handle).map(|e| e.common.layer.clone()))
            .unwrap_or_default();
        let points = display.points(prim);
        match prim.kind {
            Kind::Polyline => out.push(gpu::Entity::Polyline {
                id: id(),
                points: points.iter().copied().map(point).collect(),
                bulges: Vec::new(),
                closed: false,
                style,
                layer,
            }),
            Kind::Tris => {
                for tri in points.chunks_exact(3) {
                    out.push(gpu::Entity::Solid {
                        id: id(),
                        point1: point(tri[0]),
                        point2: point(tri[1]),
                        point3: point(tri[2]),
                        point4: point(tri[2]),
                        style: style.clone(),
                        layer: layer.clone(),
                    });
                }
            }
            Kind::Point => {
                if let Some(p) = points.first() {
                    out.push(gpu::Entity::Line {
                        id: id(),
                        start: point(*p),
                        end: point(*p),
                        style,
                        layer,
                    });
                }
            }
            _ => {}
        }
    }

    out
}

fn paper(d: &doc::Drawing, space: &doc::Space, active: Option<doc::Handle>) -> Vec<gpu::Entity> {
    let list = render::build(
        d,
        space,
        &render::Options {
            lineweights: true,
            edit_viewport: active,
            hatch_run_limit: Some(MAX_HATCH_PREVIEW_RUNS),
            ..Default::default()
        },
    );
    let mut out = display_entities(d, &list, None);
    // This outline is a guide only. Never serialize it, include it in
    // selection, or add it to the printable display list.
    if let Some(h) = active
        && let Some(e) = d.entity(h)
        && let doc::EntityKind::Viewport(vp) = &e.kind
    {
        let points = if let Some(clip) = render::viewport_clip(d, h, vp) {
            clip.polygon().to_vec()
        } else {
            let half = geom::Vec2::new(vp.width, vp.height) * 0.5;
            geom::Bounds2::new(vp.center.xy() - half, vp.center.xy() + half)
                .corners()
                .to_vec()
        };
        out.push(gpu::Entity::Polyline {
            id: background_id(u32::MAX - 2),
            points: points.into_iter().map(point).collect(),
            closed: true,
            bulges: Vec::new(),
            layer: String::new(),
            style: gpu::LineStyle {
                color: gpu::Color::Rgb(0, 162, 245),
                ..Default::default()
            },
        });
    }
    if let Some(sheet) = list.sheet {
        for (index, bounds) in [sheet.bounds(), sheet.printable].into_iter().enumerate() {
            out.push(gpu::Entity::Polyline {
                id: background_id(u32::MAX - index as u32),
                points: bounds.corners().into_iter().map(point).collect(),
                closed: true,
                bulges: vec![],
                layer: String::new(),
                style: gpu::LineStyle {
                    color: gpu::Color::Index(if index == 0 { 7 } else { 8 }),
                    ..Default::default()
                },
            });
        }
    }
    out
}

pub fn full(d: &doc::Drawing) -> gpu::GeometryData {
    full_in(d, &doc::Space::Model, None, None)
}

fn entity_at(d: &doc::Drawing, e: &doc::Entity, detail: Option<Detail>) -> Vec<gpu::Entity> {
    if matches!(e.kind, doc::EntityKind::Hatch(_)) && detail.is_some() {
        return display_at(d, e, 0., detail, &mut Vec::new());
    }
    entity(d, e)
}

pub(crate) fn metadata(d: &doc::Drawing) -> gpu::GeometryData {
    let mut out = gpu::GeometryData::new();
    for layer in &d.layers {
        let mut projected = gpu::Layer::with_color(layer.name.clone(), color(layer.color));
        projected.visible = layer.visible();
        projected.locked = layer.locked;
        projected.printable = layer.plot;
        projected.transparency = (f32::from(layer.transparency) * 2.55).round() as u8;
        projected.linetype_name = Some(layer.linetype.clone());
        projected.set_lineweight(lineweight(layer.lineweight));
        out.layers.insert(layer.name.clone(), projected);
    }
    for linetype in &d.linetypes {
        out.linetypes.add(gpu::LinetypeDefinition {
            name: linetype.name.clone(),
            description: linetype.description.clone(),
            pattern_length: linetype.pattern_length(),
            elements: linetype
                .pattern
                .iter()
                .map(|p| {
                    if p.length > 0.0 {
                        gpu::LinetypeElement::Dash(p.length)
                    } else if p.length < 0.0 {
                        gpu::LinetypeElement::Gap(-p.length)
                    } else {
                        gpu::LinetypeElement::Dot
                    }
                })
                .collect(),
        });
    }
    for (name, block) in &d.blocks {
        let mut projected = gpu::BlockDefinition::new(name.clone(), point(block.base.xy()));
        let attribute_mode = d.header.i64("ATTMODE", 1);
        projected.entities = block
            .entities
            .iter()
            .flat_map(|e| match &e.kind {
                doc::EntityKind::AttDef(def) => {
                    if !def.constant
                        || attribute_mode == 0
                        || (def.invisible && attribute_mode != 2)
                    {
                        return Vec::new();
                    }
                    let label = doc::Entity {
                        common: e.common.clone(),
                        handle: e.handle,
                        kind: def.multiline_text().map_or_else(
                            || doc::EntityKind::Text(def.text.clone()),
                            doc::EntityKind::MText,
                        ),
                    };
                    entity(d, &label)
                }
                _ => entity(d, e),
            })
            .collect();
        out.blocks.insert(name.clone(), projected);
    }
    out
}

pub(crate) fn full_in(
    d: &doc::Drawing,
    space: &doc::Space,
    active: Option<doc::Handle>,
    detail: Option<Detail>,
) -> gpu::GeometryData {
    let mut out = metadata(d);
    out.entities = match space {
        doc::Space::Model => d
            .model
            .iter()
            .flat_map(|e| entity_at(d, e, detail))
            .collect(),
        doc::Space::Paper(_) => paper(d, space, active),
    };
    out.update_bounds();
    out
}

/// Unchanged COW chunks require no entity conversion. Splits and undo retain IDs.
pub(crate) fn delta(
    before: &doc::Drawing,
    after: &doc::Drawing,
    detail: Option<Detail>,
) -> gpu::GeometryDelta {
    let mut out = gpu::GeometryDelta::new();
    if before.model.same_as(&after.model) {
        return out;
    }
    let old_chunks: HashSet<_> = before.model.chunk_slices().map(|(id, _)| id).collect();
    let new_chunks: HashSet<_> = after.model.chunk_slices().map(|(id, _)| id).collect();
    for (_, chunk) in after
        .model
        .chunk_slices()
        .filter(|(id, _)| !old_chunks.contains(id))
    {
        for e in chunk {
            let old = before.entity(e.handle);
            if old.is_some_and(|old| Arc::ptr_eq(old, e) || old.as_ref() == e.as_ref()) {
                continue;
            }
            let new_parts = entity_at(after, e, detail);
            let mut old_parts: HashMap<_, _> = old
                .map(|old| entity_at(before, old, detail))
                .unwrap_or_default()
                .into_iter()
                .map(|e| (e.id(), e))
                .collect();
            for e in new_parts {
                let id = e.id();
                if let Some(old) = old_parts.remove(&id) {
                    if old != e {
                        out.modified.push((id, e));
                    }
                } else {
                    out.added.push(e);
                }
            }
            out.removed.extend(old_parts.into_keys());
        }
    }
    for (_, chunk) in before
        .model
        .chunk_slices()
        .filter(|(id, _)| !new_chunks.contains(id))
    {
        for e in chunk {
            if after.entity(e.handle).is_none() {
                out.removed
                    .extend(entity_at(before, e, detail).iter().map(gpu::Entity::id));
            }
        }
    }
    out
}

pub fn metadata_changed(a: &doc::Drawing, b: &doc::Drawing) -> bool {
    a.layers != b.layers
        || a.text_styles != b.text_styles
        || a.linetypes != b.linetypes
        || a.dim_styles != b.dim_styles
        || a.mleader_styles != b.mleader_styles
        || a.table_styles != b.table_styles
        || a.mline_styles != b.mline_styles
        || a.hidden_objects != b.hidden_objects
        || a.header != b.header
        || a.blocks.len() != b.blocks.len()
        || a.blocks.iter().any(|(name, block)| {
            b.blocks
                .get(name)
                .is_none_or(|other| !Arc::ptr_eq(block, other))
        })
}

pub(crate) fn hatch_delta(
    d: &doc::Drawing,
    handles: &[doc::Handle],
    old: Option<Detail>,
    new: Detail,
) -> gpu::GeometryDelta {
    let mut delta = gpu::GeometryDelta::new();
    for handle in handles {
        let Some(e) = d.model.get(*handle) else {
            continue;
        };
        let before = entity_at(d, e, old);
        let after = entity_at(d, e, Some(new));
        delta
            .removed
            .extend(before.iter().skip(after.len()).map(gpu::Entity::id));
        for (i, part) in after.into_iter().enumerate() {
            match before.get(i) {
                Some(prev) if *prev == part => (),
                Some(_) => delta.modified.push((part.id(), part)),
                None => delta.added.push(part),
            }
        }
    }
    delta
}

/// Cheap visibility changes are safe only for directly projected primitives.
/// Expanded entities and blocks can depend on layers other than their own.
pub(crate) fn layer_changes(
    a: &doc::Drawing,
    b: &doc::Drawing,
    model: bool,
) -> Option<Vec<(String, bool, bool)>> {
    if a.layers.len() != b.layers.len() || a.layers == b.layers {
        return None;
    }
    let mut changes = Vec::new();
    let mut visibility = false;
    for (l, r) in a.layers.iter().zip(&b.layers) {
        if l == r {
            continue;
        }
        let mut edited = l.clone();
        edited.on = r.on;
        edited.frozen = r.frozen;
        edited.locked = r.locked;
        if &edited != r {
            return None;
        }
        visibility |= l.visible() != r.visible();
        changes.push((r.name.clone(), r.visible(), r.locked));
    }
    if visibility
        && (!model
            || !b.blocks.is_empty()
            || b.model.iter().any(|e| {
                use doc::EntityKind as K;
                !matches!(
                    e.kind,
                    K::Line(_)
                        | K::Circle(_)
                        | K::Arc(_)
                        | K::Ellipse(_)
                        | K::Solid(_)
                        | K::Trace(_)
                        | K::Point(_)
                        | K::Text(_)
                        | K::MText(_)
                ) || uses_linetype(b, e)
            }))
    {
        return None;
    }
    let mut same = a.clone();
    same.layers.clone_from(&b.layers);
    (&same == b).then_some(changes)
}
