//! WebSocket collaboration server implementation.

use crate::room::{ClientId, Room, RoomManager, SharedClientSender};
use futures_util::{SinkExt, StreamExt, future::join_all};
use hycad_core_types::collab_protocol::{CollabMessage, ProtobufCodec};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use subtle::ConstantTimeEq;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, RwLock};
use tokio_tungstenite::accept_async_with_config;
use tokio_tungstenite::tungstenite::{Message as WsMessage, protocol::WebSocketConfig};
use tracing::{error, info, warn};
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{ReadTxn, StateVector, Transact};

const MAX_COLLAB_MESSAGE_BYTES: usize = 32 * 1024 * 1024;
const MAX_IDENTIFIER_BYTES: usize = 256;

/// Server configuration.
#[derive(Clone)]
pub struct ServerConfig {
    pub addr: SocketAddr,
    pub room_timeout_secs: u64,
    pub auth_token: Option<Arc<str>>,
}

/// Run the collaboration server.
pub async fn run_server(config: ServerConfig) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(&config.addr).await?;
    let room_manager = Arc::new(RoomManager::new());

    let cleanup_manager = room_manager.clone();
    let timeout = config.room_timeout_secs;
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            let removed = cleanup_manager.cleanup_inactive_rooms(timeout).await;
            if !removed.is_empty() {
                info!(room_count = removed.len(), "Cleaned up inactive rooms");
            }
        }
    });

    info!(address = %config.addr, "Collaboration server listening");

    loop {
        let (stream, addr) = listener.accept().await?;
        let manager = room_manager.clone();
        let connection_config = config.clone();
        tokio::spawn(async move {
            if let Err(error) = handle_connection(stream, addr, manager, connection_config).await {
                error!(peer = %addr, %error, "Collaboration connection failed");
            }
        });
    }
}

fn websocket_config() -> WebSocketConfig {
    WebSocketConfig {
        max_write_buffer_size: MAX_COLLAB_MESSAGE_BYTES + (1 << 20),
        max_message_size: Some(MAX_COLLAB_MESSAGE_BYTES),
        max_frame_size: Some(MAX_COLLAB_MESSAGE_BYTES),
        ..WebSocketConfig::default()
    }
}

fn token_is_authorized(expected: Option<&str>, provided: &str) -> bool {
    match expected {
        None => true,
        Some(expected) => bool::from(expected.as_bytes().ct_eq(provided.as_bytes())),
    }
}

fn valid_identifier(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_IDENTIFIER_BYTES && !value.chars().any(char::is_control)
}

async fn send_message(sender: &SharedClientSender, message: &CollabMessage) -> Result<(), String> {
    let encoded = ProtobufCodec::encode(message).map_err(|error| error.to_string())?;
    sender
        .lock()
        .await
        .send(WsMessage::Binary(encoded))
        .await
        .map_err(|error| error.to_string())
}

async fn send_error(sender: &SharedClientSender, code: u32, message: impl Into<String>) {
    let message = CollabMessage::Error {
        code,
        message: message.into(),
    };
    if let Err(error) = send_message(sender, &message).await {
        warn!(%error, "Failed to send collaboration protocol error");
    }
}

async fn remove_client_if_present(room_manager: &RoomManager, room_id: &str, client_id: &str) {
    if let Some(room) = room_manager.get_room(room_id).await {
        room.write().await.remove_client(client_id);
    }
}

async fn apply_room_update(room: &Arc<RwLock<Room>>, update: &[u8]) -> Result<(), String> {
    let mut room_guard = room.write().await;
    {
        // yrs::Update is !Send. Decode only after the final await and consume
        // it before leaving this synchronous critical span.
        let decoded = yrs::Update::decode_v1(update)
            .map_err(|error| format!("invalid Yjs update: {error}"))?;
        let mut transaction = room_guard.doc.transact_mut();
        transaction.apply_update(decoded);
    }
    room_guard.touch();
    Ok(())
}

async fn room_for_joined_client(
    room_manager: &RoomManager,
    current_room: Option<&str>,
) -> Option<Arc<RwLock<Room>>> {
    let room_id = current_room?;
    room_manager.get_room(room_id).await
}

/// Handle a single WebSocket connection.
async fn handle_connection(
    stream: TcpStream,
    addr: SocketAddr,
    room_manager: Arc<RoomManager>,
    config: ServerConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    info!(peer = %addr, "New collaboration connection");

    let ws_stream = accept_async_with_config(stream, Some(websocket_config())).await?;
    let (write, mut read) = ws_stream.split();
    let write = Arc::new(Mutex::new(write));

    let mut current_room: Option<String> = None;
    let mut current_user_id: Option<String> = None;
    let client_id: ClientId = uuid::Uuid::new_v4().to_string();

    while let Some(message) = read.next().await {
        match message {
            Ok(WsMessage::Binary(data)) => {
                let collab_message = match ProtobufCodec::decode(&data) {
                    Ok(message) => message,
                    Err(error) => {
                        warn!(peer = %addr, %error, "Rejected malformed collaboration message");
                        send_error(&write, 400, "Malformed collaboration message").await;
                        continue;
                    }
                };

                match collab_message {
                    CollabMessage::JoinRoom {
                        room_id,
                        user_id,
                        auth_token,
                        ..
                    } => {
                        if !valid_identifier(&room_id) || !valid_identifier(&user_id) {
                            send_error(&write, 400, "Invalid room or user identifier").await;
                            continue;
                        }
                        if !token_is_authorized(config.auth_token.as_deref(), &auth_token) {
                            warn!(peer = %addr, "Rejected collaboration authentication");
                            send_error(&write, 401, "Authentication failed").await;
                            let _ = write.lock().await.send(WsMessage::Close(None)).await;
                            break;
                        }

                        if let Some(old_room_id) = current_room.take() {
                            remove_client_if_present(&room_manager, &old_room_id, &client_id).await;
                        }

                        let room = room_manager.get_or_create_room(&room_id).await;
                        room.write()
                            .await
                            .add_client(client_id.clone(), write.clone());
                        current_room = Some(room_id.clone());
                        current_user_id = Some(user_id.clone());
                        info!(%user_id, %room_id, "Client joined collaboration room");

                        // Yjs sync step 1 carries a state vector. The peer uses
                        // it to calculate the differential update for step 2.
                        let state_vector = {
                            let room_guard = room.read().await;
                            room_guard.doc.transact().state_vector().encode_v1()
                        };
                        if send_message(&write, &CollabMessage::SyncStep1 { state_vector })
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    CollabMessage::LeaveRoom { user_id } => {
                        if current_user_id.as_deref() != Some(user_id.as_str()) {
                            send_error(&write, 403, "User identity does not match this session")
                                .await;
                            continue;
                        }
                        if let Some(room_id) = current_room.take() {
                            remove_client_if_present(&room_manager, &room_id, &client_id).await;
                            info!(%user_id, %room_id, "Client left collaboration room");
                        }
                        current_user_id = None;
                    }
                    CollabMessage::SyncStep1 { state_vector } => {
                        let Some(room) =
                            room_for_joined_client(&room_manager, current_room.as_deref()).await
                        else {
                            send_error(&write, 409, "Join a room before synchronizing").await;
                            continue;
                        };

                        let update_result = {
                            let room_guard = room.read().await;
                            StateVector::decode_v1(&state_vector)
                                .map_err(|error| format!("Invalid state vector: {error}"))
                                .map(|state_vector| {
                                    room_guard
                                        .doc
                                        .transact()
                                        .encode_state_as_update_v1(&state_vector)
                                })
                        };
                        let update = match update_result {
                            Ok(update) => update,
                            Err(error) => {
                                send_error(&write, 422, error).await;
                                continue;
                            }
                        };
                        room.write().await.touch();
                        if send_message(&write, &CollabMessage::SyncStep2 { update })
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    CollabMessage::SyncStep2 { update } => {
                        let Some(room) =
                            room_for_joined_client(&room_manager, current_room.as_deref()).await
                        else {
                            send_error(&write, 409, "Join a room before synchronizing").await;
                            continue;
                        };

                        if let Err(error) = apply_room_update(&room, &update).await {
                            send_error(&write, 422, error).await;
                            continue;
                        }
                        broadcast_to_room(&room, &client_id, &data).await;
                    }
                    CollabMessage::Update {
                        user_id, update, ..
                    } => {
                        if current_user_id.as_deref() != Some(user_id.as_str()) {
                            send_error(&write, 403, "User identity does not match this session")
                                .await;
                            continue;
                        }
                        let Some(room) =
                            room_for_joined_client(&room_manager, current_room.as_deref()).await
                        else {
                            send_error(&write, 409, "Join a room before sending updates").await;
                            continue;
                        };

                        if let Err(error) = apply_room_update(&room, &update).await {
                            send_error(&write, 422, error).await;
                            continue;
                        }
                        broadcast_to_room(&room, &client_id, &data).await;
                    }
                    CollabMessage::Awareness { user_id, .. } => {
                        if current_user_id.as_deref() != Some(user_id.as_str()) {
                            send_error(&write, 403, "User identity does not match this session")
                                .await;
                            continue;
                        }
                        let Some(room) =
                            room_for_joined_client(&room_manager, current_room.as_deref()).await
                        else {
                            send_error(&write, 409, "Join a room before sending awareness").await;
                            continue;
                        };
                        room.write().await.touch();
                        broadcast_to_room(&room, &client_id, &data).await;
                    }
                    CollabMessage::Heartbeat { .. } => {
                        if let Some(room) =
                            room_for_joined_client(&room_manager, current_room.as_deref()).await
                        {
                            room.write().await.touch();
                        }
                        if write
                            .lock()
                            .await
                            .send(WsMessage::Binary(data))
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    CollabMessage::Error { .. } => {
                        warn!(peer = %addr, "Ignored client-sent protocol error message");
                    }
                }
            }
            Ok(WsMessage::Close(_)) => {
                info!(peer = %addr, "Collaboration client disconnected");
                break;
            }
            Ok(WsMessage::Ping(data)) => {
                if write
                    .lock()
                    .await
                    .send(WsMessage::Pong(data))
                    .await
                    .is_err()
                {
                    break;
                }
            }
            Err(error) => {
                warn!(peer = %addr, %error, "Collaboration WebSocket error");
                break;
            }
            _ => {}
        }
    }

    if let Some(room_id) = current_room {
        remove_client_if_present(&room_manager, &room_id, &client_id).await;
    }

    Ok(())
}

/// Broadcast without holding the room lock across network backpressure.
async fn broadcast_to_room(room: &Arc<RwLock<Room>>, exclude_client: &str, data: &[u8]) {
    let recipients: Vec<_> = {
        let room_guard = room.read().await;
        room_guard
            .clients
            .iter()
            .filter(|(client_id, _)| client_id.as_str() != exclude_client)
            .map(|(client_id, sender)| (client_id.clone(), sender.clone()))
            .collect()
    };

    let payload = Arc::new(data.to_vec());
    let results = join_all(recipients.into_iter().map(|(client_id, sender)| {
        let payload = payload.clone();
        async move {
            let result = sender
                .lock()
                .await
                .send(WsMessage::Binary((*payload).clone()))
                .await;
            (client_id, result)
        }
    }))
    .await;

    let failed_clients: Vec<_> = results
        .into_iter()
        .filter_map(|(client_id, result)| result.is_err().then_some(client_id))
        .collect();
    if !failed_clients.is_empty() {
        let mut room_guard = room.write().await;
        for client_id in failed_clients {
            room_guard.remove_client(&client_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorization_is_optional_but_exact_when_configured() {
        assert!(token_is_authorized(None, "anything"));
        assert!(token_is_authorized(Some("secret"), "secret"));
        assert!(!token_is_authorized(Some("secret"), "Secret"));
        assert!(!token_is_authorized(Some("secret"), "secret-extra"));
    }

    #[test]
    fn identifiers_reject_empty_oversized_and_control_values() {
        assert!(valid_identifier("drawing-01"));
        assert!(!valid_identifier(""));
        assert!(!valid_identifier("bad\nroom"));
        assert!(!valid_identifier(&"x".repeat(MAX_IDENTIFIER_BYTES + 1)));
    }

    #[test]
    fn websocket_messages_are_bounded() {
        let config = websocket_config();
        assert_eq!(config.max_message_size, Some(MAX_COLLAB_MESSAGE_BYTES));
        assert_eq!(config.max_frame_size, Some(MAX_COLLAB_MESSAGE_BYTES));
    }
}
