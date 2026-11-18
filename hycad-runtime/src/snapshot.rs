//! Worker handoff with display geometry and the DXF records needed for editing.
use crate::{Result, RuntimeError, doc, projection, read_dxf};
use hycad_core_types::{
    GeometryData, MAX_EXTERNAL_RKYV_BYTES,
    rkyv_codec::{RkyvDecode, RkyvEncode},
};
use serde::Serialize;

const MAGIC: &[u8; 8] = b"HYDOC002";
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
    let (bytes, geometry) = encode(source, geometry)?;
    Ok(DwgSnapshot {
        bytes,
        geometry,
        report,
    })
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
    if !current && !bytes.starts_with(LEGACY_MAGIC) {
        return Ok(None);
    }
    let snapshot = DocumentSnapshot::decode_bytes(&bytes[MAGIC.len()..])
        .map_err(|e| RuntimeError::Invalid(format!("Invalid document snapshot: {e}")))?;
    Ok(Some((snapshot, current)))
}
