//! Browser Web Speech API through its stable JavaScript surface.
//!
//! `web-sys` does not expose `SpeechRecognition` in the locked release, so
//! the constructor and event properties are accessed dynamically. Browser
//! callbacks enqueue events; a GPUI foreground task supplies `&mut App`.

use std::cell::Cell;
use std::rc::Rc;

use js_sys::{Array, Reflect};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::Event;

use super::dispatch::EventBridge;
use vgui::speech::{
    RecognitionAvailability, RecognitionConfig, RecognitionError, RecognitionEvent,
    RecognitionEventHandler, SpeechRecognizer,
};

pub(super) struct PlatformRecognizer {
    recognition: Option<JsValue>,
    availability: RecognitionAvailability,
    callbacks: Vec<Closure<dyn FnMut(Event)>>,
    running: Rc<Cell<bool>>,
    bridge: EventBridge,
}

impl PlatformRecognizer {
    pub(super) fn new() -> Self {
        let recognition = construct();
        let availability = if recognition.is_some() {
            RecognitionAvailability::Available
        } else {
            RecognitionAvailability::Unsupported
        };
        Self {
            recognition,
            availability,
            callbacks: Vec::new(),
            running: Rc::new(Cell::new(false)),
            bridge: EventBridge::new(),
        }
    }

    fn clear_handlers(&mut self) {
        if let Some(recognition) = &self.recognition {
            for name in ["onstart", "onresult", "onerror", "onend"] {
                let _ = Reflect::set(recognition, &name.into(), &JsValue::NULL);
            }
        }
        self.callbacks.clear();
    }

    fn invoke(&self, method: &str) {
        if let Some(recognition) = &self.recognition {
            if let Ok(function) = Reflect::get(recognition, &method.into()) {
                if function.is_function() {
                    let _ = function
                        .unchecked_ref::<js_sys::Function>()
                        .call0(recognition);
                }
            }
        }
    }
}

impl SpeechRecognizer for PlatformRecognizer {
    fn availability(&self) -> RecognitionAvailability {
        self.availability
    }

    fn start(
        &mut self,
        config: RecognitionConfig,
        on_event: RecognitionEventHandler,
        cx: &mut gpui::App,
    ) -> Result<(), RecognitionError> {
        if self.running.get() {
            return Err(RecognitionError::AlreadyRunning);
        }
        let recognition = self.recognition.clone().ok_or_else(|| {
            RecognitionError::Unsupported("this browser has no SpeechRecognition API".into())
        })?;

        Reflect::set(
            &recognition,
            &"lang".into(),
            &config.locale.unwrap_or_default().into(),
        )
        .map_err(js_error)?;
        Reflect::set(
            &recognition,
            &"interimResults".into(),
            &config.interim_results.into(),
        )
        .map_err(js_error)?;
        Reflect::set(
            &recognition,
            &"continuous".into(),
            &config.continuous.into(),
        )
        .map_err(js_error)?;
        if !config.phrases.is_empty() {
            let phrases = Array::new();
            for phrase in config.phrases {
                phrases.push(&JsValue::from_str(&phrase));
            }
            // Non-standard where supported; ignored by engines without it.
            let _ = Reflect::set(&recognition, &"phrases".into(), &phrases);
        }

        self.clear_handlers();
        self.bridge.run(cx, on_event);
        let sender = self.bridge.sender();
        let running = self.running.clone();
        self.running.set(true);

        let start_handler = event_callback({
            let sender = sender.clone();
            move |_| sender.send(RecognitionEvent::Start)
        });
        let result_handler = event_callback({
            let sender = sender.clone();
            move |event| {
                let Ok(results) = Reflect::get(&event, &"results".into()) else {
                    return;
                };
                if results.is_null() || results.is_undefined() {
                    return;
                }
                let result_index = Reflect::get(&event, &"resultIndex".into())
                    .ok()
                    .and_then(|value| value.as_f64())
                    .unwrap_or(0.0) as u32;
                let length = Reflect::get(&results, &"length".into())
                    .ok()
                    .and_then(|value| value.as_f64())
                    .unwrap_or(0.0) as u32;
                for index in result_index..length {
                    let Ok(result) = Reflect::get_u32(&results, index) else {
                        continue;
                    };
                    let is_final = Reflect::get(&result, &"isFinal".into())
                        .ok()
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false);
                    let alternatives = Reflect::get(&result, &"0".into()).ok();
                    let text = alternatives
                        .as_ref()
                        .and_then(|alternative| {
                            Reflect::get(alternative, &"transcript".into()).ok()
                        })
                        .and_then(|value| value.as_string())
                        .unwrap_or_default();
                    let confidence = alternatives
                        .as_ref()
                        .and_then(|alternative| {
                            Reflect::get(alternative, &"confidence".into()).ok()
                        })
                        .and_then(|value| value.as_f64())
                        .map(|value| value as f32);
                    sender.send(RecognitionEvent::Result {
                        text,
                        is_final,
                        confidence,
                    });
                }
            }
        });
        let error_handler = event_callback({
            let sender = sender.clone();
            move |event| {
                let code = Reflect::get(&event, &"error".into())
                    .ok()
                    .and_then(|value| value.as_string())
                    .unwrap_or_else(|| "recognition failure".into());
                let message = Reflect::get(&event, &"message".into())
                    .ok()
                    .and_then(|value| value.as_string())
                    .filter(|message| !message.is_empty())
                    .unwrap_or_else(|| code.clone());
                match code.as_str() {
                    "not-allowed" | "service-not-allowed" => {
                        sender.send(RecognitionEvent::Error(RecognitionError::PermissionDenied));
                    }
                    "audio-capture" => {
                        sender.send(RecognitionEvent::Error(RecognitionError::NoInputDevice));
                    }
                    "language-not-supported" => {
                        sender.send(RecognitionEvent::Error(RecognitionError::Unsupported(
                            "the selected speech-recognition language is unsupported".into(),
                        )))
                    }
                    "no-speech" | "aborted" => sender.send(RecognitionEvent::End),
                    _ => sender.send(RecognitionEvent::Error(RecognitionError::Failed(message))),
                }
            }
        });
        let end_handler = event_callback(move |_| {
            running.set(false);
            sender.send(RecognitionEvent::End);
        });

        for (name, callback) in [
            ("onstart", &start_handler),
            ("onresult", &result_handler),
            ("onerror", &error_handler),
            ("onend", &end_handler),
        ] {
            Reflect::set(
                &recognition,
                &name.into(),
                callback.as_ref().unchecked_ref(),
            )
            .map_err(js_error)?;
        }
        self.callbacks = vec![start_handler, result_handler, error_handler, end_handler];

        if let Err(error) = Reflect::get(&recognition, &"start".into()).and_then(|start| {
            start
                .unchecked_ref::<js_sys::Function>()
                .call0(&recognition)
        }) {
            self.running.set(false);
            self.clear_handlers();
            self.bridge.stop();
            return Err(js_error(error));
        }
        Ok(())
    }

    fn stop(&mut self, _cx: &mut gpui::App) {
        if self.running.get() {
            // Keep result/end handlers installed so the final transcript arrives.
            self.invoke("stop");
        }
    }

    fn cancel(&mut self, _cx: &mut gpui::App) {
        if self.running.get() {
            self.invoke("abort");
            self.running.set(false);
            self.clear_handlers();
            self.bridge.sender().send(RecognitionEvent::End);
            self.bridge.stop();
        }
    }
}

fn construct() -> Option<JsValue> {
    let window = web_sys::window()?;
    let global: &JsValue = window.as_ref();
    for name in ["SpeechRecognition", "webkitSpeechRecognition"] {
        if let Ok(constructor) = Reflect::get(global, &name.into()) {
            if constructor.is_function() {
                if let Ok(recognition) = Reflect::construct(
                    constructor.unchecked_ref::<js_sys::Function>(),
                    &Array::new(),
                ) {
                    return Some(recognition);
                }
            }
        }
    }
    None
}

fn event_callback<F>(mut f: F) -> Closure<dyn FnMut(Event)>
where
    F: FnMut(Event) + 'static,
{
    Closure::new(move |event: Event| f(event))
}

fn js_error(error: JsValue) -> RecognitionError {
    RecognitionError::Failed(
        error
            .as_string()
            .unwrap_or_else(|| format!("browser speech recognition failed: {error:?}")),
    )
}
