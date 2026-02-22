use serde::Serialize;
use serde::de::DeserializeOwned;
use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestInit, RequestMode, Response};

#[derive(Debug, Clone)]
pub struct NetworkClientConfig {
    pub max_in_flight: usize,
    pub max_retries: u32,
    pub base_backoff_ms: u32,
    pub max_backoff_ms: u32,
}

impl Default for NetworkClientConfig {
    fn default() -> Self {
        Self {
            max_in_flight: 4,
            max_retries: 3,
            base_backoff_ms: 80,
            max_backoff_ms: 1_500,
        }
    }
}

impl NetworkClientConfig {
    fn backoff_ms(&self, attempt: u32) -> u32 {
        let factor = 1u32.checked_shl(attempt.min(8)).unwrap_or(u32::MAX);
        self.base_backoff_ms
            .saturating_mul(factor)
            .min(self.max_backoff_ms)
    }
}

#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    cancelled: Rc<Cell<bool>>,
}

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.set(true);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.get()
    }

    fn ensure_not_cancelled(&self) -> Result<(), JsValue> {
        if self.is_cancelled() {
            return Err(JsValue::from_str("request cancelled"));
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct NetworkClient {
    config: NetworkClientConfig,
    in_flight: Rc<Cell<usize>>,
}

impl Default for NetworkClient {
    fn default() -> Self {
        Self::new(NetworkClientConfig::default())
    }
}

impl NetworkClient {
    pub fn new(config: NetworkClientConfig) -> Self {
        Self {
            config,
            in_flight: Rc::new(Cell::new(0)),
        }
    }

    pub fn in_flight_count(&self) -> usize {
        self.in_flight.get()
    }

    pub async fn fetch_bytes(
        &self,
        url: &str,
        cancel: Option<&CancellationToken>,
    ) -> Result<Vec<u8>, JsValue> {
        let response = self.fetch_with_retry("GET", url, None, cancel).await?;
        let array_buffer = JsFuture::from(response.array_buffer()?).await?;
        Ok(js_sys::Uint8Array::new(&array_buffer).to_vec())
    }

    pub async fn fetch_json<T: DeserializeOwned>(
        &self,
        url: &str,
        cancel: Option<&CancellationToken>,
    ) -> Result<T, JsValue> {
        let response = self.fetch_with_retry("GET", url, None, cancel).await?;
        let json = JsFuture::from(response.json()?).await?;
        serde_wasm_bindgen::from_value(json)
            .map_err(|e| JsValue::from_str(&format!("json decode error: {}", e)))
    }

    pub async fn post_json<B: Serialize, R: DeserializeOwned>(
        &self,
        url: &str,
        body: &B,
        cancel: Option<&CancellationToken>,
    ) -> Result<R, JsValue> {
        let body_value = serde_wasm_bindgen::to_value(body)
            .map_err(|e| JsValue::from_str(&format!("json encode error: {}", e)))?;
        let body_string = js_sys::JSON::stringify(&body_value)
            .map_err(|_| JsValue::from_str("json stringify failed"))?
            .as_string()
            .ok_or_else(|| JsValue::from_str("json stringify returned non-string"))?;

        let response = self
            .fetch_with_retry("POST", url, Some(body_string), cancel)
            .await?;
        let json = JsFuture::from(response.json()?).await?;
        serde_wasm_bindgen::from_value(json)
            .map_err(|e| JsValue::from_str(&format!("json decode error: {}", e)))
    }

    async fn fetch_with_retry(
        &self,
        method: &str,
        url: &str,
        body: Option<String>,
        cancel: Option<&CancellationToken>,
    ) -> Result<Response, JsValue> {
        let token = cancel.cloned().unwrap_or_default();

        for attempt in 0..=self.config.max_retries {
            token.ensure_not_cancelled()?;
            self.acquire_slot(&token).await?;

            let result = self.fetch_once(method, url, body.as_deref()).await;
            self.in_flight.set(self.in_flight.get().saturating_sub(1));

            match result {
                Ok(response) if response.ok() => return Ok(response),
                Ok(response) => {
                    if attempt == self.config.max_retries {
                        return Err(JsValue::from_str(&format!(
                            "request failed: HTTP {} {}",
                            response.status(),
                            response.status_text()
                        )));
                    }
                }
                Err(err) => {
                    if attempt == self.config.max_retries {
                        return Err(err);
                    }
                }
            }

            let backoff = self.config.backoff_ms(attempt);
            sleep_ms(backoff, &token).await?;
        }

        Err(JsValue::from_str("request retries exhausted"))
    }

    async fn acquire_slot(&self, token: &CancellationToken) -> Result<(), JsValue> {
        while self.in_flight.get() >= self.config.max_in_flight {
            token.ensure_not_cancelled()?;
            sleep_ms(8, token).await?;
        }

        self.in_flight.set(self.in_flight.get() + 1);
        Ok(())
    }

    async fn fetch_once(
        &self,
        method: &str,
        url: &str,
        body: Option<&str>,
    ) -> Result<Response, JsValue> {
        let opts = RequestInit::new();
        opts.set_method(method);
        opts.set_mode(RequestMode::Cors);
        if let Some(body) = body {
            opts.set_body(&JsValue::from_str(body));
        }

        let request = Request::new_with_str_and_init(url, &opts)?;
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("window unavailable"))?;
        let response = JsFuture::from(window.fetch_with_request(&request)).await?;
        response
            .dyn_into::<Response>()
            .map_err(|_| JsValue::from_str("fetch returned invalid response"))
    }
}

async fn sleep_ms(ms: u32, token: &CancellationToken) -> Result<(), JsValue> {
    token.ensure_not_cancelled()?;

    let promise = js_sys::Promise::new(&mut |resolve, _reject| match web_sys::window() {
        Some(window) => {
            let resolve_fn = resolve.clone();
            let callback = Closure::once(move || {
                let _ = resolve_fn.call0(&JsValue::NULL);
            });

            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                callback.as_ref().unchecked_ref(),
                ms as i32,
            );
            callback.forget();
        }
        _ => {
            let _ = resolve.call0(&JsValue::NULL);
        }
    });

    let _ = JsFuture::from(promise).await?;
    token.ensure_not_cancelled()
}
