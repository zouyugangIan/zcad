use hycad_core_types::collab_protocol::CollabMessage;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
    Error,
}

pub struct NetworkClient {
    pub url: String,
    pub state: ConnectionState,
    offline_queue: Vec<CollabMessage>,
    incoming_queue: Vec<CollabMessage>,
}

impl NetworkClient {
    pub fn new() -> Self {
        Self {
            url: "ws://localhost:8080".to_string(), // Default URL
            state: ConnectionState::Disconnected,
            offline_queue: Vec::new(),
            incoming_queue: Vec::new(),
        }
    }

    pub fn is_connected(&self) -> bool {
        self.state == ConnectionState::Connected
    }

    pub fn connection_state(&self) -> &ConnectionState {
        &self.state
    }

    pub fn send(&mut self, msg: CollabMessage) -> Result<(), String> {
        if self.is_connected() {
            // In a real implementation, this would send over the websocket
            // For now, we just simulate success
            Ok(())
        } else {
            self.offline_queue.push(msg);
            Ok(())
        }
    }

    pub fn offline_queue_len(&self) -> usize {
        self.offline_queue.len()
    }

    pub fn drain_offline_queue(&mut self) -> Vec<CollabMessage> {
        std::mem::take(&mut self.offline_queue)
    }

    // Simulation methods for testing
    pub fn simulate_connect(&mut self, _room: String, _user: String) {
        self.state = ConnectionState::Connected;
    }

    pub fn simulate_disconnect(&mut self) {
        self.state = ConnectionState::Disconnected;
    }

    pub fn simulate_receive(&mut self, msg: CollabMessage) {
        self.incoming_queue.push(msg);
    }

    pub fn poll_messages(&mut self) -> Vec<CollabMessage> {
        std::mem::take(&mut self.incoming_queue)
    }
}

impl Default for NetworkClient {
    fn default() -> Self {
        Self::new()
    }
}

pub struct ReconnectManager {
    pub attempt: u32,
    pub max_attempts: u32,
    pub initial_delay_ms: u64,
    pub max_delay_ms: u64,
    pub enabled: bool,
}

impl ReconnectManager {
    pub fn new(max_attempts: u32) -> Self {
        Self {
            attempt: 0,
            max_attempts,
            initial_delay_ms: 1000,
            max_delay_ms: 30000,
            enabled: true,
        }
    }

    pub fn get_delay(&self) -> Duration {
        if self.attempt == 0 {
            return Duration::ZERO;
        }

        // Exponential backoff: initial * 2^(attempt-1)
        let multiplier = 2u64.pow(self.attempt - 1);
        let delay_ms = self.initial_delay_ms.saturating_mul(multiplier);

        // Cap at max_delay
        let capped_ms = delay_ms.min(self.max_delay_ms);

        Duration::from_millis(capped_ms)
    }

    pub fn record_failure(&mut self) {
        self.attempt += 1;
    }

    pub fn should_reconnect(&self) -> bool {
        self.enabled && self.attempt < self.max_attempts
    }

    pub fn reset(&mut self) {
        self.attempt = 0;
    }

    pub fn disable(&mut self) {
        self.enabled = false;
    }
}

impl Default for ReconnectManager {
    fn default() -> Self {
        Self {
            attempt: 0,
            max_attempts: 5,
            initial_delay_ms: 1000,
            max_delay_ms: 30000,
            enabled: true,
        }
    }
}
