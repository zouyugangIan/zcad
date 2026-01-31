//! Collaboration Protocol - Protobuf message definitions
//!
//! 定义实时协作系统的所有消息类型，使用 prost 进行序列化。

use prost::Message;
use serde::{Deserialize, Serialize};

// 导入生成的 protobuf 类型
mod generated {
    include!("generated/hycad.collab.rs");
}
pub use generated::*;

/// 高级协作消息枚举 - 提供更友好的 API
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CollabMessage {
    JoinRoom {
        room_id: String,
        user_id: String,
        user_name: String,
        auth_token: String,
    },
    LeaveRoom {
        user_id: String,
    },
    SyncStep1 {
        state_vector: Vec<u8>,
    },
    SyncStep2 {
        update: Vec<u8>,
    },
    Update {
        user_id: String,
        update: Vec<u8>,
        timestamp: u64,
    },
    Awareness {
        user_id: String,
        user_name: String,
        cursor: Option<(f64, f64)>,
        selected_ids: Vec<String>,
    },
    Heartbeat {
        timestamp: u64,
    },
    Error {
        code: u32,
        message: String,
    },
}

/// Protobuf 编解码错误
#[derive(Debug, thiserror::Error)]
pub enum ProtobufError {
    #[error("Encode error: {0}")]
    EncodeError(#[from] prost::EncodeError),
    #[error("Decode error: {0}")]
    DecodeError(#[from] prost::DecodeError),
    #[error("Unknown message type")]
    UnknownMessageType,
    #[error("Empty payload")]
    EmptyPayload,
}

/// Protobuf 编解码器
pub struct ProtobufCodec;

impl ProtobufCodec {
    /// 将 CollabMessage 编码为 Protobuf 二进制格式
    pub fn encode(message: &CollabMessage) -> Result<Vec<u8>, ProtobufError> {
        let payload = match message {
            CollabMessage::JoinRoom {
                room_id,
                user_id,
                user_name,
                auth_token,
            } => collab_envelope::Payload::JoinRoom(JoinRoomMsg {
                room_id: room_id.clone(),
                user_id: user_id.clone(),
                user_name: user_name.clone(),
                auth_token: auth_token.clone(),
            }),
            CollabMessage::LeaveRoom { user_id } => {
                collab_envelope::Payload::LeaveRoom(LeaveRoomMsg {
                    user_id: user_id.clone(),
                })
            }
            CollabMessage::SyncStep1 { state_vector } => {
                collab_envelope::Payload::SyncStep1(SyncStep1Msg {
                    state_vector: state_vector.clone(),
                })
            }
            CollabMessage::SyncStep2 { update } => {
                collab_envelope::Payload::SyncStep2(SyncStep2Msg {
                    update: update.clone(),
                })
            }
            CollabMessage::Update {
                user_id,
                update,
                timestamp,
            } => collab_envelope::Payload::Update(UpdateMsg {
                user_id: user_id.clone(),
                update: update.clone(),
                timestamp: *timestamp,
            }),
            CollabMessage::Awareness {
                user_id,
                user_name,
                cursor,
                selected_ids,
            } => collab_envelope::Payload::Awareness(AwarenessMsg {
                user_id: user_id.clone(),
                user_name: user_name.clone(),
                cursor: cursor.map(|(x, y)| Point2D { x, y }),
                selected_ids: selected_ids.clone(),
            }),
            CollabMessage::Heartbeat { timestamp } => {
                collab_envelope::Payload::Heartbeat(HeartbeatMsg {
                    timestamp: *timestamp,
                })
            }
            CollabMessage::Error { code, message } => collab_envelope::Payload::Error(ErrorMsg {
                code: *code,
                message: message.clone(),
            }),
        };

        let envelope = CollabEnvelope {
            payload: Some(payload),
        };
        Ok(envelope.encode_to_vec())
    }

    /// 从 Protobuf 二进制格式解码为 CollabMessage
    pub fn decode(data: &[u8]) -> Result<CollabMessage, ProtobufError> {
        let envelope = CollabEnvelope::decode(data)?;
        match envelope.payload {
            Some(collab_envelope::Payload::JoinRoom(msg)) => Ok(CollabMessage::JoinRoom {
                room_id: msg.room_id,
                user_id: msg.user_id,
                user_name: msg.user_name,
                auth_token: msg.auth_token,
            }),
            Some(collab_envelope::Payload::LeaveRoom(msg)) => Ok(CollabMessage::LeaveRoom {
                user_id: msg.user_id,
            }),
            Some(collab_envelope::Payload::SyncStep1(msg)) => Ok(CollabMessage::SyncStep1 {
                state_vector: msg.state_vector,
            }),
            Some(collab_envelope::Payload::SyncStep2(msg)) => {
                Ok(CollabMessage::SyncStep2 { update: msg.update })
            }
            Some(collab_envelope::Payload::Update(msg)) => Ok(CollabMessage::Update {
                user_id: msg.user_id,
                update: msg.update,
                timestamp: msg.timestamp,
            }),
            Some(collab_envelope::Payload::Awareness(msg)) => Ok(CollabMessage::Awareness {
                user_id: msg.user_id,
                user_name: msg.user_name,
                cursor: msg.cursor.map(|p| (p.x, p.y)),
                selected_ids: msg.selected_ids,
            }),
            Some(collab_envelope::Payload::Heartbeat(msg)) => Ok(CollabMessage::Heartbeat {
                timestamp: msg.timestamp,
            }),
            Some(collab_envelope::Payload::Error(msg)) => Ok(CollabMessage::Error {
                code: msg.code,
                message: msg.message,
            }),
            None => Err(ProtobufError::EmptyPayload),
        }
    }

    /// 将 CollabMessage 编码为 JSON 格式（用于比较大小）
    pub fn encode_json(message: &CollabMessage) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_join_room_roundtrip() {
        let msg = CollabMessage::JoinRoom {
            room_id: "room-123".to_string(),
            user_id: "user-456".to_string(),
            user_name: "Alice".to_string(),
            auth_token: "token-xyz".to_string(),
        };

        let encoded = ProtobufCodec::encode(&msg).unwrap();
        let decoded = ProtobufCodec::decode(&encoded).unwrap();

        assert_eq!(msg, decoded);
    }

    #[test]
    fn test_awareness_roundtrip() {
        let msg = CollabMessage::Awareness {
            user_id: "user-1".to_string(),
            user_name: "Bob".to_string(),
            cursor: Some((100.5, 200.3)),
            selected_ids: vec!["entity-1".to_string(), "entity-2".to_string()],
        };

        let encoded = ProtobufCodec::encode(&msg).unwrap();
        let decoded = ProtobufCodec::decode(&encoded).unwrap();

        assert_eq!(msg, decoded);
    }

    #[test]
    fn test_heartbeat_roundtrip() {
        let msg = CollabMessage::Heartbeat {
            timestamp: 1234567890,
        };

        let encoded = ProtobufCodec::encode(&msg).unwrap();
        let decoded = ProtobufCodec::decode(&encoded).unwrap();

        assert_eq!(msg, decoded);
    }

    #[test]
    fn test_protobuf_smaller_than_json() {
        let msg = CollabMessage::JoinRoom {
            room_id: "room-123".to_string(),
            user_id: "user-456".to_string(),
            user_name: "Alice".to_string(),
            auth_token: "token-xyz".to_string(),
        };

        let protobuf_size = ProtobufCodec::encode(&msg).unwrap().len();
        let json_size = ProtobufCodec::encode_json(&msg).unwrap().len();

        // Protobuf should be smaller than JSON
        assert!(protobuf_size < json_size);
    }
}
