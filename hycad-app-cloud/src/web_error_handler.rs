use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use web_sys::{console, HtmlElement};

/// Web-specific error handler with user-friendly feedback and recovery options
pub struct WebErrorHandler {
    error_history: Vec<WebError>,
    recovery_strategies: HashMap<String, RecoveryStrategy>,
    user_feedback_enabled: bool,
    telemetry_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebError {
    pub error_type: String,
    pub message: String,
    pub stack_trace: Option<String>,
    pub timestamp: u64,
    pub user_agent: String,
    pub url: String,
    pub severity: ErrorSeverity,
    pub context: HashMap<String, String>,
    pub recovery_attempted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ErrorSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone)]
pub struct RecoveryStrategy {
    pub description: String,
    pub action: RecoveryAction,
    pub auto_retry: bool,
    /// Maximum number of retry attempts (currently not enforced, reserved for future use)
    #[allow(dead_code)]
    pub max_retries: u32,
}

#[derive(Debug, Clone)]
pub enum RecoveryAction {
    Reload,
    ClearCache,
    ResetView,
    RestartRenderer,
    FallbackMode,
    ContactSupport,
}

impl WebErrorHandler {
    pub fn new() -> Self {
        let mut handler = Self {
            error_history: Vec::new(),
            recovery_strategies: HashMap::new(),
            user_feedback_enabled: true,
            telemetry_enabled: false, // Disabled by default for privacy
        };

        handler.setup_recovery_strategies();
        handler.setup_global_error_handlers();
        handler
    }

    fn setup_recovery_strategies(&mut self) {
        // WebAssembly loading errors
        self.recovery_strategies.insert(
            "wasm_load_error".to_string(),
            RecoveryStrategy {
                description: "Failed to load WebAssembly module".to_string(),
                action: RecoveryAction::Reload,
                auto_retry: true,
                max_retries: 3,
            },
        );

        // Rendering errors
        self.recovery_strategies.insert(
            "render_error".to_string(),
            RecoveryStrategy {
                description: "Graphics rendering failed".to_string(),
                action: RecoveryAction::RestartRenderer,
                auto_retry: true,
                max_retries: 2,
            },
        );

        // File parsing errors
        self.recovery_strategies.insert(
            "parse_error".to_string(),
            RecoveryStrategy {
                description: "Failed to parse CAD file".to_string(),
                action: RecoveryAction::FallbackMode,
                auto_retry: false,
                max_retries: 0,
            },
        );

        // Memory errors
        self.recovery_strategies.insert(
            "memory_error".to_string(),
            RecoveryStrategy {
                description: "Out of memory".to_string(),
                action: RecoveryAction::ClearCache,
                auto_retry: true,
                max_retries: 1,
            },
        );

        // Network errors
        self.recovery_strategies.insert(
            "network_error".to_string(),
            RecoveryStrategy {
                description: "Network connection failed".to_string(),
                action: RecoveryAction::Reload,
                auto_retry: true,
                max_retries: 3,
            },
        );

        // View state errors
        self.recovery_strategies.insert(
            "view_error".to_string(),
            RecoveryStrategy {
                description: "View state corrupted".to_string(),
                action: RecoveryAction::ResetView,
                auto_retry: true,
                max_retries: 1,
            },
        );

        // Critical errors requiring support
        self.recovery_strategies.insert(
            "critical_error".to_string(),
            RecoveryStrategy {
                description: "Critical error occurred".to_string(),
                action: RecoveryAction::ContactSupport,
                auto_retry: false,
                max_retries: 0,
            },
        );
    }

    fn setup_global_error_handlers(&self) {
        // Global error handler
        let error_callback = Closure::wrap(Box::new(move |event: web_sys::ErrorEvent| {
            // Safely extract error information
            let message = if let Ok(msg) = js_sys::Reflect::get(&event, &"message".into()) {
                msg.as_string().unwrap_or_else(|| "Unknown error".to_string())
            } else {
                "Unknown error".to_string()
            };
            
            let stack_trace = if let Ok(err) = js_sys::Reflect::get(&event, &"error".into()) {
                err.as_string()
            } else {
                None
            };
            
            let filename = if let Ok(fname) = js_sys::Reflect::get(&event, &"filename".into()) {
                fname.as_string().unwrap_or_default()
            } else {
                String::new()
            };
            
            let error = WebError {
                error_type: "javascript_error".to_string(),
                message,
                stack_trace,
                timestamp: js_sys::Date::now() as u64,
                user_agent: web_sys::window()
                    .and_then(|w| w.navigator().user_agent().ok())
                    .unwrap_or_default(),
                url: filename,
                severity: ErrorSeverity::Error,
                context: HashMap::new(),
                recovery_attempted: false,
            };

            Self::handle_error_static(error);
        }) as Box<dyn FnMut(_)>);

        if let Some(window) = web_sys::window() {
            window.set_onerror(Some(error_callback.as_ref().unchecked_ref()));
            error_callback.forget();
        }

        // Unhandled promise rejection handler
        let rejection_callback =
            Closure::wrap(Box::new(move |event: web_sys::PromiseRejectionEvent| {
                let error = WebError {
                    error_type: "promise_rejection".to_string(),
                    message: format!("Unhandled promise rejection: {:?}", event.reason()),
                    stack_trace: None,
                    timestamp: js_sys::Date::now() as u64,
                    user_agent: web_sys::window()
                        .unwrap()
                        .navigator()
                        .user_agent()
                        .unwrap_or_default(),
                    url: web_sys::window()
                        .unwrap()
                        .location()
                        .href()
                        .unwrap_or_default(),
                    severity: ErrorSeverity::Warning,
                    context: HashMap::new(),
                    recovery_attempted: false,
                };

                Self::handle_error_static(error);
            }) as Box<dyn FnMut(_)>);

        if let Some(window) = web_sys::window() {
            window
                .add_event_listener_with_callback(
                    "unhandledrejection",
                    rejection_callback.as_ref().unchecked_ref(),
                )
                .unwrap();
            rejection_callback.forget();
        }
    }

    /// Handle an error with automatic recovery attempts
    pub fn handle_error(&mut self, mut error: WebError) -> Result<(), JsValue> {
        // Log error to console
        console::error_1(&format!("Hy-CAD Error: {}", error.message).into());

        // Add to error history
        self.error_history.push(error.clone());

        // Attempt recovery if strategy exists
        if let Some(strategy) = self.recovery_strategies.get(&error.error_type) {
            if strategy.auto_retry && !error.recovery_attempted {
                error.recovery_attempted = true;
                self.attempt_recovery(&error, strategy)?;
            }
        }

        // Show user-friendly error message
        if self.user_feedback_enabled {
            self.show_error_notification(&error)?;
        }

        // Send telemetry if enabled
        if self.telemetry_enabled {
            self.send_error_telemetry(&error);
        }

        Ok(())
    }

    fn attempt_recovery(
        &self,
        error: &WebError,
        strategy: &RecoveryStrategy,
    ) -> Result<(), JsValue> {
        console::log_1(&format!("Attempting recovery: {}", strategy.description).into());

        match strategy.action {
            RecoveryAction::Reload => {
                if let Some(window) = web_sys::window() {
                    window.location().reload()?;
                }
            }
            RecoveryAction::ClearCache => {
                self.clear_application_cache()?;
            }
            RecoveryAction::ResetView => {
                self.reset_view_state()?;
            }
            RecoveryAction::RestartRenderer => {
                self.restart_renderer()?;
            }
            RecoveryAction::FallbackMode => {
                self.enable_fallback_mode()?;
            }
            RecoveryAction::ContactSupport => {
                self.show_support_dialog(error)?;
            }
        }

        Ok(())
    }

    fn clear_application_cache(&self) -> Result<(), JsValue> {
        if let Some(window) = web_sys::window() {
            // Clear localStorage
            if let Ok(Some(storage)) = window.local_storage() {
                storage.clear()?;
            }

            // Clear sessionStorage
            if let Ok(Some(storage)) = window.session_storage() {
                storage.clear()?;
            }

            // Request cache clearing via service worker
            if let Ok(navigator) = js_sys::Reflect::get(&window, &"navigator".into()) {
                if let Ok(service_worker) =
                    js_sys::Reflect::get(&navigator, &"serviceWorker".into())
                {
                    if !service_worker.is_undefined() {
                        let message = js_sys::Object::new();
                        js_sys::Reflect::set(&message, &"type".into(), &"CLEAR_CACHE".into())?;

                        let _ = js_sys::Reflect::apply(
                            &js_sys::Reflect::get(&service_worker, &"postMessage".into())?
                                .dyn_into::<js_sys::Function>()?,
                            &service_worker,
                            &js_sys::Array::of1(&message),
                        );
                    }
                }
            }
        }

        Ok(())
    }

    fn reset_view_state(&self) -> Result<(), JsValue> {
        // Dispatch custom event to reset view
        if let Some(window) = web_sys::window() {
            let custom_event = web_sys::CustomEvent::new("hycad-reset-view")?;
            window.dispatch_event(&custom_event)?;
        }
        Ok(())
    }

    fn restart_renderer(&self) -> Result<(), JsValue> {
        // Dispatch custom event to restart renderer
        if let Some(window) = web_sys::window() {
            let custom_event = web_sys::CustomEvent::new("hycad-restart-renderer")?;
            window.dispatch_event(&custom_event)?;
        }
        Ok(())
    }

    fn enable_fallback_mode(&self) -> Result<(), JsValue> {
        // Dispatch custom event to enable fallback mode
        if let Some(window) = web_sys::window() {
            let custom_event = web_sys::CustomEvent::new("hycad-fallback-mode")?;
            window.dispatch_event(&custom_event)?;
        }
        Ok(())
    }

    fn show_error_notification(&self, error: &WebError) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;
        let document = window.document().ok_or("No document found")?;

        // Create error notification element
        let notification = document.create_element("div")?;
        let html_notification = notification.dyn_into::<HtmlElement>()?;

        // Set notification content and styling
        html_notification.set_class_name("error-notification");
        html_notification.set_inner_html(&format!(
            r#"
            <div class="error-content">
                <div class="error-icon">⚠️</div>
                <div class="error-message">
                    <h4>{}</h4>
                    <p>{}</p>
                </div>
                <div class="error-actions">
                    <button class="btn-retry">Retry</button>
                    <button class="btn-dismiss">Dismiss</button>
                </div>
            </div>
            "#,
            self.get_user_friendly_title(&error.error_type),
            self.get_user_friendly_message(error)
        ));

        // Add styling
        html_notification
            .style()
            .set_property("position", "fixed")?;
        html_notification.style().set_property("top", "20px")?;
        html_notification.style().set_property("right", "20px")?;
        html_notification
            .style()
            .set_property("background", "#d13438")?;
        html_notification.style().set_property("color", "white")?;
        html_notification.style().set_property("padding", "16px")?;
        html_notification
            .style()
            .set_property("border-radius", "8px")?;
        html_notification
            .style()
            .set_property("box-shadow", "0 4px 12px rgba(0,0,0,0.3)")?;
        html_notification.style().set_property("z-index", "10000")?;
        html_notification
            .style()
            .set_property("max-width", "400px")?;

        // Add to document
        document
            .body()
            .ok_or("No body element")?
            .append_child(&html_notification)?;

        // Auto-dismiss after 10 seconds
        let notification_clone = html_notification.clone();
        let timeout_callback = Closure::wrap(Box::new(move || {
            if let Some(parent) = notification_clone.parent_node() {
                let _ = parent.remove_child(&notification_clone);
            }
        }) as Box<dyn FnMut()>);

        window.set_timeout_with_callback_and_timeout_and_arguments_0(
            timeout_callback.as_ref().unchecked_ref(),
            10000,
        )?;
        timeout_callback.forget();

        Ok(())
    }

    fn show_support_dialog(&self, error: &WebError) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;

        // Create support dialog with error details
        let error_details = serde_json::to_string_pretty(error)
            .unwrap_or_else(|_| "Error details unavailable".to_string());

        let message = format!(
            "An error occurred that requires support assistance.\n\nError: {}\n\nPlease copy the following details and contact support:\n\n{}",
            error.message,
            error_details
        );

        window.alert_with_message(&message)?;
        Ok(())
    }

    fn get_user_friendly_title(&self, error_type: &str) -> &str {
        match error_type {
            "wasm_load_error" => "Loading Error",
            "render_error" => "Display Error",
            "parse_error" => "File Error",
            "memory_error" => "Memory Error",
            "network_error" => "Connection Error",
            "javascript_error" => "Application Error",
            "promise_rejection" => "Processing Error",
            _ => "Unexpected Error",
        }
    }

    fn get_user_friendly_message(&self, error: &WebError) -> String {
        match error.error_type.as_str() {
            "wasm_load_error" => "The application failed to load properly. Please refresh the page.".to_string(),
            "render_error" => "There was a problem displaying the CAD drawing. Try resetting the view.".to_string(),
            "parse_error" => format!("The file could not be opened. Please check that it's a valid CAD file. ({})", error.message),
            "memory_error" => "The application is running low on memory. Try closing other browser tabs or refreshing the page.".to_string(),
            "network_error" => "There was a problem connecting to the server. Please check your internet connection.".to_string(),
            _ => format!("An unexpected error occurred: {}", error.message),
        }
    }

    fn send_error_telemetry(&self, error: &WebError) {
        // Only send telemetry if explicitly enabled by user
        if !self.telemetry_enabled {
            return;
        }

        // In a real implementation, this would send anonymized error data to a telemetry service
        console::log_1(
            &format!(
                "Telemetry: {}",
                serde_json::to_string(error).unwrap_or_default()
            )
            .into(),
        );
    }

    /// Static method for global error handling
    fn handle_error_static(error: WebError) {
        // This is a simplified static handler - in practice, you'd want to maintain a global instance
        console::error_1(&format!("Global error: {}", error.message).into());
    }

    /// Get error statistics
    pub fn get_error_statistics(&self) -> ErrorStatistics {
        let total_errors = self.error_history.len();
        let mut by_type = HashMap::new();
        let mut by_severity = HashMap::new();

        for error in &self.error_history {
            *by_type.entry(error.error_type.clone()).or_insert(0) += 1;
            *by_severity
                .entry(format!("{:?}", error.severity))
                .or_insert(0) += 1;
        }

        ErrorStatistics {
            total_errors,
            errors_by_type: by_type,
            errors_by_severity: by_severity,
            last_error_time: self.error_history.last().map(|e| e.timestamp),
        }
    }

    /// Clear error history
    pub fn clear_error_history(&mut self) {
        self.error_history.clear();
    }

    /// Enable or disable telemetry
    pub fn set_telemetry_enabled(&mut self, enabled: bool) {
        self.telemetry_enabled = enabled;
    }

    /// Enable or disable user feedback
    pub fn set_user_feedback_enabled(&mut self, enabled: bool) {
        self.user_feedback_enabled = enabled;
    }
}

#[derive(Debug, Serialize)]
pub struct ErrorStatistics {
    pub total_errors: usize,
    pub errors_by_type: HashMap<String, usize>,
    pub errors_by_severity: HashMap<String, usize>,
    pub last_error_time: Option<u64>,
}

/// Create a WebError from a JavaScript error
impl From<JsValue> for WebError {
    fn from(js_error: JsValue) -> Self {
        let message = js_error
            .as_string()
            .unwrap_or_else(|| format!("{:?}", js_error));

        WebError {
            error_type: "javascript_error".to_string(),
            message,
            stack_trace: None,
            timestamp: js_sys::Date::now() as u64,
            user_agent: web_sys::window()
                .and_then(|w| w.navigator().user_agent().ok())
                .unwrap_or_default(),
            url: web_sys::window()
                .and_then(|w| w.location().href().ok())
                .unwrap_or_default(),
            severity: ErrorSeverity::Error,
            context: HashMap::new(),
            recovery_attempted: false,
        }
    }
}
