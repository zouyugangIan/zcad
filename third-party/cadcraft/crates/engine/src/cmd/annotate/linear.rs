use super::common::{DimText, add_dim, assoc_enabled, dim, hex_param, linear_kind, pick_at, segment_at};
use super::{
    Accept, AssocSnap, DimAssoc, DimKind, EntityKind, Handle, Input, Interactive, Prompt, Result, Session, Step, Value, Vec2, bad, json,
    point_param, point_req, str_param,
};

pub(super) fn run_linear(s: &mut Session, p: &Value) -> Result<Value> {
    run(s, p, false)
}

pub(super) fn run_aligned(s: &mut Session, p: &Value) -> Result<Value> {
    run(s, p, true)
}

fn run(s: &mut Session, p: &Value, aligned: bool) -> Result<Value> {
    let mut machine = LinearM::new(aligned);
    let id = machine.name();
    let at = point_req(id, p, "at")?;
    if let Some(h) = hex_param(p, "object") {
        let pick = point_param(p, "pick").unwrap_or(at);
        machine.select(s, h, pick)?;
    } else {
        machine.pts = vec![point_req(id, p, "p1")?, point_req(id, p, "p2")?];
    }
    if !aligned {
        machine.rotation = p.get("rotation").and_then(Value::as_f64).map(f64::to_radians);
    }
    let mut k = machine.placed(s, at).ok_or_else(|| bad(id, "A non-zero measurement is required."))?;
    if let EntityKind::Dimension(dm) = &mut k {
        dm.text = str_param(p, "text").unwrap_or("").to_owned();
    }
    Ok(json!({ "handle": add_dim(s, k)?.hex() }))
}

pub(super) fn run_ordinate(s: &mut Session, p: &Value) -> Result<Value> {
    let f = point_req("dimordinate", p, "feature")?;
    let l = point_req("dimordinate", p, "leader")?;
    let xtype = p.get("xtype").and_then(Value::as_bool).unwrap_or((l - f).y.abs() > (l - f).x.abs());
    let k = dim(s, DimKind::Ordinate { x_type: xtype }, Vec2::ZERO, f, l, Vec2::ZERO, "");
    Ok(json!({ "handle": add_dim(s, k)?.hex() }))
}

pub(super) struct LinearM {
    aligned: bool,
    smart: bool,
    pts: Vec<Vec2>,
    rotation: Option<f64>,
    text: DimText,
    selecting: bool,
    rotating: bool,
    multiple: bool,
    object: Option<Handle>,
    circle: Option<(Vec2, f64)>,
}

impl LinearM {
    pub(super) fn new(aligned: bool) -> Self {
        Self {
            aligned, smart: false, pts: Vec::new(), rotation: None, text: DimText::default(),
            selecting: false, rotating: false, multiple: false, object: None, circle: None,
        }
    }

    pub(super) fn smart() -> Self {
        Self { smart: true, ..Self::new(false) }
    }

    pub(super) fn hover(&self, s: &Session, cursor: Vec2, clearance: f64) -> Option<EntityKind> {
        let [a, b] = *self.pts.as_slice() else { return None };
        let n = (b - a).normalized().perp();
        let side = if (cursor - a).dot(n) < -s.pixel_size() { -1.0 } else { 1.0 };
        self.placed(s, a.mid(b) + n * (clearance * side))
    }

    pub(super) fn select(&mut self, s: &Session, h: Handle, p: Vec2) -> Result<()> {
        let (a, b) = if let Some(EntityKind::Circle(c)) = s.doc()?.space(&s.space()).and_then(|st| st.get(h)).map(|e| &e.kind) {
            let center = c.center.xy();
            self.circle = Some((center, c.radius));
            (center - Vec2::X * c.radius, center + Vec2::X * c.radius)
        } else if let Some(seg) = segment_at(s, h, p) {
            (seg.start(), seg.end())
        } else {
            return Err(bad(self.name(), "Select a line, polyline segment, arc or circle."));
        };
        self.object = Some(h);
        self.pts = vec![a, b];
        self.selecting = false;
        Ok(())
    }

    // A drag normal to a sloping edge offers its true length. Horizontal
    // and vertical placement remain available by moving beside either end.
    fn along_edge(&self, a: Vec2, b: Vec2, at: Vec2) -> bool {
        if self.aligned || !self.smart || self.rotation.is_some() { return self.aligned; }
        let v = b - a;
        if v.x.abs().min(v.y.abs()) <= cadcraft_geom::EPS { return false; }
        let delta = at - a.mid(b);
        let inside = delta.x.abs() <= v.x.abs() / 2.0 && delta.y.abs() <= v.y.abs() / 2.0;
        inside || delta.normalized().dot(v.normalized()).abs() < 0.28
    }

    pub(super) fn placed(&self, s: &Session, at: Vec2) -> Option<EntityKind> {
        let [mut a, mut b] = *self.pts.as_slice() else { return None };
        let kind = if let Some((center, radius)) = self.circle {
            let delta = at - center;
            let turn = self.rotation.unwrap_or_else(|| {
                if self.aligned { delta.perp().angle() } else if delta.x.abs() > delta.y.abs() { std::f64::consts::FRAC_PI_2 } else { 0.0 }
            });
            let arm = Vec2::from_angle(turn) * radius;
            (a, b) = (center - arm, center + arm);
            if self.aligned { DimKind::Aligned } else { DimKind::Linear { rotation: turn } }
        } else {
            linear_kind(a, b, at, self.rotation, self.along_edge(a, b, at))
        };
        let mut k = self.text.apply(dim(s, kind, at, a, b, Vec2::ZERO, ""));
        if let EntityKind::Dimension(dm) = &mut k {
            let (axis, _, _) = dm.linear_frame()?;
            if (a - b).dot(axis).abs() <= cadcraft_geom::EPS { return None; }
            if let Some(h) = self.object && assoc_enabled(s) {
                // Associate the selected edge, even where several objects meet.
                let source = &s.doc().ok()?.entity(h)?.kind;
                for (name, point) in [("p13", a), ("p14", b)] {
                    let snap = match source {
                        EntityKind::Circle(c) => AssocSnap::OnCircle { angle: c.center.xy().angle_to(point) },
                        EntityKind::LwPolyline(pl) => AssocSnap::Vertex { index: pl.vertices.iter().position(|v| v.p.near(point, 1e-7))? },
                        _ if name == "p13" => AssocSnap::Start,
                        _ => AssocSnap::End,
                    };
                    dm.assoc.push(DimAssoc { point: name.into(), handle: h, snap });
                }
            }
        }
        Some(k)
    }
}

impl Interactive for LinearM {
    fn name(&self) -> &'static str {
        if self.aligned { "DIMALIGNED" } else { "DIMLINEAR" }
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if self.rotating {
            return Prompt::new("Specify angle of dimension line", Accept::NUMBER);
        }
        if let Some(p) = self.text.prompt() { return p; }
        if self.selecting { return Prompt::new("Select object to dimension", Accept::POINT); }
        match self.pts.as_slice() {
            [] if self.multiple => Prompt::new("Specify first extension line origin", Accept::POINT).kw(&["Object"]).default("Finish"),
            [] => Prompt::new("Specify first extension line origin", Accept::POINT).kw(&["Object", "Multiple"]).default("select object"),
            [a] => Prompt::new("Specify second extension line origin", Accept::POINT).base(*a).kw(&["Undo"]),
            _ => Prompt::new("Specify dimension line location", Accept::POINT)
                .kw(&["Mtext", "Text", "Angle", "Horizontal", "Vertical", "aLigned", "Rotated", "aUto"]),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.rotating {
            if let Input::Text(t) = &i {
                let Some(r) = s.angle_settings().direction(t) else { return Err(bad(self.name(), "Requires a valid angle.")) };
                self.aligned = false;
                self.rotation = Some(r);
            }
            self.rotating = false;
            return Ok(Step::Continue);
        }
        if self.text.answer(s, &i) { return Ok(Step::Continue); }
        if self.selecting {
            match i {
                Input::Point(p) => {
                    let h = pick_at(s, p).ok_or_else(|| bad(self.name(), "No object at this point."))?;
                    self.select(s, h, p)?;
                }
                Input::Enter => self.selecting = false,
                _ => {}
            }
            return Ok(Step::Continue);
        }
        match (self.pts.len(), i) {
            (0, Input::Enter) if self.multiple => return Ok(Step::Done),
            (0, Input::Enter) => self.selecting = true,
            (0, Input::Keyword(k)) if k == "Multiple" => self.multiple = true,
            (0, Input::Keyword(k)) if k == "Object" => self.selecting = true,
            (1, Input::Keyword(k)) if k == "Undo" => self.pts.clear(),
            (n, Input::Point(p)) if n < 2 => {
                if self.pts.first().is_some_and(|a| a.near(p, cadcraft_geom::EPS)) {
                    return Err(bad(self.name(), "Specify a different second origin."));
                }
                self.pts.push(p);
            }
            (_, Input::Point(at)) => {
                let k = self.placed(s, at).ok_or_else(|| bad(self.name(), "Zero span. Change direction or choose another point."))?;
                let h = add_dim(s, k)?;
                if let Some(EntityKind::Dimension(d)) = s.doc()?.entity(h).map(|e| &e.kind) {
                    let g = cadcraft_render::dimension_in(s.doc()?, d);
                    s.echo(format!("Dimension text = {}", g.value));
                }
                if !self.multiple { return Ok(Step::Done); }
                *self = Self { multiple: true, ..Self::new(self.aligned) };
            }
            (_, Input::Keyword(k)) => match k.as_str() {
                "Horizontal" | "Vertical" | "aLigned" | "aUto" => {
                    self.aligned = k == "aLigned";
                    self.rotation = match k.as_str() {
                        "Horizontal" => Some(0.0),
                        "Vertical" => Some(std::f64::consts::FRAC_PI_2),
                        _ => None,
                    };
                }
                "Rotated" => self.rotating = true,
                other => { self.text.keyword(other); }
            },
            (_, Input::Enter) => return Ok(Step::Cancel),
            _ => {}
        }
        Ok(Step::Continue)
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        match self.pts.as_slice() {
            [a] => vec![crate::cmd::helpers::line(*a, c)],
            [_, _] => self.placed(s, c).into_iter().collect(),
            _ => Vec::new(),
        }
    }
}

#[derive(Default)]
pub(super) struct OrdinateM {
    feature: Option<Vec2>,
    /// Xdatum / Ydatum: the forced ordinate type (`true` = X datum).
    xtype: Option<bool>,
    text: DimText,
}

impl OrdinateM {
    fn kind(&self, s: &Session, f: Vec2, l: Vec2) -> EntityKind {
        let x = self.xtype.unwrap_or((l - f).y.abs() > (l - f).x.abs());
        self.text.apply(dim(s, DimKind::Ordinate { x_type: x }, Vec2::ZERO, f, l, Vec2::ZERO, ""))
    }
}

impl Interactive for OrdinateM {
    fn name(&self) -> &'static str {
        "DIMORDINATE"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if let Some(p) = self.text.prompt() {
            return p;
        }
        match (self.feature, self.xtype) {
            (None, _) => Prompt::new("Specify feature location", Accept::POINT),
            (Some(f), None) => Prompt::new("Specify leader endpoint", Accept::POINT).kw(&["Xdatum", "Ydatum", "Mtext", "Text", "Angle"]).base(f),
            (Some(f), Some(_)) => Prompt::new("Specify leader endpoint", Accept::POINT).kw(&["Mtext", "Text", "Angle"]).base(f),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.text.answer(s, &i) {
            return Ok(Step::Continue);
        }
        match (self.feature, i) {
            (None, Input::Point(p)) => {
                self.feature = Some(p);
                Ok(Step::Continue)
            }
            (Some(_), Input::Keyword(k)) => {
                match k.as_str() {
                    "Xdatum" => self.xtype = Some(true),
                    "Ydatum" => self.xtype = Some(false),
                    other => {
                        self.text.keyword(other);
                    }
                }
                Ok(Step::Continue)
            }
            (Some(f), Input::Point(l)) => {
                add_dim(s, self.kind(s, f, l))?;
                Ok(Step::Done)
            }
            (_, Input::Enter) => Ok(Step::Cancel),
            _ => Ok(Step::Continue),
        }
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        self.feature.map(|f| vec![self.kind(s, f, c)]).unwrap_or_default()
    }
}
