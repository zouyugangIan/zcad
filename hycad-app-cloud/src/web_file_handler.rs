use js_sys::{ArrayBuffer, Promise, Uint8Array};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{DataTransfer, Event, File, FileReader, HtmlInputElement, ProgressEvent};

/// Handles file operations in the web environment
pub struct WebFileHandler {
    file_input: Option<HtmlInputElement>,
    current_file: Option<File>,
}

impl WebFileHandler {
    pub fn new() -> Self {
        Self {
            file_input: None,
            current_file: None,
        }
    }

    /// Set up file input handlers for drag-and-drop and file selection
    pub fn setup_file_handlers(&mut self) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;
        let document = window.document().ok_or("No document found")?;

        // Create hidden file input for file selection
        let file_input = document
            .create_element("input")?
            .dyn_into::<HtmlInputElement>()?;
        file_input.set_type("file");
        file_input.set_accept(".dxf,.dwg");
        file_input.style().set_property("display", "none")?;

        document
            .body()
            .ok_or("No body element")?
            .append_child(&file_input)?;

        self.file_input = Some(file_input);

        // Set up drag and drop handlers
        self.setup_drag_drop_handlers()?;

        Ok(())
    }

    fn setup_drag_drop_handlers(&self) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;
        let document = window.document().ok_or("No document found")?;
        let body = document.body().ok_or("No body element")?;

        // Prevent default drag behaviors
        let prevent_default = Closure::wrap(Box::new(move |event: Event| {
            event.prevent_default();
        }) as Box<dyn FnMut(_)>);

        body.add_event_listener_with_callback(
            "dragenter",
            prevent_default.as_ref().unchecked_ref(),
        )?;
        body.add_event_listener_with_callback(
            "dragover",
            prevent_default.as_ref().unchecked_ref(),
        )?;
        prevent_default.forget();

        // Handle file drop
        let drop_handler = Closure::wrap(Box::new(move |event: Event| {
            event.prevent_default();

            if let Ok(drag_event) = event.dyn_into::<web_sys::DragEvent>() {
                if let Some(data_transfer) = drag_event.data_transfer() {
                    if let Some(files) = data_transfer.files() {
                        if files.length() > 0 {
                            if let Some(file) = files.get(0) {
                                // Trigger file processing
                                Self::process_dropped_file(file);
                            }
                        }
                    }
                }
            }
        }) as Box<dyn FnMut(_)>);

        body.add_event_listener_with_callback("drop", drop_handler.as_ref().unchecked_ref())?;
        drop_handler.forget();

        Ok(())
    }

    fn process_dropped_file(file: File) {
        let file_name = file.name();
        let file_size = file.size();

        web_sys::console::log_1(
            &format!(
                "Processing dropped file: {} ({} bytes)",
                file_name, file_size
            )
            .into(),
        );

        // Create FileReader to read the file
        let file_reader = FileReader::new().unwrap();
        let file_reader_rc = Rc::new(RefCell::new(file_reader));

        // Set up the onload callback
        let file_name_clone = file_name.clone();

        let onload_callback = Closure::wrap(Box::new(move |event: Event| {
            if let Ok(progress_event) = event.dyn_into::<ProgressEvent>() {
                if let Some(target) = progress_event.target() {
                    if let Ok(file_reader) = target.dyn_into::<FileReader>() {
                        if let Ok(result) = file_reader.result() {
                            if let Ok(array_buffer) = result.dyn_into::<ArrayBuffer>() {
                                let uint8_array = Uint8Array::new(&array_buffer);
                                let bytes = uint8_array.to_vec();

                                // Dispatch custom event with file data
                                Self::dispatch_file_loaded_event(&file_name_clone, &bytes);
                            }
                        }
                    }
                }
            }
        }) as Box<dyn FnMut(_)>);

        file_reader_rc
            .borrow()
            .set_onload(Some(onload_callback.as_ref().unchecked_ref()));
        onload_callback.forget();

        // Start reading the file
        file_reader_rc.borrow().read_as_array_buffer(&file).unwrap();
    }

    fn dispatch_file_loaded_event(filename: &str, data: &[u8]) {
        let _window = web_sys::window().unwrap();
        let _custom_event = web_sys::CustomEvent::new("hycad-file-loaded").unwrap();

        // Store file data in a global location or use a different approach
        // For now, we'll log the event - in a real implementation, this would
        // communicate with the main application
        web_sys::console::log_1(
            &format!("File loaded: {} ({} bytes)", filename, data.len()).into(),
        );
    }

    /// Trigger file selection dialog
    pub fn open_file_dialog(&self) -> Result<(), JsValue> {
        if let Some(input) = &self.file_input {
            input.click();
        }
        Ok(())
    }

    /// Read file as bytes
    pub async fn read_file_as_bytes(&self, file: &File) -> Result<Vec<u8>, JsValue> {
        let file_reader = FileReader::new()?;
        let promise = js_sys::Promise::new(&mut |resolve, reject| {
            let file_reader_clone = file_reader.clone();

            let onload = Closure::wrap(Box::new(move |_event: Event| {
                if let Ok(result) = file_reader_clone.result() {
                    if let Ok(array_buffer) = result.dyn_into::<ArrayBuffer>() {
                        let uint8_array = Uint8Array::new(&array_buffer);
                        resolve.call1(&JsValue::NULL, &uint8_array).unwrap();
                    }
                }
            }) as Box<dyn FnMut(_)>);

            let onerror = Closure::wrap(Box::new(move |_event: Event| {
                reject
                    .call1(&JsValue::NULL, &JsValue::from_str("Failed to read file"))
                    .unwrap();
            }) as Box<dyn FnMut(_)>);

            file_reader.set_onload(Some(onload.as_ref().unchecked_ref()));
            file_reader.set_onerror(Some(onerror.as_ref().unchecked_ref()));

            onload.forget();
            onerror.forget();
        });

        file_reader.read_as_array_buffer(file)?;

        let result = wasm_bindgen_futures::JsFuture::from(promise).await?;
        let uint8_array = result.dyn_into::<Uint8Array>()?;
        Ok(uint8_array.to_vec())
    }

    /// Export geometry data as DXF file
    pub fn export_as_dxf(&self, data: &[u8], filename: &str) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;

        // Create blob from data
        let uint8_array = Uint8Array::from(data);
        let array = js_sys::Array::new();
        array.push(&uint8_array);

        let blob = web_sys::Blob::new_with_u8_array_sequence(&array)?;

        // Create download URL
        let url = web_sys::Url::create_object_url_with_blob(&blob)?;

        // Create temporary download link
        let document = window.document().ok_or("No document found")?;
        let link = document.create_element("a")?;
        let html_link = link.dyn_into::<web_sys::HtmlAnchorElement>()?;

        html_link.set_href(&url);
        html_link.set_download(filename);
        html_link.style().set_property("display", "none")?;

        document
            .body()
            .ok_or("No body element")?
            .append_child(&html_link)?;

        // Trigger download
        html_link.click();

        // Clean up
        document
            .body()
            .ok_or("No body element")?
            .remove_child(&html_link)?;
        web_sys::Url::revoke_object_url(&url)?;

        Ok(())
    }

    /// Handle multiple file selection with progress tracking
    pub async fn handle_multiple_files(
        &self,
        files: &web_sys::FileList,
    ) -> Result<Vec<(String, Vec<u8>)>, JsValue> {
        let mut results = Vec::new();
        let file_count = files.length();

        for i in 0..file_count {
            if let Some(file) = files.get(i) {
                let filename = file.name();
                let data = self.read_file_as_bytes(&file).await?;
                results.push((filename, data));

                // Dispatch progress event
                let progress = ((i + 1) as f64 / file_count as f64) * 100.0;
                Self::dispatch_progress_event(progress);
            }
        }

        Ok(results)
    }

    /// Read file with progress tracking
    pub async fn read_file_with_progress(&self, file: &File) -> Result<Vec<u8>, JsValue> {
        let file_reader = FileReader::new()?;
        let file_size = file.size();

        let promise = Promise::new(&mut |resolve, reject| {
            let file_reader_clone = file_reader.clone();
            let resolve_clone = resolve.clone();
            let reject_clone = reject.clone();

            // Set up progress callback
            let onprogress = Closure::wrap(Box::new(move |event: Event| {
                if let Ok(progress_event) = event.dyn_into::<ProgressEvent>() {
                    let loaded = progress_event.loaded();
                    let total = progress_event.total();
                    if total > 0.0 {
                        let progress = (loaded as f64 / total as f64) * 100.0;
                        Self::dispatch_progress_event(progress);
                    }
                }
            }) as Box<dyn FnMut(_)>);

            let onload = Closure::wrap(Box::new(move |_event: Event| {
                if let Ok(result) = file_reader_clone.result() {
                    if let Ok(array_buffer) = result.dyn_into::<ArrayBuffer>() {
                        let uint8_array = Uint8Array::new(&array_buffer);
                        resolve_clone.call1(&JsValue::NULL, &uint8_array).unwrap();
                    }
                }
            }) as Box<dyn FnMut(_)>);

            let onerror = Closure::wrap(Box::new(move |_event: Event| {
                reject_clone
                    .call1(&JsValue::NULL, &JsValue::from_str("Failed to read file"))
                    .unwrap();
            }) as Box<dyn FnMut(_)>);

            file_reader.set_onprogress(Some(onprogress.as_ref().unchecked_ref()));
            file_reader.set_onload(Some(onload.as_ref().unchecked_ref()));
            file_reader.set_onerror(Some(onerror.as_ref().unchecked_ref()));

            onprogress.forget();
            onload.forget();
            onerror.forget();
        });

        file_reader.read_as_array_buffer(file)?;

        let result = JsFuture::from(promise).await?;
        let uint8_array = result.dyn_into::<Uint8Array>()?;
        Ok(uint8_array.to_vec())
    }

    /// Check file type and size before processing
    pub fn validate_file(&self, file: &File) -> Result<(), JsValue> {
        let filename = file.name();
        let file_size = file.size();
        let max_size = 100 * 1024 * 1024; // 100MB limit

        // Check file size
        if file_size > max_size as f64 {
            return Err(JsValue::from_str(&format!(
                "File {} is too large ({:.1}MB). Maximum size is 100MB.",
                filename,
                file_size as f64 / (1024.0 * 1024.0)
            )));
        }

        // Check file extension
        let extension = filename.split('.').last().unwrap_or("").to_lowercase();
        match extension.as_str() {
            "dxf" | "dwg" => Ok(()),
            _ => Err(JsValue::from_str(&format!(
                "Unsupported file type: {}. Only DXF and DWG files are supported.",
                extension
            ))),
        }
    }

    /// Handle clipboard paste events
    pub fn setup_clipboard_handlers(&self) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;
        let document = window.document().ok_or("No document found")?;

        let paste_handler = Closure::wrap(Box::new(move |event: Event| {
            if let Ok(clipboard_event) = event.dyn_into::<web_sys::ClipboardEvent>() {
                if let Some(clipboard_data) = clipboard_event.clipboard_data() {
                    if let Some(files) = clipboard_data.files() {
                        if files.length() > 0 {
                            Self::handle_clipboard_files(files);
                        }
                    }
                }
            }
        }) as Box<dyn FnMut(_)>);

        document
            .add_event_listener_with_callback("paste", paste_handler.as_ref().unchecked_ref())?;
        paste_handler.forget();

        Ok(())
    }

    fn handle_clipboard_files(files: web_sys::FileList) {
        wasm_bindgen_futures::spawn_local(async move {
            for i in 0..files.length() {
                if let Some(file) = files.get(i) {
                    let handler = WebFileHandler::new();
                    match handler.validate_file(&file) {
                        Ok(()) => match handler.read_file_with_progress(&file).await {
                            Ok(data) => {
                                Self::dispatch_file_loaded_event(&file.name(), &data);
                            }
                            Err(e) => {
                                web_sys::console::error_1(
                                    &format!("Failed to read clipboard file: {:?}", e).into(),
                                );
                            }
                        },
                        Err(e) => {
                            web_sys::console::warn_1(
                                &format!("Invalid clipboard file: {:?}", e).into(),
                            );
                        }
                    }
                }
            }
        });
    }

    fn dispatch_progress_event(progress: f64) {
        if let Some(window) = web_sys::window() {
            let custom_event = web_sys::CustomEvent::new("hycad-file-progress").unwrap();
            let detail = js_sys::Object::new();
            js_sys::Reflect::set(&detail, &"progress".into(), &progress.into()).unwrap();
            custom_event.init_custom_event_with_can_bubble_and_cancelable_and_detail(
                "hycad-file-progress",
                true,
                false,
                &detail,
            );
            let _ = window.dispatch_event(&custom_event);
        }
    }

    /// Setup service worker for offline file caching
    pub async fn setup_offline_support(&self) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("No global window exists")?;
        let navigator = window.navigator();

        if let Ok(service_worker) = js_sys::Reflect::get(&navigator, &"serviceWorker".into()) {
            if !service_worker.is_undefined() {
                let register_promise = js_sys::Reflect::apply(
                    &js_sys::Reflect::get(&service_worker, &"register".into())?
                        .dyn_into::<js_sys::Function>()?,
                    &service_worker,
                    &js_sys::Array::of1(&"sw.js".into()),
                )?;

                if let Ok(promise) = register_promise.dyn_into::<Promise>() {
                    match JsFuture::from(promise).await {
                        Ok(_) => {
                            web_sys::console::log_1(
                                &"Service worker registered successfully".into(),
                            );
                        }
                        Err(e) => {
                            web_sys::console::warn_1(
                                &format!("Service worker registration failed: {:?}", e).into(),
                            );
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Compress file data before processing
    pub async fn compress_file_data(&self, data: &[u8]) -> Result<Vec<u8>, JsValue> {
        // Use browser's compression API if available
        if let Some(window) = web_sys::window() {
            if let Ok(compression_stream) =
                js_sys::Reflect::get(&window, &"CompressionStream".into())
            {
                if !compression_stream.is_undefined() {
                    // Use native compression
                    let stream_constructor = compression_stream.dyn_into::<js_sys::Function>()?;
                    let stream = js_sys::Reflect::construct(
                        &stream_constructor,
                        &js_sys::Array::of1(&"gzip".into()),
                    )?;

                    // This is a simplified example - full implementation would use streams
                    web_sys::console::log_1(&"Using native compression".into());
                }
            }
        }

        // Fallback: return original data (in a real implementation, you might use a WASM compression library)
        Ok(data.to_vec())
    }
}
