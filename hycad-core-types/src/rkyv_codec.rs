use rkyv::bytecheck::CheckBytes;
use rkyv::rancor::Error;
use rkyv::util::AlignedVec;
use thiserror::Error as ThisError;

pub type HighSerializer<'a> =
    rkyv::api::high::HighSerializer<AlignedVec, rkyv::ser::allocator::ArenaHandle<'a>, Error>;
pub type HighValidator<'a> = rkyv::api::high::HighValidator<'a, Error>;
pub type HighFromBytesDeserializer = rkyv::rancor::Strategy<rkyv::de::Pool, Error>;

/// Trait alias for values that can be encoded with our workspace rkyv profile.
pub trait RkyvEncode {
    fn encode_bytes(&self) -> Result<Vec<u8>, RkyvCodecError>;
}

impl<T> RkyvEncode for T
where
    T: rkyv::Archive,
    T: for<'a> rkyv::Serialize<HighSerializer<'a>>,
{
    fn encode_bytes(&self) -> Result<Vec<u8>, RkyvCodecError> {
        let bytes =
            rkyv::to_bytes::<Error>(self).map_err(|e| RkyvCodecError::Serialize(e.to_string()))?;
        Ok(bytes.to_vec())
    }
}

/// Trait alias for values that can be decoded from validated rkyv bytes.
pub trait RkyvDecode: Sized {
    fn decode_bytes(bytes: &[u8]) -> Result<Self, RkyvCodecError>;
}

impl<T> RkyvDecode for T
where
    T: rkyv::Archive,
    T::Archived:
        for<'a> CheckBytes<HighValidator<'a>> + rkyv::Deserialize<T, HighFromBytesDeserializer>,
{
    fn decode_bytes(bytes: &[u8]) -> Result<Self, RkyvCodecError> {
        decode_owned_with_alignment_fallback::<T>(bytes)
    }
}

/// Trait alias for values that can be materialized from a validated archived reference.
pub trait RkyvFromArchived: Sized {
    type Archived;

    fn from_archived(archived: &Self::Archived) -> Result<Self, RkyvCodecError>;
}

impl<T> RkyvFromArchived for T
where
    T: rkyv::Archive,
    T::Archived: rkyv::Deserialize<T, rkyv::api::high::HighDeserializer<Error>>,
{
    type Archived = T::Archived;

    fn from_archived(archived: &Self::Archived) -> Result<Self, RkyvCodecError> {
        rkyv::deserialize::<T, Error>(archived)
            .map_err(|e| RkyvCodecError::Deserialize(e.to_string()))
    }
}

#[derive(Debug, ThisError, Clone)]
pub enum RkyvCodecError {
    #[error("rkyv serialize error: {0}")]
    Serialize(String),
    #[error("rkyv validation error: {0}")]
    Validate(String),
    #[error("rkyv deserialize error: {0}")]
    Deserialize(String),
}

impl RkyvCodecError {
    fn is_alignment_related(&self) -> bool {
        match self {
            Self::Validate(msg) | Self::Deserialize(msg) => {
                msg.contains("underaligned") || msg.contains("unaligned")
            }
            Self::Serialize(_) => false,
        }
    }
}

pub fn encode<T>(value: &T) -> Result<Vec<u8>, RkyvCodecError>
where
    T: RkyvEncode,
{
    value.encode_bytes()
}

fn decode_checked<T>(bytes: &[u8]) -> Result<T, RkyvCodecError>
where
    T: rkyv::Archive,
    T::Archived:
        for<'a> CheckBytes<HighValidator<'a>> + rkyv::Deserialize<T, HighFromBytesDeserializer>,
{
    rkyv::from_bytes::<T, Error>(bytes).map_err(|e| RkyvCodecError::Deserialize(e.to_string()))
}

fn decode_owned_with_alignment_fallback<T>(bytes: &[u8]) -> Result<T, RkyvCodecError>
where
    T: rkyv::Archive,
    T::Archived:
        for<'a> CheckBytes<HighValidator<'a>> + rkyv::Deserialize<T, HighFromBytesDeserializer>,
{
    match decode_checked::<T>(bytes) {
        Ok(value) => Ok(value),
        Err(err) if err.is_alignment_related() => {
            let aligned = copy_into_aligned(bytes);
            decode_checked::<T>(aligned.as_slice())
        }
        Err(err) => Err(err),
    }
}

/// Decode a payload into owned data.
///
/// This first attempts direct decode to avoid an allocation, and retries from
/// `AlignedVec` only when rkyv reports under-alignment.
pub fn decode<T>(bytes: &[u8]) -> Result<T, RkyvCodecError>
where
    T: RkyvDecode,
{
    T::decode_bytes(bytes)
}

pub fn decode_archived<T>(archived: &<T as RkyvFromArchived>::Archived) -> Result<T, RkyvCodecError>
where
    T: RkyvFromArchived,
{
    T::from_archived(archived)
}

pub fn copy_into_aligned(bytes: &[u8]) -> AlignedVec {
    let mut aligned = AlignedVec::with_capacity(bytes.len());
    aligned.extend_from_slice(bytes);
    aligned
}

pub fn validate_archived_root<A>(bytes: &[u8]) -> Result<(), RkyvCodecError>
where
    A: rkyv::Portable + for<'a> CheckBytes<HighValidator<'a>>,
{
    rkyv::access::<A, Error>(bytes)
        .map(|_| ())
        .map_err(|e| RkyvCodecError::Validate(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    struct CodecFixture {
        id: u64,
        values: Vec<u32>,
    }

    #[test]
    fn encode_decode_roundtrip() {
        let fixture = CodecFixture {
            id: 7,
            values: vec![1, 2, 3, 5, 8],
        };

        let bytes = encode(&fixture).expect("encode fixture");
        let decoded: CodecFixture = decode(&bytes).expect("decode fixture");
        assert_eq!(decoded, fixture);
    }

    #[test]
    fn decode_handles_underaligned_slice() {
        let fixture = CodecFixture {
            id: 42,
            values: vec![13, 21, 34],
        };

        let payload = encode(&fixture).expect("encode fixture");
        let mut framed = Vec::with_capacity(payload.len() + 1);
        framed.push(0xFF);
        framed.extend_from_slice(&payload);

        let decoded: CodecFixture = decode(&framed[1..]).expect("decode underaligned payload");
        assert_eq!(decoded, fixture);
    }

    #[test]
    fn validate_archived_root_rejects_invalid_input() {
        let bad = [1u8, 2, 3, 4];
        let err = validate_archived_root::<rkyv::Archived<CodecFixture>>(&bad);
        assert!(matches!(err, Err(RkyvCodecError::Validate(_))));
    }
}
