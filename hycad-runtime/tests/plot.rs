use hycad_runtime::{
    CadRuntime,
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
    r.execute(
        "text",
        &json!({"at":[40,45],"height":5,"text":"总平面图"}),
    )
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
