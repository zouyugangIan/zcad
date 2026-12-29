//! Build a paste ghost once, in coordinates relative to the insertion point.
//! The host caches these paths and only changes the camera transform on moves.
use crate::{CadRuntime, Result, geom::Vec2};
use cadcraft_engine::{cmd::clipboard, render::{self, Kind}};
use serde_json::{Value,json};
use std::fmt::Write;

// A large selection gets an honest outline of the full extent, never a
// misleading preview of just the first N objects. Paste still inserts them all.
const MAX_OBJECTS: usize = 500;
const MAX_VERTICES: usize = 40_000;

fn path(out: &mut String, pts: &[Vec2], base: Vec2, close: bool) {
    for (i,p) in pts.iter().enumerate() {
        let offset = *p - base;
        let _ = write!(out,"{}{} {} ",if i == 0 {'M'} else {'L'},offset.x,offset.y);
    }
    if close {out.push('Z');}
}

impl CadRuntime {
    pub fn clipboard_preview(&self) -> Result<Value> {
        let Some(source) = &self.session.clipboard_source else {return Ok(Value::Null)};
        let count = self.session.clipboard.len();
        let base = self.session.clipboard_base;
        let outline = || {
            let mut edges = String::new();
            let b = source.bounds;
            if b.min.is_finite() && b.max.is_finite() {
                path(&mut edges, &b.corners(), base, true);
            }
            json!({"edges":edges,"fill":"","outline":true,"count":count})
        };
        if count > MAX_OBJECTS { return Ok(outline()); }

        let (d, entities) = clipboard::preview_scene(&self.session)?;
        let pixel = self.session.pixel_size();
        let list = render::build_entities(&d, entities.iter(), &render::Options{
            tolerance: (pixel * 0.4).max(1e-9),
            linetypes:false,
            min_dash:2.*pixel,
            hatch_run_limit:std::num::NonZeroUsize::new(2000),
            ..Default::default()
        });
        if list.truncated || list.verts.len()+list.tris.len() > MAX_VERTICES || list.prims.is_empty() {
            return Ok(outline());
        }
        let mut edges = String::new();
        let mut fill = String::new();
        for prim in &list.prims {
            let pts = list.points(prim);
            if pts.iter().any(|p| !p.is_finite()) {return Ok(outline());}
            match prim.kind {
                Kind::Tris | Kind::Mask => {
                    for tri in pts.chunks_exact(3) { path(&mut fill,tri,base,true); }
                }
                Kind::Polyline => path(&mut edges,pts,base,false),
                Kind::Image{..} => path(&mut edges,pts,base,true),
                Kind::Point => {
                    if let Some(&at) = pts.first() {
                        let arm = Vec2::new(2. * pixel,0.);
                        path(&mut edges,&[at-arm,at+arm],base,false);
                    }
                }
                Kind::Infinite{..} => return Ok(outline()),
            }
        }
        Ok(json!({"edges":edges,"fill":fill,"outline":false,"count":count}))
    }
}
