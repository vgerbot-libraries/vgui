//! Onboarding / questionnaire flow.
//!
//! A multi-step wizard: one question per page, Back / Next navigation, and a
//! Finish action on the last page. Answers are accumulated in a reactive
//! store and handed to `on_finish`. Next is disabled while the current
//! question's answer is empty (or fails an optional predicate).

use std::rc::Rc;

use gpui::App;
use vgui::prelude::*;
use vgui::{click, input_cb};
use vgui_base::components::questionnaire::QuestionnaireController;

pub use vgui_base::components::questionnaire::{Advance, Question, QuestionnaireState};

/// Render an interactive questionnaire.
///
/// `on_finish` receives the collected answers in question order.
pub fn questionnaire(
    questions: Vec<Question>,
    on_finish: Rc<dyn Fn(&Vec<String>, &mut App)>,
) -> gpui::AnyElement {
    let controller = QuestionnaireController::new(questions, on_finish);
    let snapshot = controller.snapshot();
    let total = controller.questions().len();

    let is_done = snapshot.is_done(total);
    let current_idx = snapshot.index();
    let current_idx_clamped = current_idx.min(total.saturating_sub(1));
    let question_prompt = controller
        .questions()
        .get(current_idx_clamped)
        .map(|question| question.prompt.clone());
    let current_answer = snapshot.current_answer().to_string();
    let is_last = snapshot.is_last(total);
    let progress = snapshot.progress(total);
    let prompt = question_prompt.unwrap_or_default();
    let answer_count = snapshot.answers().len();

    let back_controller = controller.clone();
    let back = click(move |cx| back_controller.back(cx));
    let next_controller = controller.clone();
    let next = click(move |cx| next_controller.next(cx));
    let input_controller = controller.clone();

    let form = vgui::view! {
        <div style={vgui::css!{
            display: flex; flex-direction: column; gap: 10px; padding: 12px;
            min-width: 260px;
        }}>
            <span style={vgui::css!{ color: var(--muted-foreground); font-size: 12px; }}>
                {progress}
            </span>
            <label style={vgui::css!{ color: var(--foreground); font-size: 14px; font-weight: 500; }}>
                {prompt}
            </label>
            <input
                value={current_answer}
                style={vgui::css!{
                    height: 30px; padding-left: 8px; padding-right: 8px;
                    border-width: 1px; border-style: solid; border-color: var(--border);
                    border-radius: var(--radius); background: var(--background);
                    color: var(--foreground);
                }}
                on:input={input_cb(move |raw, cx| {
                    input_controller.input(raw, cx);
                })}
            />
            <div style={vgui::css!{ display: flex; flex-direction: row; gap: 8px; margin-top: 4px; }}>
                <button
                    style={vgui::css!{
                        height: 30px; padding-left: 12px; padding-right: 12px;
                        border-width: 1px; border-style: solid; border-color: var(--border);
                        border-radius: var(--radius); background: var(--background);
                        color: var(--foreground);
                    }}
                    on:click={back}
                >{"Back"}</button>
                <button
                    style={vgui::css!{
                        height: 30px; padding-left: 12px; padding-right: 12px;
                        border-width: 0px; border-radius: var(--radius);
                        background: var(--primary); color: var(--primary-foreground);
                    }}
                    on:click={next}
                >{if is_last { "Finish" } else { "Next" }}</button>
            </div>
        </div>
    };
    let done_view = vgui::view! {
        <div style={vgui::css!{
            display: flex; flex-direction: column; gap: 8px; padding: 12px;
        }}>
            <span style={vgui::css!{ color: var(--foreground); font-size: 14px; }}>
                {"All done"}
            </span>
            <span style={vgui::css!{ color: var(--muted-foreground); font-size: 12px; }}>
                {format!("{} answers submitted", answer_count)}
            </span>
        </div>
    };
    vgui::show(is_done, done_view, form)
}
