//! Typed, ordered worker handoff. No GPU data is used to reconstruct a document.
use crate::{CadRuntime, Result, RuntimeError, doc, projection, snapshot};
use cadcraft_io::{
    DrawingReader, DrawingSections,
    dxf::{self, Tag, Value},
};
use hycad_core_types::{GeometryData, MAX_EXTERNAL_RKYV_BYTES};

const MAGIC: &[u8; 8] = b"HYTAG002";
const LEGACY: &[u8; 8] = b"HYTAG001";
const EXTENDED_CODE: u16 = 0xfff;
const CHUNK: usize = 16384;
const MAX_EXPANDED: usize = 512 * 1024 * 1024;
const MAX_TAGS: usize = MAX_EXPANDED / std::mem::size_of::<Tag>();

fn invalid() -> RuntimeError {
    RuntimeError::Invalid("Invalid, incomplete or oversized DXF tag transfer".into())
}

pub struct TagStream {
    tags: std::vec::IntoIter<Tag>,
    seq: u32,
}
impl TagStream {
    pub fn new(bytes: &[u8], dwg: bool) -> Result<Self> {
        if bytes.len()
            > if dwg {
                64 * 1024 * 1024
            } else {
                MAX_EXTERNAL_RKYV_BYTES
            }
        {
            return Err(invalid());
        }
        let tags = dxf::parse_with_limit(bytes, MAX_TAGS.min(dxf::max_tags()))
            .map_err(|e| RuntimeError::Invalid(e.to_string()))?;
        if tags.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            tags: tags.into_iter(),
            seq: 0,
        })
    }
    pub fn remaining_chunks(&self) -> usize {
        self.tags.len().div_ceil(CHUNK)
    }

    pub fn next_chunk(&mut self) -> Option<Vec<u8>> {
        let count = self.tags.len().min(CHUNK);
        if count == 0 {
            return None;
        }
        let mut bytes = Vec::with_capacity(count * 13 + 17);
        bytes.extend(MAGIC);
        bytes.extend(self.seq.to_le_bytes());
        bytes.extend((count as u32).to_le_bytes());
        bytes.push(u8::from(count == self.tags.len()));
        self.seq += 1;
        for tag in self.tags.by_ref().take(count) {
            write_tag(&mut bytes, tag);
        }
        Some(bytes)
    }
}

// A 12-bit group code covers the standard DXF table. Reserve 0xfff for
// uncommon and negative codes. The type nibble preserves even noncanonical
// values. A real can use four bytes only on a bit-exact round trip.
fn write_tag(bytes: &mut Vec<u8>, tag: Tag) {
    let code = u16::try_from(tag.code)
        .unwrap_or(EXTENDED_CODE)
        .min(EXTENDED_CODE);
    let kind = match &tag.value {
        Value::Real(x) if f64::from(*x as i32).to_bits() == x.to_bits() => 5,
        Value::Real(_) => 0,
        Value::Int(_) => 1,
        Value::Bool(_) => 2,
        Value::Str(s) if s.len() <= 255 => 6,
        Value::Str(_) => 3,
        Value::Hex(_) => 4,
    };
    bytes.extend((code | (kind << 12)).to_le_bytes());
    if code == EXTENDED_CODE {
        bytes.extend(tag.code.to_le_bytes());
    }
    match tag.value {
        Value::Real(x) if kind == 5 => bytes.extend((x as i32).to_le_bytes()),
        Value::Real(x) => bytes.extend(x.to_le_bytes()),
        Value::Int(x) => bytes.extend(x.to_le_bytes()),
        Value::Bool(x) => bytes.push(u8::from(x)),
        Value::Str(s) | Value::Hex(s) => {
            if kind == 6 {
                bytes.push(s.len() as u8);
            } else {
                bytes.extend((s.len() as u32).to_le_bytes());
            }
            bytes.extend_from_slice(s.as_bytes());
        }
    }
}

fn read<const N: usize>(buf: &mut &[u8]) -> Result<[u8; N]> {
    let (head, tail) = buf.split_first_chunk::<N>().ok_or_else(invalid)?;
    *buf = tail;
    Ok(*head)
}

#[derive(Default)]
pub struct DrawingImport {
    sections: DrawingSections,
    version: Option<[u8; 8]>,
    seq: u32,
    complete: bool,
    expanded: usize,
    reader: Option<DrawingReader>,
    drawing: Option<doc::Drawing>,
    geometry: Option<GeometryData>,
    chunk: usize,
    projected: usize,
    ready: bool,
    issues: Vec<String>,
}

impl DrawingImport {
    pub fn push(&mut self, mut data: &[u8]) -> Result<()> {
        let version = read::<8>(&mut data)?;
        if self.complete
            || data.len() > MAX_EXTERNAL_RKYV_BYTES
            || (&version != MAGIC && &version != LEGACY)
            || self.version.is_some_and(|v| v != version)
            || u32::from_le_bytes(read(&mut data)?) != self.seq
        {
            return Err(invalid());
        }
        let count = u32::from_le_bytes(read(&mut data)?) as usize;
        let [last] = read(&mut data)?;
        if last > 1 || count == 0 || count > CHUNK || (last == 0 && count != CHUNK) {
            return Err(invalid());
        }
        let mut size = self
            .expanded
            .checked_add(count * std::mem::size_of::<Tag>())
            .ok_or_else(invalid)?;
        if size > MAX_EXPANDED {
            return Err(invalid());
        }
        let mut batch = Vec::with_capacity(count);
        for _ in 0..count {
            let (code, kind) = if &version == LEGACY {
                let code = i32::from_le_bytes(read(&mut data)?);
                let [kind] = read(&mut data)?;
                if kind > 4 {
                    return Err(invalid());
                }
                (code, kind)
            } else {
                let header = u16::from_le_bytes(read(&mut data)?);
                let code = match header & EXTENDED_CODE {
                    EXTENDED_CODE => i32::from_le_bytes(read(&mut data)?),
                    code => i32::from(code),
                };
                (code, (header >> 12) as u8)
            };
            let value = match kind {
                0 => Value::Real(f64::from_le_bytes(read(&mut data)?)),
                1 => Value::Int(i64::from_le_bytes(read(&mut data)?)),
                2 => match read(&mut data)? {
                    [0] => Value::Bool(false),
                    [1] => Value::Bool(true),
                    _ => return Err(invalid()),
                },
                5 => Value::Real(f64::from(i32::from_le_bytes(read(&mut data)?))),
                3 | 4 | 6 => {
                    let n = if kind == 6 {
                        read::<1>(&mut data)?[0] as usize
                    } else {
                        u32::from_le_bytes(read(&mut data)?) as usize
                    };
                    size = size
                        .checked_add(n)
                        .filter(|x| *x <= MAX_EXPANDED)
                        .ok_or_else(invalid)?;
                    let (str, tail) = data.split_at_checked(n).ok_or_else(invalid)?;
                    let s = std::str::from_utf8(str).map_err(|_| invalid())?.to_owned();
                    data = tail;
                    if kind != 4 {
                        Value::Str(s)
                    } else {
                        Value::Hex(s)
                    }
                }
                _ => return Err(invalid()),
            };
            batch.push(Tag::new(code, value));
        }
        if !data.is_empty() {
            return Err(invalid());
        }
        self.sections.push(batch)?;
        self.version = Some(version);
        self.expanded = size;
        self.seq += 1;
        self.complete = last != 0;
        Ok(())
    }

    pub fn map_batch(&mut self) -> Result<bool> {
        if !self.complete || self.drawing.is_some() {
            return Err(invalid());
        }
        if self.reader.is_none() {
            self.reader = Some(DrawingReader::from_sections(
                std::mem::take(&mut self.sections),
                4_000_000,
            )?);
            return Ok(false);
        }
        let reader = self.reader.as_mut().ok_or_else(invalid)?;
        if !reader.advance() {
            return Ok(false);
        }
        self.drawing = Some(self.reader.take().ok_or_else(invalid)?.finish()?);
        if let Some(d) = &self.drawing {
            self.issues.extend(
                d.skipped_records
                    .keys()
                    .filter(|k| k.starts_with("Missing annotation"))
                    .take(32)
                    .cloned(),
            );
        }
        Ok(true)
    }

    pub fn issues(&self) -> &[String] {
        &self.issues
    }

    pub fn progress(&self) -> (&'static str, usize, usize) {
        if let Some(reader) = &self.reader {
            reader.progress()
        } else if let Some(drawing) = &self.drawing {
            ("project", self.projected, drawing.model.len())
        } else {
            ("map", 0, 0)
        }
    }

    pub fn project_batch(&mut self) -> Result<bool> {
        if self.ready {
            return Ok(true);
        }
        let d = self.drawing.as_ref().ok_or_else(invalid)?;
        let g = self.geometry.get_or_insert_with(|| projection::metadata(d));
        if self.chunk == 0 {
            g.entities
                .try_reserve(d.model.len().min(65536))
                .map_err(|_| invalid())?;
        }
        let mut n = 0;
        for (_, entities) in d.model.chunk_slices().skip(self.chunk) {
            for e in entities {
                g.entities
                    .extend(projection::project(d, e, &mut self.issues));
                if g.entities.len() > MAX_EXPANDED / std::mem::size_of::<hycad_core_types::Entity>()
                {
                    return Err(invalid());
                }
            }
            self.chunk += 1;
            self.projected += entities.len();
            n += entities.len();
            if n >= 2048 {
                return Ok(false);
            }
        }
        g.update_bounds();
        self.ready = true;
        Ok(true)
    }

    pub fn report(&self) -> Result<snapshot::DwgMappingReport> {
        if !self.ready {
            return Err(invalid());
        }
        Ok(snapshot::mapping_report(
            self.drawing.as_ref().ok_or_else(invalid)?,
            self.geometry.as_ref().ok_or_else(invalid)?,
        ))
    }

    pub fn install(self, target: &mut CadRuntime, filename: &str) -> Result<GeometryData> {
        if !self.ready {
            return Err(invalid());
        }
        let geometry = self.geometry.ok_or_else(invalid)?;
        target.replace_drawing(self.drawing.ok_or_else(invalid)?, filename);
        target.projected = Some(target.session.state()?.doc.clone());
        Ok(geometry)
    }
}
