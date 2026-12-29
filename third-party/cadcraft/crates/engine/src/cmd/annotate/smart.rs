//! DIM owns one running command and delegates each placement to the same
//! machines as the individual DIM* tools. Enter at the top level finishes.

use super::common::{hex_param, pick_at};
use super::{
    Accept, AngularM, ChainM, EntityKind, Handle, Input, Interactive, LinearM, OrdinateM, Prompt, RadialM, Result, Session, Step,
    Value, Vec2, bad, json, point_param, point_req, run_linear,
};

pub(super) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    if let Some(h) = hex_param(p, "object") && p.get("rotation").is_none() {
        let at = point_req("dim", p, "at")?;
        let pick = point_param(p, "pick").unwrap_or(at);
        if let Some(tool) = RadialM::selected(s, h, pick) {
            return Ok(json!({ "handle": tool.place(s, Some(at))?.hex() }));
        }
        let mut tool = LinearM::smart();
        tool.select(s, h, pick)?;
        let mut k = tool.placed(s, at).ok_or_else(|| bad("dim", "Zero projected span."))?;
        if let EntityKind::Dimension(dm) = &mut k && let Some(text) = p.get("text").and_then(Value::as_str) {
            dm.text = text.to_owned();
        }
        return Ok(json!({ "handle": super::add_dim(s, k)?.hex() }));
    }
    run_linear(s, p)
}

#[derive(Default)]
pub(super) struct SmartDim {
    tool: Option<Box<dyn Interactive>>,
    placed: Vec<(Handle, Option<Handle>)>,
}

impl SmartDim {
    fn select(&self, s: &Session, p: Vec2) -> Option<Box<dyn Interactive>> {
        let h = pick_at(s, p)?;
        if let Some(tool) = RadialM::selected(s, h, p) {
            return Some(Box::new(tool));
        }
        if let Some(chain) = ChainM::picked(s, h, p) {
            return Some(Box::new(chain));
        }
        let mut tool = LinearM::smart();
        tool.select(s, h, p).ok()?;
        Some(Box::new(tool))
    }
}

impl Interactive for SmartDim {
    fn name(&self) -> &'static str { "DIM" }

    fn prompt(&self, s: &Session) -> Prompt {
        if let Some(tool) = &self.tool {
            return tool.prompt(s);
        }
        Prompt::new("Select object or specify first point", Accept::POINT)
            .kw(&["Points", "Angular", "Ordinate", "Continue", "Baseline", "Undo"]).default("Finish")
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if let Some(tool) = &mut self.tool {
            let before = s.last_dim;
            let step = tool.input(s, i)?;
            if before != s.last_dim {
                if before.is_some_and(|h| s.doc().is_ok_and(|d| d.entity(h).is_none())) {
                    self.placed.pop();
                } else if let Some(h) = s.last_dim {
                    self.placed.push((h, before));
                }
            }
            if step != Step::Continue {
                self.tool = None;
            }
            return Ok(Step::Continue);
        }
        match i {
            Input::Enter => return Ok(Step::Done),
            Input::Point(p) => {
                if !s.typed_point && let Some(tool) = self.select(s, p) {
                    self.tool = Some(tool);
                } else {
                    let mut line = LinearM::smart();
                    line.input(s, Input::Point(p))?;
                    self.tool = Some(Box::new(line));
                }
            }
            Input::Keyword(k) => match k.as_str() {
                "Points" => self.tool = Some(Box::new(LinearM::smart())),
                "Angular" => self.tool = Some(Box::new(AngularM::default())),
                "Ordinate" => self.tool = Some(Box::new(OrdinateM::default())),
                "Continue" | "Baseline" => self.tool = Some(Box::new(ChainM::new(s, k == "Baseline"))),
                "Undo" => {
                    if let Some(&(h, prev)) = self.placed.last() {
                        s.doc_mut()?.remove_entity(h);
                        s.last_dim = prev;
                        self.placed.pop();
                    } else {
                        s.echo("No dimension to undo.");
                    }
                }
                _ => {}
            },
            _ => {}
        }
        Ok(Step::Continue)
    }

    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        if let Some(tool) = &self.tool { return tool.preview(s, cursor); }
        let Some(h) = pick_at(s, cursor) else { return Vec::new() };
        let Ok(d) = s.doc() else { return Vec::new() };
        let st = d.dim_style(&super::common::style(s)).cloned().unwrap_or_default().with_overrides(&d.dim_overrides());
        let clearance = (s.pixel_size() * 36.).max(st.text_height * st.effective_scale(d.header.f64("DIMSCALE", 1.)) * 3.0);
        if let Some(radial) = RadialM::selected(s, h, cursor) {
            return radial.hover(s, cursor, clearance).into_iter().collect();
        }
        let mut linear = LinearM::smart();
        if linear.select(s, h, cursor).is_ok() {
            return linear.hover(s, cursor, clearance).into_iter().collect();
        }
        Vec::new()
    }

    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<cadcraft_doc::Entity> {
        self.tool.as_ref().map_or_else(Vec::new, |t| t.preview_objects(s, cursor))
    }
}
