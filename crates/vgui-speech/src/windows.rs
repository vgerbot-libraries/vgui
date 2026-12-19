//! Windows continuous dictation through `Windows.Media.SpeechRecognition`.
//!
//! WinRT callbacks run on platform threads and only send owned events through
//! the foreground bridge. Transcript state shared with those callbacks is
//! synchronized; no GPUI object or `Rc` crosses a WinRT thread boundary.

use std::rc::Rc;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use async_channel::{unbounded, Receiver, Sender};
use windows::Foundation::TypedEventHandler;
use windows::{
    core::{Ref, RuntimeType, HRESULT, HSTRING},
    Globalization::Language,
    Media::SpeechRecognition::{
        SpeechContinuousRecognitionCompletedEventArgs,
        SpeechContinuousRecognitionResultGeneratedEventArgs, SpeechRecognitionConfidence,
        SpeechRecognitionHypothesisGeneratedEventArgs, SpeechRecognitionListConstraint,
        SpeechRecognitionResultStatus, SpeechRecognitionScenario, SpeechRecognitionTopicConstraint,
        SpeechRecognizer as WinSpeechRecognizer,
    },
    Win32::Foundation::E_ACCESSDENIED,
};
use windows_future::{
    AsyncActionCompletedHandler, AsyncOperationCompletedHandler, IAsyncAction, IAsyncOperation,
};

use super::dispatch::{EventBridge, EventSender};
use vgui::speech::{
    RecognitionAvailability, RecognitionConfig, RecognitionError, RecognitionEvent,
    RecognitionEventHandler, SpeechRecognizer,
};

const PRIVACY_POLICY_NOT_ACCEPTED: HRESULT = HRESULT(0x80045509_u32 as i32);
const NO_CAPTURE_DEVICES: HRESULT = HRESULT(0xC00DABE0_u32 as i32);

pub(super) struct PlatformRecognizer {
    language: Option<Language>,
    session: Option<Session>,
    running: Arc<AtomicBool>,
    bridge: EventBridge,
    availability: RecognitionAvailability,
}

impl PlatformRecognizer {
    pub(super) fn new() -> Self {
        let language = supported_language(None).ok().flatten();
        let availability = if language.is_some() {
            RecognitionAvailability::Available
        } else {
            RecognitionAvailability::Unsupported
        };
        Self {
            language,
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

    fn start(
        &mut self,
        config: RecognitionConfig,
        on_event: RecognitionEventHandler,
        cx: &mut gpui::App,
    ) -> Result<(), RecognitionError> {
        if self.running.load(Ordering::Acquire) {
            return Err(RecognitionError::AlreadyRunning);
        }
        if let Some(mut previous) = self.session.take() {
            previous.cancel();
        }
        let language = match config.locale.as_deref() {
            Some(locale) => supported_language(Some(locale))
                .map_err(speech_error)?
                .ok_or_else(|| {
                    RecognitionError::Unsupported(format!(
                        "no installed Windows speech language matches {locale}"
                    ))
                })?,
            None => self.language.clone().ok_or_else(|| {
                RecognitionError::Unsupported(
                    "no Windows dictation language with an installed speech pack".into(),
                )
            })?,
        };
        let phrases: Vec<HSTRING> = config.phrases.iter().map(HSTRING::from).collect();

        let recognizer = WinSpeechRecognizer::Create(&language).map_err(speech_error)?;
        let continuous = recognizer
            .ContinuousRecognitionSession()
            .map_err(speech_error)?;
        let constraints = recognizer.Constraints().map_err(speech_error)?;
        let dictation = SpeechRecognitionTopicConstraint::Create(
            SpeechRecognitionScenario::Dictation,
            &HSTRING::from("dictation"),
        )
        .map_err(speech_error)?;
        constraints.Append(&dictation).map_err(speech_error)?;
        if !phrases.is_empty() {
            let phrases = windows_collections::IIterable::<HSTRING>::from(phrases);
            let list = SpeechRecognitionListConstraint::Create(&phrases).map_err(speech_error)?;
            constraints.Append(&list).map_err(speech_error)?;
        }

        let sender = self.bridge.sender();
        let transcript = Arc::new(Mutex::new(Transcript {
            text: String::new(),
            locale: language
                .LanguageTag()
                .map_err(speech_error)?
                .to_string_lossy(),
        }));
        let (commands, commands_rx) = unbounded();
        let mut session = Session {
            recognizer: recognizer.clone(),
            continuous: continuous.clone(),
            hypothesis_token: None,
            result_token: None,
            completed_token: None,
            commands,
        };

        session.hypothesis_token = Some(
            recognizer
                .HypothesisGenerated(&TypedEventHandler::new({
                    let sender = sender.clone();
                    let transcript = transcript.clone();
                    move |_, args: Ref<SpeechRecognitionHypothesisGeneratedEventArgs>| {
                        if let Some(args) = args.as_ref() {
                            let hypothesis = args.Hypothesis()?.Text()?.to_string();
                            let text = transcript
                                .lock()
                                .expect("speech transcript lock")
                                .with_hypothesis(&hypothesis);
                            sender.send(RecognitionEvent::Result {
                                text,
                                is_final: false,
                                confidence: None,
                            });
                        }
                        Ok(())
                    }
                }))
                .map_err(speech_error)?,
        );
        session.result_token = Some(
            continuous
                .ResultGenerated(&TypedEventHandler::new({
                    let sender = sender.clone();
                    let transcript = transcript.clone();
                    let commands = session.commands.clone();
                    let one_shot = !config.continuous;
                    move |_, args: Ref<SpeechContinuousRecognitionResultGeneratedEventArgs>| {
                        if let Some(args) = args.as_ref() {
                            let result = args.Result()?;
                            if result.Status()? != SpeechRecognitionResultStatus::Success {
                                return Ok(());
                            }
                            let phrase = result.Text()?.to_string();
                            if phrase.trim().is_empty() {
                                return Ok(());
                            }
                            let confidence = match result.Confidence()? {
                                SpeechRecognitionConfidence::High => Some(0.9),
                                SpeechRecognitionConfidence::Medium => Some(0.7),
                                SpeechRecognitionConfidence::Low => Some(0.4),
                                _ => None,
                            };
                            let text = transcript
                                .lock()
                                .expect("speech transcript lock")
                                .push(&phrase);
                            sender.send(RecognitionEvent::Result {
                                text,
                                is_final: false,
                                confidence,
                            });
                            if one_shot {
                                let _ = commands.try_send(Command::Stop);
                            }
                        }
                        Ok(())
                    }
                }))
                .map_err(speech_error)?,
        );
        session.completed_token = Some(
            continuous
                .Completed(&TypedEventHandler::new({
                    let sender = sender.clone();
                    let transcript = transcript.clone();
                    move |_, args: Ref<SpeechContinuousRecognitionCompletedEventArgs>| {
                        if let Some(args) = args.as_ref() {
                            let status = args.Status()?;
                            match status {
                                SpeechRecognitionResultStatus::Success
                                | SpeechRecognitionResultStatus::UserCanceled
                                | SpeechRecognitionResultStatus::TimeoutExceeded => {
                                    let text = transcript
                                        .lock()
                                        .expect("speech transcript lock")
                                        .text
                                        .clone();
                                    if !text.is_empty() {
                                        sender.send(RecognitionEvent::Result {
                                            text,
                                            is_final: true,
                                            confidence: None,
                                        });
                                    }
                                    sender.send(RecognitionEvent::End);
                                }
                                status => {
                                    sender.send(RecognitionEvent::Error(status_error(status)))
                                }
                            }
                        }
                        Ok(())
                    }
                }))
                .map_err(speech_error)?,
        );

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
        cx.spawn(async move |_| {
            let result = dictate(recognizer, continuous, commands_rx, sender.clone()).await;
            if let Err(error) = result {
                sender.send(RecognitionEvent::Error(error));
                sender.send(RecognitionEvent::End);
            }
        })
        .detach();
        Ok(())
    }

    fn stop(&mut self, _cx: &mut gpui::App) {
        if self.running.load(Ordering::Acquire) {
            if let Some(session) = &self.session {
                let _ = session.commands.try_send(Command::Stop);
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
    recognizer: WinSpeechRecognizer,
    continuous: windows::Media::SpeechRecognition::SpeechContinuousRecognitionSession,
    hypothesis_token: Option<i64>,
    result_token: Option<i64>,
    completed_token: Option<i64>,
    commands: Sender<Command>,
}

impl Session {
    fn cancel(&mut self) {
        if let Some(token) = self.hypothesis_token.take() {
            _ = self.recognizer.RemoveHypothesisGenerated(token);
        }
        if let Some(token) = self.result_token.take() {
            _ = self.continuous.RemoveResultGenerated(token);
        }
        if let Some(token) = self.completed_token.take() {
            _ = self.continuous.RemoveCompleted(token);
        }
        let recognizer = self.recognizer.clone();
        let closed = self.continuous.CancelAsync().and_then(|action| {
            action.SetCompleted(&AsyncActionCompletedHandler::new(move |_, _| {
                _ = recognizer.Close();
                Ok(())
            }))
        });
        if closed.is_err() {
            _ = self.recognizer.Close();
        }
    }
}

enum Command {
    Stop,
}

struct Transcript {
    text: String,
    locale: String,
}

impl Transcript {
    fn push(&mut self, phrase: &str) -> String {
        append_phrase(&mut self.text, phrase, &self.locale);
        self.text.clone()
    }

    fn with_hypothesis(&self, hypothesis: &str) -> String {
        if self.text.is_empty() {
            hypothesis.to_string()
        } else {
            let mut text = self.text.clone();
            append_phrase(&mut text, hypothesis, &self.locale);
            text
        }
    }
}

fn append_phrase(text: &mut String, phrase: &str, locale: &str) {
    if text.is_empty() {
        text.push_str(phrase);
        return;
    }
    if needs_space(text, phrase, locale) {
        text.push(' ');
    }
    text.push_str(phrase);
}

fn needs_space(before: &str, after: &str, locale: &str) -> bool {
    if locale_starts_unspaced(locale) {
        return false;
    }
    matches!(before.chars().next_back(), Some(c) if !c.is_whitespace())
        && !matches!(after.chars().next(), Some(c) if c.is_whitespace() || matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '。' | '，'))
}

fn locale_starts_unspaced(locale: &str) -> bool {
    ["zh", "ja", "th", "lo", "km", "my"].iter().any(|prefix| {
        locale.eq_ignore_ascii_case(prefix)
            || locale.len() > prefix.len()
                && locale[..prefix.len()].eq_ignore_ascii_case(prefix)
                && locale.as_bytes().get(prefix.len()) == Some(&b'-')
    })
}

async fn dictate(
    recognizer: WinSpeechRecognizer,
    continuous: windows::Media::SpeechRecognition::SpeechContinuousRecognitionSession,
    commands: Receiver<Command>,
    sender: EventSender,
) -> Result<(), RecognitionError> {
    let compilation =
        operation(recognizer.CompileConstraintsAsync().map_err(speech_error)?).await?;
    let status = compilation.Status().map_err(speech_error)?;
    if status != SpeechRecognitionResultStatus::Success {
        return Err(status_error(status));
    }
    action(continuous.StartAsync().map_err(speech_error)?)
        .await
        .map_err(speech_error)?;
    sender.send(RecognitionEvent::Start);
    if let Ok(Command::Stop) = commands.recv().await {
        if let Ok(stop) = continuous.StopAsync() {
            action(stop).await.map_err(speech_error)?;
        }
    }
    Ok(())
}

fn supported_language(locale: Option<&str>) -> windows::core::Result<Option<Language>> {
    let requested = match locale {
        Some(locale) => {
            let tag = HSTRING::from(locale);
            if !Language::IsWellFormed(&tag)? {
                return Ok(None);
            }
            Language::CreateLanguage(&tag)?
        }
        None => WinSpeechRecognizer::SystemSpeechLanguage()?,
    };
    let requested = requested.LanguageTag()?.to_string_lossy();
    let region_prefix = format!("{requested}-");
    let mut fallback = None;
    for language in WinSpeechRecognizer::SupportedTopicLanguages()? {
        let tag = language.LanguageTag()?.to_string_lossy();
        if tag.eq_ignore_ascii_case(&requested) {
            return Ok(Some(language));
        }
        if fallback.is_none()
            && tag.len() > region_prefix.len()
            && tag[..region_prefix.len()].eq_ignore_ascii_case(&region_prefix)
        {
            fallback = Some(language);
        }
    }
    Ok(fallback)
}

async fn operation<T: RuntimeType + 'static>(
    operation: IAsyncOperation<T>,
) -> Result<T, RecognitionError> {
    let (done, wait) = unbounded();
    operation
        .SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
            let _ = done.try_send(());
            Ok(())
        }))
        .map_err(speech_error)?;
    wait.recv()
        .await
        .map_err(|_| RecognitionError::failed("WinRT operation completed without a wakeup"))?;
    operation.GetResults().map_err(speech_error)
}

async fn action(action: IAsyncAction) -> windows::core::Result<()> {
    let (done, wait) = unbounded();
    action.SetCompleted(&AsyncActionCompletedHandler::new(move |_, _| {
        let _ = done.try_send(());
        Ok(())
    }))?;
    let _ = wait.recv().await;
    action.GetResults()
}

fn speech_error(error: windows::core::Error) -> RecognitionError {
    match error.code() {
        E_ACCESSDENIED => RecognitionError::PermissionDenied,
        NO_CAPTURE_DEVICES => RecognitionError::NoInputDevice,
        PRIVACY_POLICY_NOT_ACCEPTED => RecognitionError::Failed(
            "online speech recognition is turned off; enable it in Windows speech privacy settings"
                .into(),
        ),
        _ => RecognitionError::failed(error.to_string()),
    }
}

fn status_error(status: SpeechRecognitionResultStatus) -> RecognitionError {
    match status {
        SpeechRecognitionResultStatus::TopicLanguageNotSupported => RecognitionError::Unsupported(
            "the selected Windows speech language is not installed".into(),
        ),
        SpeechRecognitionResultStatus::MicrophoneUnavailable => RecognitionError::NoInputDevice,
        SpeechRecognitionResultStatus::NetworkFailure => {
            RecognitionError::failed("could not reach the Windows online speech service")
        }
        SpeechRecognitionResultStatus::AudioQualityFailure => {
            RecognitionError::failed("the audio was too poor to recognize")
        }
        status => RecognitionError::failed(format!(
            "Windows speech recognition ended with status {}",
            status.0
        )),
    }
}
