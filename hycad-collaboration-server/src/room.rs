//! Room management for collaboration sessions
//!
//! Each room represents a collaborative editing session for a single document.

use futures_util::stream::SplitSink;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::net::TcpStream;
use tokio::sync::{Mutex, RwLock};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use yrs::Doc;

/// Unique identifier for a room
pub type RoomId = String;

/// Unique identifier for a client
pub type ClientId = String;

/// Handle to a connected client's WebSocket sender
pub type ClientSender = SplitSink<WebSocketStream<TcpStream>, Message>;

/// Serialized handle to a client's WebSocket sink.
pub type SharedClientSender = Arc<Mutex<ClientSender>>;

/// A collaborative editing room
pub struct Room {
    /// Room identifier
    #[allow(dead_code)]
    pub id: RoomId,
    /// CRDT document for this room
    pub doc: Doc,
    /// Connected clients
    pub clients: HashMap<ClientId, SharedClientSender>,
    /// Last activity timestamp
    pub last_activity: Instant,
}

impl Room {
    /// Create a new room
    pub fn new(id: RoomId) -> Self {
        Self {
            id,
            doc: Doc::new(),
            clients: HashMap::new(),
            last_activity: Instant::now(),
        }
    }

    /// Add a client to the room
    pub fn add_client(&mut self, client_id: ClientId, sender: SharedClientSender) {
        self.clients.insert(client_id, sender);
        self.last_activity = Instant::now();
    }

    /// Remove a client from the room
    pub fn remove_client(&mut self, client_id: &str) -> bool {
        self.last_activity = Instant::now();
        self.clients.remove(client_id).is_some()
    }

    /// Check if the room is empty
    pub fn is_empty(&self) -> bool {
        self.clients.is_empty()
    }

    /// Get the number of clients in the room
    #[allow(dead_code)]
    pub fn client_count(&self) -> usize {
        self.clients.len()
    }

    /// Update last activity timestamp
    pub fn touch(&mut self) {
        self.last_activity = Instant::now();
    }
}

/// Manager for all active rooms
pub struct RoomManager {
    rooms: RwLock<HashMap<RoomId, Arc<RwLock<Room>>>>,
}

impl RoomManager {
    /// Create a new room manager
    pub fn new() -> Self {
        Self {
            rooms: RwLock::new(HashMap::new()),
        }
    }

    /// Get or create a room
    pub async fn get_or_create_room(&self, room_id: &str) -> Arc<RwLock<Room>> {
        if let Some(room) = self.get_room(room_id).await {
            return room;
        }

        let mut rooms = self.rooms.write().await;
        rooms
            .entry(room_id.to_string())
            .or_insert_with(|| Arc::new(RwLock::new(Room::new(room_id.to_string()))))
            .clone()
    }

    /// Look up an existing room without creating one.
    pub async fn get_room(&self, room_id: &str) -> Option<Arc<RwLock<Room>>> {
        self.rooms.read().await.get(room_id).cloned()
    }

    /// Remove a room
    #[allow(dead_code)]
    pub async fn remove_room(&self, room_id: &str) -> bool {
        let mut rooms = self.rooms.write().await;
        rooms.remove(room_id).is_some()
    }

    /// Get all room IDs
    #[allow(dead_code)]
    pub async fn get_room_ids(&self) -> Vec<RoomId> {
        let rooms = self.rooms.read().await;
        rooms.keys().cloned().collect()
    }

    /// Cleanup inactive rooms
    pub async fn cleanup_inactive_rooms(&self, timeout_secs: u64) -> Vec<RoomId> {
        let mut rooms = self.rooms.write().await;
        let now = Instant::now();
        let mut removed = Vec::new();

        rooms.retain(|id, room| {
            let room_guard = room.try_read();
            if let Ok(r) = room_guard {
                // A count above one means a connection currently holds a room
                // handle and may be about to join it. Do not remove that room
                // between lookup and client registration.
                if Arc::strong_count(room) == 1
                    && r.is_empty()
                    && now.duration_since(r.last_activity).as_secs() > timeout_secs
                {
                    removed.push(id.clone());
                    return false;
                }
            }
            true
        });

        removed
    }
}

impl Default for RoomManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lookup_does_not_create_a_room() {
        let manager = RoomManager::new();
        assert!(manager.get_room("missing").await.is_none());
        assert!(manager.get_room_ids().await.is_empty());
    }

    #[tokio::test]
    async fn get_or_create_is_idempotent() {
        let manager = RoomManager::new();
        let first = manager.get_or_create_room("drawing").await;
        let second = manager.get_or_create_room("drawing").await;
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(manager.get_room_ids().await, vec!["drawing".to_string()]);
    }
}
