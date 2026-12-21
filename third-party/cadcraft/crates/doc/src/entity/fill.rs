use super::common::Handle;
use super::{Color, Deserialize, PolyVertex, Serialize, Vec2, one};

/// Original DXF edge groups, plus spans for resampling elliptic arcs. The
/// vertices also serve as a validity check after grip, transform or boundary edits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HatchEdges {
    pub tags: Vec<crate::RawTag>,
    pub original: Vec<PolyVertex>,
    pub ellipses: Vec<(usize, usize, cadcraft_geom::Ellipse, bool)>,
}

impl HatchLoop {
    pub fn unmodified_edges(&self) -> Option<&HatchEdges> {
        self.edges.as_deref().filter(|edges| edges.original == self.vertices)
    }

    pub fn tessellate(&self, tolerance: f64) -> Vec<Vec2> {
        let mut vertices = self.vertices.clone();
        if let Some(edges) = self.unmodified_edges() {
            let mut next = Vec::new();
            let mut cursor = 0;
            for &(first, end, ellipse, ccw) in &edges.ellipses {
                if first < cursor || end > vertices.len() || end <= first {
                    continue;
                }
                next.extend_from_slice(&vertices[cursor..first]);
                let mut points = Vec::new();
                ellipse.tessellate(tolerance.max(ellipse.major.len() * 1e-9), &mut points);
                if !ccw {
                    points.reverse();
                }
                if let Some(last) = next.last()
                    && points.first().is_some_and(|p| last.p.near(*p, 1e-9))
                {
                    points.remove(0);
                }
                next.extend(points.into_iter().map(PolyVertex::new));
                if let Some(last) = next.last_mut() {
                    last.bulge = vertices[end - 1].bulge;
                }
                cursor = end;
            }
            next.extend_from_slice(&vertices[cursor..]);
            vertices = next;
        }
        cadcraft_geom::Polyline { vertices, closed: true }.tessellate(tolerance)
    }
}

/// A hatch boundary loop: closed polyline with bulges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HatchLoop {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edges: Option<Box<HatchEdges>>,
    pub vertices: Vec<PolyVertex>,
    #[serde(default)]
    pub outer: bool,
    /// The objects the loop was made from (DXF group 97 count, 330 handles): an associative
    /// hatch re-fills the loop from them when they change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Handle>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hatch {
    pub pattern: String,
    pub solid: bool,
    pub loops: Vec<HatchLoop>,
    #[serde(default = "one")]
    pub scale: f64,
    #[serde(default)]
    pub angle: f64,
    #[serde(default)]
    pub associative: bool,
    /// 0 normal (odd parity), 1 outer, 2 ignore.
    #[serde(default)]
    pub style: u8,
    #[serde(default)]
    pub elevation: f64,
    /// Gradient fill: name + second colour.
    #[serde(default)]
    pub gradient: Option<Gradient>,
    #[serde(default)]
    pub origin: Vec2,
    #[serde(default)]
    pub background: Option<Color>,
    /// The pattern's line families as a file defined them, for a pattern that isn't in the
    /// standard library (unit scale and angle, like the library's; empty otherwise).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pattern_lines: Vec<crate::library::PatternLine>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gradient {
    pub name: String,
    pub color1: Color,
    pub color2: Color,
    #[serde(default)]
    pub angle: f64,
    #[serde(default)]
    pub centered: bool,
}
