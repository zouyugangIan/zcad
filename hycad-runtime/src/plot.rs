//! The PDF and its preview share a single clipped, paper-space display list.
use crate::{
    CadRuntime, Result, RuntimeError,
    doc::{Space, color::Rgb},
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
}

impl CadRuntime {
    pub fn plot(&self, paper: &str, landscape: bool) -> Result<SheetPlot> {
        let space = self.display_space();
        let Space::Paper(name) = &space else {
            return Err(RuntimeError::Invalid("Choose a paper layout first.".into()));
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
                "Layout contains no printable geometry.".into(),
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
        Ok(SheetPlot { list, sheet })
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
