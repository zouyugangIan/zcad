//! Guided endpoint repairs. Preview and commit use exactly the same spatial
//! query. The host sends opaque choices, never replacement geometry.
use super::{CommandSpec, bad};
use crate::{Result, Session};
use cadcraft_doc::{EntityKind, Handle, Space};
use cadcraft_geom::{Vec2, Vec3};
use rstar::{
    AABB, RTree,
    primitives::{GeomWithData, Rectangle},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

const CMD: &str = "geometrycleanup";
const MAX_SEGMENTS: usize = 250_000;
const MAX_CHECKS: usize = 2_000_000;
const MAX_ISSUES: usize = 500;
const EPS: f64 = 1e-9;

pub(super) fn spec() -> CommandSpec {
    CommandSpec::new(CMD,"Geometry Cleanup",run)
        .menu(&["Modify","Geometry Cleanup"])
        .alias(&["geometrycleanupopen","cleanup"])
        .params("{tolerance?, angle?: degrees, selectionOnly?, kinds?: [gap|overshoot|undershoot|angle], fixes?: [{id,option}]} → scan or apply reviewed endpoint repairs")
}

#[derive(Clone, Copy)]
struct Edge {
    handle: Handle,
    start: usize,
    points: [Vec2; 2],
    z: f64,
    free: [bool; 2],
}

impl Edge {
    fn end(self, i: usize) -> End {
        End {
            handle: self.handle,
            vertex: self.start + i,
            point: self.points[i],
            base: self.points[1 - i],
        }
    }
}

#[derive(Clone, Copy)]
struct End {
    handle: Handle,
    vertex: usize,
    point: Vec2,
    base: Vec2,
}

#[derive(Serialize)]
struct Edit {
    handle: String,
    #[serde(skip)]
    target: Handle,
    vertex: usize,
    from: Vec2,
    to: Vec2,
    base: Vec2,
}

impl End {
    fn edit(self, to: Vec2) -> Option<Edit> {
        let v = self.point - self.base;
        if !to.is_finite() || to.near(self.point, EPS) || (to - self.base).dot(v.normalized()) <= EPS {
            return None;
        }
        Some(Edit {
            handle: self.handle.hex(),
            target: self.handle,
            vertex: self.vertex,
            from: self.point,
            base: self.base,
            to,
        })
    }
}

#[derive(Serialize)]
struct Fix {
    label: String,
    edits: Vec<Edit>,
}

#[derive(Serialize)]
struct Issue {
    id: String,
    kind: &'static str,
    measure: f64,
    layer: String,
    options: Vec<Fix>,
    #[serde(skip)]
    owners: Vec<Handle>,
}

fn option(label: String, edit: Option<Edit>) -> Option<Fix> {
    Some(Fix {
        label,
        edits: vec![edit?],
    })
}

type Index = RTree<GeomWithData<Rectangle<[f64; 2]>, usize>>;

fn box_at(p: Vec2, t: f64) -> AABB<[f64; 2]> {
    AABB::from_corners([p.x - t, p.y - t], [p.x + t, p.y + t])
}

struct Scan {
    edges: Vec<Edge>,
    index: Index,
    kinds: HashSet<String>,
    tol: f64,
    angle: f64,
    checks: usize,
}

impl Scan {
    fn neighbours(&mut self, index: usize, side: usize) -> Result<Option<Vec<usize>>> {
        let edge = self.edges[index];
        let end = edge.end(side);
        let mut hits = vec![];
        for entry in self.index.locate_in_envelope_intersecting(box_at(end.point, self.tol)) {
            self.checks += 1;
            if self.checks > MAX_CHECKS {
                return Err(bad(CMD, "Dense geometry. Reduce the tolerance or scan a smaller selection."));
            }
            let other = self.edges[entry.data];
            if entry.data == index || (edge.z - other.z).abs() > EPS {
                continue;
            }
            let [a, b] = other.points;
            let u = (b - a).normalized();
            let near = a + u * (end.point - a).dot(u).clamp(0., a.dist(b));
            // Never detach an existing junction in order to fix another one.
            if end.point.near(near, EPS) {
                return Ok(None);
            }
            if edge.handle != other.handle && end.point.near(near, self.tol) {
                hits.push(entry.data);
            }
        }
        hits.sort_unstable();
        Ok(Some(hits))
    }

    fn issues(&mut self, s: &Session) -> Result<Vec<Issue>> {
        let doc = s.doc()?;
        let mut out = Vec::new();
        // Check both sides of a gap. If one is already joined only the
        // other endpoint can move. A closed boundary is always read-only.
        let mut joins: HashMap<(usize, usize), bool> = HashMap::new();
        for i in 0..self.edges.len() {
            let edge = self.edges[i];
            for side in 0..2 {
                if !edge.free[side] {
                    continue;
                }
                let end = edge.end(side);
                let Some(hits) = self.neighbours(i, side)? else {
                    continue;
                };
                let angle_begin = out.len();
                let mut seen = HashSet::new();
                for j in hits {
                    if out.len() > MAX_ISSUES {
                        break;
                    }
                    let other = self.edges[j];
                    let [a, b] = other.points;
                    let mut gap = false;
                    for t in 0..2 {
                        let target = other.end(t);
                        let distance = end.point.dist(target.point);
                        if distance > self.tol {
                            continue;
                        }
                        gap = true;
                        if !self.kinds.contains("gap") || distance <= EPS || !seen.insert((target.handle, target.vertex)) {
                            continue;
                        }
                        let movable = if other.free[t] {
                            if let Some(connected) = joins.get(&(j, t)) {
                                !*connected
                            } else {
                                let joint = self.connected(j, t)?;
                                joins.insert((j, t), joint);
                                !joint
                            }
                        } else {
                            false
                        };
                        if movable && j < i {
                            continue;
                        }
                        let mut options = Vec::new();
                        if let Some(fix) = option(
                            format!("Move #{} to #{}", end.handle.hex(), target.handle.hex()),
                            end.edit(target.point),
                        ) {
                            options.push(fix);
                        }
                        if movable {
                            if let Some(fix) = option(
                                format!("Move #{} to #{}", target.handle.hex(), end.handle.hex()),
                                target.edit(end.point),
                            ) {
                                options.push(fix);
                            }
                            let mid = end.point.mid(target.point);
                            if let (Some(x), Some(y)) = (end.edit(mid), target.edit(mid)) {
                                options.push(Fix {
                                    label: "Meet halfway".into(),
                                    edits: vec![x, y],
                                });
                            }
                        }
                        if !options.is_empty() {
                            out.push(Issue {
                                id: format!(
                                    "g-{}-{}-{}-{}",
                                    end.handle.hex(),
                                    end.vertex,
                                    target.handle.hex(),
                                    target.vertex
                                ),
                                kind: "gap",
                                measure: distance,
                                layer: String::new(),
                                options,
                                owners: vec![end.handle, target.handle],
                            });
                        }
                    }
                    if gap {
                        continue;
                    }
                    // Use an actual intersection on the finite target. A
                    // projection onto its infinite extension is not a joint.
                    let dir = (end.point - end.base).normalized();
                    let v = (b - a).normalized();
                    let det = dir.cross(v);
                    if det.abs() < 1e-10 {
                        continue;
                    }
                    let shift = (a - end.point).cross(v) / det;
                    let along = (a - end.point).cross(dir) / det;
                    if !shift.is_finite()
                        || shift.abs() > self.tol
                        || shift.abs() <= EPS
                        || along <= EPS
                        || along >= a.dist(b) - EPS
                    {
                        continue;
                    }
                    let (kind, action) = if shift > 0. {
                        ("undershoot", "Extend")
                    } else {
                        ("overshoot", "Trim")
                    };
                    if !self.kinds.contains(kind) {
                        continue;
                    }
                    if let Some(fix) = option(
                        format!("{action} #{} to #{}", end.handle.hex(), other.handle.hex()),
                        end.edit(end.point + dir * shift),
                    ) {
                        out.push(Issue {
                            id: format!(
                                "{kind}-{}-{}-{}-{}",
                                end.handle.hex(),
                                end.vertex,
                                other.handle.hex(),
                                other.start
                            ),
                            kind,
                            measure: shift.abs(),
                            options: vec![fix],
                            owners: vec![end.handle, other.handle],
                            layer: String::new(),
                        });
                    }
                    if out.len() > MAX_ISSUES {
                        break;
                    }
                }
                if self.kinds.contains("angle") {
                    let delta = end.point - end.base;
                    let angle = delta
                        .x
                        .abs()
                        .min(delta.y.abs())
                        .atan2(delta.x.abs().max(delta.y.abs()))
                        .to_degrees();
                    if angle > 1e-10 && angle <= self.angle {
                        let (label, to) = if delta.x.abs() > delta.y.abs() {
                            ("Horizontal", Vec2::new(end.point.x, end.base.y))
                        } else {
                            ("Vertical", Vec2::new(end.base.x, end.point.y))
                        };
                        if let Some(fix) = option(format!("{label} · move vertex {}", end.vertex + 1), end.edit(to)) {
                            let id = format!("a-{}-{}", end.handle.hex(), edge.start);
                            if let Some(issue) = out[..angle_begin].last_mut().filter(|p| p.id == id) {
                                issue.options.push(fix);
                            } else {
                                out.push(Issue {
                                    id,
                                    kind: "angle",
                                    measure: angle,
                                    options: vec![fix],
                                    owners: vec![end.handle],
                                    layer: String::new(),
                                });
                            }
                        }
                    }
                }
                if out.len() > MAX_ISSUES {
                    break;
                }
            }
            if out.len() > MAX_ISSUES {
                break;
            }
        }
        for issue in &mut out {
            if let Some(e) = doc.entity(issue.owners[0]) {
                issue.layer.clone_from(&e.common.layer);
            }
        }
        Ok(out)
    }

    fn connected(&mut self, index: usize, side: usize) -> Result<bool> {
        let edge = self.edges[index];
        let p = edge.points[side];
        for entry in self.index.locate_in_envelope_intersecting(box_at(p, EPS)) {
            self.checks += 1;
            if self.checks > MAX_CHECKS {
                return Err(bad(CMD, "Dense geometry. Scan a smaller selection."));
            }
            let other = self.edges[entry.data];
            if entry.data == index || (edge.z - other.z).abs() > EPS {
                continue;
            }
            let [a, b] = other.points;
            let u = (b - a).normalized();
            if p.near(a + u * (p - a).dot(u).clamp(0., a.dist(b)), EPS) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let state = s.state()?;
    let d = &state.doc;
    if state.space != Space::Model || state.block_edit.is_some() || d.refedit.is_some() {
        return Err(bad(
            CMD,
            "Return to the Model tab and close block editing to review geometry.",
        ));
    }
    let setting = |key: &str, default: f64, max: f64| -> Result<f64> {
        p.get(key)
            .map_or(Some(default), Value::as_f64)
            .filter(|n| n.is_finite() && *n > EPS && *n <= max)
            .ok_or_else(|| bad(CMD, format!("Enter a positive {key} up to {max}.")))
    };
    let tol = setting("tolerance", 0.1, 1e6)?;
    let angle = setting("angle", 0.1, 10.)?;
    let names = ["gap", "overshoot", "undershoot", "angle"];
    let kinds = match p.get("kinds") {
        None => names.into_iter().map(str::to_owned).collect(),
        Some(Value::Array(a)) if !a.is_empty() && a.iter().all(|v| v.as_str().is_some_and(|k| names.contains(&k))) => {
            a.iter().filter_map(Value::as_str).map(str::to_owned).collect()
        }
        _ => return Err(bad(CMD, "Select at least one valid issue type.")),
    };
    let selected: HashSet<_> = state.selection.iter().copied().collect();
    let scope = p
        .get("selectionOnly")
        .map_or(Some(false), Value::as_bool)
        .ok_or_else(|| bad(CMD, "Invalid scan scope."))?;
    if scope && selected.is_empty() {
        return Err(bad(CMD, "Select objects to check first."));
    }
    let protected: HashSet<_> = d.constraints.iter().flat_map(|c| c.refs.iter().map(|r| r.handle)).collect();
    let mut edges = vec![];
    let mut skipped = 0;
    let mut scanned = 0;
    for e in d.model.iter() {
        let h = e.handle;
        if scope && !selected.contains(&h) || !d.is_visible(e) {
            continue;
        }
        if d.layer(&e.common.layer).is_some_and(|l| l.locked)
            || protected.contains(&h)
            || e.common.extrusion != Vec3::Z
            || e.common.thickness != 0.
        {
            skipped += 1;
            continue;
        }
        let before = edges.len();
        let mut add = |start, points: [Vec2; 2], z: f64, free| -> Result<()> {
            if edges.len() >= MAX_SEGMENTS {
                return Err(bad(CMD, "More than 250,000 segments. Scan a smaller selection."));
            }
            if z.is_finite()
                && points
                    .iter()
                    .all(|pt| pt.is_finite() && pt.x.abs() < 1e100 && pt.y.abs() < 1e100)
                && !points[0].near(points[1], EPS)
            {
                edges.push(Edge {
                    handle: h,
                    start,
                    points,
                    z,
                    free,
                });
            }
            Ok(())
        };
        match &e.kind {
            EntityKind::Line(l) if l.a.z == l.b.z => add(0, [l.a.xy(), l.b.xy()], l.a.z, [true, true])?,
            EntityKind::LwPolyline(poly) if poly.vertices.len() >= 2 => {
                let n = poly.vertices.len();
                for i in 0..(n - 1 + usize::from(poly.closed)) {
                    let a = poly.vertices[i];
                    let b = poly.vertices[(i + 1) % n];
                    if a.bulge == 0. {
                        add(
                            i,
                            [a.p, b.p],
                            poly.elevation,
                            [!poly.closed && i == 0, !poly.closed && i + 2 == n],
                        )?;
                    }
                }
            }
            _ => {}
        }
        if before == edges.len() {
            skipped += 1;
        } else {
            scanned += 1;
        }
    }
    let entries = edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let [a, b] = e.points;
            GeomWithData::new(Rectangle::from_corners([a.x, a.y], [b.x, b.y]), i)
        })
        .collect();
    let mut scan = Scan {
        edges,
        index: RTree::bulk_load(entries),
        kinds,
        tol,
        angle,
        checks: 0,
    };
    let mut issues = scan.issues(s)?;
    let truncated = issues.len() > MAX_ISSUES;
    issues.truncate(MAX_ISSUES);
    let Some(choices) = p.get("fixes") else {
        return Ok(
            json!({"issues":issues,"scanned":scanned,"skipped":skipped,"truncated":truncated,"segments":scan.edges.len()}),
        );
    };
    let choices = choices
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= MAX_ISSUES)
        .ok_or_else(|| bad(CMD, "Choose one or more repairs."))?;
    // A proposed fix may use another endpoint as a stationary reference.
    // Validate the whole batch before borrowing the writable document.
    let mut writers = HashSet::new();
    let mut readers = HashSet::new();
    let mut edits = vec![];
    for choice in choices {
        let id = choice.get("id").and_then(Value::as_str).unwrap_or_default();
        let issue = issues
            .iter()
            .find(|i| i.id == id)
            .ok_or_else(|| bad(CMD, "The scan changed. Review it again."))?;
        let fix = choice
            .get("option")
            .and_then(Value::as_u64)
            .and_then(|i| usize::try_from(i).ok())
            .and_then(|i| issue.options.get(i))
            .ok_or_else(|| bad(CMD, "Unknown repair option."))?;
        if issue.owners.iter().any(|h| writers.contains(h)) || fix.edits.iter().any(|e| readers.contains(&e.target)) {
            return Err(bad(CMD, "Two repairs affect the same object. Apply one, then rescan."));
        }
        readers.extend(issue.owners.iter().copied());
        for edit in &fix.edits {
            writers.insert(edit.target);
            edits.push(edit);
        }
    }
    let d = s.doc_mut()?;
    for edit in edits {
        d.modify_entity(edit.target, |entity| match &mut entity.kind {
            EntityKind::Line(l) => {
                let v = if edit.vertex == 0 { &mut l.a } else { &mut l.b };
                *v = edit.to.to3(v.z);
            }
            EntityKind::LwPolyline(poly) => poly.vertices[edit.vertex].p = edit.to,
            _ => unreachable!("only straight endpoints generate edits"),
        })?;
    }
    Ok(json!({"changed":writers.len(),"fixed":choices.len()}))
}
