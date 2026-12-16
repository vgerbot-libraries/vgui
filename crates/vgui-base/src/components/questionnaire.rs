//! Questionnaire answers, validation, navigation and submission state.
//!
//! The controller owns the reactive answer buffer and current position. The
//! style layer supplies all prompts, progress text and controls.

use std::rc::Rc;

use gpui::App;
use vgui::{create_store, SetStore, Store};

/// Predicate validating one answer.
pub type AnswerValidator = Rc<dyn Fn(&str) -> bool>;
/// Called with all answers after the final question.
pub type FinishHandler = Rc<dyn Fn(&Vec<String>, &mut App)>;

/// One question in a questionnaire.
#[derive(Clone)]
pub struct Question {
    /// Short prompt shown above the input.
    pub prompt: String,
    /// Optional validity predicate over the current answer.
    pub accept: Option<AnswerValidator>,
}

impl Question {
    /// A question with a prompt; any non-empty answer is accepted.
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
            accept: None,
        }
    }

    /// Require the answer to satisfy `predicate`.
    pub fn accept_when(mut self, predicate: impl Fn(&str) -> bool + 'static) -> Self {
        self.accept = Some(Rc::new(predicate));
        self
    }

    /// Check an answer against the custom predicate or the non-empty default.
    pub fn valid(&self, answer: &str) -> bool {
        match &self.accept {
            Some(predicate) => predicate(answer),
            None => !answer.trim().is_empty(),
        }
    }
}

/// Result of requesting the next question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advance {
    /// The current answer failed validation; the position did not change.
    Blocked,
    /// The position advanced to the next question.
    Advanced,
    /// The last question was accepted and the questionnaire finished.
    Finished,
}

/// Plain questionnaire state, independent of rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionnaireState {
    answers: Vec<String>,
    index: usize,
    done: bool,
}

impl QuestionnaireState {
    /// Create an empty answer buffer with one slot per question.
    ///
    /// Empty questionnaires retain one blank answer slot, matching the
    /// renderer's stable input buffer.
    pub fn new(total: usize) -> Self {
        Self {
            answers: vec![String::new(); total.max(1)],
            index: 0,
            done: false,
        }
    }

    /// All answers in question order.
    pub fn answers(&self) -> &[String] {
        &self.answers
    }

    /// Current question index.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Whether submission has completed.
    pub fn is_finished(&self) -> bool {
        self.done
    }

    /// An empty questionnaire is immediately complete.
    pub fn is_done(&self, total: usize) -> bool {
        self.done || total == 0
    }

    /// Whether the current position is the final question.
    pub fn is_last(&self, total: usize) -> bool {
        total == 0 || self.index + 1 >= total
    }

    /// Progress label for the current position.
    pub fn progress(&self, total: usize) -> String {
        format!("Step {} / {}", self.index + 1, total.max(1))
    }

    /// Answer at `index`, if an answer slot exists.
    pub fn answer(&self, index: usize) -> Option<&str> {
        self.answers.get(index).map(String::as_str)
    }

    /// Answer at the current question, or an empty string when unavailable.
    pub fn current_answer(&self) -> &str {
        self.answer(self.index).unwrap_or_default()
    }

    /// Replace the current answer.
    pub fn set_current_answer(&mut self, answer: impl Into<String>) {
        if let Some(slot) = self.answers.get_mut(self.index) {
            *slot = answer.into();
        }
    }

    /// Move back one question without passing the first.
    pub fn back(&mut self) {
        if self.index > 0 {
            self.index -= 1;
        }
    }

    /// Validate and advance, or finish on the final question.
    pub fn next(&mut self, questions: &[Question]) -> Advance {
        let Some(question) = questions.get(self.index) else {
            return Advance::Blocked;
        };
        let Some(answer) = self.answers.get(self.index) else {
            return Advance::Blocked;
        };
        if !question.valid(answer) {
            return Advance::Blocked;
        }
        if self.index + 1 < questions.len() {
            self.index += 1;
            Advance::Advanced
        } else {
            self.done = true;
            Advance::Finished
        }
    }
}

/// Reactive questionnaire state and event handlers.
#[derive(Clone)]
pub struct QuestionnaireController {
    questions: Rc<Vec<Question>>,
    state: Store<QuestionnaireState>,
    set_state: SetStore<QuestionnaireState>,
    on_finish: FinishHandler,
}

impl QuestionnaireController {
    /// Create the reactive state in the current component scope.
    pub fn new(questions: Vec<Question>, on_finish: FinishHandler) -> Self {
        let (state, set_state) = create_store(QuestionnaireState::new(questions.len()));
        Self {
            questions: Rc::new(questions),
            state,
            set_state,
            on_finish,
        }
    }

    /// Questions in order.
    pub fn questions(&self) -> &[Question] {
        &self.questions
    }

    /// Clone the current state and track it while rendering.
    pub fn snapshot(&self) -> QuestionnaireState {
        self.state.get()
    }

    /// Handle Back.
    pub fn back(&self, cx: &mut App) {
        self.set_state.update(cx, QuestionnaireState::back);
    }

    /// Handle Next or Finish, invoking the completion callback only when the
    /// final answer is accepted.
    pub fn next(&self, cx: &mut App) {
        let mut submitted = None;
        self.set_state.update(cx, |state| {
            if state.next(&self.questions) == Advance::Finished {
                submitted = Some(state.answers.clone());
            }
        });
        if let Some(answers) = submitted {
            (self.on_finish)(&answers, cx);
        }
    }

    /// Handle input for the current question.
    pub fn input(&self, answer: &str, cx: &mut App) {
        self.set_state
            .update(cx, |state| state.set_current_answer(answer));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_validation_requires_non_blank_answers() {
        let question = Question::new("Prompt");
        assert!(!question.valid(""));
        assert!(!question.valid("   "));
        assert!(question.valid(" answer "));
    }

    #[test]
    fn custom_predicate_controls_acceptance() {
        let question = Question::new("Prompt").accept_when(|answer| answer == "yes");
        assert!(!question.valid(""));
        assert!(!question.valid("no"));
        assert!(question.valid("yes"));
    }

    #[test]
    fn navigation_blocks_invalid_answers_and_back_clamps() {
        let questions = vec![Question::new("A"), Question::new("B")];
        let mut state = QuestionnaireState::new(questions.len());

        assert_eq!(state.next(&questions), Advance::Blocked);
        assert_eq!(state.index(), 0);
        state.back();
        assert_eq!(state.index(), 0);

        state.set_current_answer("one");
        assert_eq!(state.next(&questions), Advance::Advanced);
        assert_eq!(state.index(), 1);
        state.back();
        assert_eq!(state.index(), 0);
    }

    #[test]
    fn finishing_preserves_answer_order_and_marks_done() {
        let questions = vec![
            Question::new("A").accept_when(|_| true),
            Question::new("B").accept_when(|_| true),
        ];
        let mut state = QuestionnaireState::new(questions.len());
        state.set_current_answer("first");
        assert_eq!(state.next(&questions), Advance::Advanced);
        state.set_current_answer("second");

        assert_eq!(state.next(&questions), Advance::Finished);
        assert!(state.is_finished());
        assert_eq!(state.answers(), ["first", "second"]);
    }

    #[test]
    fn empty_questionnaire_is_done_and_keeps_a_stable_answer_slot() {
        let state = QuestionnaireState::new(0);
        assert!(state.is_done(0));
        assert!(state.is_last(0));
        assert_eq!(state.answers().len(), 1);
        assert_eq!(state.progress(0), "Step 1 / 1");
    }
}
