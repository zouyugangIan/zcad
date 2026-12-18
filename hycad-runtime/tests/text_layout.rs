use hycad_core_types::{Entity, Point2D, TextAlignment, VerticalAlignment};
use hycad_runtime::{CadRuntime, doc::EntityKind, parse_snapshot};

const SOURCE: &str = "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nSTYLE\n70\n1\n\
0\nSTYLE\n2\nREBAR\n3\nTSSDENG.SHX\n4\ntssdchn.shx\n41\n0.8\n50\n12\n\
0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
0\nTEXT\n5\nA1\n7\nREBAR\n1\n%%13216@200\n10\n1\n20\n2\n11\n30\n21\n40\n\
40\n2.5\n41\n0.8\n50\n30\n51\n12\n72\n2\n73\n2\n\
0\nMTEXT\n5\nA2\n7\nREBAR\n1\nA{\\W0.5x;B}\\PC\n10\n1\n20\n5\n40\n2.5\n41\n12\n71\n2\n44\n1.2\n\
0\nENDSEC\n0\nEOF\n";

#[test]
fn projection_and_dxf_roundtrip_keep_separate_display_and_source_values() {
    let (bytes, _) = parse_snapshot(SOURCE.as_bytes()).unwrap();
    let mut app = CadRuntime::new();
    let geometry = app.open_snapshot(&bytes, "rebar.dxf").unwrap();
    let Entity::Text {
        content,
        position,
        height,
        rotation,
        text_style: Some(style),
        ..
    } = &geometry.entities[0]
    else {
        panic!("missing TEXT")
    };
    assert_eq!(content, "ⅢΦ16@200");
    assert_eq!(*position, Point2D::new(30.0, 40.0));
    assert_eq!(*height, 2.5);
    assert!((rotation.to_degrees() - 30.0).abs() < 1e-8);
    assert_eq!(style.width_factor, 0.8);
    assert_eq!(style.oblique_angle_deg, 12.0);
    assert_eq!(style.alignment, TextAlignment::Right);
    assert_eq!(style.vertical_alignment, VerticalAlignment::Middle);
    assert_eq!(style.style_name.as_deref(), Some("REBAR"));
    assert_eq!(style.font_family, "TSSDENG.SHX");
    let Entity::Text {
        content,
        text_style: Some(style),
        ..
    } = &geometry.entities[1]
    else {
        panic!("missing MTEXT")
    };
    assert_eq!(content, "AB\nC");
    assert_eq!(style.reference_width, Some(12.0));
    assert_eq!(style.width_factor, 0.8);
    assert_eq!(style.inline_runs[1].width_factor, Some(0.4));
    assert_eq!(style.inline_runs[2].width_factor, None);
    assert_eq!(style.line_spacing_factor, 1.2);

    let mut reopened = CadRuntime::new();
    reopened
        .open_dxf(&app.export_dxf().unwrap(), "saved.dxf")
        .unwrap();
    let drawing = reopened.drawing().unwrap();
    let style = drawing.text_style("REBAR").unwrap();
    assert_eq!(style.font, "TSSDENG.SHX");
    assert_eq!(style.big_font, "tssdchn.shx");
    assert_eq!(style.width_factor, 0.8);
    let mut model = drawing.model.iter();
    let EntityKind::Text(t) = &model.next().unwrap().kind else {
        panic!()
    };
    assert_eq!(t.value, "%%13216@200");
    assert_eq!(t.width_factor, 0.8);
    assert_eq!(t.style, "REBAR");
    let EntityKind::MText(t) = &model.next().unwrap().kind else {
        panic!()
    };
    assert_eq!(t.contents, r"A{\W0.5x;B}\PC");
}

#[test]
fn moved_dimension_translates_its_override_and_nested_tick_together() {
    let source = b"0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nTICK\n0\nLINE\n10\n0\n20\n0\n11\n1\n21\n1\n0\nENDBLK\n\
0\nBLOCK\n2\n*D1\n0\nINSERT\n2\nTICK\n10\n2\n20\n3\n0\nMTEXT\n1\n\\A1;350\n10\n5\n20\n6\n40\n2\n71\n5\n0\nENDBLK\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n0\nDIMENSION\n2\n*D1\n70\n32\n12\n10\n22\n20\n0\nENDSEC\n0\nEOF\n";
    let (_, geometry) = parse_snapshot(source).unwrap();
    assert!(
        geometry
            .entities
            .iter()
            .any(|e| matches!(e, Entity::Polyline {points,..}
        if points == &[Point2D::new(12.,23.), Point2D::new(13.,24.)]))
    );
    assert!(
        geometry
            .entities
            .iter()
            .any(|e| matches!(e, Entity::Text {content,position,..}
        if content == "350" && *position == Point2D::new(15.,26.)))
    );
}
