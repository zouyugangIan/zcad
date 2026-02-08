use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct CommandFeedbackSystem;

impl CommandFeedbackSystem {
    pub fn new() -> Self {
        Self
    }

    pub fn success(&self, _message: String) {}
    pub fn warning(&self, _message: String) {}
    pub fn error(&self, _message: String) {}
    pub fn info(&self, _message: String) {}
    pub fn set_verbose(&self, _verbose: bool) {}
    pub fn set_prompt(&self, _prompt: String) {}
    pub fn get_state(&self) -> FeedbackState {
        FeedbackState
    }
    pub fn get_messages(&self, _count: usize) -> Vec<FeedbackMessage> {
        Vec::new()
    }
    pub fn clear_messages(&self) {}
    pub fn get_history(&self, _count: usize) -> Vec<String> {
        Vec::new()
    }
    pub fn history_previous(&self) -> Option<String> {
        None
    }
    pub fn history_next(&self) -> Option<String> {
        None
    }
}

#[wasm_bindgen]
#[derive(serde::Serialize)]
pub struct FeedbackMessage;

#[wasm_bindgen]
#[derive(serde::Serialize)]
pub struct FeedbackState;

#[wasm_bindgen]
#[derive(serde::Serialize)]
pub struct FeedbackType;
