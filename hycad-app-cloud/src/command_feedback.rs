use serde::{Deserialize, Serialize};
use std::cell::RefCell;

const MAX_MESSAGES: usize = 500;
const MAX_HISTORY: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackType {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedbackMessage {
    pub level: FeedbackType,
    pub message: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedbackState {
    pub verbose: bool,
    pub prompt: String,
    pub message_count: usize,
    pub history_len: usize,
    pub last_level: Option<FeedbackType>,
}

#[derive(Debug, Clone)]
struct FeedbackStore {
    verbose: bool,
    prompt: String,
    messages: Vec<FeedbackMessage>,
    history: Vec<String>,
    history_cursor: Option<usize>,
}

impl Default for FeedbackStore {
    fn default() -> Self {
        Self {
            verbose: true,
            prompt: "Command:".to_string(),
            messages: Vec::new(),
            history: Vec::new(),
            history_cursor: None,
        }
    }
}

pub struct CommandFeedbackSystem {
    store: RefCell<FeedbackStore>,
}

impl CommandFeedbackSystem {
    pub fn new() -> Self {
        Self {
            store: RefCell::new(FeedbackStore::default()),
        }
    }

    pub fn success(&self, message: String) {
        self.push_message(FeedbackType::Success, message);
    }

    pub fn warning(&self, message: String) {
        self.push_message(FeedbackType::Warning, message);
    }

    pub fn error(&self, message: String) {
        self.push_message(FeedbackType::Error, message);
    }

    pub fn info(&self, message: String) {
        self.push_message(FeedbackType::Info, message);
    }

    pub fn set_verbose(&self, verbose: bool) {
        self.store.borrow_mut().verbose = verbose;
    }

    pub fn set_prompt(&self, prompt: String) {
        let trimmed = prompt.trim();
        if trimmed.is_empty() {
            return;
        }
        self.store.borrow_mut().prompt = trimmed.to_string();
    }

    pub fn get_state(&self) -> FeedbackState {
        let store = self.store.borrow();
        FeedbackState {
            verbose: store.verbose,
            prompt: store.prompt.clone(),
            message_count: store.messages.len(),
            history_len: store.history.len(),
            last_level: store.messages.last().map(|message| message.level.clone()),
        }
    }

    pub fn get_messages(&self, count: usize) -> Vec<FeedbackMessage> {
        let store = self.store.borrow();
        if count == 0 || store.messages.is_empty() {
            return Vec::new();
        }

        let start = store.messages.len().saturating_sub(count);
        store.messages[start..].to_vec()
    }

    pub fn clear_messages(&self) {
        self.store.borrow_mut().messages.clear();
    }

    pub fn get_history(&self, count: usize) -> Vec<String> {
        let store = self.store.borrow();
        if count == 0 || store.history.is_empty() {
            return Vec::new();
        }

        let start = store.history.len().saturating_sub(count);
        store.history[start..].to_vec()
    }

    pub fn history_previous(&self) -> Option<String> {
        let mut store = self.store.borrow_mut();
        if store.history.is_empty() {
            return None;
        }

        let next_cursor = match store.history_cursor {
            None => store.history.len().saturating_sub(1),
            Some(0) => 0,
            Some(index) => index.saturating_sub(1),
        };
        store.history_cursor = Some(next_cursor);
        store.history.get(next_cursor).cloned()
    }

    pub fn history_next(&self) -> Option<String> {
        let mut store = self.store.borrow_mut();
        if store.history.is_empty() {
            return None;
        }

        let cursor = store.history_cursor?;
        if cursor + 1 >= store.history.len() {
            store.history_cursor = None;
            return Some(String::new());
        }

        let next_cursor = cursor + 1;
        store.history_cursor = Some(next_cursor);
        store.history.get(next_cursor).cloned()
    }

    fn push_message(&self, level: FeedbackType, message: String) {
        let trimmed = message.trim();
        if trimmed.is_empty() {
            return;
        }

        let mut store = self.store.borrow_mut();

        let normalized = trimmed.to_string();
        store.messages.push(FeedbackMessage {
            level,
            message: normalized.clone(),
            timestamp_ms: current_time_ms(),
        });

        if store.messages.len() > MAX_MESSAGES {
            let drop_count = store.messages.len() - MAX_MESSAGES;
            store.messages.drain(0..drop_count);
        }

        store.history.push(normalized);
        if store.history.len() > MAX_HISTORY {
            let drop_count = store.history.len() - MAX_HISTORY;
            store.history.drain(0..drop_count);
        }

        store.history_cursor = None;
    }
}

fn current_time_ms() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        return js_sys::Date::now() as u64;
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        return SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);
    }
}

#[cfg(test)]
mod tests {
    use super::CommandFeedbackSystem;

    #[test]
    fn feedback_history_navigation_behaves_like_command_line() {
        let system = CommandFeedbackSystem::new();
        system.info("first".to_string());
        system.info("second".to_string());

        assert_eq!(system.history_previous().as_deref(), Some("second"));
        assert_eq!(system.history_previous().as_deref(), Some("first"));
        assert_eq!(system.history_next().as_deref(), Some("second"));
        assert_eq!(system.history_next().as_deref(), Some(""));
        assert!(system.history_next().is_none());
    }
}
