//! WebSocket server implementation

use crate::room::{ClientId, RoomManager};
use futures_util::{SinkExt, StreamExt};
use hycad_core_types::collab_protocol::{CollabMessage, ProtobufCodec};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::RwLock;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tracing::{error, info, warn};
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{ReadTxn, Transact};

/// Server configuration
#[derive(Clone)]
pub struct ServerConfig {
    pub addr: SocketAddr,
    pub room_timeout_secs: u64,
}

/// Run the collaboration server
pub async fn run_server(config: ServerConfig) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(&config.addr).await?;
    let room_manager = Arc::new(RoomManager::new());

    // Spawn cleanup task
    let cleanup_manager = room_manager.clone();
    let timeout = config.room_timeout_secs;
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            let removed = cleanup_manager.cleanup_inactive_rooms(timeout).await;
            if !removed.is_empty() {
                info!("Cleaned up {} inactive rooms", removed.len());
            }
        }
    });

    info!("Collaboration server listening on {}", config.addr);

    while let Ok((stream, addr)) = listener.accept().await {
        let manager = room_manager.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_connection(stream, addr, manager).await {
                error!("Connection error from {}: {}", addr, e);
            }
        });
    }

    Ok(())
}

/// Handle a single WebSocket connection
async fn handle_connection(
    stream: TcpStream,
    addr: SocketAddr,
    room_manager: Arc<RoomManager>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    info!("New connection from {}", addr);

    let ws_stream = tokio_tungstenite::accept_async(stream).await?;
    let (write, mut read) = ws_stream.split();
    let write = Arc::new(RwLock::new(write));

    let mut current_room: Option<String> = None;
    let client_id: ClientId = uuid::Uuid::new_v4().to_string();

    while let Some(msg) = read.next().await {
        match msg {
            Ok(WsMessage::Binary(data)) => {
                match ProtobufCodec::decode(&data) {
                    Ok(collab_msg) => {
                        match &collab_msg {
                            CollabMessage::JoinRoom {
                                room_id, user_id, ..
                            } => {
                                // Leave current room if any
                                if let Some(ref old_room_id) = current_room {
                                    let room = room_manager.get_or_create_room(old_room_id).await;
                                    room.write().await.remove_client(&client_id);
                                }

                                // Join new room
                                let room = room_manager.get_or_create_room(room_id).await;
                                room.write()
                                    .await
                                    .add_client(client_id.clone(), write.clone());
                                current_room = Some(room_id.clone());

                                info!("Client {} joined room {}", user_id, room_id);

                                // Send sync step 1 (request state)
                                let room_guard = room.read().await;
                                let state_vector =
                                    room_guard.doc.transact().state_vector().encode_v1();
                                drop(room_guard);

                                let sync_msg = CollabMessage::SyncStep2 {
                                    update: state_vector,
                                };
                                if let Ok(encoded) = ProtobufCodec::encode(&sync_msg) {
                                    let mut w = write.write().await;
                                    let _ = w.send(WsMessage::Binary(encoded.into())).await;
                                }
                            }
                            CollabMessage::LeaveRoom { user_id } => {
                                if let Some(ref room_id) = current_room {
                                    let room = room_manager.get_or_create_room(room_id).await;
                                    room.write().await.remove_client(&client_id);
                                    info!("Client {} left room {}", user_id, room_id);
                                }
                                current_room = None;
                            }
                            CollabMessage::Update { update, .. } => {
                                if let Some(ref room_id) = current_room {
                                    let room = room_manager.get_or_create_room(room_id).await;

                                    // Apply update to room's doc
                                    {
                                        let mut room_guard = room.write().await;
                                        if let Ok(update_decoded) = yrs::Update::decode_v1(update) {
                                            let mut txn = room_guard.doc.transact_mut();
                                            txn.apply_update(update_decoded);
                                        }
                                        room_guard.touch();
                                    }

                                    // Broadcast to other clients
                                    broadcast_to_room(&room, &client_id, &data).await;
                                }
                            }
                            CollabMessage::Awareness { .. } => {
                                if let Some(ref room_id) = current_room {
                                    let room = room_manager.get_or_create_room(room_id).await;
                                    broadcast_to_room(&room, &client_id, &data).await;
                                }
                            }
                            CollabMessage::Heartbeat { .. } => {
                                // Echo heartbeat back
                                let mut w = write.write().await;
                                let _ = w.send(WsMessage::Binary(data.into())).await;
                            }
                            _ => {}
                        }
                    }
                    Err(e) => {
                        warn!("Failed to decode message from {}: {}", addr, e);
                    }
                }
            }
            Ok(WsMessage::Close(_)) => {
                info!("Client {} disconnected", addr);
                break;
            }
            Ok(WsMessage::Ping(data)) => {
                let mut w = write.write().await;
                let _ = w.send(WsMessage::Pong(data)).await;
            }
            Err(e) => {
                error!("WebSocket error from {}: {}", addr, e);
                break;
            }
            _ => {}
        }
    }

    // Cleanup on disconnect
    if let Some(ref room_id) = current_room {
        let room = room_manager.get_or_create_room(room_id).await;
        room.write().await.remove_client(&client_id);
    }

    Ok(())
}

/// Broadcast a message to all clients in a room except the sender
async fn broadcast_to_room(
    room: &Arc<RwLock<crate::room::Room>>,
    exclude_client: &str,
    data: &[u8],
) {
    let room_guard = room.read().await;
    for (client_id, sender) in &room_guard.clients {
        if client_id != exclude_client {
            let mut w = sender.write().await;
            let _ = w.send(WsMessage::Binary(data.to_vec().into())).await;
        }
    }
}
