//! A chain keeps a reference to its base, not a copy of the drawing. A picked
//! end can be used in either direction without reversing the original dimension.

use super::common::{add_measured, assoc_enabled, dim, hex_param, pick_at};
use super::{Accept, DimKind, Dimension, EntityKind, Handle, Input, Interactive, Prompt, Result, Session, Step, Value, Vec2, bad, json, point_param, points_param, v3};

pub(super) const MAX_CHAIN: usize = 100_000;

#[derive(Clone, Copy)]
struct Base {
    handle: Handle,
    first: bool,
}

impl Base {
    fn resolve(self, s: &Session) -> Option<(&Dimension, &str)> {
        let d = s.doc().ok()?;
        let entity = d.space(&s.space())?.get(self.handle)?;
        let EntityKind::Dimension(dm) = &entity.kind else { return None };
        let (_, a, b) = dm.linear_frame()?;
        (d.is_visible(entity) && !a.near(b, cadcraft_geom::EPS)).then_some((dm, &entity.common.layer))
    }

    fn from_handle(s: &Session, handle: Handle, baseline: bool, pick: Option<Vec2>) -> Option<Self> {
        let mut base = Self { handle, first: baseline };
        let (dm, _) = base.resolve(s)?;
        if let Some(p) = pick {
            let (_, a, b) = dm.linear_frame()?;
            let distance = |start, end| cadcraft_geom::Segment::Line(cadcraft_geom::Line::new(start, end)).closest(p).dist(p);
            base.first = distance(dm.p13.xy(), a) < distance(dm.p14.xy(), b);
        }
        Some(base)
    }

    fn origin(self, dm: &Dimension) -> Vec2 {
        if self.first { dm.p13.xy() } else { dm.p14.xy() }
    }

    fn plan(self, s: &Session, next: Vec2, baseline: bool, offset: Option<f64>) -> Option<(EntityKind, Option<String>)> {
        let (prev, layer) = self.resolve(s)?;
        let (axis, _, _) = prev.linear_frame()?;
        let first = self.origin(prev);
        let span = next - first;
        if span.dot(axis).abs() <= cadcraft_geom::EPS {
            return None;
        }
        // Following an aligned base, a point off its axis measures the projection.
        // Keeping Aligned there would rotate each link independently.
        let kind = if prev.kind == DimKind::Aligned && span.cross(axis).abs() > cadcraft_geom::EPS {
            DimKind::Linear { rotation: axis.angle() }
        } else {
            prev.kind
        };
        let mut k = dim(s, kind, prev.defpt.xy(), first, next, Vec2::ZERO, "");
        let EntityKind::Dimension(dm) = &mut k else { return None };
        let inherited = s.settings.dim_continue_mode;
        if inherited {
            dm.style.clone_from(&prev.style);
            dm.overrides.clone_from(&prev.overrides);
        }
        dm.marks.oblique = prev.marks.oblique;
        if baseline {
            let d = s.doc().ok()?;
            let style = d.dim_style(&dm.style).cloned().unwrap_or_default().with_overrides(&dm.overrides);
            let spacing = offset.unwrap_or_else(|| style.baseline_spacing * style.effective_scale(d.header.f64("DIMSCALE", 1.0)));
            let n = axis.perp();
            let step = if (dm.defpt.xy() - first).dot(n) < 0.0 { -spacing } else { spacing };
            dm.defpt = v3(dm.defpt.xy() + n * step);
        }
        let (_, _, end) = dm.linear_frame()?;
        dm.defpt = v3(end);
        if assoc_enabled(s) {
            let name = if self.first { "p13" } else { "p14" };
            if let Some(a) = prev.assoc.iter().find(|a| a.point == name) {
                dm.assoc.push(cadcraft_doc::DimAssoc { point: "p13".into(), ..a.clone() });
            }
        }
        Some((k, inherited.then(|| layer.to_owned())))
    }
}

fn place(s: &mut Session, mut k: EntityKind, layer: Option<&str>, snaps: Option<&crate::assoc::SnapIndex>) -> Result<Handle> {
    if let EntityKind::Dimension(dm) = &mut k && assoc_enabled(s) {
        let pts = [("p13", dm.p13.xy()), ("p14", dm.p14.xy())];
        let pts = if dm.assoc.is_empty() { &pts[..] } else { &pts[1..] };
        dm.assoc.extend(match snaps {
            Some(ix) => ix.auto_assoc(pts),
            None => crate::assoc::auto_assoc(s.doc()?, &s.space(), pts),
        });
    }
    add_measured(s, k, layer)
}

fn chain_run(s: &mut Session, p: &Value, baseline: bool) -> Result<Value> {
    let id = if baseline { "dimbaseline" } else { "dimcontinue" };
    let pts = p.get("points").and_then(Value::as_array).ok_or_else(|| bad(id, "`points` is required"))?;
    if pts.len() > MAX_CHAIN {
        return Err(bad(id, format!("at most {MAX_CHAIN} points per call")));
    }
    let pts = points_param(p, "points").ok_or_else(|| bad(id, "`points` must be a list of points"))?;
    let handle = if p.get("base").is_some() { hex_param(p, "base") } else { s.last_dim };
    let mut base = handle.and_then(|h| Base::from_handle(s, h, baseline, point_param(p, "pick")))
        .ok_or_else(|| bad(id, "Select a linear or aligned base dimension."))?;
    let offset = p.get("offset").map(|v| v.as_f64().filter(|x| *x > 0.0 && x.is_finite()).ok_or_else(|| bad(id, "Expected a positive offset."))).transpose()?;
    let snaps = if assoc_enabled(s) { Some(crate::assoc::SnapIndex::new(s.doc()?, &s.space())) } else { None };
    let mut out = Vec::new();
    let last = s.last_dim;
    for q in pts {
        let result = base.plan(s, q, baseline, offset).ok_or_else(|| bad(id, "Zero projected span."))
            .and_then(|(k, layer)| place(s, k, layer.as_deref(), snaps.as_ref()));
        let h = result.inspect_err(|_| s.last_dim = last)?;
        base = Base { handle: h, first: baseline };
        out.push(h.hex());
    }
    Ok(json!({ "handles": out }))
}

pub(super) fn run_continue(s: &mut Session, p: &Value) -> Result<Value> {
    chain_run(s, p, false)
}

pub(super) fn run_baseline(s: &mut Session, p: &Value) -> Result<Value> {
    chain_run(s, p, true)
}

pub(super) struct ChainM {
    baseline: bool,
    base: Option<Base>,
    offset: Option<f64>,
    asking_offset: bool,
    created: Vec<(Handle, Base, Option<Handle>)>,
}

impl ChainM {
    pub(super) fn picked(s: &Session, h: Handle, point: Vec2) -> Option<Self> {
        let base = Base::from_handle(s, h, false, Some(point))?;
        Some(Self { base: Some(base), ..Self::new(s, false) })
    }

    pub(super) fn new(s: &Session, baseline: bool) -> Self {
        let selected = s.selection();
        let handle = match selected.as_slice() {
            [h] if s.settings.pickfirst => Some(*h),
            _ => s.last_dim,
        };
        let base = handle.and_then(|h| Base::from_handle(s, h, baseline, None));
        Self { baseline, base, offset: None, asking_offset: false, created: Vec::new() }
    }
}

impl Interactive for ChainM {
    fn name(&self) -> &'static str {
        if self.baseline { "DIMBASELINE" } else { "DIMCONTINUE" }
    }
    fn prompt(&self, s: &Session) -> Prompt {
        if self.asking_offset {
            return Prompt::new("Specify baseline spacing", Accept::NUMBER).default("Style");
        }
        let Some((base, dm)) = self.base.and_then(|b| b.resolve(s).map(|(d, _)| (b, d))) else {
            return Prompt::new("Select a linear dimension near the desired extension line", Accept::POINT).kw(&["Undo"]).default("Finish");
        };
        let message = if self.baseline { "Specify next baseline origin" } else { "Specify next extension line origin" };
        Prompt::new(message, Accept::POINT)
            .kw(if self.baseline { &["Select", "Reverse", "Continue", "Offset", "Undo"] } else { &["Select", "Reverse", "Baseline", "Undo"] })
            .default("Select").base(base.origin(dm))
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.asking_offset {
            self.offset = match i {
                Input::Enter => None,
                Input::Text(t) => Some(crate::cmd::machines::number(&t).filter(|v| v.is_finite() && *v > 0.)
                    .ok_or_else(|| bad("dimbaseline", "Expected a positive spacing."))?),
                _ => return Ok(Step::Continue),
            };
            self.asking_offset = false;
            return Ok(Step::Continue);
        }
        match i {
            Input::Keyword(k) if k == "Undo" => {
                if let Some(&(h, base, last)) = self.created.last() {
                    s.doc_mut()?.remove_entity(h);
                    self.created.pop();
                    self.base = Some(base);
                    s.last_dim = last;
                } else {
                    s.echo("No segment to undo.");
                }
            }
            Input::Keyword(k) if k == "Reverse" => {
                if let Some(b) = &mut self.base { b.first = !b.first; }
            }
            Input::Keyword(k) if k == "Offset" => self.asking_offset = true,
            Input::Keyword(k) if k == "Continue" || k == "Baseline" => self.baseline = k == "Baseline",
            Input::Keyword(k) if k == "Select" => self.base = None,
            Input::Enter if self.base.is_some() => self.base = None,
            Input::Enter => return Ok(Step::Done),
            Input::Point(p) => {
                if let Some(base) = self.base {
                    let (k, layer) = base.plan(s, p, self.baseline, self.offset)
                        .ok_or_else(|| bad(self.name(), "Zero span. Pick a different extension line or select a new base."))?;
                    let last = s.last_dim;
                    let h = place(s, k, layer.as_deref(), None)?;
                    self.created.push((h, base, last));
                    self.base = Some(Base { handle: h, first: self.baseline });
                } else {
                    self.base = pick_at(s, p).and_then(|h| Base::from_handle(s, h, self.baseline, Some(p)));
                    if self.base.is_none() {
                        s.echo("Pick a linear or aligned dimension.");
                    }
                }
            }
            _ => {}
        }
        Ok(Step::Continue)
    }
    fn preview_objects(&self, s: &Session, c: Vec2) -> Vec<cadcraft_doc::Entity> {
        if self.asking_offset { return Vec::new(); }
        self.base.and_then(|b| b.plan(s, c, self.baseline, self.offset)).map(|(kind, layer)| {
            let mut common = s.current_common();
            common.layer = s.dimension_layer(layer.as_deref());
            cadcraft_doc::Entity { handle: Handle(0), common, kind }
        }).into_iter().collect()
    }
}
