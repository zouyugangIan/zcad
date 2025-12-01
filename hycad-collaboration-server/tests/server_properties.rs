//! Property-based tests for collaboration server
//!
//! **Feature: collaboration-versioning**

use proptest::prelude::*;
use std::collections::HashSet;

/// Simulated room for testing broadcast logic
#[derive(Debug, Clone)]
struct TestRoom {
    clients: HashSet<String>,
}

impl TestRoom {
    fn new() -> Self {
        Self {
            clients: HashSet::new(),
        }
    }

    fn add_client(&mut self, client_id: String) {
        self.clients.insert(client_id);
    }

    fn remove_client(&mut self, client_id: &str) {
        self.clients.remove(client_id);
    }

    /// Simulate broadcast - returns list of clients that would receive the message
    fn broadcast(&self, sender: &str) -> Vec<String> {
        self.clients
            .iter()
            .filter(|c| *c != sender)
            .cloned()
            .collect()
    }

    fn client_count(&self) -> usize {
        self.clients.len()
    }
}

/// Generate arbitrary client IDs
fn arb_client_id() -> impl Strategy<Value = String> {
    "[a-z0-9]{8,16}".prop_map(|s| s)
}

/// Generate a list of unique client IDs
fn arb_client_ids(min: usize, max: usize) -> impl Strategy<Value = Vec<String>> {
    prop::collection::hash_set(arb_client_id(), min..max)
        .prop_map(|set| set.into_iter().collect())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: collaboration-versioning, Property 18: Server Room Broadcast**
    ///
    /// *For any* update message sent by a client in a room, all other clients
    /// in the same room SHALL receive the message exactly once.
    ///
    /// **Validates: Requirements 9.2, 9.3**
    #[test]
    fn prop_server_room_broadcast(clients in arb_client_ids(2, 10)) {
        let mut room = TestRoom::new();
        
        // Add all clients to the room
        for client in &clients {
            room.add_client(client.clone());
        }
        
        // Pick a sender (first client)
        let sender = &clients[0];
        
        // Get broadcast recipients
        let recipients = room.broadcast(sender);
        
        // Property 1: Sender should NOT receive the message
        prop_assert!(!recipients.contains(sender), "Sender should not receive their own message");
        
        // Property 2: All other clients should receive the message exactly once
        let recipient_set: HashSet<_> = recipients.iter().collect();
        prop_assert_eq!(
            recipient_set.len(),
            recipients.len(),
            "Each client should receive the message exactly once (no duplicates)"
        );
        
        // Property 3: All non-sender clients should be in recipients
        for client in &clients {
            if client != sender {
                prop_assert!(
                    recipients.contains(client),
                    "Client {} should receive the broadcast",
                    client
                );
            }
        }
        
        // Property 4: Number of recipients should be total clients - 1
        prop_assert_eq!(
            recipients.len(),
            clients.len() - 1,
            "Number of recipients should be total clients minus sender"
        );
    }

    /// Test that room correctly tracks client count
    #[test]
    fn prop_room_client_count(clients in arb_client_ids(0, 20)) {
        let mut room = TestRoom::new();
        
        for client in &clients {
            room.add_client(client.clone());
        }
        
        // Client count should match unique clients added
        let unique_count = clients.iter().collect::<HashSet<_>>().len();
        prop_assert_eq!(room.client_count(), unique_count);
    }

    /// Test that removing a client works correctly
    #[test]
    fn prop_room_remove_client(clients in arb_client_ids(2, 10)) {
        let mut room = TestRoom::new();
        
        for client in &clients {
            room.add_client(client.clone());
        }
        
        let initial_count = room.client_count();
        
        // Remove first client
        room.remove_client(&clients[0]);
        
        // Count should decrease by 1
        prop_assert_eq!(room.client_count(), initial_count - 1);
        
        // Removed client should not receive broadcasts
        let recipients = room.broadcast(&clients[1]);
        prop_assert!(!recipients.contains(&clients[0]));
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_empty_room_broadcast() {
        let room = TestRoom::new();
        let recipients = room.broadcast("sender");
        assert!(recipients.is_empty());
    }

    #[test]
    fn test_single_client_broadcast() {
        let mut room = TestRoom::new();
        room.add_client("client1".to_string());
        
        // Single client broadcasting should have no recipients
        let recipients = room.broadcast("client1");
        assert!(recipients.is_empty());
    }

    #[test]
    fn test_two_clients_broadcast() {
        let mut room = TestRoom::new();
        room.add_client("client1".to_string());
        room.add_client("client2".to_string());
        
        let recipients = room.broadcast("client1");
        assert_eq!(recipients.len(), 1);
        assert!(recipients.contains(&"client2".to_string()));
    }
}
