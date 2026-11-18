//! Worker handoff: an owned rkyv display snapshot plus the original DXF source.
//! Keeping source records avoids reducing the editable document to its display.
use crate::{CadRuntime, Result, RuntimeError};
use hycad_core_types::{
    GeometryData, MAX_EXTERNAL_RKYV_BYTES,
    rkyv_codec::{RkyvDecode, RkyvEncode},
};

const MAGIC: &[u8; 8] = b"HYDOC002";
const LEGACY_MAGIC: &[u8; 8] = b"HYDOC001";

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub(crate) struct DocumentSnapshot {
    pub source: Vec<u8>,
    pub geometry: GeometryData,
}

pub fn parse_snapshot(source: &[u8]) -> Result<(Vec<u8>, GeometryData)> {
    let mut runtime = CadRuntime::new();
    runtime.open_dxf(source, "drawing.dxf")?;
    let geometry = runtime.geometry()?;
    let snapshot = DocumentSnapshot {
        source: source.to_vec(),
        geometry: geometry.clone(),
    };
    let payload = snapshot
        .encode_bytes()
        .map_err(|e| RuntimeError::Invalid(e.to_string()))?;
    let mut bytes = Vec::with_capacity(MAGIC.len() + payload.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&payload);
    Ok((bytes, geometry))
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
