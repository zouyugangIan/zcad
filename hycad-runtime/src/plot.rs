//! The PDF and its preview share a single clipped, paper-space display list.
use crate::{
    CadRuntime, Result, RuntimeError,
    doc::{Space, color::Rgb},
    geom::{Bounds2, Vec2},
};
use cadcraft_engine::{
    fonts,
    render::{self, Kind},
};
use std::fmt::Write;

const POINTS_PER_MM: f64 = 72. / 25.4;

pub fn register_font(family: &str, bytes: &[u8]) {
    fonts::ttf::register(family, bytes.to_vec());
    if family == "Noto Sans SC" {
        fonts::ttf::set_fallback_fonts(family);
    }
}

pub struct SheetPlot {
    list: render::DisplayList,
    sheet: render::Sheet,
    units_per_mm: f64,
    monochrome: bool,
}

#[derive(Default, Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlotArea {
    #[default]
    Extents,
    Display,
    /// Opposite screen corners in world coordinates, with the current twist.
    Window([[f64; 2]; 2]),
}

#[derive(Debug, serde::Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelPlot {
    pub area: PlotArea,
    pub paper: String,
    pub landscape: bool,
    pub margin: f64,
    /// Drawing units per printed mm. None fits to the printable area.
    pub units_per_mm: Option<f64>,
    pub lineweights: bool,
    pub monochrome: bool,
}

impl Default for ModelPlot {
    fn default() -> Self {
        Self {
            area: PlotArea::Extents,
            paper: "A4".into(),
            landscape: true,
            margin: 5.,
            units_per_mm: None,
            lineweights: true,
            monochrome: false,
        }
    }
}

impl CadRuntime {
    pub fn plot(&self, paper: &str, landscape: bool) -> Result<SheetPlot> {
        if self.block_edit().is_some() {
            return Err(RuntimeError::Invalid(
                "Close the block editor before plotting.".into(),
            ));
        }
        let space = self.display_space();
        let Space::Paper(name) = &space else {
            return self.plot_model(&ModelPlot {
                paper: if paper.is_empty() {
                    "A4".into()
                } else {
                    paper.into()
                },
                landscape,
                ..Default::default()
            });
        };
        let mut d = self.drawing()?.clone();
        let page = &mut d
            .layouts
            .iter_mut()
            .find(|l| l.name == *name)
            .ok_or_else(|| RuntimeError::Invalid("Missing layout".into()))?
            .page;
        if !paper.is_empty() {
            (page.width_mm, page.height_mm) = match paper {
                "A4" => (210., 297.),
                "A3" => (297., 420.),
                _ => {
                    return Err(RuntimeError::Invalid(
                        "Choose A3, A4 or the layout sheet.".into(),
                    ));
                }
            };
            page.landscape = landscape;
        }
        let lineweights = page.lineweights;
        let sheet = render::sheet(&d, name)
            .ok_or_else(|| RuntimeError::Invalid("No paper setup".into()))?;
        let opts = render::Options {
            lineweights,
            tolerance: 0.01 / sheet.unit_mm,
            ..Default::default()
        };
        let list = render::build_plot(&d, &space, &opts);
        SheetPlot::checked(list, sheet, 1. / sheet.unit_mm, false)
    }

    pub fn plot_model(&self, settings: &ModelPlot) -> Result<SheetPlot> {
        let invalid = |msg: &str| RuntimeError::Invalid(msg.into());
        if self.display_space() != Space::Model || self.block_edit().is_some() {
            return Err(invalid(
                "Choose Model and close block editing before plotting.",
            ));
        }
        let paper =
            render::paper_size(&settings.paper).ok_or_else(|| invalid("Unknown paper size."))?;
        let mut size = Vec2::new(paper.width_mm, paper.height_mm);
        if settings.landscape {
            size = Vec2::new(size.y, size.x);
        }
        let m = settings.margin;
        if !m.is_finite() || m < 0. || m * 2. >= size.x.min(size.y) {
            return Err(invalid("Margins leave no printable area."));
        }
        if settings
            .units_per_mm
            .is_some_and(|n| !n.is_finite() || n <= 0.)
        {
            return Err(invalid("Enter a positive scale in drawing units per mm."));
        }
        let margin = Vec2::new(m, m);
        let mut sheet = render::Sheet {
            size,
            printable: Bounds2::new(margin, size - margin),
            unit_mm: 1.,
        };
        let view = self.view()?;
        let window = match settings.area {
            PlotArea::Extents => None,
            PlotArea::Display => {
                let (w, h) = self.session.viewport_px;
                Some((view.center, Vec2::new(view.height * w / h, view.height)))
            }
            PlotArea::Window([[x1, y1], [x2, y2]]) => {
                let a = Vec2::new(x1, y1);
                let b = Vec2::new(x2, y2);
                let span = (b - a).rotate(view.twist);
                let span = Vec2::new(span.x.abs(), span.y.abs());
                if !a.is_finite()
                    || !b.is_finite()
                    || !span.is_finite()
                    || span.x <= 0.
                    || span.y <= 0.
                {
                    return Err(invalid(
                        "Choose two opposite corners of a non-empty window.",
                    ));
                }
                Some((Bounds2::new(a, b).center(), span))
            }
        };
        let opts = render::Options {
            lineweights: settings.lineweights,
            tolerance: settings
                .units_per_mm
                .map_or(0.001, |n| (n * 0.01).max(1e-10)),
            // Avoid expanding every off-screen hatch when plotting a detail.
            view: window.map(|(center, span)| {
                let half = span * 0.5;
                Bounds2::from_points(
                    Bounds2::new(-half, half)
                        .corners()
                        .map(|p| center + p.rotate(-view.twist)),
                )
            }),
            ..Default::default()
        };
        let mut list = render::build_plot(self.drawing()?, &Space::Model, &opts);
        if let Some((origin, span)) = window {
            // Translate before rotating to retain detail at large coordinates.
            // Infinite primitives store a direction as their second vertex.
            for p in &list.prims {
                let start = p.start as usize;
                let buffer = if matches!(p.kind, Kind::Tris | Kind::Mask) {
                    &mut list.tris
                } else {
                    &mut list.verts
                };
                for (i, point) in buffer[start..start + p.len as usize].iter_mut().enumerate() {
                    if !(i == 1 && matches!(p.kind, Kind::Infinite { .. })) {
                        *point -= origin;
                    }
                    *point = point.rotate(view.twist);
                }
            }
            list = render::clip_rect(&list, Bounds2::new(span * (-0.5), span * 0.5));
        }
        // Use printable primitives, not drawing extents that include off and
        // non-plot layers. Blank space in a chosen window stays on the sheet.
        let bounds = Bounds2::from_points(list.verts.iter().chain(&list.tris).copied());
        let (center, span) = window.map_or(
            (bounds.center(), Vec2::new(bounds.width(), bounds.height())),
            |(_, size)| (Vec2::ZERO, size),
        );
        let pen = if window.is_none() {
            list.prims
                .iter()
                .map(|p| f64::from(p.lw))
                .fold(0.08, f64::max)
        } else {
            0.
        };
        let available = sheet.printable.max - sheet.printable.min - Vec2::new(pen, pen);
        if available.x <= 0. || available.y <= 0. {
            return Err(invalid("Margins leave no room for lineweights."));
        }
        let fit = (span.x / available.x).max(span.y / available.y);
        let units = settings
            .units_per_mm
            .unwrap_or(if fit > 0. { fit } else { 1. });
        if !fit.is_finite() || units < fit * (1. - 1e-10) {
            return Err(invalid(
                "Area exceeds the sheet at this scale. Use Fit, a larger sheet or a higher denominator.",
            ));
        }
        if window.is_some() {
            let half = span * (0.5 / units);
            sheet.printable = Bounds2::new(size * 0.5 - half, size * 0.5 + half);
        }
        for point in list.verts.iter_mut().chain(&mut list.tris) {
            *point = (*point - center) / units + size * 0.5;
        }
        SheetPlot::checked(list, sheet, units, settings.monochrome)
    }
}

impl SheetPlot {
    pub fn units_per_mm(&self) -> f64 {
        self.units_per_mm
    }

    fn checked(
        list: render::DisplayList,
        sheet: render::Sheet,
        units_per_mm: f64,
        monochrome: bool,
    ) -> Result<Self> {
        if list.truncated || !list.plot_errors.is_empty() {
            return Err(RuntimeError::Invalid(format!(
                "Plot incomplete ({}). {}",
                if list.truncated {
                    "expansion limit"
                } else {
                    "unsupported objects"
                },
                list.plot_errors.into_iter().collect::<Vec<_>>().join(", ")
            )));
        }
        if list.prims.is_empty() {
            return Err(RuntimeError::Invalid(
                "Selected area contains no printable geometry.".into(),
            ));
        }
        for p in &list.prims {
            if matches!(p.kind, Kind::Image { .. } | Kind::Infinite { .. })
                || list.points(p).iter().any(|v| !v.is_finite())
            {
                return Err(RuntimeError::Invalid(format!(
                    "Unsupported {:?} #{}",
                    p.kind,
                    p.handle.hex()
                )));
            }
        }
        if !sheet.size.is_finite()
            || !sheet.printable.min.is_finite()
            || !sheet.printable.max.is_finite()
            || sheet.printable.width() <= 0.
            || sheet.printable.height() <= 0.
        {
            return Err(RuntimeError::Invalid("Invalid printable area.".into()));
        }
        Ok(Self {
            list,
            sheet,
            units_per_mm,
            monochrome,
        })
    }
}

impl SheetPlot {
    fn render(&self, svg: bool) -> String {
        let sheet = self.sheet;
        let area = sheet.printable;
        let (w, h) = (sheet.size.x, sheet.size.y);
        let (x, y, a, b) = (area.min.x, area.min.y, area.width(), area.height());
        let mut out = String::new();
        if svg {
            let _ = writeln!(
                out,
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="white"/><clipPath id="margin"><rect x="{x}" y="{y}" width="{a}" height="{b}"/></clipPath><g transform="translate(0 {h}) scale(1 -1)" clip-path="url(#margin)">"#
            );
        } else {
            let scale = sheet.unit_mm * POINTS_PER_MM;
            let _ = writeln!(
                out,
                "q {scale:.10} 0 0 {scale:.10} 0 0 cm {x:.6} {y:.6} {a:.6} {b:.6} re W n"
            );
        }
        for p in &self.list.prims {
            let Rgb(r, g, b) = if matches!(p.kind, Kind::Mask) {
                Rgb(255, 255, 255)
            } else if self.monochrome {
                Rgb(0, 0, 0)
            } else {
                p.display_rgb(Rgb(255, 255, 255))
            };
            let width = f64::from(p.lw).max(0.08) / sheet.unit_mm;
            let stroke = matches!(p.kind, Kind::Polyline);
            if svg {
                let color = format!("rgb({r},{g},{b})");
                if stroke {
                    let _ = write!(
                        out,
                        r#"<path fill="none" stroke="{color}" stroke-width="{width}" d=""#
                    );
                } else {
                    let _ = write!(out, r#"<path fill="{color}" d=""#);
                }
            } else {
                let op = if stroke { "RG" } else { "rg" };
                let _ = writeln!(
                    out,
                    "{:.5} {:.5} {:.5} {op} {width:.6} w",
                    r as f64 / 255.,
                    g as f64 / 255.,
                    b as f64 / 255.
                );
            }
            let mut vertex = |start: bool, x: f64, y: f64| {
                if svg {
                    let _ = write!(out, "{}{x:.6} {y:.6} ", if start { "M" } else { "L" });
                } else {
                    let _ = write!(out, "{x:.6} {y:.6} {} ", if start { "m" } else { "l" });
                }
            };
            for (i, pt) in self.list.points(p).iter().enumerate() {
                if matches!(p.kind, Kind::Point) {
                    let r = width / 2.;
                    vertex(true, pt.x - r, pt.y - r);
                    vertex(false, pt.x + r, pt.y - r);
                    vertex(false, pt.x + r, pt.y + r);
                    vertex(false, pt.x - r, pt.y + r);
                } else {
                    vertex(if stroke { i == 0 } else { i % 3 == 0 }, pt.x, pt.y);
                }
            }
            out.push_str(if svg {
                "\"/>\n"
            } else if stroke {
                "S\n"
            } else {
                "f\n"
            });
        }
        out.push_str(if svg { "</g></svg>" } else { "Q\n" });
        out
    }
    pub fn preview(&self) -> String {
        self.render(true)
    }

    pub fn pdf(&self) -> Vec<u8> {
        let size = self.sheet.size * (self.sheet.unit_mm * POINTS_PER_MM);
        let content = self.render(false);
        let mut pdf = String::from("%PDF-1.4\n");
        let mut xref = String::from("xref\n0 5\n0000000000 65535 f \n");
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintScaling /None >> >>"
                .to_owned(),
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.6} {:.6}] /Contents 4 0 R /Resources << >> >>",
                size.x, size.y
            ),
            format!(
                "<< /Length {} >>\nstream\n{content}endstream",
                content.len()
            ),
        ];
        for (i, obj) in objects.iter().enumerate() {
            let _ = writeln!(xref, "{:010} 00000 n ", pdf.len());
            let _ = writeln!(pdf, "{} 0 obj\n{obj}\nendobj", i + 1);
        }
        let start = pdf.len();
        let _ = writeln!(
            pdf,
            "{xref}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF"
        );
        pdf.into_bytes()
    }
}
