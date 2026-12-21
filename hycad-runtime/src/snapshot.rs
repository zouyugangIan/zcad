//! Worker handoff with display geometry and the DXF records needed for editing.
use crate::{Result, RuntimeError, doc, projection, read_dxf};
use hycad_core_types::{
    GeometryData, MAX_EXTERNAL_RKYV_BYTES,
    rkyv_codec::{RkyvDecode, RkyvEncode},
};
use serde::Serialize;

// Older projections omitted nested dimension arrows or block translations.
// Their binary layout is unchanged. Reproject from the embedded source.
const MAGIC: &[u8; 8] = b"HYDOC005";
const LEGACY_MAGIC: &[u8; 8] = b"HYDOC001";

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub(crate) struct DocumentSnapshot {
    pub source: Vec<u8>,
    pub geometry: GeometryData,
}

pub fn parse_snapshot(source: &[u8]) -> Result<(Vec<u8>, GeometryData)> {
    let drawing = read_dxf(source)?;
    encode(source, projection::full(&drawing))
}

#[derive(Debug, Serialize)]
pub struct DwgMappingReport {
    pub unmapped_records: usize,
    pub unknown_entities: usize,
    pub paper_space_entities: usize,
    pub external_drawings: usize,
    pub raster_references: usize,
    pub model_entities: usize,
    pub projected_entities: usize,
}

pub struct DwgSnapshot {
    pub bytes: Vec<u8>,
    pub geometry: GeometryData,
    pub report: DwgMappingReport,
}

/// Prepare the DWG bridge's intermediate DXF using the same document mapping
/// and GPU projection as a regular DXF open.
pub fn parse_dwg_intermediate_snapshot(source: &[u8]) -> Result<DwgSnapshot> {
    let drawing = read_dxf(source)?;
    let geometry = projection::full(&drawing);
    let report = mapping_report(&drawing, &geometry);
    let (bytes, geometry) = encode(source, geometry)?;
    Ok(DwgSnapshot {
        bytes,
        geometry,
        report,
    })
}

pub(crate) fn mapping_report(drawing: &doc::Drawing, geometry: &GeometryData) -> DwgMappingReport {
    let mut report = DwgMappingReport {
        unmapped_records: drawing.skipped_records.values().sum(),
        unknown_entities: 0,
        paper_space_entities: drawing
            .layouts
            .iter()
            .flat_map(|layout| layout.entities.iter())
            .filter(|entity| !matches!(&entity.kind, doc::EntityKind::Viewport(viewport) if viewport.id == 1))
            .count(),
        external_drawings: drawing
            .blocks
            .values()
            .filter(|b| b.xref_path.is_some())
            .count(),
        raster_references: 0,
        model_entities: drawing.model.len(),
        projected_entities: geometry.entities.len(),
    };
    let stores = std::iter::once(&drawing.model)
        .chain(drawing.layouts.iter().map(|layout| &layout.entities))
        .chain(drawing.blocks.values().map(|block| &block.entities));
    for entity in stores.flat_map(doc::EntityStore::iter) {
        match entity.kind {
            doc::EntityKind::Unknown(_) => report.unknown_entities += 1,
            doc::EntityKind::Image(_) => report.raster_references += 1,
            _ => {}
        }
    }
    report
}

fn encode(source: &[u8], geometry: GeometryData) -> Result<(Vec<u8>, GeometryData)> {
    let snapshot = DocumentSnapshot {
        source: source.to_vec(),
        geometry,
    };
    let payload = snapshot
        .encode_bytes()
        .map_err(|e| RuntimeError::Invalid(e.to_string()))?;
    if payload.len() > MAX_EXTERNAL_RKYV_BYTES - MAGIC.len() {
        return Err(RuntimeError::Invalid(
            "Document snapshot exceeds size limit".into(),
        ));
    }
    let mut bytes = Vec::with_capacity(MAGIC.len() + payload.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&payload);
    Ok((bytes, snapshot.geometry))
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Option<(DocumentSnapshot, bool)>> {
    if bytes.len() > MAX_EXTERNAL_RKYV_BYTES {
        return Err(RuntimeError::Invalid(
            "Document snapshot exceeds size limit".into(),
        ));
    }
    let current = bytes.starts_with(MAGIC);
    if !current
        && !bytes.starts_with(LEGACY_MAGIC)
        && !bytes.starts_with(b"HYDOC002")
        && !bytes.starts_with(b"HYDOC003")
        && !bytes.starts_with(b"HYDOC004")
    {
        return Ok(None);
    }
    let snapshot = DocumentSnapshot::decode_bytes(&bytes[MAGIC.len()..])
        .map_err(|e| RuntimeError::Invalid(format!("Invalid document snapshot: {e}")))?;
    Ok(Some((snapshot, current)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::Entity;

    #[test]
    fn older_document_snapshots_reproject_text_from_source() {
        let source = b"0\nSECTION\n2\nENTITIES\n0\nTEXT\n1\nA\n10\n0\n20\n0\n40\n1\n41\n0.68\n0\nENDSEC\n0\nEOF\n";
        let (mut bytes, _) = encode(source, GeometryData::new()).unwrap();
        for magic in [b"HYDOC001", b"HYDOC002", b"HYDOC003", b"HYDOC004"] {
            bytes[..8].copy_from_slice(magic);
            let mut runtime = crate::CadRuntime::new();
            let geometry = runtime.open_snapshot(&bytes, "older.dxf").unwrap();
            let Entity::Text {
                text_style: Some(style),
                ..
            } = &geometry.entities[0]
            else {
                panic!()
            };
            assert_eq!(style.width_factor, 0.68);
        }
    }
}
