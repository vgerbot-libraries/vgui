//! Onboarding / questionnaire flow.
//!
//! One question is shown at a time. Answers survive Back navigation, choice
//! answers use their option label, and completion is emitted once per run.

use std::rc::Rc;

use gpui::{App, IntoElement, ParentElement};
use vgui::prelude::*;
use vgui::{click, input_cb};
use vgui_base::components::questionnaire::{CancelHandler, QuestionKind, QuestionnaireController};

pub use vgui_base::components::questionnaire::{Advance, Question, QuestionnaireState};

/// Props for [`questionnaire_with_options`].
pub struct QuestionnaireProps {
    pub questions: Vec<Question>,
    pub initial_answers: Vec<String>,
    pub on_finish: Rc<dyn Fn(&Vec<String>, &mut App)>,
    pub on_cancel: Option<CancelHandler>,
}

/// Render an interactive questionnaire.
pub fn questionnaire(
    questions: Vec<Question>,
    on_finish: Rc<dyn Fn(&Vec<String>, &mut App)>,
) -> gpui::AnyElement {
    questionnaire_with_options(QuestionnaireProps {
        questions,
        initial_answers: Vec::new(),
        on_finish,
        on_cancel: None,
    })
}

/// Render a questionnaire with initial answers.
pub fn questionnaire_with_initial<I, S>(
    questions: Vec<Question>,
    initial_answers: I,
    on_finish: Rc<dyn Fn(&Vec<String>, &mut App)>,
) -> gpui::AnyElement
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    questionnaire_with_options(QuestionnaireProps {
        questions,
        initial_answers: initial_answers.into_iter().map(Into::into).collect(),
        on_finish,
        on_cancel: None,
    })
}

/// Render a questionnaire with optional cancellation and initial answers.
pub fn questionnaire_with_options(props: QuestionnaireProps) -> gpui::AnyElement {
    let QuestionnaireProps {
        questions,
        initial_answers,
        on_finish,
        on_cancel,
    } = props;
    let has_cancel = on_cancel.is_some();
    let controller = QuestionnaireController::with_initial(questions, initial_answers, on_finish);
    controller.set_on_cancel(on_cancel);
    let snapshot = controller.snapshot();
    let total = controller.questions().len();

    let is_done = snapshot.is_done(total);
    let current_idx = snapshot.index();
    let current_idx_clamped = current_idx.min(total.saturating_sub(1));
    let question = controller.questions().get(current_idx_clamped).cloned();
    let current_answer = snapshot.current_answer().to_string();
    let error = snapshot.error().map(str::to_string);
    let is_last = snapshot.is_last(total);
    let progress = snapshot.progress(total);
    let answer_count = snapshot.answers().len();

    let back_controller = controller.clone();
    let back = click(move |cx| back_controller.back(cx));
    let next_controller = controller.clone();
    let next = click(move |cx| next_controller.next(cx));
    let restart_controller = controller.clone();
    let restart = click(move |cx| restart_controller.restart(cx));
    let cancel_controller = controller.clone();
    let cancel = click(move |cx| cancel_controller.cancel(cx));
    let input_controller = controller.clone();

    let secondary_button = css! {
        height: 30px; padding-left: 12px; padding-right: 12px;
        border-width: 1px; border-style: solid; border-color: var(--border);
        border-radius: var(--radius); background: var(--background);
        color: var(--foreground); cursor: pointer;
    };
    let primary_button = css! {
        height: 30px; padding-left: 12px; padding-right: 12px;
        border-width: 0px; border-radius: var(--radius);
        background: var(--primary); color: var(--primary-foreground); cursor: pointer;
    };

    let mut button_row = gpui::div()
        .flex()
        .flex_row()
        .gap(gpui::px(8.))
        .mt(gpui::px(4.))
        .child(
            vgui::view! {
                <button style={secondary_button.clone()} on:click={back}>{"Back"}</button>
            }
            .into_any_element(),
        )
        .child(
            vgui::view! {
                <button style={primary_button} on:click={next}>
                    {if is_last { "Finish" } else { "Next" }}
                </button>
            }
            .into_any_element(),
        );
    if has_cancel {
        button_row = button_row.child(
            vgui::view! {
                <button style={secondary_button.clone()} on:click={cancel}>{"Cancel"}</button>
            }
            .into_any_element(),
        );
    }

    let prompt = question
        .as_ref()
        .map(|q| q.prompt.clone())
        .unwrap_or_default();
    let mut question_body = gpui::div().flex().flex_col().gap(gpui::px(8.));
    if let Some(question) = question {
        if let Some(description) = question.description {
            question_body = question_body.child(
                vgui::view! {
                    <span style={css! { color: var(--muted-foreground); font-size: 12px; }}>
                        {description}
                    </span>
                }
                .into_any_element(),
            );
        }
        match question.kind {
            QuestionKind::Text { multiline } => {
                if multiline {
                    question_body = question_body.child(
                        vgui::view! {
                            <textarea
                                value={current_answer}
                                rows={4}
                                style={css! {
                                    min-height: 84px; padding: 8px;
                                    border-width: 1px; border-style: solid; border-color: var(--border);
                                    border-radius: var(--radius); background: var(--background);
                                    color: var(--foreground);
                                }}
                                on:input={input_cb(move |raw, cx| {
                                    input_controller.input(raw, cx);
                                })}
                            />
                        }
                        .into_any_element(),
                    );
                } else {
                    question_body = question_body.child(
                        vgui::view! {
                            <input
                                value={current_answer}
                                style={css! {
                                    height: 30px; padding-left: 8px; padding-right: 8px;
                                    border-width: 1px; border-style: solid; border-color: var(--border);
                                    border-radius: var(--radius); background: var(--background);
                                    color: var(--foreground);
                                }}
                                on:input={input_cb(move |raw, cx| {
                                    input_controller.input(raw, cx);
                                })}
                            />
                        }
                        .into_any_element(),
                    );
                }
            }
            QuestionKind::Choice { options } => {
                let mut choices = gpui::div().flex().flex_col().gap(gpui::px(6.));
                for option in options {
                    let selected = current_answer == option;
                    let controller = input_controller.clone();
                    let answer = option.clone();
                    choices = choices.child(
                        vgui::view! {
                            <button
                                role="radio"
                                aria:selected={selected}
                                style={if selected {
                                    css! {
                                        text-align: left; padding: 8px 10px;
                                        border-width: 1px; border-style: solid; border-color: var(--primary);
                                        border-radius: var(--radius); background: var(--primary);
                                        color: var(--primary-foreground); cursor: pointer;
                                    }
                                } else {
                                    css! {
                                        text-align: left; padding: 8px 10px;
                                        border-width: 1px; border-style: solid; border-color: var(--border);
                                        border-radius: var(--radius); background: var(--background);
                                        color: var(--foreground); cursor: pointer;
                                    }
                                }}
                                on:click={click(move |cx| controller.select_choice(&answer, cx))}
                            >{option}</button>
                        }
                        .into_any_element(),
                    );
                }
                question_body = question_body.child(choices);
            }
        }
    }

    if let Some(error) = error {
        question_body = question_body.child(
            vgui::view! {
                <span role="alert" style={css! { color: var(--destructive); font-size: 12px; }}>
                    {error}
                </span>
            }
            .into_any_element(),
        );
    }

    let form = vgui::view! {
        <div style={css! {
            display: flex; flex-direction: column; gap: 10px; padding: 12px;
            min-width: 260px;
        }}>
            <span style={css! { color: var(--muted-foreground); font-size: 12px; }}>
                {progress}
            </span>
            <label style={css! { color: var(--foreground); font-size: 14px; font-weight: 500; }}>
                {prompt}
            </label>
            {question_body}
            {button_row}
        </div>
    };
    let done_view = vgui::view! {
        <div style={css! {
            display: flex; flex-direction: column; gap: 8px; padding: 12px;
        }}>
            <span style={css! { color: var(--foreground); font-size: 14px; }}>
                {"All done"}
            </span>
            <span style={css! { color: var(--muted-foreground); font-size: 12px; }}>
                {format!("{} answers submitted", answer_count)}
            </span>
            <button style={secondary_button} on:click={restart}>{"Restart"}</button>
        </div>
    };
    vgui::show(is_done, done_view, form)
}
