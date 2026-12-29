//! Layout for QDIM Fit and DIMARRANGE. Work in the dimension's local frame in
//! drawing units. Zoom, selection order and the host's font cache play no part.

use cadcraft_doc::{Dimension, Drawing, Entity};
use cadcraft_geom::{Bounds2, Vec2};
use super::{Accept, EntityKind, Handle, Input, Interactive, Prompt, Result, SelOutcome, SelectPhase, Session, Step, Value, bad, json, point_param, targets};

const LIMIT: usize = 1024;

#[derive(Default)]
pub(super) struct Plan {
    moves: Vec<(usize, Vec2)>,
    unresolved: usize,
    protected: usize,
}

struct Label {
    index: usize,
    center: Vec2,
    half: Vec2,
    middle: Vec2,
    outside: bool,
    side: f64,
    clearance: f64,
}

impl Label {
    fn bounds(&self, center: Vec2) -> Bounds2 {
        Bounds2::new(center - self.half, center + self.half)
    }
}

/// Keep pins as obstacles, then place ordinary labels before the ones the
/// style has pushed past an arrow. Try successive rows, always above the
/// measured span's own midpoint. Never shrink a value or its arrowheads.
fn plan<'a>(
    d: &Drawing,
    items: impl Iterator<Item = (usize, &'a Dimension, bool)>,
    side_point: Option<Vec2>,
) -> Result<Plan> {
    let mut result = Plan::default();
    let mut occupied = Vec::new();
    let mut labels = Vec::new();
    let mut frame = None;
    for (index, dm, locked) in items {
        let Some((dir, a, b)) = dm.linear_frame() else { continue };
        if labels.len() + occupied.len() >= LIMIT {
            return Err(bad("dimarrange", format!("Select at most {LIMIT} dimensions in one row.")));
        }
        let (origin, axis) = *frame.get_or_insert((a, dir));
        if axis.cross(dir).abs() > 1e-7 {
            return Err(bad("dimarrange", "Select parallel dimension lines."));
        }
        let n = axis.perp();
        let local = |p: Vec2| Vec2::new((p - origin).dot(axis), (p - origin).dot(n));
        let g = cadcraft_render::dimension_in(d, dm);
        if g.value.is_empty() || g.text_size.x <= 0.0 || !g.text_size.is_finite() { continue; }
        let style = d.dim_style(&dm.style).cloned().unwrap_or_default().with_overrides(&dm.overrides);
        let scale = style.effective_scale(d.header.f64("DIMSCALE", 1.0));
        let gap = (style.text_gap.abs() * scale).max(0.18 * g.text_height);
        let t = Vec2::from_angle(g.text_angle);
        let extent = |u: Vec2| {
            (g.text_size.x * u.dot(t).abs() + g.text_size.y.max(g.text_height) * u.dot(t.perp()).abs()) / 2. + gap / 2.
        };
        let middle = a.mid(b);
        let center = if dm.block.is_some() && dm.text_mid.xy() != Vec2::ZERO { dm.text_mid.xy() } else { g.text_pos };
        let outward = side_point.map_or(middle - dm.p13.xy(), |p| p - middle);
        let label = Label {
            index, center: local(center), middle: local(middle),
            half: Vec2::new(extent(axis), extent(n)),
            outside: (center - middle).dot(axis).abs() > a.dist(b) / 2.0,
            side: if outward.dot(n) >= 0.0 { 1.0 } else { -1.0 },
            clearance: (style.ext_extend.max(style.arrow_size / 2.0) * scale).max(0.0) + gap,
        };
        if locked || dm.user_text_pos || !dm.marks.is_empty() || !matches!(dm.text.as_str(), "" | "<>") {
            let bounds = label.bounds(label.center);
            if occupied.iter().any(|b| bounds.intersects(b)) { result.unresolved += 1; }
            result.protected += 1;
            occupied.push(bounds);
        } else {
            labels.push(label);
        }
    }
    let Some((origin, axis)) = frame else { return Err(bad("dimarrange", "Select linear or aligned dimensions.")) };
    labels.sort_by(|a, b| a.outside.cmp(&b.outside)
        .then_with(|| a.middle.x.total_cmp(&b.middle.x)).then_with(|| a.middle.y.total_cmp(&b.middle.y)));
    for label in labels {
        let original = label.bounds(label.center);
        let free = |bounds: &Bounds2| !occupied.iter().any(|b| bounds.intersects(b));
        if !label.outside && free(&original) {
            occupied.push(original);
            continue;
        }
        let candidate = (0..6).map(|i| {
            let lift = label.clearance + label.half.y * (1.0 + 2.25 * i as f64);
            label.middle + Vec2::Y * (label.side * lift)
        }).find(|&c| c.is_finite() && free(&label.bounds(c)));
        if let Some(center) = candidate {
            let target = origin + axis * center.x + axis.perp() * center.y;
            if target.is_finite() {
                result.moves.push((label.index, target));
                occupied.push(label.bounds(center));
                continue;
            }
        }
        occupied.push(original);
        result.unresolved += 1;
    }
    Ok(result)
}

fn relocate(dm: &mut Dimension, point: Vec2) {
    dm.text_mid = point.to3(dm.text_mid.z);
    dm.user_text_pos = true;
    dm.block = None;
    dm.insertion_point = Default::default();
    // DXF readers must keep the line in place when regenerating this label.
    dm.overrides.insert("textMove".into(), json!(2));
}

pub(super) fn fit_new(d: &Drawing, kinds: &mut [EntityKind]) -> Result<usize> {
    let items = kinds.iter().enumerate().filter_map(|(i, k)| match k {
        EntityKind::Dimension(dm) => Some((i, dm, false)),
        _ => None,
    });
    let layout = plan(d, items, None)?;
    for (i, point) in layout.moves {
        if let EntityKind::Dimension(dm) = &mut kinds[i] { relocate(dm, point); }
    }
    Ok(layout.unresolved)
}

fn arrange(s: &Session, hs: &[Handle], side: Option<Vec2>) -> Result<Plan> {
    let d = s.doc()?;
    let store = d.space(&s.space()).ok_or_else(|| bad("dimarrange", "No active drawing space."))?;
    let mut seen = std::collections::HashSet::new();
    plan(d, hs.iter().enumerate().filter_map(|(i, &h)| {
        let e = store.get(h)?;
        let EntityKind::Dimension(dm) = &e.kind else { return None };
        if !d.is_visible(e) || !seen.insert(h) { return None; }
        Some((i, dm, crate::cmd::curves::is_locked(s, h)))
    }), side)
}

fn apply(s: &mut Session, hs: &[Handle], side: Option<Vec2>) -> Result<Value> {
    let plan = arrange(s, hs, side)?;
    for &(i, pt) in &plan.moves {
        s.doc_mut()?.modify_entity(hs[i], |e| {
            if let EntityKind::Dimension(dm) = &mut e.kind { relocate(dm, pt); }
        })?;
    }
    let count = plan.moves.len();
    s.echo(format!("Moved {count} label(s), {} protected, {} unresolved.", plan.protected, plan.unresolved));
    Ok(json!({ "moved": count, "protected": plan.protected, "unresolved": plan.unresolved }))
}

pub(super) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    apply(s, &targets(s, p)?, point_param(p, "side"))
}

#[derive(Default)]
pub(super) struct ArrangeM {
    sel: SelectPhase,
}

impl Interactive for ArrangeM {
    fn name(&self) -> &'static str { "DIMARRANGE" }

    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = SelectPhase::begin(s);
        Ok(Step::Continue)
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        if self.sel.done {
            Prompt::new("Pick a side for overlapping labels", Accept::POINT).kw(&["Auto"]).default("Auto")
        } else {
            Prompt::new("Select parallel dimensions to arrange", Accept::SELECT)
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if !self.sel.done {
            return Ok(match self.sel.feed(s, &i)? {
                SelOutcome::Empty => Step::Done,
                _ => Step::Continue,
            });
        }
        let side = match i {
            Input::Point(p) => Some(p),
            Input::Enter | Input::Keyword(_) => None,
            _ => return Ok(Step::Continue),
        };
        apply(s, &self.sel.picked, side)?;
        s.set_selection(Vec::new());
        Ok(Step::Done)
    }

    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        if !self.sel.done { return Vec::new(); }
        let Ok(layout) = arrange(s, &self.sel.picked, Some(cursor)) else { return Vec::new() };
        layout.moves.into_iter().filter_map(|(i, pt)| {
            let mut e = s.doc().ok()?.entity(self.sel.picked[i])?.as_ref().clone();
            if let EntityKind::Dimension(dm) = &mut e.kind { relocate(dm, pt); }
            Some(e)
        }).collect()
    }
}
