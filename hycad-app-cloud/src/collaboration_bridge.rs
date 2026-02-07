use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncFrameKind {
    Delta,
    Keyframe,
}

#[derive(Debug, Clone)]
pub struct SyncFrame {
    pub sequence: u64,
    pub generation: u64,
    pub kind: SyncFrameKind,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
pub struct CollaborationBridgeConfig {
    pub max_outbound_queue: usize,
    pub keyframe_every_n_deltas: u32,
}

impl Default for CollaborationBridgeConfig {
    fn default() -> Self {
        Self {
            max_outbound_queue: 512,
            keyframe_every_n_deltas: 120,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CollaborationStats {
    pub generation: u64,
    pub queued_outbound: usize,
    pub queued_inbound: usize,
    pub dropped_outbound: u64,
    pub last_acked_sequence: Option<u64>,
}

/// Lightweight collaboration bridge with bounded queues, generation-based
/// cancellation, and periodic keyframe scheduling.
pub struct CollaborationBridge {
    cfg: CollaborationBridgeConfig,
    generation: u64,
    next_sequence: u64,
    delta_since_keyframe: u32,
    outbound: VecDeque<SyncFrame>,
    inbound: VecDeque<SyncFrame>,
    dropped_outbound: u64,
    last_acked_sequence: Option<u64>,
}

impl CollaborationBridge {
    pub fn new() -> Self {
        Self::with_config(CollaborationBridgeConfig::default())
    }

    pub fn with_config(cfg: CollaborationBridgeConfig) -> Self {
        Self {
            cfg,
            generation: 1,
            next_sequence: 1,
            delta_since_keyframe: 0,
            outbound: VecDeque::new(),
            inbound: VecDeque::new(),
            dropped_outbound: 0,
            last_acked_sequence: None,
        }
    }

    /// Start a new generation. This clears buffered frames and invalidates any
    /// stale in-flight work from previous connections.
    pub fn reset_generation(&mut self) {
        self.generation = self.generation.saturating_add(1);
        self.outbound.clear();
        self.inbound.clear();
        self.delta_since_keyframe = 0;
        self.last_acked_sequence = None;
    }

    pub fn enqueue_delta(&mut self, payload: Vec<u8>) -> SyncFrame {
        let frame = self.enqueue_frame(SyncFrameKind::Delta, payload);
        self.delta_since_keyframe = self.delta_since_keyframe.saturating_add(1);
        frame
    }

    pub fn enqueue_keyframe(&mut self, payload: Vec<u8>) -> SyncFrame {
        self.delta_since_keyframe = 0;
        self.enqueue_frame(SyncFrameKind::Keyframe, payload)
    }

    pub fn should_emit_keyframe(&self) -> bool {
        self.delta_since_keyframe >= self.cfg.keyframe_every_n_deltas
    }

    pub fn enqueue_inbound(&mut self, frame: SyncFrame) {
        if frame.generation != self.generation {
            return;
        }
        self.inbound.push_back(frame);
    }

    pub fn pop_inbound(&mut self) -> Option<SyncFrame> {
        self.inbound.pop_front()
    }

    pub fn drain_outbound(&mut self, limit: usize) -> Vec<SyncFrame> {
        let mut frames = Vec::with_capacity(limit.min(self.outbound.len()));
        for _ in 0..limit {
            if let Some(frame) = self.outbound.pop_front() {
                frames.push(frame);
            } else {
                break;
            }
        }
        frames
    }

    pub fn ack_up_to(&mut self, sequence: u64) {
        self.last_acked_sequence = Some(sequence);
    }

    pub fn stats(&self) -> CollaborationStats {
        CollaborationStats {
            generation: self.generation,
            queued_outbound: self.outbound.len(),
            queued_inbound: self.inbound.len(),
            dropped_outbound: self.dropped_outbound,
            last_acked_sequence: self.last_acked_sequence,
        }
    }

    fn enqueue_frame(&mut self, kind: SyncFrameKind, payload: Vec<u8>) -> SyncFrame {
        let frame = SyncFrame {
            sequence: self.next_sequence,
            generation: self.generation,
            kind,
            payload,
        };
        self.next_sequence = self.next_sequence.saturating_add(1);

        self.enforce_backpressure(kind);
        self.outbound.push_back(frame.clone());
        frame
    }

    fn enforce_backpressure(&mut self, incoming_kind: SyncFrameKind) {
        if self.outbound.len() < self.cfg.max_outbound_queue {
            return;
        }

        // Prefer dropping old deltas first so that new keyframes can recover quickly.
        if let Some(index) = self
            .outbound
            .iter()
            .position(|frame| frame.kind == SyncFrameKind::Delta)
        {
            let _ = self.outbound.remove(index);
            self.dropped_outbound = self.dropped_outbound.saturating_add(1);
            return;
        }

        // Queue is all keyframes; if incoming frame is also keyframe, replace oldest.
        if incoming_kind == SyncFrameKind::Keyframe {
            let _ = self.outbound.pop_front();
            self.dropped_outbound = self.dropped_outbound.saturating_add(1);
        }
    }
}

impl Default for CollaborationBridge {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_old_deltas_under_backpressure() {
        let mut bridge = CollaborationBridge::with_config(CollaborationBridgeConfig {
            max_outbound_queue: 2,
            keyframe_every_n_deltas: 10,
        });

        bridge.enqueue_delta(vec![1]);
        bridge.enqueue_delta(vec![2]);
        bridge.enqueue_delta(vec![3]);

        let frames = bridge.drain_outbound(10);
        assert_eq!(frames.len(), 2);
        assert!(frames.iter().all(|f| f.kind == SyncFrameKind::Delta));
        assert_eq!(bridge.stats().dropped_outbound, 1);
    }

    #[test]
    fn reset_generation_invalidates_stale_frames() {
        let mut bridge = CollaborationBridge::new();
        bridge.enqueue_delta(vec![1]);
        bridge.reset_generation();

        bridge.enqueue_inbound(SyncFrame {
            sequence: 1,
            generation: 1,
            kind: SyncFrameKind::Delta,
            payload: vec![9],
        });

        assert!(bridge.pop_inbound().is_none());
    }
}
