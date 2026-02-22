//! Room management for collaboration sessions
//!
//! Each room represents a collaborative editing session for a single document.

use futures_util::stream::SplitSink;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::net::TcpStream;
use tokio::sync::RwLock;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use yrs::Doc;

/// Unique identifier for a room
pub type RoomId = String;

/// Unique identifier for a client
pub type ClientId = String;

/// Handle to a connected client's WebSocket sender
pub type ClientSender = SplitSink<WebSocketStream<TcpStream>, Message>;

/// A collaborative editing room
pub struct Room {
    /// Room identifier
    #[allow(dead_code)]
    pub id: RoomId,
    /// CRDT document for this room
    pub doc: Doc,
    /// Connected clients
    pub clients: HashMap<ClientId, Arc<RwLock<ClientSender>>>,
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
    pub fn add_client(&mut self, client_id: ClientId, sender: Arc<RwLock<ClientSender>>) {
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
        let mut rooms = self.rooms.write().await;
        if let Some(room) = rooms.get(room_id) {
            room.clone()
        } else {
            let room = Arc::new(RwLock::new(Room::new(room_id.to_string())));
            rooms.insert(room_id.to_string(), room.clone());
            room
        }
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
                if r.is_empty() && now.duration_since(r.last_activity).as_secs() > timeout_secs {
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
