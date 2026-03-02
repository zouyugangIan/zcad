use crate::geometry::{extract_snapshot_payload, validate_external_payload_size};
use crate::rkyv_codec;
use crate::{ArchivedGeometryData, BoundingBox, GeometryData, Point2D, RkyvGeometryError};
use rkyv::util::AlignedVec;
use std::sync::Arc;

#[derive(Clone)]
pub struct AlignedBytes {
    data: AlignedVec,
}

impl AlignedBytes {
    pub fn from_external(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        validate_external_payload_size(bytes.len())?;

        let aligned = rkyv_codec::copy_into_aligned(bytes);

        rkyv_codec::validate_archived_root::<ArchivedGeometryData>(aligned.as_slice())
            .map_err(RkyvGeometryError::from)?;

        Ok(Self { data: aligned })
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

    pub fn as_bytes(&self) -> &[u8] {
        self.data.as_slice()
    }
}

#[derive(Clone)]
pub enum GeometryStore {
    Archived {
        bytes: Arc<AlignedBytes>,
        cached_bounds: Option<BoundingBox>,
    },
    Owned(GeometryData),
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
    pub fn from_snapshot_bytes(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        let payload = extract_snapshot_payload(bytes, false)?;
        Self::from_external_bytes(payload)
    }

    pub fn from_external_bytes(bytes: &[u8]) -> Result<Self, RkyvGeometryError> {
        let aligned = AlignedBytes::from_external(bytes)?;
        Ok(Self::Archived {
            bytes: Arc::new(aligned),
            cached_bounds: None,
        })
    }

    pub fn from_owned(data: GeometryData) -> Self {
        Self::Owned(data)
    }

    pub fn as_view(&self) -> GeometryStoreView<'_> {
        match self {
            GeometryStore::Archived { bytes, .. } => {
                GeometryStoreView::Archived(bytes.as_archived())
            }
            GeometryStore::Owned(data) => GeometryStoreView::Owned(data),
        }
    }

    pub fn ensure_owned(&mut self) -> Result<&mut GeometryData, RkyvGeometryError> {
        if let GeometryStore::Archived { bytes, .. } = self {
            let archived = bytes.as_archived();
            let owned: GeometryData =
                rkyv_codec::decode_archived(archived).map_err(RkyvGeometryError::from)?;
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
            GeometryStore::Archived { bytes, .. } => {
                let archived = bytes.as_archived();
                rkyv_codec::decode_archived(archived).map_err(RkyvGeometryError::from)
            }
        }
    }

    pub fn to_rkyv_bytes(&self) -> Result<Vec<u8>, RkyvGeometryError> {
        match self {
            GeometryStore::Archived { bytes, .. } => Ok(bytes.as_bytes().to_vec()),
            GeometryStore::Owned(data) => data.to_rkyv_bytes(),
        }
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
