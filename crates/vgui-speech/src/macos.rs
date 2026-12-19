//! macOS speech recognition and microphone capture.
//!
//! Framework blocks only send owned events to the local foreground bridge.

use std::{
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

use block2::RcBlock;
use objc2::{rc::Retained, AnyThread};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_avf_audio::{AVAudioEngine, AVAudioInputNode, AVAudioPCMBuffer, AVAudioTime};
use objc2_foundation::{NSArray, NSBundle, NSError, NSLocale, NSString};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
    SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus,
};

use super::dispatch::{EventBridge, EventSender};
use vgui::speech::{
    RecognitionAvailability, RecognitionConfig, RecognitionError, RecognitionEvent,
    RecognitionEventHandler, SpeechRecognizer,
};

const USAGE_DESCRIPTION_KEY: &str = "NSSpeechRecognitionUsageDescription";
const NO_SPEECH_DOMAIN: &str = "kAFAssistantErrorDomain";
const NO_SPEECH_CODE: isize = 1110;

pub(super) struct PlatformRecognizer {
    recognizer: Option<Retained<SFSpeechRecognizer>>,
    session: Option<Session>,
    running: Arc<AtomicBool>,
    bridge: EventBridge,
    availability: RecognitionAvailability,
}

impl PlatformRecognizer {
    pub(super) fn new() -> Self {
        let recognizer = if has_usage_description() {
            unsafe { SFSpeechRecognizer::init(SFSpeechRecognizer::alloc()) }
        } else {
            None
        };
        let available = recognizer
            .as_ref()
            .is_some_and(|recognizer| unsafe { recognizer.isAvailable() });
        let availability = if !available {
            RecognitionAvailability::Unsupported
        } else if speech_status() != SFSpeechRecognizerAuthorizationStatus::Authorized
            || microphone_status() != AVAuthorizationStatus::Authorized
        {
            RecognitionAvailability::PermissionRequired
        } else {
            RecognitionAvailability::Available
        };
        Self {
            recognizer,
            session: None,
            running: Arc::new(AtomicBool::new(false)),
            bridge: EventBridge::new(),
            availability,
        }
    }
}

impl SpeechRecognizer for PlatformRecognizer {
    fn availability(&self) -> RecognitionAvailability {
        self.availability
    }

    fn request_permission(
        &mut self,
        on_event: RecognitionEventHandler,
        cx: &mut gpui::App,
    ) -> Result<(), RecognitionError> {
        if !has_usage_description() {
            return Err(RecognitionError::Unsupported(format!(
                "the app Info.plist must contain {USAGE_DESCRIPTION_KEY}"
            )));
        }
        if speech_denied() || microphone_denied() {
            return Err(RecognitionError::PermissionDenied);
        }
        self.bridge.run(cx, on_event);
        request_access(self.bridge.sender());
        Ok(())
    }

    fn start(
        &mut self,
        config: RecognitionConfig,
        on_event: RecognitionEventHandler,
        cx: &mut gpui::App,
    ) -> Result<(), RecognitionError> {
        if self.running.load(Ordering::Acquire) {
            return Err(RecognitionError::AlreadyRunning);
        }
        if !has_usage_description() {
            return Err(RecognitionError::Unsupported(format!(
                "the app Info.plist must contain {USAGE_DESCRIPTION_KEY}"
            )));
        }
        if speech_status() != SFSpeechRecognizerAuthorizationStatus::Authorized
            || microphone_status() != AVAuthorizationStatus::Authorized
        {
            return Err(RecognitionError::PermissionDenied);
        }
        let recognizer = match &config.locale {
            Some(locale) => {
                let identifier = NSString::from_str(locale);
                let locale =
                    unsafe { NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &identifier) };
                unsafe { SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale) }
                    .ok_or_else(|| {
                        RecognitionError::Unsupported(
                            "no macOS speech recognizer for the requested locale".into(),
                        )
                    })?
            }
            None => self.recognizer.clone().ok_or_else(|| {
                RecognitionError::Unsupported("no system speech recognizer".into())
            })?,
        };
        if !unsafe { recognizer.isAvailable() } {
            return Err(RecognitionError::Unsupported(
                "the selected macOS speech recognizer is unavailable".into(),
            ));
        }

        let phrases = NSArray::from_retained_slice(
            &config
                .phrases
                .iter()
                .map(|phrase| NSString::from_str(phrase))
                .collect::<Vec<_>>(),
        );
        let request = unsafe { SFSpeechAudioBufferRecognitionRequest::new() };
        unsafe {
            request.setShouldReportPartialResults(config.interim_results);
            request.setRequiresOnDeviceRecognition(recognizer.supportsOnDeviceRecognition());
            request.setContextualStrings(&phrases);
        }

        let sender = self.bridge.sender();
        let result_handler = RcBlock::new(
            move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
                if let Some(result) = unsafe { result.as_ref() } {
                    let text = unsafe { result.bestTranscription().formattedString().to_string() };
                    let is_final = unsafe { result.isFinal() };
                    sender.send(RecognitionEvent::Result {
                        text,
                        is_final,
                        confidence: None,
                    });
                    if is_final {
                        sender.send(RecognitionEvent::End);
                        return;
                    }
                }
                if let Some(error) = unsafe { error.as_ref() } {
                    let domain = error.domain().to_string();
                    let code = error.code();
                    let message = error.localizedDescription().to_string();
                    if domain == NO_SPEECH_DOMAIN && code == NO_SPEECH_CODE {
                        sender.send(RecognitionEvent::End);
                    } else {
                        sender.send(RecognitionEvent::Error(RecognitionError::failed(format!(
                            "{message} ({domain} {code})"
                        ))));
                        sender.send(RecognitionEvent::End);
                    }
                }
            },
        );
        let task = unsafe {
            recognizer.recognitionTaskWithRequest_resultHandler(&request, &result_handler)
        };

        let mut session = Session {
            request,
            task,
            engine: None,
            input_node: None,
        };
        if let Err(error) = session.start_audio() {
            unsafe { session.task.cancel() };
            return Err(error);
        }

        let running = self.running.clone();
        let handler: RecognitionEventHandler = Rc::new(move |event, cx| {
            if matches!(
                event,
                RecognitionEvent::Result { is_final: true, .. }
                    | RecognitionEvent::Error(_)
                    | RecognitionEvent::End
            ) {
                running.store(false, Ordering::Release);
            }
            on_event(event, cx);
        });
        self.bridge.run(cx, handler);
        self.session = Some(session);
        self.running.store(true, Ordering::Release);
        self.bridge.sender().send(RecognitionEvent::Start);
        Ok(())
    }

    fn stop(&mut self, _cx: &mut gpui::App) {
        if self.running.load(Ordering::Acquire) {
            if let Some(session) = &mut self.session {
                session.stop_audio();
                unsafe { session.request.endAudio() };
            }
        }
    }

    fn cancel(&mut self, _cx: &mut gpui::App) {
        self.running.store(false, Ordering::Release);
        if let Some(mut session) = self.session.take() {
            session.cancel();
        }
        self.bridge.stop();
    }
}

struct Session {
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Retained<SFSpeechRecognitionTask>,
    engine: Option<Retained<AVAudioEngine>>,
    input_node: Option<Retained<AVAudioInputNode>>,
}

impl Session {
    fn start_audio(&mut self) -> Result<(), RecognitionError> {
        let engine = unsafe { AVAudioEngine::new() };
        let input = unsafe { engine.inputNode() };
        let format = unsafe { input.outputFormatForBus(0) };
        let request = self.request.clone();
        let tap = RcBlock::new(
            move |buffer: std::ptr::NonNull<AVAudioPCMBuffer>,
                  _when: std::ptr::NonNull<AVAudioTime>| {
                let buffer = unsafe { buffer.as_ref() };
                unsafe { request.appendAudioPCMBuffer(buffer) };
            },
        );
        unsafe {
            input.installTapOnBus_bufferSize_format_block(
                0,
                4096,
                Some(&format),
                RcBlock::as_ptr(&tap).cast(),
            );
            engine.startAndReturnError().map_err(|error| {
                RecognitionError::failed(error.localizedDescription().to_string())
            })?;
        }
        self.engine = Some(engine);
        self.input_node = Some(input);
        Ok(())
    }

    fn stop_audio(&mut self) {
        if let Some(input) = &self.input_node {
            unsafe { input.removeTapOnBus(0) };
        }
        if let Some(engine) = &self.engine {
            unsafe { engine.stop() };
        }
    }

    fn cancel(&mut self) {
        self.stop_audio();
        unsafe { self.task.cancel() };
    }
}

fn has_usage_description() -> bool {
    unsafe {
        NSBundle::mainBundle()
            .objectForInfoDictionaryKey(&NSString::from_str(USAGE_DESCRIPTION_KEY))
            .is_some()
    }
}

fn speech_status() -> SFSpeechRecognizerAuthorizationStatus {
    unsafe { SFSpeechRecognizer::authorizationStatus() }
}

fn speech_denied() -> bool {
    matches!(
        speech_status(),
        SFSpeechRecognizerAuthorizationStatus::Denied
            | SFSpeechRecognizerAuthorizationStatus::Restricted
    )
}

fn microphone_status() -> AVAuthorizationStatus {
    let Some(media_type) = (unsafe { AVMediaTypeAudio }) else {
        return AVAuthorizationStatus::Restricted;
    };
    unsafe { AVCaptureDevice::authorizationStatusForMediaType(media_type) }
}

fn microphone_denied() -> bool {
    matches!(
        microphone_status(),
        AVAuthorizationStatus::Denied | AVAuthorizationStatus::Restricted
    )
}

fn request_access(sender: EventSender) {
    let answers = Arc::new(Mutex::new((None, None)));
    let completed = Arc::new(AtomicBool::new(false));
    let speech_block = RcBlock::new({
        let sender = sender.clone();
        let answers = answers.clone();
        let completed = completed.clone();
        move |status: SFSpeechRecognizerAuthorizationStatus| {
            let granted = status == SFSpeechRecognizerAuthorizationStatus::Authorized;
            answers.lock().expect("permission answers poisoned").0 = Some(granted);
            finish_permission(&answers, &completed, &sender);
        }
    });
    unsafe { SFSpeechRecognizer::requestAuthorization(&speech_block) };

    let Some(media_type) = (unsafe { AVMediaTypeAudio }) else {
        sender.send(RecognitionEvent::Error(RecognitionError::NoInputDevice));
        return;
    };
    let microphone_block = RcBlock::new(move |granted: objc2::runtime::Bool| {
        answers.lock().expect("permission answers poisoned").1 = Some(granted.as_bool());
        finish_permission(&answers, &completed, &sender);
    });
    unsafe {
        AVCaptureDevice::requestAccessForMediaType_completionHandler(media_type, &microphone_block)
    };
}

fn finish_permission(
    answers: &Arc<Mutex<(Option<bool>, Option<bool>)>>,
    completed: &Arc<AtomicBool>,
    sender: &EventSender,
) {
    let answers = answers.lock().expect("permission answers poisoned");
    let (Some(speech), Some(microphone)) = *answers else {
        return;
    };
    if completed.swap(true, Ordering::AcqRel) {
        return;
    }
    if speech && microphone {
        sender.send(RecognitionEvent::Start);
    } else {
        sender.send(RecognitionEvent::Error(RecognitionError::PermissionDenied));
    }
}
