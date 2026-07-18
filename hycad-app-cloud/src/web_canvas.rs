use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Event, HtmlCanvasElement, KeyboardEvent, MouseEvent, WheelEvent};

const ENABLE_CANVAS_EVENT_LOGS: bool = false;

/// Manages canvas setup and event handling for the web application
pub struct WebCanvasManager {
    canvas: Option<HtmlCanvasElement>,
    event_handlers: Vec<EventHandler>,
    resize_observer: Option<JsValue>,
    resize_callback: Option<Closure<dyn FnMut(js_sys::Array)>>,
}

struct EventHandler {
    element: web_sys::EventTarget,
    event_type: String,
    closure: Closure<dyn FnMut(Event)>,
}

impl WebCanvasManager {
    pub fn new() -> Self {
        Self {
            canvas: None,
            event_handlers: Vec::new(),
            resize_observer: None,
            resize_callback: None,
        }
    }

    /// Set up the canvas for WGPU rendering and event handling
    pub fn setup_canvas(&mut self, canvas: &HtmlCanvasElement) -> Result<(), JsValue> {
        self.canvas = Some(canvas.clone());

        // Set canvas properties for optimal rendering
        self.configure_canvas_properties(canvas)?;

        // Set up event listeners
        self.setup_event_listeners(canvas)?;

        // Set up resize observer
        self.setup_resize_observer(canvas)?;

        Ok(())
    }

    fn configure_canvas_properties(&self, canvas: &HtmlCanvasElement) -> Result<(), JsValue> {
        // Set canvas to fill its container
        canvas.style().set_property("width", "100%")?;
        canvas.style().set_property("height", "100%")?;
        canvas.style().set_property("display", "block")?;

        // Prevent context menu on right click
        canvas.style().set_property("user-select", "none")?;
        canvas.style().set_property("-webkit-user-select", "none")?;
        canvas.style().set_property("-moz-user-select", "none")?;

        // Set up high DPI support
        let window = web_sys::window().ok_or("No global window exists")?;
        let device_pixel_ratio = window.device_pixel_ratio();

        let element: &web_sys::Element = canvas.as_ref();
        let rect = element.get_bounding_client_rect();
        let width = (rect.width() * device_pixel_ratio) as u32;
        let height = (rect.height() * device_pixel_ratio) as u32;

        canvas.set_width(width);
        canvas.set_height(height);

        Ok(())
    }

    fn setup_event_listeners(&mut self, canvas: &HtmlCanvasElement) -> Result<(), JsValue> {
        let canvas_target = canvas.clone().dyn_into::<web_sys::EventTarget>()?;

        // Mouse events
        self.add_mouse_event_listener(&canvas_target, "mousedown")?;
        self.add_mouse_event_listener(&canvas_target, "mouseup")?;
        self.add_mouse_event_listener(&canvas_target, "mousemove")?;
        self.add_wheel_event_listener(&canvas_target)?;

        // Touch events for mobile support
        self.add_touch_event_listener(&canvas_target, "touchstart")?;
        self.add_touch_event_listener(&canvas_target, "touchend")?;
        self.add_touch_event_listener(&canvas_target, "touchmove")?;

        // Keyboard events (need to be on document for focus)
        let window = web_sys::window().ok_or("No global window exists")?;
        let document = window.document().ok_or("No document found")?;
        let document_target = document.dyn_into::<web_sys::EventTarget>()?;

        self.add_keyboard_event_listener(&document_target, "keydown")?;
        self.add_keyboard_event_listener(&document_target, "keyup")?;

        // Context menu prevention
        let context_menu_handler = Closure::wrap(Box::new(move |event: Event| {
            event.prevent_default();
        }) as Box<dyn FnMut(_)>);

        canvas_target.add_event_listener_with_callback(
            "contextmenu",
            context_menu_handler.as_ref().unchecked_ref(),
        )?;

        self.event_handlers.push(EventHandler {
            element: canvas_target.clone(),
            event_type: "contextmenu".to_string(),
            closure: context_menu_handler,
        });

        Ok(())
    }

    fn add_mouse_event_listener(
        &mut self,
        target: &web_sys::EventTarget,
        event_type: &str,
    ) -> Result<(), JsValue> {
        let event_type_clone = event_type.to_string();
        let handler = Closure::wrap(Box::new(move |event: Event| {
            if let Ok(mouse_event) = event.dyn_into::<MouseEvent>() {
                let x = mouse_event.offset_x() as f64;
                let y = mouse_event.offset_y() as f64;
                let button = mouse_event.button() as u32;

                // Dispatch custom event with mouse data
                Self::dispatch_mouse_event(&event_type_clone, x, y, Some(button));
            }
        }) as Box<dyn FnMut(_)>);

        target.add_event_listener_with_callback(event_type, handler.as_ref().unchecked_ref())?;

        self.event_handlers.push(EventHandler {
            element: target.clone(),
            event_type: event_type.to_string(),
            closure: handler,
        });

        Ok(())
    }

    fn add_wheel_event_listener(&mut self, target: &web_sys::EventTarget) -> Result<(), JsValue> {
        let handler = Closure::wrap(Box::new(move |event: Event| {
            if let Some(wheel_event) = event.dyn_ref::<WheelEvent>() {
                event.prevent_default();

                let delta_y = wheel_event.delta_y();
                let x = wheel_event.offset_x() as f64;
                let y = wheel_event.offset_y() as f64;

                // Dispatch custom wheel event
                Self::dispatch_wheel_event(x, y, delta_y);
            }
        }) as Box<dyn FnMut(_)>);

        target.add_event_listener_with_callback("wheel", handler.as_ref().unchecked_ref())?;

        self.event_handlers.push(EventHandler {
            element: target.clone(),
            event_type: "wheel".to_string(),
            closure: handler,
        });

        Ok(())
    }

    fn add_touch_event_listener(
        &mut self,
        target: &web_sys::EventTarget,
        event_type: &str,
    ) -> Result<(), JsValue> {
        let event_type_clone = event_type.to_string();
        let handler = Closure::wrap(Box::new(move |event: Event| {
            if let Some(touch_event) = event.dyn_ref::<web_sys::TouchEvent>() {
                event.prevent_default();

                let touches = touch_event.touches();
                if touches.length() > 0 {
                    if let Some(touch) = touches.item(0) {
                        let x = touch.client_x() as f64;
                        let y = touch.client_y() as f64;

                        // Convert touch events to mouse events
                        let mouse_event_type = match event_type_clone.as_str() {
                            "touchstart" => "mousedown",
                            "touchend" => "mouseup",
                            "touchmove" => "mousemove",
                            _ => return,
                        };

                        Self::dispatch_mouse_event(mouse_event_type, x, y, Some(0));
                    }
                }
            }
        }) as Box<dyn FnMut(_)>);

        target.add_event_listener_with_callback(event_type, handler.as_ref().unchecked_ref())?;

        self.event_handlers.push(EventHandler {
            element: target.clone(),
            event_type: event_type.to_string(),
            closure: handler,
        });

        Ok(())
    }

    fn add_keyboard_event_listener(
        &mut self,
        target: &web_sys::EventTarget,
        event_type: &str,
    ) -> Result<(), JsValue> {
        let event_type_clone = event_type.to_string();
        let handler = Closure::wrap(Box::new(move |event: Event| {
            if let Some(keyboard_event) = event.dyn_ref::<KeyboardEvent>() {
                let key = keyboard_event.key();

                // Prevent default for certain keys to avoid browser shortcuts
                match key.as_str() {
                    "F1" | "F2" | "F3" | "F4" | "F5" | "F11" | "F12" => event.prevent_default(),
                    _ if keyboard_event.ctrl_key() => match key.as_str() {
                        "s" | "o" | "z" | "y" => event.prevent_default(),
                        _ => {}
                    },
                    _ => {}
                }

                Self::dispatch_keyboard_event(&event_type_clone, &key);
            }
        }) as Box<dyn FnMut(_)>);

        target.add_event_listener_with_callback(event_type, handler.as_ref().unchecked_ref())?;

        self.event_handlers.push(EventHandler {
            element: target.clone(),
            event_type: event_type.to_string(),
            closure: handler,
        });

        Ok(())
    }

    fn setup_resize_observer(&mut self, canvas: &HtmlCanvasElement) -> Result<(), JsValue> {
        let canvas_clone = canvas.clone();
        let resize_callback: Closure<dyn FnMut(js_sys::Array)> =
            Closure::wrap(Box::new(move |_entries: js_sys::Array| {
                let element: &web_sys::Element = canvas_clone.as_ref();
                let rect = element.get_bounding_client_rect();
                let window = web_sys::window().unwrap();
                let device_pixel_ratio = window.device_pixel_ratio();

                let width = (rect.width() * device_pixel_ratio) as u32;
                let height = (rect.height() * device_pixel_ratio) as u32;

                // Assigning canvas.width/height resets the canvas even when
                // the numeric value is unchanged. On a configured WebGPU
                // canvas that can destroy the active device, while old GPU
                // buffers appear to keep drawing until text needs to grow.
                if canvas_clone.width() != width {
                    canvas_clone.set_width(width);
                }
                if canvas_clone.height() != height {
                    canvas_clone.set_height(height);
                }

                // Dispatch resize event
                Self::dispatch_resize_event(width, height);
            }));

        // Create ResizeObserver if available
        if let Ok(resize_observer_constructor) =
            js_sys::Reflect::get(&web_sys::window().unwrap(), &"ResizeObserver".into())
        {
            if !resize_observer_constructor.is_undefined() {
                let resize_observer = js_sys::Reflect::construct(
                    &resize_observer_constructor.dyn_into::<js_sys::Function>()?,
                    &js_sys::Array::of1(resize_callback.as_ref().unchecked_ref()),
                )?;

                let observe_method = js_sys::Reflect::get(&resize_observer, &"observe".into())?;
                js_sys::Reflect::apply(
                    &observe_method.dyn_into::<js_sys::Function>()?,
                    &resize_observer,
                    &js_sys::Array::of1(&canvas.clone()),
                )?;

                self.resize_observer = Some(resize_observer.into());
                self.resize_callback = Some(resize_callback);
            }
        }

        Ok(())
    }

    fn dispatch_mouse_event(event_type: &str, x: f64, y: f64, button: Option<u32>) {
        let _window = web_sys::window().unwrap();
        let _custom_event = web_sys::CustomEvent::new("hycad-mouse-event").unwrap();

        if ENABLE_CANVAS_EVENT_LOGS {
            web_sys::console::log_1(
                &format!(
                    "Mouse event: {} at ({}, {}) button: {:?}",
                    event_type, x, y, button
                )
                .into(),
            );
        }
    }

    fn dispatch_wheel_event(x: f64, y: f64, delta_y: f64) {
        let _window = web_sys::window().unwrap();
        let _custom_event = web_sys::CustomEvent::new("hycad-wheel-event").unwrap();

        if ENABLE_CANVAS_EVENT_LOGS {
            web_sys::console::log_1(
                &format!("Wheel event at ({}, {}) delta: {}", x, y, delta_y).into(),
            );
        }
    }

    fn dispatch_keyboard_event(event_type: &str, key: &str) {
        let _window = web_sys::window().unwrap();
        let _custom_event = web_sys::CustomEvent::new("hycad-keyboard-event").unwrap();

        if ENABLE_CANVAS_EVENT_LOGS {
            web_sys::console::log_1(&format!("Keyboard event: {} key: {}", event_type, key).into());
        }
    }
    fn dispatch_resize_event(width: u32, height: u32) {
        let _window = web_sys::window().unwrap();
        let _custom_event = web_sys::CustomEvent::new("hycad-resize-event").unwrap();

        if ENABLE_CANVAS_EVENT_LOGS {
            web_sys::console::log_1(&format!("Resize event: {}x{}", width, height).into());
        }
    }
    /// Get the current canvas element
    pub fn get_canvas(&self) -> Option<&HtmlCanvasElement> {
        self.canvas.as_ref()
    }

    /// Get canvas dimensions
    pub fn get_canvas_size(&self) -> Option<(u32, u32)> {
        self.canvas
            .as_ref()
            .map(|canvas| (canvas.width(), canvas.height()))
    }
}

impl Drop for WebCanvasManager {
    fn drop(&mut self) {
        for handler in self.event_handlers.drain(..) {
            let _ = handler.element.remove_event_listener_with_callback(
                &handler.event_type,
                handler.closure.as_ref().unchecked_ref(),
            );
        }

        if let Some(observer) = self.resize_observer.take()
            && let Ok(disconnect) = js_sys::Reflect::get(&observer, &"disconnect".into())
            && let Ok(disconnect) = disconnect.dyn_into::<js_sys::Function>()
        {
            let _ = js_sys::Reflect::apply(&disconnect, &observer, &js_sys::Array::new());
        }
        self.resize_callback = None;
        self.canvas = None;
    }
}
