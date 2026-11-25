use acadrust::{
    CadDocument, DwgWriter, DxfVersion, EntityType,
    entities::{
        Line, Text,
        hatch::{BoundaryEdge, BoundaryPath, Hatch, HatchPattern, HatchPatternLine, LineEdge},
    },
    tables::{Layer, LineType, LineTypeElement},
    types::{Color, Vector2, Vector3},
};
use hycad_dwg::{OpenError, convert};
use hycad_runtime::geom::Vec2;
use hycad_runtime::{
    CadRuntime,
    doc::{self, EntityKind, Handle},
    parse_dwg_intermediate_snapshot,
};

const AUTOCAD_SAMPLE: &[u8] = include_bytes!("fixtures/dimassoc-perpendicular.dwg");

#[test]
fn modern_and_legacy_dwg_keep_line_coordinates() {
    use DxfVersion::*;
    for version in [
        AC1009, AC1012, AC1014, AC1015, AC1018, AC1021, AC1024, AC1027, AC1032,
    ] {
        let mut source = CadDocument::new();
        source.version = version;
        let handle = source
            .add_entity(EntityType::Line(Line::from_coords(
                1_000_001.25,
                -200.5,
                3.0,
                1_000_009.75,
                400.25,
                4.0,
            )))
            .unwrap();
        let dwg = DwgWriter::write_to_vec(&source).unwrap();

        let (dxf, report) = convert(&dwg).unwrap_or_else(|e| panic!("{version:?}: {e}"));
        assert_eq!(report.version, format!("{version:?}"));
        assert_eq!(report.skipped_records, 0, "{version:?}");
        let snapshot = parse_dwg_intermediate_snapshot(&dxf).unwrap();
        let mut runtime = CadRuntime::new();
        let display = runtime
            .open_snapshot(&snapshot.bytes, "drawing.DWG")
            .unwrap();
        assert_eq!(display.entities.len(), 1, "{version:?}");
        let entity = runtime.drawing().unwrap().model.iter().next().unwrap();
        let EntityKind::Line(line) = &entity.kind else {
            panic!("{version:?}: expected LINE")
        };
        assert_eq!(
            [line.a.x, line.a.y, line.b.x, line.b.y],
            [1_000_001.25, -200.5, 1_000_009.75, 400.25],
            "{version:?}"
        );
        if version != AC1009 {
            assert_eq!([line.a.z, line.b.z], [3.0, 4.0], "{version:?}");
            assert_eq!(entity.handle, Handle(handle.value()), "{version:?}");
        }
    }
}

#[test]
fn ac1032_preserves_unicode_true_color_and_paper_space_in_dxf_copy() {
    let mut source = CadDocument::new();
    source.version = DxfVersion::AC1032;
    source.header.insertion_units = 4;
    let view = source.vports.get_mut("*Active").unwrap();
    view.view_center = Vector2::new(24.0, 19.0);
    view.view_height = 75.0;
    let mut layer = Layer::new("工程轴线");
    layer.color = Color::Rgb {
        r: 32,
        g: 177,
        b: 245,
    };
    source.layers.add(layer).unwrap();
    let mut text = Text::with_value("剖面 A–A Ø20", Vector3::new(5.0, 1.0, 0.0));
    text.common.layer = "工程轴线".into();
    let model_text = source.add_entity(EntityType::Text(text)).unwrap();
    source.add_layout("Sheet A").unwrap();
    let paper_line = source
        .add_entity_to_layout(
            EntityType::Line(Line::from_coords(1.0, 2.0, 0.0, 3.0, 4.0, 0.0)),
            "Sheet A",
        )
        .unwrap();

    let (dxf, _) = convert(&DwgWriter::write_to_vec(&source).unwrap()).unwrap();
    let snapshot = parse_dwg_intermediate_snapshot(&dxf).unwrap();
    assert_eq!(snapshot.report.model_entities, 1);
    assert_eq!(snapshot.report.paper_space_entities, 1);
    let mut opened = CadRuntime::new();
    opened
        .open_snapshot(&snapshot.bytes, "section.dwg")
        .unwrap();
    let view = opened.view().unwrap();
    assert_eq!(
        [view.center.x, view.center.y, view.height],
        [24.0, 19.0, 75.0]
    );
    let copy = opened.export_dxf().unwrap();
    opened.open_dxf(&copy, "section.dxf").unwrap();
    let drawing = opened.drawing().unwrap();
    assert_eq!(drawing.header.i64("INSUNITS", 0), 4);
    let text = drawing.entity(Handle(model_text.value())).unwrap();
    let EntityKind::Text(text) = &text.kind else {
        panic!("expected TEXT")
    };
    assert_eq!(text.value, "剖面 A–A Ø20");
    assert_eq!(
        drawing.layer("工程轴线").unwrap().color,
        doc::color::Color::True(doc::color::Rgb(32, 177, 245))
    );
    let layout = drawing
        .layouts
        .iter()
        .find(|layout| layout.name == "Sheet A")
        .unwrap();
    assert!(layout.entities.iter().any(|entity| {
        entity.handle == Handle(paper_line.value()) && matches!(entity.kind, EntityKind::Line(_))
    }));
}

#[test]
fn independently_written_autocad_file_preserves_graphics_and_handles() {
    let (dxf, report) = convert(AUTOCAD_SAMPLE).unwrap();
    assert_eq!(report.version, "AC1027");
    assert_eq!(report.skipped_records, 0);
    let parsed = parse_dwg_intermediate_snapshot(&dxf).unwrap();
    let mut runtime = CadRuntime::new();
    runtime
        .open_snapshot(&parsed.bytes, "dimassoc-perpendicular.dwg")
        .unwrap();
    let drawing = runtime.drawing().unwrap();
    for (handle, end) in [(0x2C1, [100.0, 0.0]), (0x2C2, [100.0, 80.0])] {
        let EntityKind::Line(line) = &drawing.entity(Handle(handle)).unwrap().kind else {
            panic!("expected LINE")
        };
        assert_eq!([line.b.x, line.b.y], end);
    }
    assert!(matches!(
        drawing.entity(Handle(0x2C3)).unwrap().kind,
        EntityKind::Dimension(_)
    ));
}

#[test]
fn dense_patterns_open_with_bounded_display_and_survive_dxf_export() {
    let mut source = CadDocument::new();
    source.version = DxfVersion::AC1024;
    let view = source.vports.get_mut("*Active").unwrap();
    view.view_height = 20.0;

    let mut linetype = LineType::new("TESTDASH");
    linetype.add_element(LineTypeElement::dash(0.1));
    linetype.add_element(LineTypeElement::space(0.1));
    source.line_types.add(linetype).unwrap();
    let mut long = Line::from_coords(0.0, 0.0, 0.0, 8_000.0, 0.0, 0.0);
    long.common.linetype = "TESTDASH".into();
    let mut short = Line::from_coords(0.0, 2.0, 0.0, 4.0, 2.0, 0.0);
    short.common.linetype = "TESTDASH".into();
    let long = Handle(source.add_entity(EntityType::Line(long)).unwrap().value());
    let short = Handle(source.add_entity(EntityType::Line(short)).unwrap().value());

    let mut hatch = Hatch::with_pattern(HatchPattern::new("DENSE_TEST"));
    hatch.pattern.lines.push(HatchPatternLine {
        angle: 0.0,
        base_point: Vector2::ZERO,
        offset: Vector2::new(0.0, 0.5),
        dash_lengths: vec![1.0, -1.0],
    });
    let corners = [
        Vector2::ZERO,
        Vector2::new(800.0, 0.0),
        Vector2::new(800.0, 800.0),
        Vector2::new(0.0, 800.0),
    ];
    let mut path = BoundaryPath::new();
    for (start, end) in corners.into_iter().zip(corners.into_iter().cycle().skip(1)) {
        path.edges.push(BoundaryEdge::Line(LineEdge { start, end }));
    }
    hatch.paths.push(path);
    let fill = Handle(
        source
            .add_entity(EntityType::Hatch(Box::new(hatch)))
            .unwrap()
            .value(),
    );

    let dwg = DwgWriter::write_to_vec(&source).unwrap();
    let (dxf, _) = convert(&dwg).unwrap();
    let snapshot = parse_dwg_intermediate_snapshot(&dxf).unwrap();
    assert_eq!(snapshot.report.model_entities, 3);
    let mut runtime = CadRuntime::new();
    let display = runtime
        .open_snapshot(&snapshot.bytes, "patterns.dwg")
        .unwrap();
    let parts = |owner| {
        display
            .entities
            .iter()
            .filter(move |part| hycad_runtime::handle(part.id()) == Some(owner))
    };
    assert_eq!(parts(long).count(), 1);
    assert_eq!(parts(short).count(), 20);
    assert_eq!(parts(fill).count(), 2);

    let saved = runtime.export_dxf().unwrap();
    runtime.open_dxf(&saved, "patterns.dxf").unwrap();
    let drawing = runtime.drawing().unwrap();
    let line = drawing.entity(long).unwrap();
    assert_eq!(line.common.linetype, "TESTDASH");
    let EntityKind::Line(line) = &line.kind else {
        panic!("expected LINE")
    };
    assert_eq!(line.b.xy(), Vec2::new(8_000.0, 0.0));
    let EntityKind::Hatch(hatch) = &drawing.entity(fill).unwrap().kind else {
        panic!("expected HATCH");
    };
    assert!(!hatch.solid);
    assert_eq!(hatch.pattern, "DENSE_TEST");
    assert_eq!(hatch.pattern_lines[0].dashes, [1.0, -1.0]);
}

#[test]
fn distinguishes_valid_empty_drawing_from_a_damaged_or_unsupported_file() {
    for version in [DxfVersion::AC1009, DxfVersion::AC1032] {
        let mut source = CadDocument::new();
        source.version = version;
        let (dxf, _) = convert(&DwgWriter::write_to_vec(&source).unwrap()).unwrap();
        assert_eq!(
            parse_dwg_intermediate_snapshot(&dxf)
                .unwrap()
                .report
                .model_entities,
            0
        );
    }
    assert!(matches!(
        convert(b"This is a DXF renamed as DWG"),
        Err(OpenError::InvalidSignature)
    ));
    assert!(matches!(
        convert(b"AC1099\0\0"),
        Err(OpenError::UnsupportedVersion(_))
    ));
    assert!(matches!(convert(b"AC1032"), Err(OpenError::Unreadable(_))));
    assert!(matches!(
        convert(&AUTOCAD_SAMPLE[..AUTOCAD_SAMPLE.len() / 2]),
        Err(OpenError::Unreadable(_))
    ));
    let mut oversized = vec![0; hycad_dwg::MAX_DWG_BYTES + 1];
    oversized[..6].copy_from_slice(b"AC1032");
    assert!(matches!(convert(&oversized), Err(OpenError::InputLimit)));
}
