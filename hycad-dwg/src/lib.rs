//! Read-only DWG bridge. The decoder is bundled separately from the drawing engine.
#![forbid(unsafe_code)]

use acadrust::{DwgReadOptions, DwgReader, DxfVersion, DxfWriter, objects::ObjectType};
use serde::Serialize;
use std::io::{self, Cursor, Write};

pub const MAX_DWG_BYTES: usize = 64 * 1024 * 1024;
const MAX_DECOMPRESSED_BYTES: usize = 128 * 1024 * 1024;
const MAX_DXF_BYTES: usize = 64 * 1024 * 1024;
const MAX_MESH_FACES: usize = 100_000;
const MAX_MESH_FACE_INDICES: usize = 1_000_000;
const MAX_DIAGNOSTICS: usize = 8;

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("Invalid DWG signature. Choose an original DWG file.")]
    InvalidSignature,
    #[error("DWG version {0} is unsupported. Save a copy in AutoCAD 2018 DWG or DXF format.")]
    UnsupportedVersion(String),
    #[error("DWG input exceeds the 64 MiB open limit.")]
    InputLimit,
    #[error("DWG could not be read: {0}")]
    Unreadable(String),
    #[error("The DWG expands beyond the 64 MiB drawing data limit.")]
    OutputLimit,
    #[error("DWG object conversion failed: {0}")]
    Conversion(String),
}

#[derive(Debug, Serialize)]
pub struct DecoderReport {
    pub version: String,
    pub skipped_records: usize,
    pub recovered_errors: usize,
    pub omitted_arch_records: usize,
    pub native_only_objects: usize,
    pub diagnostics: Vec<String>,
    pub omitted_diagnostics: usize,
}

fn source_version(bytes: &[u8]) -> Result<DxfVersion, OpenError> {
    use DxfVersion::*;
    let signature = bytes.get(..6).ok_or(OpenError::InvalidSignature)?;
    Ok(match signature {
        b"AC1009" | b"AD1009" => AC1009,
        b"AC1012" => AC1012,
        b"AC1014" => AC1014,
        b"AC1015" => AC1015,
        b"AC1018" => AC1018,
        b"AC1021" => AC1021,
        b"AC1024" => AC1024,
        b"AC1027" => AC1027,
        b"AC1032" => AC1032,
        [b'A', b'C', b'1', b'0', a, b] if a.is_ascii_digit() && b.is_ascii_digit() => {
            return Err(OpenError::UnsupportedVersion(
                String::from_utf8_lossy(signature).into_owned(),
            ));
        }
        _ => return Err(OpenError::InvalidSignature),
    })
}

/// Decode native DWG bytes to an in-memory DXF. Call this in an isolated job
/// so that a stalled decoder or WebAssembly trap can be discarded by the host.
pub fn convert(bytes: &[u8]) -> Result<(Vec<u8>, DecoderReport), OpenError> {
    if bytes.len() > MAX_DWG_BYTES {
        return Err(OpenError::InputLimit);
    }
    let version = source_version(bytes)?;
    let options = DwgReadOptions::failsafe()
        .with_max_decompressed_bytes(MAX_DECOMPRESSED_BYTES)
        .with_mesh_limits(MAX_MESH_FACES, MAX_MESH_FACE_INDICES);
    let outcome = DwgReader::from_stream_with_options(Cursor::new(bytes), options)
        .read_with_stats()
        .map_err(|error| OpenError::Unreadable(error.to_string()))?;
    let stats = outcome.stats;
    // Modern empty drawings still have table/object records. For AC1009 the
    // decoder's record count only covers entities, so allow a valid empty one.
    if !stats.record_stream_read
        || !stats.stream_completed
        || outcome.document.version != version
        || (version != DxfVersion::AC1009 && !stats.has_usable_drawing_data())
    {
        let reason = stats.diagnostics.first().map_or_else(
            || "No usable object records were decoded.".to_owned(),
            |diagnostic| diagnostic.message.clone(),
        );
        return Err(OpenError::Unreadable(reason));
    }

    let document = outcome.document;
    let writer = DxfWriter::new(&document);
    let mut output = BoundedDxf::new(MAX_DXF_BYTES);
    let written = writer.write_to_writer(&mut output);
    if output.limit_reached {
        return Err(OpenError::OutputLimit);
    }
    written.map_err(|error| OpenError::Conversion(error.to_string()))?;

    let omitted_arch_records = writer.omitted_architecture_records().len();
    let native_only_objects = document
        .objects
        .values()
        .filter(|object| {
            matches!(
                object,
                ObjectType::Unknown {
                    raw_dwg_data: Some(_),
                    raw_dxf_codes: None,
                    ..
                }
            )
        })
        .count();
    let diagnostics = stats
        .diagnostics
        .iter()
        .take(MAX_DIAGNOSTICS)
        .map(|d| {
            let message: String = d.message.chars().take(240).collect();
            format!("{} ({}) — {message}", d.stage, d.code)
        })
        .collect();

    Ok((
        output.bytes,
        DecoderReport {
            version: format!("{version:?}"),
            skipped_records: stats.skipped_source_records,
            recovered_errors: stats.recovered_errors,
            omitted_arch_records,
            native_only_objects,
            diagnostics,
            omitted_diagnostics: stats.diagnostics.len().saturating_sub(MAX_DIAGNOSTICS),
        },
    ))
}

struct BoundedDxf {
    bytes: Vec<u8>,
    limit: usize,
    limit_reached: bool,
}

impl BoundedDxf {
    fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
            limit_reached: false,
        }
    }
}

impl Write for BoundedDxf {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let next = self.bytes.len().saturating_add(data.len());
        if self.limit_reached || next > self.limit {
            self.limit_reached = true;
            return Err(io::Error::other("DXF output limit reached"));
        }
        let capacity = self.bytes.capacity();
        if next > capacity {
            let target = next.max(capacity.saturating_mul(2)).min(self.limit);
            self.bytes
                .try_reserve_exact(target - self.bytes.len())
                .map_err(io::Error::other)?;
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub fn convert_dwg(bytes: &[u8]) -> Result<JsValue, JsError> {
        let (dxf, report) =
            super::convert(bytes).map_err(|error| JsError::new(&error.to_string()))?;
        let result = js_sys::Object::new();
        let report = serde_wasm_bindgen::to_value(&report)?;
        js_sys::Reflect::set(&result, &"report".into(), &report)
            .map_err(|_| JsError::new("Could not return DWG diagnostics"))?;
        js_sys::Reflect::set(
            &result,
            &"dxf".into(),
            &js_sys::Uint8Array::from(dxf.as_slice()),
        )
        .map_err(|_| JsError::new("Could not return converted drawing data"))?;
        Ok(result.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_writer_enforces_boundary_before_allocating() {
        let mut writer = BoundedDxf::new(7);
        writer.write_all(b"1234").unwrap();
        writer.write_all(b"567").unwrap();
        assert!(writer.write_all(b"8").is_err());
        assert_eq!(writer.bytes, b"1234567");
        assert!(writer.limit_reached);
    }
}
