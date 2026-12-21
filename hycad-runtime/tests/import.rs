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
    assert!(bytes * 10 < baseline.len() * 7);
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
