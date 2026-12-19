//! Speech-recognition button, interim transcript, and recovery messages.
//!
//! The component is intentionally a presentation/adapter layer over
//! [`RecognitionController`]. Applications supply the platform recognizer
//! (from `vgui-speech` or a test fake); final text is reported through
//! `on_transcript` and is not inserted into a text field automatically.

use std::rc::Rc;

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled,
};
use vgui::prelude::*;
use vgui::speech::{
    RecognitionAvailability, RecognitionConfig, RecognitionController, RecognitionError,
    RecognitionSnapshot, RecognitionStatus, TranscriptHandler,
};
use vgui::{next_auto_id, on_cleanup};
use vgui_base::components::button::{button as base_button, ButtonProps, ButtonStyles};
use vgui_base::state_style::StateStyles;

use super::icon::icon;

/// Props for [`speech_input_with_options`].
pub struct SpeechInputProps {
    controller: RecognitionController,
    config: RecognitionConfig,
    on_transcript: Option<TranscriptHandler>,
    disabled: bool,
    show_transcript: bool,
    accessibility_label: SharedString,
}

impl SpeechInputProps {
    /// Create props with interim results enabled and one-shot recognition.
    pub fn new(
        controller: RecognitionController,
        on_transcript: impl Fn(String, &mut App) + 'static,
    ) -> Self {
        Self {
            controller,
            config: RecognitionConfig::new().interim_results(true),
            on_transcript: Some(Rc::new(on_transcript)),
            disabled: false,
            show_transcript: true,
            accessibility_label: "Speech input".into(),
        }
    }

    /// Replace the recognition configuration.
    pub fn config(mut self, config: RecognitionConfig) -> Self {
        self.config = config;
        self
    }

    /// Set a BCP-47 locale.
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.config.locale = Some(locale.into());
        self
    }

    /// Enable or disable continuous recognition.
    pub fn continuous(mut self, continuous: bool) -> Self {
        self.config.continuous = continuous;
        self
    }

    /// Disable all recognition actions.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Show the latest final transcript below the controls.
    pub fn show_transcript(mut self, show: bool) -> Self {
        self.show_transcript = show;
        self
    }

    /// Override the accessible name of the microphone button group.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = label.into();
        self
    }
}

/// A compact speech-input control with default configuration.
pub fn speech_input(
    controller: RecognitionController,
    on_transcript: impl Fn(String, &mut App) + 'static,
) -> AnyElement {
    speech_input_with_options(SpeechInputProps::new(controller, on_transcript))
}

/// Render a configurable speech-input control.
pub fn speech_input_with_options(props: SpeechInputProps) -> AnyElement {
    let SpeechInputProps {
        controller,
        config,
        on_transcript,
        disabled,
        show_transcript,
        accessibility_label,
    } = props;

    let initial = controller.refresh_snapshot();
    let (snapshot, set_snapshot) = create_signal(initial);
    controller.set_listener({
        let set_snapshot = set_snapshot.clone();
        move |next, cx| set_snapshot.set(cx, next.clone())
    });
    on_cleanup({
        let controller = controller.clone();
        move || controller.clear_listener()
    });
    if let Some(on_transcript) = on_transcript {
        controller.on_transcript(move |text, cx| on_transcript(text, cx));
    }

    let state = snapshot.get();
    let busy = matches!(
        state.status,
        RecognitionStatus::Listening | RecognitionStatus::Processing
    );
    let unavailable = state.availability == Some(RecognitionAvailability::Unsupported);
    let actions_disabled = disabled || unavailable;

    let primary = {
        let controller = controller.clone();
        let config = config.clone();
        let status = state.status;
        base_button(ButtonProps {
            disabled: actions_disabled || status == RecognitionStatus::Processing,
            selected: status == RecognitionStatus::Listening,
            styles: primary_styles(status == RecognitionStatus::Listening),
            accessibility_label: Some(primary_label(&state).into()),
            on_click: Some(Box::new(move |cx| match status {
                RecognitionStatus::Listening => controller.stop(cx),
                RecognitionStatus::Processing => {}
                _ => {
                    if controller.snapshot().availability
                        == Some(RecognitionAvailability::PermissionRequired)
                    {
                        let _ = controller.request_permission(cx);
                        return;
                    }
                    let _ = controller.start(config.clone(), cx);
                }
            })),
            children: vec![
                primary_icon(status),
                gpui::div()
                    .text_size(gpui::px(13.0))
                    .child(primary_label(&state))
                    .into_any_element(),
            ],
        })
    };

    let mut row = gpui::div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(primary);

    if busy {
        row = row.child({
            let controller = controller.clone();
            base_button(ButtonProps {
                disabled,
                selected: false,
                styles: icon_button_styles(),
                accessibility_label: Some("Cancel speech recognition".into()),
                on_click: Some(Box::new(move |cx| controller.cancel(cx))),
                children: vec![icon("x").size_px(15.0).into_any_element()],
            })
        });
    }

    if state.availability == Some(RecognitionAvailability::PermissionRequired) {
        row = row.child({
            let controller = controller.clone();
            base_button(ButtonProps {
                disabled,
                selected: false,
                styles: secondary_styles(),
                accessibility_label: Some(
                    "Grant microphone and speech recognition permission".into(),
                ),
                on_click: Some(Box::new(move |cx| {
                    let _ = controller.request_permission(cx);
                })),
                children: vec![gpui::div()
                    .text_size(gpui::px(12.0))
                    .child("Allow access")
                    .into_any_element()],
            })
        });
    }

    let message = status_message(&state, show_transcript);
    let mut root = gpui::div()
        .id(("speech-input", next_auto_id()))
        .aria_label(accessibility_label)
        .flex()
        .flex_col()
        .gap_1()
        .min_w_0()
        .child(row);
    if let Some(message) = message {
        root = root.child(
            gpui::div()
                .id(("speech-status", next_auto_id()))
                .role(gpui::accesskit::Role::Status)
                .text_size(gpui::px(12.0))
                .text_color(status_color(&state))
                .child(message),
        );
    }
    root.into_any_element()
}

fn primary_icon(status: RecognitionStatus) -> AnyElement {
    let name = match status {
        RecognitionStatus::Listening => "square_stop",
        RecognitionStatus::Processing => "loader_circle",
        RecognitionStatus::Idle | RecognitionStatus::Error => "mic",
    };
    icon(name).size_px(15.0).into_any_element()
}

fn primary_label(snapshot: &RecognitionSnapshot) -> &'static str {
    match snapshot.status {
        RecognitionStatus::Listening => "Stop",
        RecognitionStatus::Processing => "Finishing…",
        RecognitionStatus::Error => "Try again",
        RecognitionStatus::Idle => "Dictate",
    }
}

fn status_message(snapshot: &RecognitionSnapshot, show_transcript: bool) -> Option<String> {
    if snapshot.availability == Some(RecognitionAvailability::Unsupported) {
        return Some("Speech recognition isn’t supported on this platform or browser.".to_string());
    }
    if let Some(error) = &snapshot.error {
        return Some(match error {
            RecognitionError::PermissionDenied => {
                "Microphone and speech recognition access is required. Allow access in system settings, then try again."
                    .to_string()
            }
            RecognitionError::NoInputDevice => {
                "No microphone is available. Connect one and try again.".to_string()
            }
            RecognitionError::Unsupported(message) if !message.is_empty() => message.clone(),
            _ => error.to_string(),
        });
    }
    if snapshot.availability == Some(RecognitionAvailability::PermissionRequired) {
        return Some("Allow microphone and speech recognition access to dictate.".to_string());
    }
    if !snapshot.interim.is_empty() {
        return Some(snapshot.interim.clone());
    }
    match snapshot.status {
        RecognitionStatus::Listening => Some("Listening… Speak now.".to_string()),
        RecognitionStatus::Processing => Some("Finishing the transcript…".to_string()),
        RecognitionStatus::Idle if show_transcript && !snapshot.transcript.is_empty() => {
            Some(snapshot.transcript.clone())
        }
        RecognitionStatus::Idle => None,
        RecognitionStatus::Error => None,
    }
}

fn status_color(snapshot: &RecognitionSnapshot) -> gpui::Hsla {
    if snapshot.status == RecognitionStatus::Error
        || matches!(snapshot.error, Some(RecognitionError::PermissionDenied))
    {
        vgui::__var_color("--destructive", Some(gpui::hsla(0.0, 0.7, 0.5, 1.0)))
    } else if !snapshot.interim.is_empty() || snapshot.status == RecognitionStatus::Listening {
        vgui::__var_color("--foreground", Some(gpui::hsla(0.0, 0.0, 0.1, 1.0)))
    } else {
        vgui::__var_color("--muted-foreground", Some(gpui::hsla(0.0, 0.0, 0.4, 1.0)))
    }
}

fn primary_styles(listening: bool) -> ButtonStyles {
    ButtonStyles {
        base: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            justify-content: center;
            gap: 8px;
            height: 36px;
            padding: 0px 12px;
            border-radius: var(--radius);
            border-width: 1px;
            border-style: solid;
            border-color: var(--input);
            background: var(--background);
            color: var(--foreground);
            font-size: 13px;
            cursor: pointer;
        },
        hover: Some(css! { background: var(--accent); }),
        selected: listening.then(|| {
            css! {
                background: var(--primary);
                color: var(--primary-foreground);
                border-color: var(--primary);
            }
        }),
        disabled: Some(css! { opacity: 0.5; cursor: not-allowed; }),
        ..StateStyles::default()
    }
}

fn secondary_styles() -> ButtonStyles {
    ButtonStyles {
        base: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            justify-content: center;
            height: 32px;
            padding: 0px 10px;
            border-radius: var(--radius);
            border-width: 1px;
            border-style: solid;
            border-color: var(--input);
            background: var(--background);
            color: var(--foreground);
            cursor: pointer;
        },
        hover: Some(css! { background: var(--accent); }),
        ..StateStyles::default()
    }
}

fn icon_button_styles() -> ButtonStyles {
    ButtonStyles {
        base: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            justify-content: center;
            width: 36px;
            height: 36px;
            border-radius: var(--radius);
            border-width: 1px;
            border-style: solid;
            border-color: var(--input);
            background: var(--background);
            color: var(--muted-foreground);
            cursor: pointer;
        },
        hover: Some(css! { background: var(--accent); color: var(--foreground); }),
        ..StateStyles::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_and_permission_messages_are_actionable() {
        let snapshot = RecognitionSnapshot {
            availability: Some(RecognitionAvailability::Unsupported),
            ..RecognitionSnapshot::default()
        };
        assert!(status_message(&snapshot, true)
            .unwrap()
            .contains("isn’t supported"));

        let snapshot = RecognitionSnapshot {
            availability: Some(RecognitionAvailability::PermissionRequired),
            ..RecognitionSnapshot::default()
        };
        assert!(status_message(&snapshot, true)
            .unwrap()
            .contains("Allow microphone"));
    }

    #[test]
    fn interim_and_final_text_are_shown_without_becoming_keyboard_input() {
        let mut snapshot = RecognitionSnapshot {
            status: RecognitionStatus::Listening,
            interim: "hel".into(),
            ..RecognitionSnapshot::default()
        };
        assert_eq!(status_message(&snapshot, true).as_deref(), Some("hel"));
        snapshot.status = RecognitionStatus::Idle;
        snapshot.interim.clear();
        snapshot.transcript = "hello".into();
        assert_eq!(status_message(&snapshot, true).as_deref(), Some("hello"));
        assert_eq!(status_message(&snapshot, false), None);
    }
}
