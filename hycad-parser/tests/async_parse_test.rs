use hycad_parser::DxfParser;

#[tokio::test]
async fn parse_bytes_async_handles_basic_dxf() {
    let parser = DxfParser::new();
    let dxf_content = r#"0
SECTION
2
ENTITIES
0
LINE
8
0
10
0.0
20
0.0
11
100.0
21
100.0
0
ENDSEC
0
EOF
"#;

    let geometry = parser
        .parse_bytes_async(dxf_content.as_bytes().to_vec())
        .await
        .expect("async parse bytes");

    assert!(!geometry.entities.is_empty());
}

#[cfg(feature = "parallel")]
#[test]
fn parse_bytes_parallel_matches_entity_count() {
    let parser = DxfParser::new();
    let dxf_content = r#"0
SECTION
2
ENTITIES
0
LINE
8
0
10
0.0
20
0.0
11
100.0
21
100.0
0
LINE
8
0
10
10.0
20
0.0
11
110.0
21
100.0
0
ENDSEC
0
EOF
"#;

    let geometry = parser
        .parse_bytes(dxf_content.as_bytes())
        .expect("parallel parse bytes");

    assert_eq!(geometry.entities.len(), 2);
}
