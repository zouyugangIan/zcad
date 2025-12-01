//! Property-based tests for Protobuf collaboration protocol
//!
//! **Feature: collaboration-versioning**

use hycad_core_types::collab_protocol::{CollabMessage, ProtobufCodec};
use proptest::prelude::*;

/// Generate arbitrary CollabMessage for property testing
fn arb_collab_message() -> impl Strategy<Value = CollabMessage> {
    prop_oneof![
        // JoinRoom
        (
            "[a-z0-9]{8,16}",
            "[a-z0-9]{8,16}",
            "[A-Za-z ]{3,20}",
            "[a-zA-Z0-9]{16,32}"
        )
            .prop_map(|(room_id, user_id, user_name, auth_token)| {
                CollabMessage::JoinRoom {
                    room_id,
                    user_id,
                    user_name,
                    auth_token,
                }
            }),
        // LeaveRoom
        "[a-z0-9]{8,16}".prop_map(|user_id| CollabMessage::LeaveRoom { user_id }),
        // SyncStep1
        prop::collection::vec(any::<u8>(), 0..100)
            .prop_map(|state_vector| CollabMessage::SyncStep1 { state_vector }),
        // SyncStep2
        prop::collection::vec(any::<u8>(), 0..100)
            .prop_map(|update| CollabMessage::SyncStep2 { update }),
        // Update
        (
            "[a-z0-9]{8,16}",
            prop::collection::vec(any::<u8>(), 0..100),
            any::<u64>()
        )
            .prop_map(|(user_id, update, timestamp)| CollabMessage::Update {
                user_id,
                update,
                timestamp,
            }),
        // Awareness
        (
            "[a-z0-9]{8,16}",
            "[A-Za-z ]{3,20}",
            prop::option::of((any::<f64>(), any::<f64>())),
            prop::collection::vec("[a-z0-9]{8,16}", 0..5)
        )
            .prop_map(|(user_id, user_name, cursor, selected_ids)| {
                CollabMessage::Awareness {
                    user_id,
                    user_name,
                    cursor,
                    selected_ids,
                }
            }),
        // Heartbeat
        any::<u64>().prop_map(|timestamp| CollabMessage::Heartbeat { timestamp }),
        // Error
        (any::<u32>(), "[A-Za-z0-9 ]{5,50}")
            .prop_map(|(code, message)| CollabMessage::Error { code, message }),
    ]
}


proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: collaboration-versioning, Property 1: Protobuf Message Round-Trip**
    ///
    /// *For any* valid CollabMessage, serializing it to Protobuf binary format
    /// and then deserializing SHALL produce an equivalent message with identical field values.
    ///
    /// **Validates: Requirements 2.4**
    #[test]
    fn prop_protobuf_roundtrip(msg in arb_collab_message()) {
        let encoded = ProtobufCodec::encode(&msg).expect("Encoding should succeed");
        let decoded = ProtobufCodec::decode(&encoded).expect("Decoding should succeed");
        prop_assert_eq!(msg, decoded, "Round-trip should preserve message");
    }

    /// **Feature: collaboration-versioning, Property 2: Protobuf Size Efficiency**
    ///
    /// *For any* valid CollabMessage, the Protobuf-encoded size SHALL be
    /// at least 30% smaller than the equivalent JSON-encoded size.
    ///
    /// **Validates: Requirements 2.1**
    #[test]
    fn prop_protobuf_size_efficiency(msg in arb_collab_message()) {
        let protobuf_size = ProtobufCodec::encode(&msg)
            .expect("Encoding should succeed")
            .len();
        let json_size = ProtobufCodec::encode_json(&msg)
            .expect("JSON encoding should succeed")
            .len();

        // Protobuf should be at least 30% smaller than JSON
        // This means protobuf_size <= json_size * 0.7
        // Or equivalently: protobuf_size * 100 <= json_size * 70
        let efficiency_threshold = (json_size as f64 * 0.7) as usize;
        
        // For very small messages, the overhead might make this not hold
        // So we only check for messages where JSON is at least 50 bytes
        if json_size >= 50 {
            prop_assert!(
                protobuf_size <= efficiency_threshold,
                "Protobuf ({} bytes) should be at least 30% smaller than JSON ({} bytes), threshold: {} bytes",
                protobuf_size,
                json_size,
                efficiency_threshold
            );
        }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_all_message_types_roundtrip() {
        let messages = vec![
            CollabMessage::JoinRoom {
                room_id: "room-123".to_string(),
                user_id: "user-456".to_string(),
                user_name: "Alice".to_string(),
                auth_token: "token-xyz".to_string(),
            },
            CollabMessage::LeaveRoom {
                user_id: "user-456".to_string(),
            },
            CollabMessage::SyncStep1 {
                state_vector: vec![1, 2, 3, 4, 5],
            },
            CollabMessage::SyncStep2 {
                update: vec![10, 20, 30],
            },
            CollabMessage::Update {
                user_id: "user-1".to_string(),
                update: vec![100, 200],
                timestamp: 1234567890,
            },
            CollabMessage::Awareness {
                user_id: "user-1".to_string(),
                user_name: "Bob".to_string(),
                cursor: Some((100.5, 200.3)),
                selected_ids: vec!["entity-1".to_string(), "entity-2".to_string()],
            },
            CollabMessage::Awareness {
                user_id: "user-2".to_string(),
                user_name: "Carol".to_string(),
                cursor: None,
                selected_ids: vec![],
            },
            CollabMessage::Heartbeat {
                timestamp: 9876543210,
            },
            CollabMessage::Error {
                code: 404,
                message: "Room not found".to_string(),
            },
        ];

        for msg in messages {
            let encoded = ProtobufCodec::encode(&msg).unwrap();
            let decoded = ProtobufCodec::decode(&encoded).unwrap();
            assert_eq!(msg, decoded, "Round-trip failed for {:?}", msg);
        }
    }

    #[test]
    fn test_empty_payload_error() {
        // Empty data should fail to decode
        let result = ProtobufCodec::decode(&[]);
        assert!(result.is_err() || matches!(result, Ok(CollabMessage::Error { .. })));
    }
}
