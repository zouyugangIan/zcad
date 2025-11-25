//! Progress reporting for DXF parsing
//!
//! **Feature: performance-optimization**
//! **Requirements: 8.1**

use std::sync::atomic::{AtomicU64, AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Progress callback type
pub type ProgressCallback = Box<dyn Fn(ParseProgress) + Send + Sync>;

/// Parsing progress information
#[derive(Debug, Clone)]
pub struct ParseProgress {
    /// Current parsing phase
    pub phase: ParsePhase,
    /// Progress percentage (0.0 - 100.0)
    pub percentage: f32,
    /// Number of items processed in current phase
    pub items_processed: u64,
    /// Total items to process (if known)
    pub total_items: Option<u64>,
    /// Elapsed time since parsing started
    pub elapsed: Duration,
    /// Estimated time remaining (if calculable)
    pub estimated_remaining: Option<Duration>,
    /// Current item being processed (for debugging)
    pub current_item: Option<String>,
}

/// Parsing phases
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParsePhase {
    /// Loading file into memory
    Loading,
    /// Parsing header section
    ParsingHeader,
    /// Parsing layers
    ParsingLayers,
    /// Parsing blocks
    ParsingBlocks,
    /// Parsing entities
    ParsingEntities,
    /// Building geometry
    BuildingGeometry,
    /// Completed
    Complete,
}

impl ParsePhase {
    /// Get human-readable name for the phase
    pub fn name(&self) -> &'static str {
        match self {
            ParsePhase::Loading => "Loading file",
            ParsePhase::ParsingHeader => "Parsing header",
            ParsePhase::ParsingLayers => "Parsing layers",
            ParsePhase::ParsingBlocks => "Parsing blocks",
            ParsePhase::ParsingEntities => "Parsing entities",
            ParsePhase::BuildingGeometry => "Building geometry",
            ParsePhase::Complete => "Complete",
        }
    }
}

/// Progress tracker for parsing operations
pub struct ProgressTracker {
    /// Start time of parsing
    start_time: Instant,
    /// Last progress report time
    last_report_time: AtomicU64,
    /// Minimum interval between reports (in milliseconds)
    report_interval_ms: u64,
    /// Current phase
    current_phase: std::sync::Mutex<ParsePhase>,
    /// Items processed in current phase
    items_processed: AtomicU64,
    /// Total items in current phase
    total_items: AtomicU64,
    /// Whether total is known
    total_known: AtomicBool,
    /// Progress callback
    callback: Option<ProgressCallback>,
    /// Whether tracking is enabled
    enabled: AtomicBool,
}

impl ProgressTracker {
    /// Create a new progress tracker
    pub fn new() -> Self {
        Self {
            start_time: Instant::now(),
            last_report_time: AtomicU64::new(0),
            report_interval_ms: 100, // Report every 100ms by default
            current_phase: std::sync::Mutex::new(ParsePhase::Loading),
            items_processed: AtomicU64::new(0),
            total_items: AtomicU64::new(0),
            total_known: AtomicBool::new(false),
            callback: None,
            enabled: AtomicBool::new(false),
        }
    }

    /// Create a progress tracker with callback
    pub fn with_callback(callback: ProgressCallback) -> Self {
        let mut tracker = Self::new();
        tracker.callback = Some(callback);
        tracker.enabled.store(true, Ordering::SeqCst);
        tracker
    }

    /// Set the report interval in milliseconds
    pub fn set_report_interval(&mut self, interval_ms: u64) {
        self.report_interval_ms = interval_ms;
    }

    /// Start a new phase
    pub fn start_phase(&self, phase: ParsePhase, total: Option<u64>) {
        if !self.enabled.load(Ordering::SeqCst) {
            return;
        }

        {
            let mut current = self.current_phase.lock().unwrap();
            *current = phase;
        }
        
        self.items_processed.store(0, Ordering::SeqCst);
        
        if let Some(t) = total {
            self.total_items.store(t, Ordering::SeqCst);
            self.total_known.store(true, Ordering::SeqCst);
        } else {
            self.total_known.store(false, Ordering::SeqCst);
        }

        // Force report on phase change
        self.report_progress(None);
    }

    /// Update progress within current phase
    pub fn update(&self, items_processed: u64) {
        if !self.enabled.load(Ordering::SeqCst) {
            return;
        }

        self.items_processed.store(items_processed, Ordering::SeqCst);
        self.maybe_report_progress(None);
    }

    /// Increment progress by one
    pub fn increment(&self) {
        if !self.enabled.load(Ordering::SeqCst) {
            return;
        }

        let new_count = self.items_processed.fetch_add(1, Ordering::SeqCst) + 1;
        
        // Only check for reporting every 100 items to reduce overhead
        if new_count % 100 == 0 {
            self.maybe_report_progress(None);
        }
    }

    /// Increment with current item info
    pub fn increment_with_item(&self, item: &str) {
        if !self.enabled.load(Ordering::SeqCst) {
            return;
        }

        let new_count = self.items_processed.fetch_add(1, Ordering::SeqCst) + 1;
        
        if new_count % 100 == 0 {
            self.maybe_report_progress(Some(item.to_string()));
        }
    }

    /// Mark parsing as complete
    pub fn complete(&self) {
        if !self.enabled.load(Ordering::SeqCst) {
            return;
        }

        {
            let mut current = self.current_phase.lock().unwrap();
            *current = ParsePhase::Complete;
        }
        
        self.report_progress(None);
    }

    /// Check if enough time has passed and report progress
    fn maybe_report_progress(&self, current_item: Option<String>) {
        let now = self.start_time.elapsed().as_millis() as u64;
        let last = self.last_report_time.load(Ordering::SeqCst);
        
        if now - last >= self.report_interval_ms {
            self.report_progress(current_item);
        }
    }

    /// Force report progress
    fn report_progress(&self, current_item: Option<String>) {
        let now = self.start_time.elapsed().as_millis() as u64;
        self.last_report_time.store(now, Ordering::SeqCst);

        if let Some(ref callback) = self.callback {
            let progress = self.build_progress(current_item);
            callback(progress);
        }
    }

    /// Build progress information
    fn build_progress(&self, current_item: Option<String>) -> ParseProgress {
        let phase = *self.current_phase.lock().unwrap();
        let items_processed = self.items_processed.load(Ordering::SeqCst);
        let elapsed = self.start_time.elapsed();
        
        let (percentage, total_items, estimated_remaining) = if self.total_known.load(Ordering::SeqCst) {
            let total = self.total_items.load(Ordering::SeqCst);
            let pct = if total > 0 {
                (items_processed as f32 / total as f32) * 100.0
            } else {
                0.0
            };
            
            let remaining = if items_processed > 0 && pct > 0.0 {
                let rate = items_processed as f64 / elapsed.as_secs_f64();
                let remaining_items = total.saturating_sub(items_processed);
                if rate > 0.0 {
                    Some(Duration::from_secs_f64(remaining_items as f64 / rate))
                } else {
                    None
                }
            } else {
                None
            };
            
            (pct, Some(total), remaining)
        } else {
            (0.0, None, None)
        };

        ParseProgress {
            phase,
            percentage,
            items_processed,
            total_items,
            elapsed,
            estimated_remaining,
            current_item,
        }
    }

    /// Check if tracking is enabled
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }
}

impl Default for ProgressTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Shared progress tracker for use across threads
pub type SharedProgressTracker = Arc<ProgressTracker>;

/// Create a shared progress tracker
pub fn create_shared_tracker() -> SharedProgressTracker {
    Arc::new(ProgressTracker::new())
}

/// Create a shared progress tracker with callback
pub fn create_shared_tracker_with_callback(callback: ProgressCallback) -> SharedProgressTracker {
    Arc::new(ProgressTracker::with_callback(callback))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn test_progress_tracker_creation() {
        let tracker = ProgressTracker::new();
        assert!(!tracker.is_enabled());
    }

    #[test]
    fn test_progress_tracker_with_callback() {
        let call_count = Arc::new(AtomicU32::new(0));
        let call_count_clone = call_count.clone();
        
        let callback = Box::new(move |_progress: ParseProgress| {
            call_count_clone.fetch_add(1, Ordering::SeqCst);
        });
        
        let tracker = ProgressTracker::with_callback(callback);
        assert!(tracker.is_enabled());
        
        tracker.start_phase(ParsePhase::ParsingEntities, Some(100));
        
        // Should have been called at least once
        assert!(call_count.load(Ordering::SeqCst) >= 1);
    }

    #[test]
    fn test_parse_phase_names() {
        assert_eq!(ParsePhase::Loading.name(), "Loading file");
        assert_eq!(ParsePhase::ParsingEntities.name(), "Parsing entities");
        assert_eq!(ParsePhase::Complete.name(), "Complete");
    }

    #[test]
    fn test_progress_percentage_calculation() {
        let call_count = Arc::new(AtomicU32::new(0));
        let last_percentage = Arc::new(std::sync::Mutex::new(0.0f32));
        let last_percentage_clone = last_percentage.clone();
        let call_count_clone = call_count.clone();
        
        let callback = Box::new(move |progress: ParseProgress| {
            call_count_clone.fetch_add(1, Ordering::SeqCst);
            *last_percentage_clone.lock().unwrap() = progress.percentage;
        });
        
        let mut tracker = ProgressTracker::with_callback(callback);
        tracker.set_report_interval(0); // Report immediately for testing
        
        tracker.start_phase(ParsePhase::ParsingEntities, Some(100));
        tracker.update(50);
        tracker.report_progress(None);
        
        let pct = *last_percentage.lock().unwrap();
        assert!((pct - 50.0).abs() < 0.1);
    }
}
