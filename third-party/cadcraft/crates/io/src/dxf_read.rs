//! DXF → Drawing.

use std::collections::HashMap;

use cadcraft_color::{Color, Rgb};
use cadcraft_doc::{
    Arc, AssocSnap, Attrib, AttribModes, AttribProps, Block, Circle, Common, DashElement, DimAssoc, DimKind, DimStyle, Dimension, Drawing, Ellipse,
    Entity, EntityKind, Face3d, Gradient, Group, HAlign, HVal, Handle, Hatch, HatchLoop, Helix, HelixConstrain, Insert, Layer, Layout, Leader, Line,
    Linetype, Lineweight, LwPolyline, MAX_FRAME_CHARS, MLeaderStyle, MText, MultilineAttrib, NamedView, PageSetup, Point, Polyline3d, RawTag,
    RayLine, Solid, Table, TableCell, Text, TextStyle, Tolerance, Transparency, Ucs, Unknown, VAlign, Viewport, VportConfig, VportTile, Wipeout,
};
use cadcraft_dxf::{Section, Tag, Value, records};
use cadcraft_geom::{PolyVertex, Spline, Vec2, Vec3};

use crate::{IoError, Result};

mod common;
mod dimassoc;
mod document;
mod entities;
mod hatch;
mod objects;
mod tables;
mod text;

use document::{apply_sortents, count_skipped, dropped_paper_views, place_blocks, place_entities, read_blocks, read_objects, setup_layouts};
#[cfg(test)]
use entities::acad_table;
use entities::{entity, plot_style_names};
use objects::Objects;
use tables::{header, tables};

pub(crate) mod mtext_dxf;

/// Handle maps and references gathered while reading.
#[derive(Default)]
struct Rx {
    /// STYLE record handle (upper case) → text style name.
    styles: HashMap<String, String>,
    /// BLOCK_RECORD handle (upper case) → block name.
    brs: HashMap<String, String>,
    /// LTYPE record handle (upper case) → linetype name (DIMLTYPE, DIMLTEX1, DIMLTEX2).
    ltypes: HashMap<String, String>,
    /// Upper-case block name → (insertion units, explodable) from its BLOCK_RECORD.
    block_props: HashMap<String, (u8, bool)>,
    /// Upper-case names of anonymous `*T` blocks drawn by ACAD_TABLE entities.
    table_blocks: std::collections::HashSet<String>,
    /// Upper-case block names used by INSERTs.
    inserted: std::collections::HashSet<String>,
    /// Tables whose style is known only by TABLESTYLE handle: (table, style handle).
    table_style_fix: Vec<(Handle, String)>,
    /// Multileaders' style handles and block attribute values, resolved with the objects.
    mleader_fix: Vec<(Handle, crate::dxf_mleader::Pending)>,
    /// Upper-case xref block name → the external drawing's path (BLOCK group 1).
    xref_paths: HashMap<String, String>,
    /// Plot style name placeholder handle (upper case) → plot style name (`ACAD_PLOTSTYLENAME`).
    pstyles: HashMap<String, String>,
    /// Upper-case block name → associative array parameters from its BLOCK_RECORD.
    block_arrays: HashMap<String, cadcraft_doc::ArrayParams>,
    /// LAYER record handle (upper case) → layer name (VIEWPORT group 331/341 frozen layers).
    layers: HashMap<String, String>,
    /// Owner handle, paper flag and enclosing block (upper case) of each generated sheet viewport
    /// (PAPERVIEW) the reader dropped.
    paper_views_dropped: Vec<(Option<String>, bool, Option<String>)>,
    /// Upper-case name of the BLOCK whose entities are being read, if any.
    block: Option<String>,
}

/// Read a DXF file into a drawing.
pub fn read(bytes: &[u8]) -> Result<Drawing> {
    read_budgeted(bytes, 4_000_000)
}

/// A block definition read from BLOCKS: name, base point, description, entities (owner, paper
/// flag, entity) and block flags.
type BlockDef = (String, Vec3, String, Vec<(Option<String>, bool, Entity)>, i64);

/// A layout read from OBJECTS: name, tab order, paper block handle and page setup.
/// A LAYOUT object: name, tab order, block record, page setup and its limits (groups 10/11).
type LayoutDef = (String, u32, String, PageSetup, Option<(Vec2, Vec2)>);

/// Import DXF sections while sharing one materialized-table-cell budget across blocks and entity sections.
fn read_budgeted(bytes: &[u8], table_cells_left: usize) -> Result<Drawing> {
    let tags = cadcraft_dxf::parse(bytes).map_err(|e| IoError::Format(e.to_string()))?;
    let mut job = DrawingReader::new(tags, table_cells_left)?;
    while !job.advance() {}
    job.finish()
}

/// Assemble sections while receiving validated tag chunks. No entity is
/// allocated until every existing handle has been seen, including handles in
/// later sections. A chunk boundary can even fall between SECTION and its name.
#[derive(Default)]
pub struct DrawingSections {
    secs: Vec<Section>,
    awaiting_name: bool,
    inside: bool,
    outside: usize,
    counting_inside: bool,
    max_handle: Option<Handle>,
    own_seed: bool,
}

fn string(tag: &Tag) -> &str {
    match &tag.value {
        Value::Str(s) | Value::Hex(s) => s,
        _ => "",
    }
}

impl DrawingSections {
    pub fn push(&mut self, batch: Vec<Tag>) -> Result<()> {
        for tag in batch {
            if tag.code == 0 {
                match string(&tag) {
                    "SECTION" => self.counting_inside = true,
                    "ENDSEC" => self.counting_inside = false,
                    "EOF" => {}
                    _ if !self.counting_inside => self.outside += 1,
                    _ => {}
                }
            }
            if self.awaiting_name {
                self.awaiting_name = false;
                if tag.code == 2 && let Some(sec) = self.secs.last_mut() {
                    sec.name = tag.str().trim_end().to_string();
                }
            } else if !self.inside {
                if tag.code == 0 && string(&tag).trim_end() == "SECTION" {
                    self.inside = true;
                    self.awaiting_name = true;
                    self.secs.push(Section { name: String::new(), tags: Vec::new() });
                }
            } else if tag.code == 0 && string(&tag).trim_end() == "ENDSEC" {
                self.inside = false;
            } else if let Some(sec) = self.secs.last_mut() {
                if matches!(tag.code, 5 | 105) {
                    self.max_handle = self.max_handle.max(Handle::parse_hex(tag.str().trim()));
                } else if tag.code == 3 && sec.name == "OBJECTS" && string(&tag) == crate::dxf_ext::HANDSEED_KEY {
                    self.own_seed = true;
                }
                sec.tags.try_reserve(1).map_err(|_| IoError::Format("Not enough memory for DXF section".into()))?;
                sec.tags.push(tag);
            }
        }
        Ok(())
    }
}

type Entities = Vec<(Option<String>, bool, Entity)>;

/// One mapping pass shared by synchronous reads and cancellable worker imports.
/// A batch never splits a POLYLINE/VERTEX or INSERT/ATTRIB sequence.
pub struct DrawingReader {
    secs: Vec<Section>,
    section: usize,
    total_tags: usize,
    completed_tags: usize,
    total_batches: usize,
    offset: usize,
    seen: std::collections::HashSet<Handle>,
    d: Drawing,
    rx: Rx,
    blocks: Vec<BlockDef>,
    layout_objs: Vec<LayoutDef>,
    entities: std::collections::VecDeque<Entities>,
    placement: Option<document::Placement>,
    objs: Objects,
    skipped: std::collections::BTreeMap<String, usize>,
    table_cells_left: usize,
}

impl DrawingReader {
    pub fn new(tags: Vec<Tag>, table_cells_left: usize) -> Result<Self> {
        let mut sections = DrawingSections::default();
        sections.push(tags)?;
        Self::from_sections(sections, table_cells_left)
    }

    pub fn from_sections(sections: DrawingSections, table_cells_left: usize) -> Result<Self> {
        let DrawingSections { secs, outside, max_handle, own_seed, .. } = sections;
        if secs.is_empty() {
            return Err(IoError::Format("no sections found".into()));
        }
        let total_tags = secs.iter().map(|s| s.tags.len()).sum();
        let mut d = Drawing::new_imperial();
        d.layouts.clear();
        // A file without $INSUNITS declares no units (#1209); only new drawings take the template's.
        d.header.set_i64("INSUNITS", 0);
        let rx = Rx { pstyles: plot_style_names(&secs), ..Rx::default() };
        // Every handle another program's file already uses is taken before anything gets a new one:
        // its $HANDSEED can be lower than its handles, and entities made while reading (the faces of
        // a polygon mesh) would otherwise get handles that records further on still have. A file
        // CADCraft wrote names its own next handle, above which its rebuilt records are numbered
        // (#495), so it is left to that.
        if !own_seed && let Some(h) = max_handle {
            d.bump_handseed(h);
        }
        let mut skipped = std::collections::BTreeMap::new();
        count_skipped(&mut skipped, "(no section)", outside);
        Ok(Self {
            d,
            rx,
            secs,
            skipped,
            table_cells_left,
            section: 0,
            total_tags,
            completed_tags: 0,
            total_batches: 0,
            offset: 0,
            seen: Default::default(),
            blocks: Vec::new(),
            layout_objs: Vec::new(),
            entities: Default::default(),
            placement: None,
            objs: Objects::default(),
        })
    }

    /// Units within the current phase, not an estimated time to completion.
    pub fn progress(&self) -> (&'static str, usize, usize) {
        if self.placement.is_some() {
            ("place", self.total_batches - self.entities.len(), self.total_batches)
        } else {
            ("map", self.completed_tags + self.offset, self.total_tags)
        }
    }

    pub fn advance(&mut self) -> bool {
        let Some(s) = self.secs.get(self.section) else {
            if let Some(placement) = &mut self.placement {
                if let Some(batch) = self.entities.pop_front() {
                    place_entities(&mut self.d, batch, &self.rx, placement);
                }
                return self.entities.is_empty();
            }
            let (paper_block_for, first_layout) = setup_layouts(&mut self.d, &mut self.layout_objs, &self.rx);
            place_blocks(&mut self.d, std::mem::take(&mut self.blocks), &mut self.rx, &paper_block_for, &first_layout);
            self.total_batches = self.entities.len();
            self.placement = Some(document::Placement::new(&self.d, paper_block_for, first_layout));
            return self.entities.is_empty();
        };
        let (d, rx) = (&mut self.d, &mut self.rx);
        match s.name.as_str() {
            "HEADER" => header(&s.tags, d),
            "TABLES" => tables(&s.tags, d, rx),
            "BLOCKS" => self.blocks.extend(read_blocks(&s.tags, d, rx, &mut self.table_cells_left, &mut self.skipped)),
            "ENTITIES" | "OBJECTS" => {
                let mut end = (self.offset + 16384).min(s.tags.len());
                while let Some(tag) = s.tags.get(end) {
                    if tag.code == 0 && !matches!(string(tag), "VERTEX" | "ATTRIB" | "SEQEND") {
                        break;
                    }
                    end += 1;
                }
                let batch = &s.tags[self.offset..end];
                if s.name == "OBJECTS" {
                    read_objects(batch, &mut self.objs, &mut self.layout_objs);
                } else {
                    let mut n = 0;
                    let recs = document::entity_records(batch);
                    self.entities.push_back(document::parse_batch(&recs, d, rx, &mut n, &mut self.table_cells_left, &mut self.seen));
                    count_skipped(&mut self.skipped, "ENTITIES", n);
                }
                if end < s.tags.len() {
                    self.offset = end;
                    return false;
                }
                self.offset = 0;
                self.seen.clear();
            }
            _ => {}
        }
        self.completed_tags += s.tags.len();
        self.section += 1;
        false
    }

    pub fn finish(self) -> Result<Drawing> {
        if self.section < self.secs.len() || !self.entities.is_empty() {
            return Err(IoError::Format("Incomplete drawing".into()));
        }
        let Self { mut d, rx, secs, skipped, placement, objs, .. } = self;
        let document::Placement { paper_block_for, first_layout, .. } = placement.ok_or_else(|| IoError::Format("Incomplete layout mapping".into()))?;
        // A file CADCraft wrote names its own next handle (#495): its table records and objects
        // are numbered above it and rebuilt on save, so following $HANDSEED would drift every save.
        let own_seed = objs.xrecord_text(crate::dxf_ext::HANDSEED_KEY).and_then(|t| Handle::parse_hex(t.trim()));
        number_unknown_viewport_ids(&mut d, &dropped_paper_views(&rx, &paper_block_for, &first_layout));
        apply_sortents(&mut d, &objs.sortents, &rx.brs, &paper_block_for, &first_layout);
        objs.apply(&mut d, &rx);
        crate::dxf_image::resolve(&secs, &mut d);
        crate::dxf_mline::resolve(&secs, &mut d);
        // Keep handles unique against the header's seed.
        let seed = d.header.str("HANDSEED", "");
        if let Some(h) = own_seed.or_else(|| Handle::parse_hex(&seed)) {
            d.bump_handseed(Handle(h.0.saturating_sub(1)));
        }
        if d.layer("0").is_none() {
            d.layers.insert(0, Layer::default());
        }
        d.skipped_records = skipped;
        crate::dxf_raw::read(&secs, &mut d);
        crate::dxf_clip::read(&mut d);
        Ok(d)
    }
}

/// Viewport ids another program left unknown (ZWCAD writes 69 = -1, read as 0). A layout whose
/// viewports all lack an id gets them numbered in file order, as DWG readers do; when only
/// some lack one and none is 1, the first viewport is the sheet and gets id 1. Either way the
/// sheet keeps id 1, so saving does not add a second sheet viewport ahead of it (#1463). A layout
/// whose generated sheet (PAPERVIEW) the reader just dropped is left alone: none of its viewports
/// is the sheet, and numbering one as 1 would lose the generated sheet on the next save.
fn number_unknown_viewport_ids(d: &mut Drawing, sheet_dropped: &std::collections::HashSet<String>) {
    for l in d.layouts.iter_mut().filter(|l| !sheet_dropped.contains(&l.name)) {
        let mut vps: Vec<Entity> = l.entities.iter().filter(|e| matches!(&e.kind, EntityKind::Viewport(_))).map(|e| (**e).clone()).collect();
        let id = |e: &Entity| if let EntityKind::Viewport(v) = &e.kind { v.id } else { 0 };
        if vps.iter().all(|e| id(e) == 0) {
            for (i, e) in vps.iter_mut().enumerate() {
                if let EntityKind::Viewport(v) = &mut e.kind {
                    v.id = i as u32 + 1;
                }
            }
        } else if vps.iter().all(|e| id(e) != 1) && vps.first().is_some_and(|e| id(e) == 0) {
            if let Some(EntityKind::Viewport(v)) = vps.first_mut().map(|e| &mut e.kind) {
                v.id = 1;
            }
        } else {
            continue;
        }
        for e in vps {
            l.entities.replace(e);
        }
    }
}

/// An entity from the groups of a DXF record of type `kind` (without its `0` group), as the
/// reader makes it, with plain strings as [`crate::entity_groups`] gives them (not the file's
/// `^ ` escapes). AutoLISP's `entmake` and `entmod` are built on it.
pub fn entity_from_groups(kind: &str, tags: &[Tag]) -> Option<(Common, EntityKind)> {
    // AutoLISP's strings are plain: escape them as the file has them (see `entity_groups`).
    let mut tags = tags.to_vec();
    mtext_dxf::map_text_groups(kind, &mut tags, mtext_dxf::encode_line);
    entity(&kind.to_ascii_uppercase(), &tags)
}

#[cfg(test)]
mod table_budget_tests {
    use super::*;
    /// Build synthetic table tags with a requested row and column count for allocation-budget checks.
    fn table_tags(rows: i64, cols: i64) -> Vec<Tag> {
        vec![Tag::s(100, "AcDbTable"), Tag::i(91, rows), Tag::i(92, cols), Tag::i(171, 1), Tag::s(1, "cell")]
    }
    /// A table that cannot fit allocates no cell grid, while a smaller table spends only its cell count.
    #[test]
    fn exhausted_budget_rejects_before_materializing_cells() {
        let mut left = 3;
        let table = acad_table(&table_tags(2, 2), &mut left);
        assert!(table.cells.is_empty() && table.row_heights.is_empty() && table.col_widths.is_empty());
        assert_eq!(left, 3);
        let table = acad_table(&table_tags(1, 2), &mut left);
        assert_eq!(table.cells[0].len(), 2);
        assert_eq!(left, 1);
    }
    /// Tables in blocks and repeated entity sections consume one document-wide cell allowance.
    #[test]
    fn blocks_and_entity_sections_share_one_budget() {
        let table = "0\nACAD_TABLE\n100\nAcDbTable\n91\n1\n92\n2\n171\n1\n1\ncell\n";
        let dxf = format!(
            "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nTEST\n10\n0\n20\n0\n{table}0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{table}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{table}0\nENDSEC\n0\nEOF\n"
        );
        let d = read_budgeted(dxf.as_bytes(), 2).unwrap();
        let block = d.block("TEST").unwrap();
        let count = |e: &Entity| match &e.kind {
            EntityKind::Table(t) => t.cells.iter().map(Vec::len).sum::<usize>(),
            _ => 0,
        };
        assert_eq!(block.entities.iter().map(|e| count(e)).sum::<usize>(), 2);
        assert_eq!(d.model.iter().map(|e| count(e)).sum::<usize>(), 0);
    }
}
