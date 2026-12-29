//! Dimensions and leaders: DIMLINEAR, DIMALIGNED, DIMRADIUS, DIMDIAMETER, DIMANGULAR, DIMARC,
//! DIMORDINATE, DIMCONTINUE, DIMBASELINE, QDIM, DIM (smart), MLEADER, LEADER, DIMOVERRIDE,
//! DIMREASSOCIATE / DIMDISASSOCIATE, DIMTEDIT, DIMSPACE; DIMEDIT, DIMJOGGED, DIMJOGLINE,
//! DIMBREAK and DIMINSPECT in `annotate_dimedit.rs`.

use cadcraft_doc::{AssocSnap, DimAssoc, DimKind, Dimension, EntityKind, Handle, MLeader, MText};
use cadcraft_geom::{Segment, Vec2, Vec3};
use serde_json::{Value, json};

use super::helpers::v3;
use super::machines::{SelOutcome, SelectPhase, SelectRun};
use super::{CommandSpec, bad, point_param, point_req, points_param, str_param, targets};

use crate::{Accept, EngineError, Input, Interactive, LeaderOrder, MLeaderOptions, Prompt, Result, Session, Step};

mod angular;
mod arrange;
mod chain;
mod common;
mod edit;
mod leader;
mod linear;
mod mleader;
mod radial;
mod smart;

use angular::{AngularM, ArcLenM, run_angular, run_arclen};
pub(super) use common::segment_at;
use common::{DimText, add_dim, assoc_enabled, circle_of, dim, pick_at};
use edit::{DimSpaceM, OverrideM, dims_of, run_dimspace, run_dimtedit, run_disassociate, run_override, run_reassociate, run_tedit, run_update};
use chain::{ChainM, MAX_CHAIN, run_baseline, run_continue};
use linear::{LinearM, OrdinateM, run_aligned, run_linear, run_ordinate};
use mleader::{MLeaderM, run_leader, run_mleader};
use radial::{RadialM, run_diameter, run_radius};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("dimlinear", "Linear", run_linear)
            .menu(&["Dimension", "Linear"])
            .alias(&["dli", "dimlin"])
            .params("{p1, p2, at, rotation? (degrees; default: horizontal/vertical from `at`), text?} | {object: hex, at} (associative)")
            .interactive(|_| Ok(Box::new(LinearM::new(false)))),
        CommandSpec::new("dimaligned", "Aligned", run_aligned)
            .menu(&["Dimension", "Aligned"])
            .alias(&["dal", "dimali"])
            .params("{p1, p2, at, text?}")
            .interactive(|_| Ok(Box::new(LinearM::new(true)))),
        CommandSpec::new("dimradius", "Radius", run_radius)
            .menu(&["Dimension", "Radius"])
            .alias(&["dra", "dimrad"])
            .params("{handle, at?} | {center, point}")
            .interactive(|_| Ok(Box::new(RadialM::new(false)))),
        CommandSpec::new("dimdiameter", "Diameter", run_diameter)
            .menu(&["Dimension", "Diameter"])
            .alias(&["ddi", "dimdia"])
            .params("{handle, at?} | {center, point}")
            .interactive(|_| Ok(Box::new(RadialM::new(true)))),
        CommandSpec::new("dimangular", "Angular", run_angular)
            .menu(&["Dimension", "Angular"])
            .alias(&["dan", "dimang"])
            .params("{vertex, p1, p2, at} | {lines: [hex, hex], at} | {arc: hex, at} (associative)")
            .interactive(|_| Ok(Box::new(AngularM::default()))),
        CommandSpec::new("dimarc", "Arc Length", run_arclen)
            .menu(&["Dimension", "Arc Length"])
            .alias(&["dar"])
            .params("{handle, at}")
            .interactive(|_| Ok(Box::new(ArcLenM::default()))),
        CommandSpec::new("dimordinate", "Ordinate", run_ordinate)
            .menu(&["Dimension", "Ordinate"])
            .alias(&["dor", "dimord"])
            .params("{feature, leader, xtype?: bool}")
            .interactive(|_| Ok(Box::new(OrdinateM::default()))),
        CommandSpec::new("dimcontinue", "Continue", run_continue)
            .menu(&["Dimension", "Continue"])
            .alias(&["dco", "dimcont"])
            .params("{points: [[x,y]...], base?: hex, pick?: [x,y]} (continues a selected or the last linear dimension)")
            .interactive(|s| Ok(Box::new(ChainM::new(s, false)))),
        CommandSpec::new("dimbaseline", "Baseline", run_baseline)
            .menu(&["Dimension", "Baseline"])
            .alias(&["dba", "dimbase"])
            .params("{points: [[x,y]...], base?: hex, pick?: [x,y], offset?: number}")
            .interactive(|s| Ok(Box::new(ChainM::new(s, true)))),
        CommandSpec::new("qdim", "Quick Dimension", qdim::run)
            .menu(&["Dimension", "Quick Dimension"])
            .params(qdim::PARAMS)
            .interactive(|_| Ok(Box::new(qdim::QDimM::new()))),
        CommandSpec::new("dimarrange", "Arrange Dimension Text", arrange::run)
            .menu(&["Dimension", "Arrange Text"])
            .alias(&["darr"])
            .params("{handles?, side?: [x,y]} (separate labels on parallel dimensions and keep manual placements)")
            .interactive(|_| Ok(Box::new(arrange::ArrangeM::default()))),
        CommandSpec::new("dimstyle.preview", "Preview Dimension Style", preview_style)
            .params("{name, fields?: {<dimension style fields>}}")
            .noundo(),
        CommandSpec::new("dim", "Smart Dimension", smart::run)
            .menu(&["Dimension", "Dimension"])
            .params("{object: hex, pick?: [x,y], at} | {p1, p2, at, rotation?, text?}")
            .interactive(|_| Ok(Box::new(smart::SmartDim::default()))),
        CommandSpec::new("mleader", "Multileader", run_mleader)
            .menu(&["Dimension", "Multileader"])
            .alias(&["mld"])
            .params("{points: [[arrow], ..., [landing]] ([location] with leaderType none), text?, leaderType?: straight|spline|none, block?: name, blockAttach?: center|insertion}")
            .interactive(|s| Ok(Box::new(MLeaderM::new(s)))),
        CommandSpec::new("leader", "Leader", run_leader)
            .alias(&["lead"])
            .params("{points: [[x,y]...], text?}")
            .interactive(|_| Ok(Box::new(leader::LeaderM::default()))),
        CommandSpec::new("dimstyle.update", "Update", run_update)
            .menu(&["Dimension", "Update"])
            .params("{handles?}")
            .interactive(|_| Ok(Box::new(SelectRun::new("dimstyle.update", "DIMSTYLE")))),
        CommandSpec::new("dimoverride", "Override", run_override)
            .menu(&["Dimension", "Override"])
            .alias(&["dov", "dimover"])
            .params("{handles?, <DimStyle fields or DIM* variables: values>, clear?: bool, text?: override text}")
            .interactive(|s| Ok(Box::new(OverrideM::new(s)))),
        CommandSpec::new("dimreassociate", "Reassociate Dimensions", run_reassociate)
            .menu(&["Dimension", "Reassociate Dimensions"])
            .alias(&["dre"])
            .params("{handles?} (dimensions; attaches their definition points to the objects under them)")
            .interactive(|_| Ok(Box::new(SelectRun::new("dimreassociate", "DIMREASSOCIATE")))),
        CommandSpec::new("dimdisassociate", "Disassociate Dimensions", run_disassociate)
            .alias(&["dda"])
            .params("{handles?}")
            .interactive(|_| Ok(Box::new(SelectRun::new("dimdisassociate", "DIMDISASSOCIATE")))),
        CommandSpec::new("dimtedit.home", "Home", |s, p| run_tedit(s, p, "home")).menu(&["Dimension", "Align Text", "Home"]).params("{handles?}"),
        CommandSpec::new("dimtedit.angle", "Angle", |s, p| run_tedit(s, p, "angle"))
            .menu(&["Dimension", "Align Text", "Angle"])
            .params("{handles?, angle: degrees}")
            .interactive(|_| Ok(Box::new(tedit::TEditM::angle()))),
        CommandSpec::new("dimtedit.left", "Left", |s, p| run_tedit(s, p, "left")).menu(&["Dimension", "Align Text", "Left"]).params("{handles?}"),
        CommandSpec::new("dimtedit.center", "Center", |s, p| run_tedit(s, p, "center"))
            .menu(&["Dimension", "Align Text", "Center"])
            .params("{handles?}"),
        CommandSpec::new("dimtedit.right", "Right", |s, p| run_tedit(s, p, "right")).menu(&["Dimension", "Align Text", "Right"]).params("{handles?}"),
        CommandSpec::new("dimtedit", "Dimension Text Edit", run_dimtedit)
            .alias(&["dimted"])
            .params("{handles?, at?: [x,y], mode?: home|angle|left|center|right, angle?}")
            .interactive(|_| Ok(Box::new(tedit::TEditM::default()))),
        CommandSpec::new("dimspace", "Dimension Space", run_dimspace)
            .menu(&["Dimension", "Dimension Space"])
            .params("{base: hex, handles: [hex], spacing?: number (default: twice the effective text height)}")
            .interactive(|_| Ok(Box::new(DimSpaceM::default()))),
    ]
    .into_iter()
    .chain(dimedit::specs())
    .collect()
}

/// Two adjoining sample spans, using the same geometry and font metrics as
/// the drawing. The style dialog only fits the returned ink in its SVG view.
fn preview_style(s: &mut Session, p: &Value) -> Result<Value> {
    let d = s.doc()?;
    let name = str_param(p, "name").ok_or_else(|| bad("dimstyle.preview", "Choose a style."))?;
    let mut st = d.dim_style(name).cloned().ok_or_else(|| bad("dimstyle.preview", "Unknown style."))?;
    if let Some(fields) = p.get("fields").and_then(Value::as_object) {
        let rejected = st.apply_fields(fields);
        if !rejected.is_empty() {
            return Err(bad("dimstyle.preview", format!("Check {}", rejected.join(", "))));
        }
    }
    let font = cadcraft_render::dim_text(d, &st);
    let factor = st.effective_scale(d.header.f64("DIMSCALE", 1.));
    let th = if font.fixed_height > 0. { font.fixed_height } else { st.text_height * factor };
    let mut strokes = Vec::new();
    let mut fills = Vec::new();
    for (start, end) in [(0., 14.), (14., 18.)] {
        let EntityKind::Dimension(mut dm) = dim(s, DimKind::Linear { rotation: 0. }, Vec2::new(end, 3.) * th,
            Vec2::X * (start * th), Vec2::X * (end * th), Vec2::ZERO, "") else { continue };
        dm.overrides.clear();
        let g = cadcraft_render::dimension_geometry_with(&dm, &st, factor, &font);
        strokes.extend(g.lines);
        strokes.extend(g.text);
        strokes.extend(g.text_glyphs.into_iter().flatten());
        fills.extend(g.fills);
    }
    Ok(json!({ "lines": strokes, "fills": fills, "textHeight": th, "arrowSize": st.arrow_size * factor, "screenHeight": th / s.pixel_size() }))
}

/// QDIM: its modes and prompts.
#[path = "annotate_qdim.rs"]
mod qdim;

#[path = "annotate_tedit.rs"]
mod tedit;

#[path = "annotate_dimedit.rs"]
mod dimedit;

#[cfg(test)]
mod tests;
