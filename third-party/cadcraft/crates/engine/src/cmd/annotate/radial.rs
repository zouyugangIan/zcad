use super::common::{DimText, add_dim, add_measured, assoc_enabled, dim, pick_at, segment_at, text_at};
use super::{Accept, DimKind, EntityKind, Handle, Input, Interactive, Prompt, Result, Segment, Session, Step, Value, Vec2, bad, json, point_param, targets};

#[derive(Clone, Copy)]
struct Target {
    handle: Handle,
    center: Vec2,
    radius: f64,
    arc: Option<cadcraft_geom::Arc>,
}

impl Target {
    fn at(s: &Session, handle: Handle, pick: Vec2) -> Option<Self> {
        let kind = &s.doc().ok()?.space(&s.space())?.get(handle)?.kind;
        let (center, radius, arc) = match kind {
            EntityKind::Circle(c) => (c.center.xy(), c.radius, None),
            _ => match segment_at(s, handle, pick)? {
                Segment::Arc { arc, .. } => (arc.center, arc.radius, Some(arc)),
                _ => return None,
            },
        };
        (radius.is_finite() && radius > cadcraft_geom::EPS).then_some(Self { handle, center, radius, arc })
    }
}

fn radial(s: &mut Session, p: &Value, diameter: bool) -> Result<Value> {
    let id = if diameter { "dimdiameter" } else { "dimradius" };
    let mut tool = RadialM::new(diameter);
    let h = if let (Some(c), Some(pt)) = (point_param(p, "center"), point_param(p, "point")) {
        let k = tool.make(s, c, pt, None);
        add_dim(s, k)?
    } else {
        let h = targets(s, p)?.first().copied().ok_or_else(|| bad(id, "Select a circle or arc."))?;
        let at = point_param(p, "at");
        tool.target = Target::at(s, h, point_param(p, "pick").or(at).unwrap_or_default());
        tool.place(s, at)?
    };
    Ok(json!({ "handle": h.hex() }))
}

pub(super) fn run_radius(s: &mut Session, p: &Value) -> Result<Value> {
    radial(s, p, false)
}

pub(super) fn run_diameter(s: &mut Session, p: &Value) -> Result<Value> {
    radial(s, p, true)
}

pub(super) struct RadialM {
    diameter: bool,
    target: Option<Target>,
    text: DimText,
    arc_length: bool,
}

impl RadialM {
    pub(super) fn new(diameter: bool) -> Self {
        Self { diameter, target: None, text: DimText::default(), arc_length: false }
    }

    pub(super) fn selected(s: &Session, h: Handle, pick: Vec2) -> Option<Self> {
        let target = Target::at(s, h, pick)?;
        Some(Self { target: Some(target), ..Self::new(target.arc.is_none()) })
    }

    fn make(&self, s: &Session, center: Vec2, pt: Vec2, at: Option<Vec2>) -> EntityKind {
        let (kind, start) = if self.diameter {
            (DimKind::Diameter, center + (center - pt))
        } else {
            (DimKind::Radius, center)
        };
        let k = self.text.apply(dim(s, kind, start, Vec2::ZERO, Vec2::ZERO, pt, ""));
        match at { Some(p) => text_at(k, p), None => k }
    }

    fn kind(&self, s: &Session, at: Option<Vec2>) -> Option<EntityKind> {
        let t = self.target?;
        if self.arc_length {
            let a = t.arc?;
            return Some(self.text.apply(dim(s, DimKind::ArcLength, at?, a.start_point(), a.end_point(), a.center, "")));
        }
        let cursor = at.unwrap_or_else(|| t.arc.map_or(t.center + Vec2::new(1., 1.), |a| a.mid_point()));
        if cursor.near(t.center, cadcraft_geom::EPS) { return None; }
        let pt = t.arc.map_or_else(|| t.center + (cursor - t.center).normalized() * t.radius, |a| a.closest(cursor));
        Some(self.make(s, t.center, pt, at))
    }

    pub(super) fn place(&self, s: &mut Session, at: Option<Vec2>) -> Result<Handle> {
        let target = self.target.ok_or_else(|| bad(self.name(), "Select a circle or arc segment."))?;
        let mut k = self.kind(s, at).ok_or_else(|| bad(self.name(), "Specify a location away from the center."))?;
        if self.arc_length { return add_dim(s, k); }
        if let EntityKind::Dimension(dm) = &mut k && assoc_enabled(s) {
            // Do not attach to an unrelated concentric entity when the arc
            // belongs to a polyline whose radial snap cannot be represented.
            dm.assoc = crate::assoc::radial_assoc(s.doc()?, target.handle, self.diameter, dm.defpt.xy(), dm.p15.xy());
        }
        add_measured(s, k, None)
    }

    pub(super) fn hover(&self, s: &Session, p: Vec2, distance: f64) -> Option<EntityKind> {
        let t = self.target?;
        self.kind(s, Some(t.center + (p - t.center).normalized() * (t.radius + distance)))
    }
}

impl Interactive for RadialM {
    fn name(&self) -> &'static str {
        if self.arc_length { "DIMARC" } else if self.diameter { "DIMDIAMETER" } else { "DIMRADIUS" }
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if let Some(p) = self.text.prompt() { return p; }
        match self.target {
            None => Prompt::new("Select arc or circle", Accept::POINT),
            Some(t) => Prompt::new(format!("Specify {} location", if self.arc_length { "arc length" } else if self.diameter { "diameter" } else { "radius" }), Accept::POINT)
                .kw(if t.arc.is_some() { &["Radius", "Diameter", "arc Length", "Mtext", "Text", "Angle"] }
                    else { &["Radius", "Diameter", "Mtext", "Text", "Angle"] }).base(t.center),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.text.answer(s, &i) { return Ok(Step::Continue); }
        match (self.target, i) {
            (None, Input::Point(p)) => {
                self.target = pick_at(s, p).and_then(|h| Target::at(s, h, p));
                if self.target.is_none() { s.echo("Select a circle, arc or polyline arc segment."); }
            }
            (Some(_), Input::Point(at)) => {
                self.place(s, Some(at))?;
                return Ok(Step::Done);
            }
            (Some(_), Input::Keyword(k)) => match k.as_str() {
                "Radius" | "Diameter" | "arc Length" => {
                    self.arc_length = k == "arc Length";
                    self.diameter = k == "Diameter";
                }
                _ => { self.text.keyword(&k); }
            },
            (_, Input::Enter) => return Ok(Step::Cancel),
            _ => {}
        }
        Ok(Step::Continue)
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        self.kind(s, Some(c)).into_iter().collect()
    }
}
