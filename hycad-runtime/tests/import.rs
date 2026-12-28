use hycad_runtime::{CadRuntime, DrawingImport, TagStream, parse_snapshot};
use std::fmt::Write;

#[test]
fn handoff_rejects_corruption_replay_and_incomplete_activation() {
    let mut r = CadRuntime::new();
    r.start("line").unwrap();
    let mut stream = TagStream::new(include_bytes!("../../test_colors.dxf"), false).unwrap();
    let first = stream.next_chunk().unwrap();
    let mut job = DrawingImport::default();
    let mut bad = first.clone();
    bad[7] = b'9';
    assert!(job.push(&bad).is_err());
    assert!(job.push(&first[..first.len() - 1]).is_err());
    job.push(&first).unwrap();
    assert!(job.push(&first).is_err());
    assert!(job.install(&mut r, "broken.dxf").is_err());
    assert_eq!(r.command(), Some("line"));
}

#[test]
fn handoff_preserves_64000_lines_with_less_transfer() {
    let mut source = String::from("0\nSECTION\n2\nENTITIES\n");
    for i in 0..64000 {
        writeln!(source, "0\nLINE\n8\n0\n10\n0\n20\n{i}\n11\n100\n21\n{i}").unwrap();
    }
    source.push_str("0\nENDSEC\n0\nEOF\n");
    let (baseline, geometry) = parse_snapshot(source.as_bytes()).unwrap();
    let mut s = TagStream::new(source.as_bytes(), false).unwrap();
    let mut job = DrawingImport::default();
    let mut bytes = 0;
    let mut count = 0;
    while let Some(chunk) = s.next_chunk() {
        if count == 1 {
            assert!(DrawingImport::default().push(&chunk).is_err());
        }
        job.push(&chunk).unwrap();
        bytes += chunk.len();
        count += 1;
    }
    let mut steps = 0;
    while !job.map_batch().unwrap() {
        steps += 1;
    }
    while !job.project_batch().unwrap() {
        steps += 1;
    }
    assert!(steps > 20);
    assert_eq!(job.report().unwrap().model_entities, 64000);
    println!(
        "source={} previous={} transfer={bytes} chunks={count}",
        source.len(),
        baseline.len()
    );
    assert!(bytes < source.len() && bytes * 10 < baseline.len() * 7);
    let mut r = CadRuntime::new();
    let g = job.install(&mut r, "test.dxf").unwrap();
    assert_eq!(g.entities.len(), geometry.entities.len());
    assert!(
        g.entities
            .iter()
            .zip(geometry.entities)
            .all(|(a, b)| a == &b)
    );
}

#[test]
fn handoff_preserves_unknown_and_unicode_records() {
    let src="0\nSECTION\n2\nENTITIES\n0\nTEXT\n5\n15\n1\n图纸\n10\n10\n20\n30\n40\n1\n0\nACME\n5\nA0\n1\nnotes\n0\nENDSEC\n0\nEOF\n".as_bytes();
    let mut direct = CadRuntime::new();
    direct.open_dxf(src, "a.dxf").unwrap();
    let mut job = DrawingImport::default();
    job.push(&TagStream::new(src, false).unwrap().next_chunk().unwrap())
        .unwrap();
    while !job.map_batch().unwrap() {}
    while !job.project_batch().unwrap() {}
    let mut other = CadRuntime::new();
    job.install(&mut other, "b.dxf").unwrap();
    assert_eq!(direct.drawing().unwrap(), other.drawing().unwrap());
    assert_eq!(direct.export_dxf().unwrap(), other.export_dxf().unwrap());
}

#[test]
fn compact_transfer_preserves_precision_and_continuations_at_chunk_edges() {
    // Split immediately after SECTION and then inside a POLYLINE.
    let mut source = "999\ncomment\n".repeat(16383);
    source.push_str("0\nSECTION\n2\nENTITIES\n");
    source.push_str(&"999\ncomment\n".repeat(16379));
    source.push_str("0\nPOLYLINE\n5\n1F\n66\n1\n70\n0\n0\nVERTEX\n10\n-0.0\n20\n-2147483648\n0\nVERTEX\n10\n1.2345678901234567\n20\n4294967296\n0\nSEQEND\n");
    source
        .push_str("0\nCUSTOM\n5\n2F\n310\nA0BC\n290\n1\n160\n9223372036854775807\n5000\nraw\n1\n");
    source.push_str(&"注".repeat(150));
    source.push_str("\n0\nENDSEC\n0\nEOF\n");
    let mut stream = TagStream::new(source.as_bytes(), false).unwrap();
    assert_eq!(stream.remaining_chunks(), 3);
    let mut job = DrawingImport::default();
    while let Some(chunk) = stream.next_chunk() {
        assert_eq!(&chunk[..8], b"HYTAG002");
        job.push(&chunk).unwrap();
    }
    while !job.map_batch().unwrap() {}
    while !job.project_batch().unwrap() {}
    let mut r = CadRuntime::new();
    job.install(&mut r, "parts.dxf").unwrap();
    assert_eq!(r.drawing().unwrap().model.len(), 2);
    let mut direct = CadRuntime::new();
    direct.open_dxf(source.as_bytes(), "direct.dxf").unwrap();
    assert_eq!(r.drawing().unwrap(), direct.drawing().unwrap());
    assert_eq!(r.export_dxf().unwrap(), direct.export_dxf().unwrap());
    let hycad_runtime::doc::EntityKind::LwPolyline(poly) =
        &r.drawing().unwrap().model.iter().next().unwrap().kind
    else {
        panic!("lost polyline")
    };
    assert_eq!(poly.vertices.len(), 2);
    assert!(poly.vertices[0].p.x.is_sign_negative());
    assert_eq!(poly.vertices[1].p.x, 1.2345678901234567);
}

#[test]
fn old_tag_handoffs_and_invalid_headers_are_distinguished() {
    let mut bytes = b"HYTAG001".to_vec();
    bytes.extend(0u32.to_le_bytes());
    bytes.extend(4u32.to_le_bytes());
    bytes.push(1);
    for (code, text) in [
        (0i32, "SECTION"),
        (2, "ENTITIES"),
        (0, "ENDSEC"),
        (0, "EOF"),
    ] {
        bytes.extend(code.to_le_bytes());
        bytes.push(3);
        bytes.extend((text.len() as u32).to_le_bytes());
        bytes.extend(text.as_bytes());
    }
    let mut job = DrawingImport::default();
    let mut corrupt = bytes.clone();
    corrupt[21] = 6;
    assert!(job.push(&corrupt).is_err());
    job.push(&bytes).unwrap();
    while !job.map_batch().unwrap() {}
    while !job.project_batch().unwrap() {}
    assert_eq!(job.report().unwrap().model_entities, 0);
}
