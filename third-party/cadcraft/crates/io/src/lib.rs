//! Lossless DXF mapping from the pinned CADCraft core. See ../../README.md.
#![forbid(unsafe_code)]

mod dxf_raw;
mod dxf_clip;
mod dxf_ext;
mod dxf_image;
mod dxf_mleader;
mod dxf_read;
mod dxf_table;
mod dxf_write;
mod dxf_xref;
mod dxf_mline;
mod dxf_region;

pub use cadcraft_dxf::{self as dxf, Version};
pub use dxf_read::{DrawingReader, DrawingSections};
pub use dxf_read::entity_from_groups;
pub use dxf_write::entity_groups;

#[derive(Debug, thiserror::Error)]
pub enum IoError {
    #[error("{0}")]
    Format(String),
}
pub type Result<T> = std::result::Result<T, IoError>;

pub fn read_dxf(bytes: &[u8]) -> Result<cadcraft_doc::Drawing> {
    dxf_read::read(bytes)
}

pub fn write_dxf(drawing: &cadcraft_doc::Drawing) -> Vec<u8> {
    let version = drawing.header.get("ACADVER")
        .and_then(cadcraft_doc::HVal::as_str)
        .and_then(Version::for_acadver).unwrap_or_default();
    let tags = dxf_write::tags(drawing, version);
    if version.utf8() {
        cadcraft_dxf::write_ascii_as(&tags, true).into_bytes()
    } else {
        cadcraft_dxf::write_ascii_in(&tags, &dxf_write::code_page(drawing, version))
    }
}
