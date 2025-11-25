//! Property-based tests for progress reporting
//!
//! **Feature: performance-optimization, Property 18: Progress Reporting Frequency**
//! **Validates: Requirements 8.1**

use hycad_parser::{ParsePhase, ParseProgress, ProgressTracker};
use proptest::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

proptest! {
    /// **Feature: performance-optimization, Property 18: Progress Reporting Frequency**
    ///
    /// *For any* parsing operation, progress SHALL be reported at least once
    /// when a phase starts.
    ///
    /// **Validates: Requirements 8.1**
    #[test]
    fn prop_progress_reported_on_phase_start(total_items in 1u64..=1000) {
        let call_count = Arc::new(AtomicU32::new(0));
        let call_count_clone = call_count.clone();
        
        let callback = Box::new(move |_progress: ParseProgress| {
            call_count_clone.fetch_add(1, Ordering::SeqCst);
        });
        
        let tracker = ProgressTracker::with_callback(callback);
        tracker.start_phase(ParsePhase::ParsingEntities, Some(total_items));
        
        prop_assert!(
            call_count.load(Ordering::SeqCst) >= 1,
            "Progress should be reported when phase starts"
        );
    }

    /// **Feature: performance-optimization, Property 18: Progress Reporting Frequency**
    ///
    /// *For any* progress update, the percentage SHALL be between 0 and 100.
    ///
    /// **Validates: Requirements 8.1**
    #[test]
    fn prop_progress_percentage_valid_range(
        total_items in 1u64..=1000,
        processed in 0u64..=1000
    ) {
        let last_percentage = Arc::new(std::sync::Mutex::new(0.0f32));
        let last_percentage_clone = last_percentage.clone();
        
        let callback = Box::new(move |progress: ParseProgress| {
            *last_percentage_clone.lock().unwrap() = progress.percentage;
        });
        
        let mut tracker = ProgressTracker::with_callback(callback);
        tracker.set_report_interval(0); // Report immediately
        
        tracker.start_phase(ParsePhase::ParsingEntities, Some(total_items));
        tracker.update(processed.min(total_items));
        
        let pct = *last_percentage.lock().unwrap();
        prop_assert!(
            pct >= 0.0 && pct <= 100.0,
            "Progress percentage {} should be between 0 and 100",
            pct
        );
    }

    /// **Feature: performance-optimization, Property 18: Progress Reporting Frequency**
    ///
    /// *For any* completed parsing, the final phase SHALL be Complete.
    ///
    /// **Validates: Requirements 8.1**
    #[test]
    fn prop_complete_phase_on_finish(_dummy in 0..10i32) {
        let last_phase = Arc::new(std::sync::Mutex::new(ParsePhase::Loading));
        let last_phase_clone = last_phase.clone();
        
        let callback = Box::new(move |progress: ParseProgress| {
            *last_phase_clone.lock().unwrap() = progress.phase;
        });
        
        let tracker = ProgressTracker::with_callback(callback);
        tracker.start_phase(ParsePhase::ParsingEntities, Some(100));
        tracker.complete();
        
        let phase = *last_phase.lock().unwrap();
        prop_assert_eq!(
            phase,
            ParsePhase::Complete,
            "Final phase should be Complete"
        );
    }

    /// **Feature: performance-optimization, Property 18: Progress Reporting Frequency**
    ///
    /// *For any* progress with known total, percentage SHALL increase monotonically
    /// as items are processed.
    ///
    /// **Validates: Requirements 8.1**
    #[test]
    fn prop_progress_monotonically_increasing(total_items in 10u64..=100) {
        let percentages = Arc::new(std::sync::Mutex::new(Vec::new()));
        let percentages_clone = percentages.clone();
        
        let callback = Box::new(move |progress: ParseProgress| {
            percentages_clone.lock().unwrap().push(progress.percentage);
        });
        
        let mut tracker = ProgressTracker::with_callback(callback);
        tracker.set_report_interval(0); // Report immediately
        
        tracker.start_phase(ParsePhase::ParsingEntities, Some(total_items));
        
        // Process items in order
        for i in 1..=total_items {
            tracker.update(i);
        }
        
        let pcts = percentages.lock().unwrap();
        
        // Check monotonicity (allowing for equal values due to rounding)
        for i in 1..pcts.len() {
            prop_assert!(
                pcts[i] >= pcts[i - 1],
                "Progress should be monotonically increasing: {} < {}",
                pcts[i],
                pcts[i - 1]
            );
        }
    }

    /// **Feature: performance-optimization, Property 18: Progress Reporting Frequency**
    ///
    /// *For any* progress tracker, elapsed time SHALL be non-negative.
    ///
    /// **Validates: Requirements 8.1**
    #[test]
    fn prop_elapsed_time_non_negative(_dummy in 0..10i32) {
        let elapsed = Arc::new(std::sync::Mutex::new(Duration::ZERO));
        let elapsed_clone = elapsed.clone();
        
        let callback = Box::new(move |progress: ParseProgress| {
            *elapsed_clone.lock().unwrap() = progress.elapsed;
        });
        
        let tracker = ProgressTracker::with_callback(callback);
        tracker.start_phase(ParsePhase::ParsingEntities, Some(100));
        
        let e = *elapsed.lock().unwrap();
        prop_assert!(
            e >= Duration::ZERO,
            "Elapsed time should be non-negative"
        );
    }
}

#[test]
fn test_progress_tracker_disabled_by_default() {
    let tracker = ProgressTracker::new();
    assert!(!tracker.is_enabled());
    
    // These should not panic even when disabled
    tracker.start_phase(ParsePhase::ParsingEntities, Some(100));
    tracker.update(50);
    tracker.increment();
    tracker.complete();
}

#[test]
fn test_progress_tracker_with_callback_enabled() {
    let call_count = Arc::new(AtomicU32::new(0));
    let call_count_clone = call_count.clone();
    
    let callback = Box::new(move |_: ParseProgress| {
        call_count_clone.fetch_add(1, Ordering::SeqCst);
    });
    
    let tracker = ProgressTracker::with_callback(callback);
    assert!(tracker.is_enabled());
    
    tracker.start_phase(ParsePhase::ParsingEntities, Some(100));
    assert!(call_count.load(Ordering::SeqCst) >= 1);
}

#[test]
fn test_parse_phase_transitions() {
    let phases = Arc::new(std::sync::Mutex::new(Vec::new()));
    let phases_clone = phases.clone();
    
    let callback = Box::new(move |progress: ParseProgress| {
        phases_clone.lock().unwrap().push(progress.phase);
    });
    
    let tracker = ProgressTracker::with_callback(callback);
    
    tracker.start_phase(ParsePhase::Loading, None);
    tracker.start_phase(ParsePhase::ParsingLayers, Some(10));
    tracker.start_phase(ParsePhase::ParsingEntities, Some(100));
    tracker.complete();
    
    let recorded_phases = phases.lock().unwrap();
    assert!(recorded_phases.contains(&ParsePhase::Loading));
    assert!(recorded_phases.contains(&ParsePhase::ParsingLayers));
    assert!(recorded_phases.contains(&ParsePhase::ParsingEntities));
    assert!(recorded_phases.contains(&ParsePhase::Complete));
}

#[test]
fn test_progress_percentage_at_completion() {
    let last_percentage = Arc::new(std::sync::Mutex::new(0.0f32));
    let last_percentage_clone = last_percentage.clone();
    
    let callback = Box::new(move |progress: ParseProgress| {
        *last_percentage_clone.lock().unwrap() = progress.percentage;
    });
    
    let mut tracker = ProgressTracker::with_callback(callback);
    tracker.set_report_interval(0);
    
    tracker.start_phase(ParsePhase::ParsingEntities, Some(100));
    tracker.update(100);
    
    let pct = *last_percentage.lock().unwrap();
    assert!((pct - 100.0).abs() < 0.1, "Should be 100% at completion");
}

#[test]
fn test_increment_updates_count() {
    let last_count = Arc::new(std::sync::Mutex::new(0u64));
    let last_count_clone = last_count.clone();
    
    let callback = Box::new(move |progress: ParseProgress| {
        *last_count_clone.lock().unwrap() = progress.items_processed;
    });
    
    let mut tracker = ProgressTracker::with_callback(callback);
    tracker.set_report_interval(0);
    
    tracker.start_phase(ParsePhase::ParsingEntities, Some(1000));
    
    // Increment 100 times (reports every 100)
    for _ in 0..100 {
        tracker.increment();
    }
    
    let count = *last_count.lock().unwrap();
    assert_eq!(count, 100);
}
