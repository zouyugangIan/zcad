use cadcraft_geom::Bounds2;

use super::{Deserialize, Serialize, Vec2};

/// A 2D view of a space: world centre and visible height in drawing units, and the view twist
/// (VIEWTWIST, DVIEW TWist): how far the view is turned on screen, in radians counterclockwise
/// (the drawing appears turned by `twist`; 0 is the plain plan view).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub center: Vec2,
    pub height: f64,
    #[serde(default)]
    pub twist: f64,
}

impl Default for View {
    fn default() -> Self {
        View { center: Vec2::new(6.0, 4.5), height: 10.0, twist: 0.0 }
    }
}

impl View {
    pub fn world_at_pixel(self, pixel: Vec2, viewport: (f64, f64)) -> Vec2 {
        let (width, height) = viewport;
        let offset = Vec2::new(pixel.x - width * 0.5, height * 0.5 - pixel.y);
        self.center + (offset * (self.height / height)).rotate(-self.twist)
    }

    pub fn pixel_at_world(self, point: Vec2, viewport: (f64, f64)) -> Vec2 {
        let (width, height) = viewport;
        let local = (point - self.center).rotate(self.twist) * (height / self.height);
        Vec2::new(width * 0.5 + local.x, height * 0.5 - local.y)
    }

    /// Keep a model point at the same pixel as the magnification changes.
    pub fn zoomed_about(self, factor: f64, about: Vec2) -> Self {
        if factor == 1.0 {
            return self;
        }
        let height = (self.height / factor).clamp(1e-9, 1e12);
        let center = self.center + (about - self.center) * (1.0 - height / self.height);
        Self { center, height, ..self }
    }

    /// Box `b` (world) as a view turned by `twist` shows it: the world centre of the box it
    /// makes on screen, and that box's width and height (`b`'s own when there is no twist).
    pub fn twisted_box(b: Bounds2, twist: f64) -> (Vec2, f64, f64) {
        if twist == 0.0 || !twist.is_finite() {
            return (b.center(), b.width(), b.height());
        }
        let (sin, cos) = twist.sin_cos();
        let (w, h) = (b.width(), b.height());
        (b.center(), w * cos.abs() + h * sin.abs(), w * sin.abs() + h * cos.abs())
    }
}

pub(crate) fn usable_view(v: &View) -> bool {
    v.center.is_finite() && v.height.is_finite() && v.height > 1e-12 && v.twist.is_finite()
}

/// The view drawing `d` was saved at, when it records a usable one: OPEN opens on it, and nothing
/// after the open (resolving xrefs, the UI's first frame) fits the extents over it.
pub(crate) fn saved_view(d: &cadcraft_doc::Drawing) -> Option<View> {
    d.header.saved_view().map(|(center, height)| View { center, height, twist: 0.0 }).filter(usable_view)
}

/// Tiled model viewports (VPORTS): the session side of the drawing's `*Active` configuration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelTiles {
    /// The tile corners these views belong to (when the drawing's tiles change, by VPORTS or
    /// undo, its views take over).
    pub rects: Vec<(Vec2, Vec2)>,
    /// Each tile's view; the current tile shows the model space view itself.
    pub views: Vec<View>,
    /// The current tile.
    pub active: usize,
}

/// One tile of the model space drawing area, for the UI ([`Session::model_tiles`]): its corners
/// as fractions of the drawing area (0,0 lower left) and its view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelTile {
    pub min: Vec2,
    pub max: Vec2,
    pub view: View,
    pub active: bool,
}
