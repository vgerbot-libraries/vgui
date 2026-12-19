//! Questionnaire answers, validation, navigation and submission state.
//!
//! The controller owns the reactive answer buffer and current position. The
//! style layer supplies all prompts, progress text and controls.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::App;
use vgui::{create_store, SetStore, Store};

/// Predicate validating one answer.
pub type AnswerValidator = Rc<dyn Fn(&str) -> bool>;
/// Called with all answers after the final question, at most once per run.
pub type FinishHandler = Rc<dyn Fn(&Vec<String>, &mut App)>;
/// Called when the host cancels the questionnaire.
pub type CancelHandler = Rc<dyn Fn(&mut App)>;

/// Editor kind for a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionKind {
    /// A single-line or multi-line text answer.
    Text { multiline: bool },
    /// A single choice whose option label is stored as the answer.
    Choice { options: Vec<String> },
}

impl Default for QuestionKind {
    fn default() -> Self {
        Self::Text { multiline: false }
    }
}

/// One question in a questionnaire.
#[derive(Clone)]
pub struct Question {
    /// Short prompt shown above the input.
    pub prompt: String,
    /// Longer explanatory text shown below the prompt.
    pub description: Option<String>,
    /// Whether a blank answer blocks progression. Defaults to `true`.
    pub required: bool,
    /// Error displayed when validation blocks progression.
    pub invalid_message: Option<String>,
    /// Optional validity predicate over the current answer.
    pub accept: Option<AnswerValidator>,
    /// Control used to collect the answer.
    pub kind: QuestionKind,
}

impl Question {
    /// A required text question; any non-empty answer is accepted.
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
            description: None,
            required: true,
            invalid_message: None,
            accept: None,
            kind: QuestionKind::Text { multiline: false },
        }
    }

    /// A single-choice question.
    pub fn choice(prompt: impl Into<String>, options: Vec<String>) -> Self {
        Self {
            kind: QuestionKind::Choice { options },
            ..Self::new(prompt)
        }
    }

    /// Attach explanatory text.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set whether a blank answer may advance.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Allow a blank answer.
    pub fn optional(self) -> Self {
        self.required(false)
    }

    /// Set the visible validation error.
    pub fn invalid_message(mut self, message: impl Into<String>) -> Self {
        self.invalid_message = Some(message.into());
        self
    }

    /// Select a single-line or multi-line text editor.
    pub fn multiline(mut self, multiline: bool) -> Self {
        if let QuestionKind::Text { multiline: current } = &mut self.kind {
            *current = multiline;
        }
        self
    }

    /// Require the answer to satisfy `predicate`.
    pub fn accept_when(mut self, predicate: impl Fn(&str) -> bool + 'static) -> Self {
        self.accept = Some(Rc::new(predicate));
        self
    }

    /// Return the validation error for an answer, or `None` when valid.
    pub fn error(&self, answer: &str) -> Option<String> {
        let blank = answer.trim().is_empty();
        if blank && !self.required {
            return None;
        }
        let valid = match &self.accept {
            Some(predicate) => predicate(answer),
            None => !blank,
        };
        if valid {
            None
        } else {
            Some(
                self.invalid_message
                    .clone()
                    .unwrap_or_else(|| "Please provide a valid answer.".to_string()),
            )
        }
    }

    /// Check an answer against the configured requirements.
    pub fn valid(&self, answer: &str) -> bool {
        self.error(answer).is_none()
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
    error: Option<String>,
}

impl QuestionnaireState {
    /// Create an empty answer buffer with one slot per question.
    ///
    /// Empty questionnaires retain one blank answer slot, matching the
    /// renderer's stable input buffer.
    pub fn new(total: usize) -> Self {
        Self::with_answers(total, Vec::new())
    }

    /// Create state with initial answers. Missing entries become blank and
    /// extra entries are ignored.
    pub fn with_answers(total: usize, initial: Vec<String>) -> Self {
        let mut answers = vec![String::new(); total.max(1)];
        for (slot, value) in answers.iter_mut().zip(initial) {
            *slot = value;
        }
        Self {
            answers,
            index: 0,
            done: false,
            error: None,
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

    /// Visible validation error for the current question.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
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

    /// Replace the current answer and clear its visible validation error.
    pub fn set_current_answer(&mut self, answer: impl Into<String>) {
        if let Some(slot) = self.answers.get_mut(self.index) {
            *slot = answer.into();
            self.error = None;
        }
    }

    /// Move back one question without passing the first. Answers are kept.
    pub fn back(&mut self) {
        if self.index > 0 {
            self.index -= 1;
            self.error = None;
        }
    }

    /// Restart at the first question with the supplied answers.
    pub fn restart(&mut self, initial: &[String]) {
        self.index = 0;
        self.done = false;
        self.error = None;
        for (index, slot) in self.answers.iter_mut().enumerate() {
            *slot = initial.get(index).cloned().unwrap_or_default();
        }
    }

    /// Clear the current validation error.
    pub fn clear_error(&mut self) {
        self.error = None;
    }

    /// Validate and advance, or finish on the final question. Once finished,
    /// further calls never produce another finish transition.
    pub fn next(&mut self, questions: &[Question]) -> Advance {
        if self.done {
            return Advance::Blocked;
        }
        let Some(question) = questions.get(self.index) else {
            return Advance::Blocked;
        };
        let Some(answer) = self.answers.get(self.index) else {
            return Advance::Blocked;
        };
        if let Some(error) = question.error(answer) {
            self.error = Some(error);
            return Advance::Blocked;
        }
        self.error = None;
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
    initial: Rc<Vec<String>>,
    state: Store<QuestionnaireState>,
    set_state: SetStore<QuestionnaireState>,
    on_finish: FinishHandler,
    on_cancel: Rc<RefCell<Option<CancelHandler>>>,
}

impl QuestionnaireController {
    /// Create the reactive state in the current component scope.
    pub fn new(questions: Vec<Question>, on_finish: FinishHandler) -> Self {
        Self::with_initial(questions, Vec::<String>::new(), on_finish)
    }

    /// Create the state with initial answers in question order.
    pub fn with_initial<I, S>(
        questions: Vec<Question>,
        initial: I,
        on_finish: FinishHandler,
    ) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let initial: Vec<String> = initial.into_iter().map(Into::into).collect();
        let (state, set_state) = create_store(QuestionnaireState::with_answers(
            questions.len(),
            initial.clone(),
        ));
        Self {
            questions: Rc::new(questions),
            initial: Rc::new(initial),
            state,
            set_state,
            on_finish,
            on_cancel: Rc::new(RefCell::new(None)),
        }
    }

    /// Install the callback used by [`Self::cancel`].
    pub fn set_on_cancel(&self, on_cancel: Option<CancelHandler>) {
        *self.on_cancel.borrow_mut() = on_cancel;
    }

    /// Questions in order.
    pub fn questions(&self) -> &[Question] {
        &self.questions
    }

    /// Clone the current state and track it while rendering.
    pub fn snapshot(&self) -> QuestionnaireState {
        self.state.get()
    }

    /// Handle Back, preserving every answer.
    pub fn back(&self, cx: &mut App) {
        self.set_state.update(cx, QuestionnaireState::back);
    }

    /// Handle Next or Finish, invoking the completion callback only on the
    /// transition into the finished state.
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

    /// Handle input for the current question and clear its error.
    pub fn input(&self, answer: &str, cx: &mut App) {
        self.set_state
            .update(cx, |state| state.set_current_answer(answer));
    }

    /// Select a choice option by its label.
    pub fn select_choice(&self, option: &str, cx: &mut App) {
        self.input(option, cx);
    }

    /// Restart from the initial answers.
    pub fn restart(&self, cx: &mut App) {
        let initial = self.initial.clone();
        self.set_state.update(cx, |state| state.restart(&initial));
    }

    /// Invoke the host cancellation callback without changing answers.
    pub fn cancel(&self, cx: &mut App) {
        if let Some(handler) = self.on_cancel.borrow().clone() {
            handler(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_questions_reject_blank_answers() {
        let question = Question::new("Prompt");
        assert!(!question.valid(""));
        assert!(!question.valid("   "));
        assert!(question.valid(" answer "));
    }

    #[test]
    fn optional_blank_answers_advance_but_custom_invalid_text_does_not() {
        let question = Question::new("Prompt").optional();
        assert!(question.valid(""));
        let checked = Question::new("Prompt")
            .optional()
            .accept_when(|answer| answer == "yes")
            .invalid_message("Say yes");
        assert!(!checked.valid("no"));
        assert_eq!(checked.error("no").as_deref(), Some("Say yes"));
        assert!(checked.valid(""));
    }

    #[test]
    fn custom_predicate_controls_acceptance() {
        let question = Question::new("Prompt").accept_when(|answer| answer == "yes");
        assert!(!question.valid(""));
        assert!(!question.valid("no"));
        assert!(question.valid("yes"));
    }

    #[test]
    fn navigation_blocks_invalid_answers_and_back_preserves_answers() {
        let questions = vec![Question::new("A"), Question::new("B")];
        let mut state = QuestionnaireState::new(questions.len());

        assert_eq!(state.next(&questions), Advance::Blocked);
        assert_eq!(state.error(), Some("Please provide a valid answer."));
        assert_eq!(state.index(), 0);
        state.back();
        assert_eq!(state.index(), 0);

        state.set_current_answer("one");
        assert_eq!(state.error(), None);
        assert_eq!(state.next(&questions), Advance::Advanced);
        assert_eq!(state.index(), 1);
        state.back();
        assert_eq!(state.index(), 0);
        assert_eq!(state.current_answer(), "one");
    }

    #[test]
    fn finishing_preserves_answer_order_and_is_idempotent() {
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
        assert_eq!(state.next(&questions), Advance::Blocked);
        assert_eq!(state.answers(), ["first", "second"]);
    }

    #[test]
    fn initial_answers_and_restart_restore_the_same_run() {
        let mut state = QuestionnaireState::with_answers(2, vec!["a".into(), "b".into()]);
        assert_eq!(state.current_answer(), "a");
        state.next(&[Question::new("A"), Question::new("B")]);
        assert_eq!(state.index(), 1);
        state.restart(&["a".into(), "b".into()]);
        assert_eq!(state.index(), 0);
        assert!(!state.is_finished());
        assert_eq!(state.answers(), ["a", "b"]);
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
