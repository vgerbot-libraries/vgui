//! Real platform speech recognition for vgui.
//!
//! [`SystemRecognizer`] selects the platform backend:
//! - Windows dictation through `Windows.Media.SpeechRecognition`.
//! - macOS on-device `SFSpeechRecognizer` with microphone capture through
//!   `AVAudioEngine`.
//! - Browser `SpeechRecognition` / `webkitSpeechRecognition` on WASM.
//! - [`RecognitionAvailability::Unsupported`] on Linux and other targets.
//!
//! The crate has no default native SDK feature: target-specific dependencies
//! are compiled only for their corresponding targets. All callbacks run on
//! the vgui/UI thread; platform threads forward events through the GPUI
//! foreground executor. No public future requires `Send` or `Sync`.

use std::{cell::RefCell, rc::Rc};

pub use vgui::speech::{
    reduce_recognition_event, RecognitionAvailability, RecognitionConfig, RecognitionController,
    RecognitionError, RecognitionEvent, RecognitionEventHandler, RecognitionListener,
    RecognitionSession, RecognitionSnapshot, RecognitionStatus, SpeechRecognizer,
    TranscriptHandler,
};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(any(target_os = "macos", target_os = "windows", target_family = "wasm"))]
mod dispatch;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_family = "wasm")))]
mod unsupported;

#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_family = "wasm")))]
use unsupported as platform;
#[cfg(target_family = "wasm")]
use web as platform;
#[cfg(target_os = "windows")]
use windows as platform;

/// The selected operating-system or browser recognizer.
pub struct SystemRecognizer {
    inner: platform::PlatformRecognizer,
}

impl SystemRecognizer {
    /// Construct the platform recognizer and inspect current availability.
    ///
    /// Construction never prompts for permission. On macOS, an app without
    /// `NSSpeechRecognitionUsageDescription` is reported as unsupported
    /// because requesting authorization without that key terminates the
    /// process. On Linux this returns an unsupported recognizer.
    pub fn new() -> Self {
        Self {
            inner: platform::PlatformRecognizer::new(),
        }
    }

    /// Shared controller convenience for hosts that do not need to retain the
    /// concrete recognizer separately.
    pub fn controller() -> RecognitionController {
        RecognitionController::new(Rc::new(RefCell::new(Self::new())))
    }
}

impl Default for SystemRecognizer {
    fn default() -> Self {
        Self::new()
    }
}

impl SpeechRecognizer for SystemRecognizer {
    fn availability(&self) -> RecognitionAvailability {
        self.inner.availability()
    }

    fn request_permission(
        &mut self,
        on_event: RecognitionEventHandler,
        cx: &mut gpui::App,
    ) -> Result<(), RecognitionError> {
        self.inner.request_permission(on_event, cx)
    }

    fn start(
        &mut self,
        config: RecognitionConfig,
        on_event: RecognitionEventHandler,
        cx: &mut gpui::App,
    ) -> Result<(), RecognitionError> {
        self.inner.start(config, on_event, cx)
    }

    fn stop(&mut self, cx: &mut gpui::App) {
        self.inner.stop(cx);
    }

    fn cancel(&mut self, cx: &mut gpui::App) {
        self.inner.cancel(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_builders_preserve_values() {
        let config = RecognitionConfig::new()
            .locale("en-US")
            .interim_results(true)
            .continuous(true)
            .phrases(["vgui", "speech"]);
        assert_eq!(config.locale.as_deref(), Some("en-US"));
        assert!(config.interim_results);
        assert!(config.continuous);
        assert_eq!(config.phrases, ["vgui", "speech"]);
    }

    #[test]
    fn duplicate_start_is_rejected_without_restarting() {
        let mut session = RecognitionSession::new();
        session.start().unwrap();
        assert_eq!(session.start(), Err(RecognitionError::AlreadyRunning));
        assert!(session.is_active());
        session.cancel();
        session.start().unwrap();
    }

    #[cfg(not(target_family = "wasm"))]
    mod controller {
        use std::{cell::RefCell, rc::Rc};

        use gpui::{App, TestAppContext};

        use super::{
            RecognitionAvailability, RecognitionConfig, RecognitionController, RecognitionError,
            RecognitionEvent, RecognitionEventHandler, SpeechRecognizer,
        };

        struct FakeRecognizer {
            availability: RecognitionAvailability,
            running: bool,
            starts: usize,
            stops: usize,
            cancels: usize,

            events: Vec<RecognitionEventHandler>,
        }

        impl FakeRecognizer {
            fn new() -> Self {
                Self {
                    availability: RecognitionAvailability::Available,
                    running: false,
                    starts: 0,
                    stops: 0,
                    cancels: 0,

                    events: Vec::new(),
                }
            }

            fn emit(&mut self, event: RecognitionEvent, cx: &mut App) {
                let handler = self.events.last().expect("session handler").clone();
                if matches!(event, RecognitionEvent::End | RecognitionEvent::Error(_)) {
                    self.running = false;
                }
                handler(event, cx);
            }
        }

        impl SpeechRecognizer for FakeRecognizer {
            fn availability(&self) -> RecognitionAvailability {
                self.availability
            }

            fn start(
                &mut self,
                _config: RecognitionConfig,
                on_event: RecognitionEventHandler,
                _cx: &mut App,
            ) -> Result<(), RecognitionError> {
                if self.running {
                    return Err(RecognitionError::AlreadyRunning);
                }
                self.running = true;
                self.starts += 1;
                self.events.push(on_event);
                Ok(())
            }

            fn stop(&mut self, _cx: &mut App) {
                self.stops += 1;
            }

            fn cancel(&mut self, _cx: &mut App) {
                self.cancels += 1;
                self.running = false;
            }
        }

        struct Harness {
            cx: TestAppContext,
            recognizer: Rc<RefCell<FakeRecognizer>>,
            controller: RecognitionController,
            transcripts: Rc<RefCell<Vec<String>>>,
            events: Rc<RefCell<Vec<RecognitionEvent>>>,
        }

        impl Harness {
            fn new() -> Self {
                let cx = TestAppContext::single();
                let recognizer = Rc::new(RefCell::new(FakeRecognizer::new()));
                let controller = RecognitionController::new(recognizer.clone());
                let transcripts = Rc::new(RefCell::new(Vec::new()));
                let events = Rc::new(RefCell::new(Vec::new()));
                controller.on_transcript({
                    let transcripts = transcripts.clone();
                    move |text, _| transcripts.borrow_mut().push(text)
                });
                controller.set_listener({
                    let events = events.clone();
                    move |snapshot, _| {
                        if let Some(error) = &snapshot.error {
                            events
                                .borrow_mut()
                                .push(RecognitionEvent::Error(error.clone()));
                        }
                    }
                });
                Self {
                    cx,
                    recognizer,
                    controller,
                    transcripts,
                    events,
                }
            }

            fn start(&self) -> Result<(), RecognitionError> {
                self.cx
                    .update(|cx| self.controller.start(RecognitionConfig::default(), cx))
            }

            fn emit(&self, event: RecognitionEvent) {
                self.cx
                    .update(|cx| self.recognizer.borrow_mut().emit(event, cx));
            }

            fn stop(&self) {
                self.cx.update(|cx| self.controller.stop(cx));
            }

            fn cancel(&self) {
                self.cx.update(|cx| self.controller.cancel(cx));
            }
        }

        #[test]
        fn controller_runs_one_session_and_emits_one_final_transcript() {
            let harness = Harness::new();
            harness.start().unwrap();
            assert_eq!(harness.start(), Err(RecognitionError::AlreadyRunning));
            assert_eq!(harness.recognizer.borrow().starts, 1);

            harness.emit(RecognitionEvent::Start);
            harness.emit(RecognitionEvent::Result {
                text: "hel".into(),
                is_final: false,
                confidence: None,
            });
            assert_eq!(harness.controller.snapshot().interim, "hel");
            let final_result = RecognitionEvent::Result {
                text: "hello".into(),
                is_final: true,
                confidence: Some(0.95),
            };
            harness.emit(final_result.clone());
            harness.emit(final_result);
            assert_eq!(*harness.transcripts.borrow(), ["hello"]);

            harness.stop();
            harness.stop();
            assert_eq!(harness.recognizer.borrow().stops, 1);
            harness.emit(RecognitionEvent::End);
            assert_eq!(
                harness.controller.snapshot().status,
                super::RecognitionStatus::Idle
            );
            harness.cancel();
            harness.cancel();
            assert_eq!(harness.recognizer.borrow().cancels, 0);
        }

        #[test]
        fn controller_cancel_suppresses_stale_events_and_allows_restart() {
            let harness = Harness::new();
            harness.start().unwrap();
            let old_handler = harness.recognizer.borrow().events.last().unwrap().clone();
            harness.cancel();
            harness.cancel();
            assert_eq!(harness.recognizer.borrow().cancels, 1);
            harness.cx.update(|cx| {
                old_handler(
                    RecognitionEvent::Result {
                        text: "discarded".into(),
                        is_final: true,
                        confidence: None,
                    },
                    cx,
                );
            });
            assert!(harness.transcripts.borrow().is_empty());

            harness.start().unwrap();
            assert_eq!(harness.recognizer.borrow().starts, 2);
            harness.emit(RecognitionEvent::Error(RecognitionError::NoInputDevice));
            assert_eq!(
                harness.controller.snapshot().error,
                Some(RecognitionError::NoInputDevice)
            );
            harness.emit(RecognitionEvent::End);
            assert_eq!(
                harness.controller.snapshot().status,
                super::RecognitionStatus::Error
            );
            assert_eq!(harness.events.borrow().len(), 1);
        }

        #[test]
        fn start_error_is_observable_and_does_not_remain_running() {
            // A fake that refuses startup exercises the controller's error path.
            struct Denied;
            impl SpeechRecognizer for Denied {
                fn availability(&self) -> RecognitionAvailability {
                    RecognitionAvailability::PermissionRequired
                }
                fn start(
                    &mut self,
                    _: RecognitionConfig,
                    _: RecognitionEventHandler,
                    _: &mut App,
                ) -> Result<(), RecognitionError> {
                    Err(RecognitionError::PermissionDenied)
                }
                fn stop(&mut self, _: &mut App) {}
                fn cancel(&mut self, _: &mut App) {}
            }
            let harness = Harness::new();
            let controller = RecognitionController::new(Rc::new(RefCell::new(Denied)));
            harness.cx.update(|cx| {
                assert_eq!(
                    controller.start(RecognitionConfig::default(), cx),
                    Err(RecognitionError::PermissionDenied)
                );
            });
            assert_eq!(
                controller.snapshot().error,
                Some(RecognitionError::PermissionDenied)
            );
            assert_eq!(
                controller.snapshot().status,
                super::RecognitionStatus::Error
            );
        }
    }

    #[test]
    fn final_is_delivered_once_and_late_events_are_ignored() {
        let mut session = RecognitionSession::new();
        session.start().unwrap();
        let first = RecognitionEvent::Result {
            text: "hello".into(),
            is_final: true,
            confidence: Some(0.9),
        };
        assert!(session.accept(first.clone()).is_some());
        assert!(session.accept(first).is_none());
        assert!(session.accept(RecognitionEvent::End).is_some());
        assert!(session
            .accept(RecognitionEvent::Result {
                text: "late".into(),
                is_final: false,
                confidence: None,
            })
            .is_none());
    }

    #[test]
    fn error_ends_session_and_cancel_is_idempotent() {
        let mut session = RecognitionSession::new();
        session.start().unwrap();
        let error = RecognitionEvent::Error(RecognitionError::PermissionDenied);
        assert!(session.accept(error).is_some());
        assert!(!session.is_active());
        assert!(session.accept(RecognitionEvent::End).is_none());
        session.cancel();
        session.cancel();
    }

    #[test]
    fn snapshot_reports_interim_and_final_only_to_callback_once() {
        let mut snapshot = RecognitionSnapshot::default();
        assert_eq!(
            reduce_recognition_event(&mut snapshot, &RecognitionEvent::Start),
            None
        );
        assert_eq!(snapshot.status, RecognitionStatus::Listening);
        assert_eq!(
            reduce_recognition_event(
                &mut snapshot,
                &RecognitionEvent::Result {
                    text: "hel".into(),
                    is_final: false,
                    confidence: None,
                }
            ),
            None
        );
        assert_eq!(snapshot.interim, "hel");
        let final_event = RecognitionEvent::Result {
            text: "hello".into(),
            is_final: true,
            confidence: Some(0.8),
        };
        assert_eq!(
            reduce_recognition_event(&mut snapshot, &final_event),
            Some("hello".into())
        );
        assert!(snapshot.interim.is_empty());
        assert_eq!(snapshot.transcript, "hello");
        reduce_recognition_event(&mut snapshot, &RecognitionEvent::End);
        assert_eq!(snapshot.status, RecognitionStatus::Idle);
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_family = "wasm")))]
    #[test]
    fn linux_and_other_targets_report_unsupported() {
        let recognizer = SystemRecognizer::new();
        assert_eq!(
            recognizer.availability(),
            RecognitionAvailability::Unsupported
        );
    }
}
