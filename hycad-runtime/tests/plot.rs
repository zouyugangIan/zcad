use hycad_runtime::{
    CadRuntime, ModelPlot, PlotArea,
    doc::{self, EntityKind, Space},
    geom::{Vec2, Vec3},
};
use serde_json::json;
#[test]
fn vector_sheet_keeps_two_viewport_scales_and_title() {
    let mut d = doc::Drawing::new_metric();
    let space = Space::Paper("Layout1".into());
    let mut add_line = |layer: &str, y: f64| {
        d.ensure_layer(layer);
        d.add(
            &Space::Model,
            doc::Common {
                layer: layer.into(),
                ..Default::default()
            },
            EntityKind::Line(doc::Line {
                a: Vec3::new(0., y, 0.),
                b: Vec3::new(1000., y, 0.),
            }),
        )
        .unwrap();
    };
    add_line("0", 0.);
    add_line("frozen", 100.);
    add_line("no_plot", -100.);
    d.layer_mut("no_plot").unwrap().plot = false;
    for (id, x, scale) in [(2, 50., 50.), (3, 150., 100.)] {
        d.add(
            &space,
            Default::default(),
            EntityKind::Viewport(doc::Viewport {
                center: Vec3::new(x, 100., 0.),
                width: 60.,
                height: 40.,
                view_center: Vec2::new(500., 0.),
                view_height: 40. * scale,
                id,
                frozen_layers: vec!["frozen".into()],
                on: true,
                ..Default::default()
            }),
        )
        .unwrap();
    }
    let mut r = CadRuntime::new();
    r.open_dxf(&cadcraft_io::write_dxf(&d), "sheet.dxf")
        .unwrap();
    r.execute("layout.set", &json!({"name":"Layout1"})).unwrap();
    hycad_runtime::register_font(
        "Noto Sans SC",
        include_bytes!("../../hycad-core/assets/fonts/NotoSansSC-Regular.otf"),
    );
    r.execute("text", &json!({"at":[40,45],"height":5,"text":"总平面图"}))
        .unwrap();
    let plot = r.plot("A4", true).unwrap();
    let pdf = plot.pdf();
    if let Ok(path) = std::env::var("HYCAD_TEST_PDF") {
        std::fs::write(path, &pdf).unwrap();
    }
    let pdf = String::from_utf8(pdf).unwrap();
    assert!(pdf.starts_with("%PDF-1.4"));
    assert!(pdf.contains("841.889764 595.275591"));
    assert!(pdf.contains("40.000000 100.000000 m 60.000000 100.000000 l"));
    assert!(pdf.contains("145.000000 100.000000 m 155.000000 100.000000 l"));
    assert!(!pdf.contains(" 102.000000 m") && !pdf.contains(" 98.000000 m"));
    assert!(
        plot.preview()
            .contains("M40.000000 100.000000 L60.000000 100.000000")
    );
    assert!(pdf.matches(" l ").count() > 120);
    assert!(r.is_dirty());
}

fn plan() -> CadRuntime {
    let mut r = CadRuntime::new();
    r.execute(
        "layer.new",
        &json!({"name":"Walls","current":true,"color":"Red","lineweight":0.5}),
    )
    .unwrap();
    r.execute("line", &json!({"points":[[0,0],[1000,0]]}))
        .unwrap();
    r.execute(
        "layer.new",
        &json!({"name":"Guides","plot":false,"current":true}),
    )
    .unwrap();
    r.execute("line", &json!({"points":[[0,200],[1e8,200]]}))
        .unwrap();
    r
}

#[test]
fn model_preview_and_pdf_have_the_same_physical_scale_lineweight_and_ink() {
    let r = plan();
    let before = r.revision();
    let view = r.view().unwrap();
    for (denominator, x1, x2) in [(50., 138.5, 158.5), (100., 143.5, 153.5)] {
        let p = r
            .plot_model(&ModelPlot {
                units_per_mm: Some(denominator),
                ..Default::default()
            })
            .unwrap();
        let svg = p.preview();
        let pdf = String::from_utf8(p.pdf()).unwrap();
        assert_eq!(p.units_per_mm(), denominator);
        assert!(svg.contains(&format!("M{x1:.6} 105.000000 L{x2:.6} 105.000000")));
        assert!(pdf.contains(&format!("{x1:.6} 105.000000 m {x2:.6} 105.000000 l")));
        assert!(pdf.contains("1.00000 0.00000 0.00000 RG 0.500000 w"));
        assert_eq!(svg.matches("<path").count(), 1);
    }
    let mono = r
        .plot_model(&ModelPlot {
            monochrome: true,
            lineweights: false,
            landscape: false,
            ..Default::default()
        })
        .unwrap();
    assert!(mono.preview().contains("rgb(0,0,0)"));
    assert!(!mono.preview().contains("rgb(255,0,0)"));
    let pdf = String::from_utf8(mono.pdf()).unwrap();
    assert!(pdf.contains("595.275591 841.889764"));
    assert!(!pdf.contains("0.500000 w"));
    assert!(
        (5.0..5.1).contains(&mono.units_per_mm()),
        "off-plot geometry must not shrink the drawing"
    );
    assert_eq!(r.view().unwrap(), view);
    assert_eq!(r.revision(), before);
}

#[test]
fn window_and_display_clip_to_the_twisted_view_and_keep_blank_space() {
    let mut r = plan();
    r.set_viewport(
        800.,
        600.,
        Vec2::new(500., 25.),
        300.,
        std::f64::consts::FRAC_PI_2,
    )
    .unwrap();
    let corners = [[0., 0.], [800., 600.]].map(|[x, y]| {
        let p = r.screen_to_world(Vec2::new(x, y)).unwrap();
        [p.x, p.y]
    });
    let settings = ModelPlot {
        area: PlotArea::Display,
        units_per_mm: Some(2.),
        ..Default::default()
    };
    let display = r.plot_model(&settings).unwrap();
    let window = r
        .plot_model(&ModelPlot {
            area: PlotArea::Window(corners),
            ..settings
        })
        .unwrap();
    assert_eq!(display.pdf(), window.pdf());
    assert!(
        window
            .preview()
            .contains("M161.000000 30.000000 L161.000000 180.000000")
    );
    let pdf = String::from_utf8(window.pdf()).unwrap();
    assert!(pdf.contains("48.500000 30.000000 200.000000 150.000000 re W n"));
    assert!(pdf.contains("161.000000 30.000000 m 161.000000 180.000000 l"));
}

#[test]
fn model_rejects_empty_oversized_or_invalid_plots_and_clips_infinite_rays() {
    let mut r = CadRuntime::new();
    assert!(r.plot_model(&ModelPlot::default()).is_err());
    r.execute("ray", &json!({"base":[0,0],"through":[1,0]}))
        .unwrap();
    let good = ModelPlot {
        area: PlotArea::Window([[20., -10.], [140., 10.]]),
        units_per_mm: Some(1.),
        ..Default::default()
    };
    let svg = r.plot_model(&good).unwrap().preview();
    assert!(svg.contains("M88.500000 105.000000 L208.500000 105.000000"));
    for bad in [
        ModelPlot::default(),
        ModelPlot {
            margin: f64::NAN,
            ..Default::default()
        },
        ModelPlot {
            paper: "invalid".into(),
            ..Default::default()
        },
        ModelPlot {
            area: PlotArea::Window([[0., 0.], [0., 1.]]),
            ..Default::default()
        },
        ModelPlot {
            area: PlotArea::Window([[-140., -10.], [-10., 10.]]),
            ..Default::default()
        },
        ModelPlot {
            area: good.area,
            margin: 105.,
            ..Default::default()
        },
        ModelPlot {
            area: good.area,
            units_per_mm: Some(0.1),
            ..Default::default()
        },
        ModelPlot {
            area: good.area,
            units_per_mm: Some(0.),
            ..Default::default()
        },
    ] {
        assert!(r.plot_model(&bad).is_err(), "{bad:?}");
    }
}

#[test]
fn model_fit_discards_off_layers_and_keeps_detail_at_a_large_origin() {
    let mut r = CadRuntime::new();
    r.execute("line", &json!({"points":[[1e9,1e9],[1e9+100.,1e9]]}))
        .unwrap();
    r.execute("layer.new", &json!({"name":"Hidden","current":true}))
        .unwrap();
    r.execute("line", &json!({"points":[[0,0],[1000,0]]}))
        .unwrap();
    r.execute("layer.set", &json!({"name":"Hidden","on":false}))
        .unwrap();
    let fit = r.plot_model(&ModelPlot::default()).unwrap();
    assert!((0.34..0.36).contains(&fit.units_per_mm()));
    let detail = r
        .plot_model(&ModelPlot {
            paper: "A3".into(),
            units_per_mm: Some(0.5),
            area: PlotArea::Window([[1e9 + 25., 1e9 + 10.], [1e9 + 75., 1e9 - 10.]]),
            ..Default::default()
        })
        .unwrap();
    assert!(
        detail
            .preview()
            .contains("M160.000000 148.500000 L260.000000 148.500000")
    );
    if let Ok(path) = std::env::var("HYCAD_TEST_MODEL_PDF") {
        std::fs::write(path, detail.pdf()).unwrap();
    }
}
