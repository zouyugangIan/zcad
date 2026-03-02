use crate::geometry::{
    SpatialIndexEntrySnapshot, extract_snapshot_payload, snapshot_has_spatial_index,
    validate_external_payload_size, wrap_snapshot_bytes,
};
use crate::rkyv_codec;
use crate::{
    ArchivedGeometryData, ArchivedGeometrySnapshotEnvelope, ArchivedSpatialIndexEntrySnapshot,
    BoundingBox, EntityId, GeometryData, Point2D, RkyvGeometryError,
};
use rkyv::bytecheck::CheckBytes;
use rkyv::util::AlignedVec;
use std::sync::Arc;

#[derive(Clone)]
pub struct AlignedBytes {
    data: AlignedVec,
}

impl AlignedBytes {
    fn from_external_typed<A>(bytes: &[u8]) -> Result<Self, RkyvGeometryError>
    where
        A: rkyv::Portable + for<'a> CheckBytes<rkyv_codec::HighValidator<'a>>,
    {
        validate_external_payload_size(bytes.len())?;

        let aligned = rkyv_codec::copy_into_aligned(bytes);

        rkyv_codec::validate_archived_root::<A>(aligned.as_slice())
            .map_err(RkyvGeometryError::from)?;

        Ok(Self { data: aligned })
    }

    pub fn from_external(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        Self::from_external_typed::<ArchivedGeometryData>(bytes)
    }

    pub fn from_external_snapshot_envelope(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        Self::from_external_typed::<ArchivedGeometrySnapshotEnvelope>(bytes)
    }

    /// Build from an aligned byte buffer produced by internal storage paths.
    ///
    /// Even for internal producers we still validate once to preserve safety
    /// around `as_archived` unchecked access.
    pub fn from_internal(aligned: AlignedVec) -> Result<Self, RkyvGeometryError> {
        rkyv_codec::validate_archived_root::<ArchivedGeometryData>(aligned.as_slice())
            .map_err(RkyvGeometryError::from)?;
        Ok(Self { data: aligned })
    }

    #[inline]
    pub fn as_archived(&self) -> &ArchivedGeometryData {
        // SAFETY: data is aligned and validated in from_external, or constructed from
        // trusted internal serialized output.
        unsafe { rkyv::access_unchecked::<ArchivedGeometryData>(self.data.as_slice()) }
    }

    #[inline]
    pub fn as_archived_envelope(&self) -> &ArchivedGeometrySnapshotEnvelope {
        // SAFETY: data is aligned and validated in from_external_snapshot_envelope.
        unsafe { rkyv::access_unchecked::<ArchivedGeometrySnapshotEnvelope>(self.data.as_slice()) }
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.data.as_slice()
    }
}

#[derive(Clone)]
pub enum GeometryStore {
    Archived {
        bytes: Arc<AlignedBytes>,
        layout: ArchivedLayout,
        snapshot_flags: u16,
        snapshot_wrapped: bool,
        cached_bounds: Option<BoundingBox>,
    },
    Owned(GeometryData),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchivedLayout {
    GeometryOnly,
    SnapshotEnvelope,
}

/// Compact spatial seed extracted from snapshot sidecar, optimized for
/// downstream index builders that consume f32 AABB coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialIndexEntrySeed {
    pub id: EntityId,
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub lod_level: u8,
}

impl SpatialIndexEntrySeed {
    #[inline]
    fn from_archived(archived: &ArchivedSpatialIndexEntrySnapshot) -> Self {
        Self {
            id: archived.id,
            min: [archived.bounds.min.x.into(), archived.bounds.min.y.into()],
            max: [archived.bounds.max.x.into(), archived.bounds.max.y.into()],
            lod_level: archived.lod_level.into(),
        }
    }

    #[inline]
    fn into_snapshot(self) -> SpatialIndexEntrySnapshot {
        SpatialIndexEntrySnapshot {
            id: self.id,
            bounds: BoundingBox {
                min: Point2D::new(self.min[0], self.min[1]),
                max: Point2D::new(self.max[0], self.max[1]),
            },
            lod_level: self.lod_level,
        }
    }
}

pub enum GeometryStoreView<'a> {
    Archived(&'a ArchivedGeometryData),
    Owned(&'a GeometryData),
}

impl<'a> GeometryStoreView<'a> {
    pub fn entity_count(&self) -> usize {
        match self {
            GeometryStoreView::Archived(data) => data.entities.len(),
            GeometryStoreView::Owned(data) => data.entities.len(),
        }
    }

    pub fn layer_count(&self) -> usize {
        match self {
            GeometryStoreView::Archived(data) => data.layers.len(),
            GeometryStoreView::Owned(data) => data.layers.len(),
        }
    }

    pub fn bounds(&self) -> BoundingBox {
        match self {
            GeometryStoreView::Archived(data) => BoundingBox {
                min: Point2D::new(data.bounds.min.x.into(), data.bounds.min.y.into()),
                max: Point2D::new(data.bounds.max.x.into(), data.bounds.max.y.into()),
            },
            GeometryStoreView::Owned(data) => data.bounds.clone(),
        }
    }
}

impl GeometryStore {
    #[inline]
    fn decode_archived_geometry(
        bytes: &AlignedBytes,
        layout: ArchivedLayout,
    ) -> Result<GeometryData, RkyvGeometryError> {
        match layout {
            ArchivedLayout::GeometryOnly => {
                rkyv_codec::decode_archived(bytes.as_archived()).map_err(RkyvGeometryError::from)
            }
            ArchivedLayout::SnapshotEnvelope => {
                let archived_envelope = bytes.as_archived_envelope();
                rkyv_codec::decode_archived(&archived_envelope.geometry)
                    .map_err(RkyvGeometryError::from)
            }
        }
    }

    pub fn from_snapshot_bytes(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        let snapshot = extract_snapshot_payload(bytes, false)?;

        if snapshot_has_spatial_index(snapshot.flags) {
            let aligned = AlignedBytes::from_external_snapshot_envelope(snapshot.payload)?;
            return Ok(Self::Archived {
                bytes: Arc::new(aligned),
                layout: ArchivedLayout::SnapshotEnvelope,
                snapshot_flags: snapshot.flags,
                snapshot_wrapped: snapshot.has_header,
                cached_bounds: None,
            });
        }

        let aligned = AlignedBytes::from_external(snapshot.payload)?;
        Ok(Self::Archived {
            bytes: Arc::new(aligned),
            layout: ArchivedLayout::GeometryOnly,
            snapshot_flags: snapshot.flags,
            snapshot_wrapped: snapshot.has_header,
            cached_bounds: None,
        })
    }

    pub fn from_external_bytes(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        let aligned = AlignedBytes::from_external(bytes)?;
        Ok(Self::Archived {
            bytes: Arc::new(aligned),
            layout: ArchivedLayout::GeometryOnly,
            snapshot_flags: 0,
            snapshot_wrapped: false,
            cached_bounds: None,
        })
    }

    pub fn from_owned(data: GeometryData) -> Self {
        Self::Owned(data)
    }

    pub fn as_view(&self) -> GeometryStoreView<'_> {
        match self {
            GeometryStore::Archived { bytes, layout, .. } => match layout {
                ArchivedLayout::GeometryOnly => GeometryStoreView::Archived(bytes.as_archived()),
                ArchivedLayout::SnapshotEnvelope => {
                    GeometryStoreView::Archived(&bytes.as_archived_envelope().geometry)
                }
            },
            GeometryStore::Owned(data) => GeometryStoreView::Owned(data),
        }
    }

    pub fn snapshot_spatial_entry_count(&self) -> Option<usize> {
        match self {
            GeometryStore::Archived {
                bytes,
                layout: ArchivedLayout::SnapshotEnvelope,
                ..
            } => Some(bytes.as_archived_envelope().spatial_index.len()),
            _ => None,
        }
    }

    pub fn for_each_snapshot_spatial_entry<F>(
        &self,
        mut visitor: F,
    ) -> Result<bool, RkyvGeometryError>
    where
        F: FnMut(SpatialIndexEntrySnapshot),
    {
        let found = self.for_each_snapshot_spatial_seed(|seed| visitor(seed.into_snapshot()))?;
        Ok(found)
    }

    pub fn for_each_snapshot_spatial_seed<F>(
        &self,
        mut visitor: F,
    ) -> Result<bool, RkyvGeometryError>
    where
        F: FnMut(SpatialIndexEntrySeed),
    {
        match self {
            GeometryStore::Archived {
                bytes,
                layout: ArchivedLayout::SnapshotEnvelope,
                ..
            } => {
                let envelope = bytes.as_archived_envelope();
                for archived_entry in envelope.spatial_index.iter() {
                    visitor(SpatialIndexEntrySeed::from_archived(archived_entry));
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    pub fn snapshot_spatial_entries(
        &self,
    ) -> Result<Option<Vec<SpatialIndexEntrySnapshot>>, RkyvGeometryError> {
        let Some(count) = self.snapshot_spatial_entry_count() else {
            return Ok(None);
        };

        let mut out = Vec::with_capacity(count);
        let found = self.for_each_snapshot_spatial_entry(|entry| out.push(entry))?;
        if found { Ok(Some(out)) } else { Ok(None) }
    }

    pub fn ensure_owned(&mut self) -> Result<&mut GeometryData, RkyvGeometryError> {
        if let GeometryStore::Archived { bytes, layout, .. } = self {
            let owned = Self::decode_archived_geometry(bytes.as_ref(), *layout)?;
            *self = GeometryStore::Owned(owned);
        }

        match self {
            GeometryStore::Owned(data) => Ok(data),
            GeometryStore::Archived { .. } => unreachable!(),
        }
    }

    pub fn into_owned(self) -> Result<GeometryData, RkyvGeometryError> {
        match self {
            GeometryStore::Owned(data) => Ok(data),
            GeometryStore::Archived { bytes, layout, .. } => {
                Self::decode_archived_geometry(bytes.as_ref(), layout)
            }
        }
    }

    pub fn to_rkyv_bytes(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        match self {
            GeometryStore::Archived {
                bytes,
                snapshot_flags,
                snapshot_wrapped,
                ..
            } => {
                if *snapshot_wrapped {
                    Ok(wrap_snapshot_bytes(bytes.as_bytes(), *snapshot_flags))
                } else {
                    Ok(bytes.as_bytes().to_vec())
                }
            }
            GeometryStore::Owned(data) => data.to_rkyv_bytes(),
        }
    }

    /// Export as versioned snapshot container bytes.
    ///
    /// This always emits the HYCD snapshot header, allowing callers to persist
    /// or transmit a stable container format regardless of how the store was
    /// constructed (raw payload or snapshot input).
    pub fn to_snapshot_bytes(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        match self {
            GeometryStore::Archived {
                bytes,
                snapshot_flags,
                ..
            } => Ok(wrap_snapshot_bytes(bytes.as_bytes(), *snapshot_flags)),
            GeometryStore::Owned(data) => data.serialize_snapshot(),
        }
    }

    pub fn snapshot_flags(&self) -> Option<u16> {
        match self {
            GeometryStore::Archived {
                snapshot_flags,
                snapshot_wrapped: true,
                ..
            } => Some(*snapshot_flags),
            _ => None,
        }
    }

    pub fn is_snapshot_container(&self) -> bool {
        matches!(
            self,
            GeometryStore::Archived {
                snapshot_wrapped: true,
                ..
            }
        )
    }

    pub fn cached_bounds(&self) -> Option<&BoundingBox> {
        match self {
            GeometryStore::Archived { cached_bounds, .. } => cached_bounds.as_ref(),
            GeometryStore::Owned(data) => Some(&data.bounds),
        }
    }

    pub fn set_cached_bounds(&mut self, bounds: BoundingBox) {
        if let GeometryStore::Archived { cached_bounds, .. } = self {
            *cached_bounds = Some(bounds);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entity, LineStyle, Point2D};
    use uuid::Uuid;

    fn sample_geometry() -> GeometryData {
        let mut geometry = GeometryData::new();
        geometry.add_entity(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 5.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        });
        geometry
    }

    #[test]
    fn from_external_bytes_creates_archived_view() {
        let geometry = sample_geometry();
        let bytes = geometry.to_rkyv_bytes().expect("serialize");

        let store = GeometryStore::from_external_bytes(&bytes).expect("from external");
        assert_eq!(store.as_view().entity_count(), 1);
    }

    #[test]
    fn from_snapshot_bytes_accepts_versioned_payload() {
        let geometry = sample_geometry();
        let bytes = geometry.serialize_snapshot().expect("serialize snapshot");

        let store = GeometryStore::from_snapshot_bytes(&bytes).expect("from snapshot");
        let view = store.as_view();
        assert_eq!(view.entity_count(), 1);
        assert_eq!(view.layer_count(), 1);
    }

    #[test]
    fn snapshot_store_exposes_spatial_index_entries() {
        let geometry = sample_geometry();
        let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
        let store = GeometryStore::from_snapshot_bytes(&bytes).expect("from snapshot");

        let entries = store
            .snapshot_spatial_entries()
            .expect("load spatial entries")
            .expect("snapshot entries present");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, geometry.entities[0].id());
    }

    #[test]
    fn snapshot_store_exposes_spatial_index_seeds() {
        let geometry = sample_geometry();
        let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
        let store = GeometryStore::from_snapshot_bytes(&bytes).expect("from snapshot");

        let mut seen = 0usize;
        let found = store
            .for_each_snapshot_spatial_seed(|seed| {
                seen += 1;
                assert_eq!(seed.id, geometry.entities[0].id());
                assert!(seed.max[0] >= seed.min[0]);
                assert!(seed.max[1] >= seed.min[1]);
            })
            .expect("iterate sidecar seeds");

        assert!(found);
        assert_eq!(seen, 1);
    }

    #[test]
    fn into_owned_materializes_snapshot_geometry() {
        let geometry = sample_geometry();
        let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
        let store = GeometryStore::from_snapshot_bytes(&bytes).expect("from snapshot");

        let owned = store.into_owned().expect("into owned from snapshot");
        assert_eq!(owned.entities.len(), 1);
        assert_eq!(owned.layers.len(), 1);
    }

    #[test]
    fn to_rkyv_bytes_preserves_snapshot_container_roundtrip() {
        let geometry = sample_geometry();
        let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
        let store = GeometryStore::from_snapshot_bytes(&bytes).expect("from snapshot");

        assert!(store.is_snapshot_container());
        assert!(store.snapshot_flags().is_some());

        let emitted = store.to_rkyv_bytes().expect("emit bytes");
        let decoded = GeometryData::deserialize_snapshot(&emitted).expect("decode snapshot");
        assert_eq!(decoded.entities.len(), 1);
        assert_eq!(decoded.layers.len(), 1);
    }

    #[test]
    fn to_rkyv_bytes_keeps_raw_payload_for_external_container() {
        let geometry = sample_geometry();
        let raw = geometry.to_rkyv_bytes().expect("serialize raw");
        let store = GeometryStore::from_external_bytes(&raw).expect("from external");

        assert!(!store.is_snapshot_container());
        assert_eq!(store.snapshot_flags(), None);
        assert_eq!(store.to_rkyv_bytes().expect("emit bytes"), raw);
    }

    #[test]
    fn to_snapshot_bytes_wraps_external_payload_in_header_container() {
        let geometry = sample_geometry();
        let raw = geometry.to_rkyv_bytes().expect("serialize raw");
        let store = GeometryStore::from_external_bytes(&raw).expect("from external");

        let snapshot = store.to_snapshot_bytes().expect("snapshot bytes");
        assert!(snapshot.len() > raw.len());

        let decoded = GeometryData::deserialize_snapshot(&snapshot).expect("decode snapshot");
        assert_eq!(decoded.entities.len(), 1);
        assert_eq!(decoded.layers.len(), 1);
    }

    #[test]
    fn to_snapshot_bytes_keeps_snapshot_container_decodable() {
        let geometry = sample_geometry();
        let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
        let store = GeometryStore::from_snapshot_bytes(&bytes).expect("from snapshot");

        let snapshot = store.to_snapshot_bytes().expect("snapshot bytes");
        let decoded = GeometryData::deserialize_snapshot(&snapshot).expect("decode snapshot");
        assert_eq!(decoded.entities.len(), 1);
        assert_eq!(decoded.layers.len(), 1);
    }

    #[test]
    fn ensure_owned_materializes_archived_data() {
        let geometry = sample_geometry();
        let bytes = geometry.to_rkyv_bytes().expect("serialize");

        let mut store = GeometryStore::from_external_bytes(&bytes).expect("from external");
        let owned = store.ensure_owned().expect("materialize");
        assert_eq!(owned.entities.len(), 1);
        assert!(matches!(store, GeometryStore::Owned(_)));
    }

    #[test]
    fn into_owned_materializes_without_mutating_original_clone() {
        let geometry = sample_geometry();
        let bytes = geometry.to_rkyv_bytes().expect("serialize");

        let store = GeometryStore::from_external_bytes(&bytes).expect("from external");
        let owned = store.clone().into_owned().expect("into owned");
        assert_eq!(owned.entities.len(), 1);

        let view = store.as_view();
        assert_eq!(view.entity_count(), 1);
    }

    #[test]
    fn from_external_bytes_rejects_invalid_payload() {
        let bad = vec![1u8, 2, 3, 4, 5];
        let result = GeometryStore::from_external_bytes(&bad);
        assert!(result.is_err());
    }

    #[test]
    fn validates_max_payload_without_allocating_large_buffer() {
        let too_large = crate::geometry::MAX_EXTERNAL_RKYV_BYTES + 1;
        let result = validate_external_payload_size(too_large);
        assert!(matches!(
            result,
            Err(RkyvGeometryError::PayloadTooLarge { size, max }) if size == too_large && max == crate::geometry::MAX_EXTERNAL_RKYV_BYTES
        ));
    }
}
