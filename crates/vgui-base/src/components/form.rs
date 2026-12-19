//! Validation registry, form submission scope and built-in validators.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{AnyElement, App, Div, InteractiveElement, IntoElement, ParentElement, Styled};
use vgui::{
    create_signal, create_store, form_scope, provide_context, use_context, Context, Css,
    ReadSignal, WriteSignal,
};

use super::button::{button, ButtonProps, ButtonStyles};

/// A field validator returning an error message, or `None` when valid.
pub type Validator = Rc<dyn Fn(&str) -> Option<String>>;
/// Called after a successful validation.
pub type SubmitHandler = Rc<dyn Fn(&mut App)>;
/// Called when the form requests a reset, before field errors are cleared.
pub type ResetHandler = Rc<dyn Fn(&mut App)>;

struct FieldEntry {
    validate: Rc<dyn Fn() -> Option<String>>,
    set_error: WriteSignal<Option<String>>,
}

struct FormRuntime {
    fields: Vec<FieldEntry>,
    on_submit: SubmitHandler,
    on_reset: Option<ResetHandler>,
}

/// Shared validation registry and submit action for one form.
///
/// Fields repopulate the registry on each render; submit evaluates the
/// current set. The latest callbacks are replaced on every render, so a form
/// constructed by an outer render never retains stale controlled values.
#[derive(Clone)]
pub struct FormController {
    runtime: Rc<RefCell<FormRuntime>>,
    rendering: Rc<Cell<bool>>,
}

thread_local! {
    static ACTIVE_FORM: RefCell<Option<FormController>> = const { RefCell::new(None) };
}

impl FormController {
    /// Create a controller. This is public for hosts that own a form outside
    /// the render function; the usual entry point is [`form`].
    pub fn new(on_submit: SubmitHandler) -> Self {
        Self {
            runtime: Rc::new(RefCell::new(FormRuntime {
                fields: Vec::new(),
                on_submit,
                on_reset: None,
            })),
            rendering: Rc::new(Cell::new(false)),
        }
    }

    /// Replace the submit callback used by subsequent submissions.
    pub fn set_on_submit(&self, on_submit: SubmitHandler) {
        self.runtime.borrow_mut().on_submit = on_submit;
    }

    /// Replace the reset callback.
    pub fn set_on_reset(&self, on_reset: Option<ResetHandler>) {
        self.runtime.borrow_mut().on_reset = on_reset;
    }

    /// Validate all currently registered fields and publish their errors.
    pub fn validate(&self, cx: &mut App) -> bool {
        let entries = self.runtime.borrow().fields.len();
        let mut valid = true;
        for index in 0..entries {
            // Validators are plain synchronous functions. Release the registry
            // borrow while invoking one so a validator can safely use the
            // controller or update application state.
            let entry = {
                let runtime = self.runtime.borrow();
                let Some(entry) = runtime.fields.get(index) else {
                    continue;
                };
                (entry.validate.clone(), entry.set_error.clone())
            };
            let error = (entry.0)();
            if error.is_some() {
                valid = false;
            }
            entry.1.set(cx, error);
        }
        valid
    }

    /// Clear all visible field errors without running validators.
    pub fn reset_errors(&self, cx: &mut App) {
        let entries: Vec<_> = self
            .runtime
            .borrow()
            .fields
            .iter()
            .map(|entry| entry.set_error.clone())
            .collect();
        for set_error in entries {
            set_error.set(cx, None);
        }
    }

    /// Validate and, when valid, invoke the latest submit callback.
    pub fn submit(&self, cx: &mut App) {
        if self.validate(cx) {
            let handler = self.runtime.borrow().on_submit.clone();
            handler(cx);
        }
    }

    /// Clear errors and notify the host to reset its controlled values.
    pub fn reset(&self, cx: &mut App) {
        self.reset_errors(cx);
        let handler = self.runtime.borrow().on_reset.clone();
        if let Some(handler) = handler {
            handler(cx);
        }
    }

    fn begin_render(&self) {
        assert!(
            !self.rendering.replace(true),
            "a FormController cannot render recursively"
        );
        self.runtime.borrow_mut().fields.clear();
    }

    fn end_render(&self) {
        self.rendering.set(false);
    }

    fn register(&self, entry: FieldEntry) {
        self.runtime.borrow_mut().fields.push(entry);
    }
}

static FORM_CONTROLLER: Context<FormController> = Context::new();

/// Return the nearest form controller while its content is being constructed.
pub fn use_form() -> Option<FormController> {
    use_context(&FORM_CONTROLLER)
}

/// Imperatively validate the active form. Returns `true` when all fields pass
/// and pushes error messages into any that fail.
pub fn validate_form(cx: &mut App) -> bool {
    ACTIVE_FORM.with(|active| {
        active
            .borrow()
            .as_ref()
            .map(|controller| controller.validate(cx))
            .unwrap_or(true)
    })
}

/// Clear errors on the active form.
pub fn reset_form_errors(cx: &mut App) {
    if let Some(controller) = use_form() {
        controller.reset_errors(cx);
    } else {
        ACTIVE_FORM.with(|active| {
            if let Some(controller) = active.borrow().as_ref() {
                controller.reset_errors(cx);
            }
        });
    }
}

fn with_active_form<R>(controller: &FormController, f: impl FnOnce() -> R) -> R {
    let previous = ACTIVE_FORM.with(|active| active.borrow_mut().replace(controller.clone()));
    let result = f();
    let restored = previous.or_else(|| Some(controller.clone()));
    ACTIVE_FORM.with(|active| *active.borrow_mut() = restored);
    result
}

/// Props for [`form_with_options`].
#[derive(Clone)]
pub struct FormProps {
    /// Latest successful-submit callback.
    pub on_submit: SubmitHandler,
    /// Optional reset callback. The component always clears its own errors
    /// before invoking it; controlled values remain owned by the host.
    pub on_reset: Option<ResetHandler>,
}

/// A validation form. `on_submit` runs only when every field is valid, when
/// submitted through [`form_submit_button`] or the Enter-key form scope.
pub fn form(on_submit: Rc<dyn Fn(&mut App)>, content: impl Fn() -> Div + 'static) -> Div {
    form_with_options(
        FormProps {
            on_submit,
            on_reset: None,
        },
        content,
    )
}

/// Render a form with an explicit reset callback.
///
/// The controller is created once in the current render scope and retains its
/// field signal writers across renders. Nested forms restore the outer active
/// controller after their content has been constructed.
pub fn form_with_options(props: FormProps, content: impl Fn() -> Div + 'static) -> Div {
    let (controller_store, _) = create_store(FormController::new(props.on_submit.clone()));
    let controller = controller_store.get();
    controller.set_on_submit(props.on_submit);
    controller.set_on_reset(props.on_reset);

    let submit_controller = controller.clone();
    let reset_controller = controller.clone();
    let content_controller = controller.clone();
    controller.begin_render();
    let result = with_active_form(&controller, || {
        form_scope(
            Some(Box::new(move |cx| submit_controller.submit(cx))),
            Some(Box::new(move |cx| reset_controller.reset(cx))),
            move || {
                let _guard = provide_context(&FORM_CONTROLLER, content_controller.clone());
                content()
            },
        )
    });
    controller.end_render();
    result
}

/// Visual slots for a validated field.
pub struct FormFieldStyles {
    pub root: Css,
    pub label: Css,
    pub error: Css,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for FormFieldStyles {
    fn default() -> Self {
        Self {
            root: empty_css(),
            label: empty_css(),
            error: empty_css(),
        }
    }
}

/// Props for [`form_field`].
pub struct FormFieldProps {
    pub label: String,
    pub control: AnyElement,
    pub value: String,
    pub validate: Validator,
    pub styles: FormFieldStyles,
}

/// Register one field and render its label, control and validation message.
pub fn form_field(props: FormFieldProps) -> AnyElement {
    let FormFieldProps {
        label,
        control,
        value,
        validate,
        styles,
    } = props;
    let FormFieldStyles {
        root,
        label: label_style,
        error: error_style,
    } = styles;
    let (error, set_error) = create_signal(Option::<String>::None);
    if let Some(controller) = use_context(&FORM_CONTROLLER) {
        // Re-registered on every render with the field's latest value.
        controller.register(FieldEntry {
            validate: Rc::new(move || validate(&value)),
            set_error: set_error.clone(),
        });
    }
    let current: ReadSignal<Option<String>> = error;
    let message = current.get();
    let validation = match message {
        Some(message) => vgui::view! {
            <span style={error_style} role="alert">{message}</span>
        }
        .into_any_element(),
        None => vgui::view! { <span></span> }.into_any_element(),
    };

    vgui::view! {
        <div style={root}>
            <label style={label_style}>{label}</label>
            {control}
            {validation}
        </div>
    }
    .into_any_element()
}

/// Props for [`form_submit_button`].
pub struct FormSubmitProps {
    pub label: String,
    pub style: Css,
}

/// Render a button that validates the enclosing form before submitting it.
pub fn form_submit_button(props: FormSubmitProps) -> AnyElement {
    let FormSubmitProps { label, style } = props;
    let controller = use_context(&FORM_CONTROLLER);
    button(ButtonProps {
        disabled: false,
        accessibility_label: None,
        selected: false,
        styles: ButtonStyles {
            base: style,
            ..ButtonStyles::default()
        },
        on_click: Some(Box::new(move |cx| {
            if let Some(controller) = controller.clone() {
                controller.submit(cx);
            }
        })),
        children: vec![gpui::SharedString::from(label).into_any_element()],
    })
}

/// Props for [`form_reset_button`].
pub struct FormResetProps {
    pub label: String,
    pub style: Css,
}

/// Render a button that clears errors and invokes the form reset callback.
pub fn form_reset_button(props: FormResetProps) -> AnyElement {
    let FormResetProps { label, style } = props;
    let controller = use_context(&FORM_CONTROLLER);
    button(ButtonProps {
        disabled: false,
        accessibility_label: None,
        selected: false,
        styles: ButtonStyles {
            base: style,
            ..ButtonStyles::default()
        },
        on_click: Some(Box::new(move |cx| {
            if let Some(controller) = controller.clone() {
                controller.reset(cx);
            }
        })),
        children: vec![gpui::SharedString::from(label).into_any_element()],
    })
}

/// Error when the trimmed value is empty.
pub fn required(message: impl Into<String>) -> Validator {
    let message = message.into();
    Rc::new(move |v: &str| {
        if v.trim().is_empty() {
            Some(message.clone())
        } else {
            None
        }
    })
}

/// Error when shorter than `n` characters.
pub fn min_len(n: usize, message: impl Into<String>) -> Validator {
    let message = message.into();
    Rc::new(move |v: &str| {
        if v.chars().count() < n {
            Some(message.clone())
        } else {
            None
        }
    })
}

/// Error when longer than `n` characters.
pub fn max_len(n: usize, message: impl Into<String>) -> Validator {
    let message = message.into();
    Rc::new(move |v: &str| {
        if v.chars().count() > n {
            Some(message.clone())
        } else {
            None
        }
    })
}

/// Error when the value is not a simple email shape.
pub fn email(message: impl Into<String>) -> Validator {
    let message = message.into();
    Rc::new(move |v: &str| {
        let valid = {
            let mut parts = v.split('@');
            match (parts.next(), parts.next(), parts.next()) {
                (Some(user), Some(domain), None) => {
                    !user.is_empty() && domain.contains('.') && !domain.starts_with('.')
                }
                _ => false,
            }
        };
        if valid {
            None
        } else {
            Some(message.clone())
        }
    })
}

/// Error when the predicate rejects the value.
pub fn pattern(matches: Rc<dyn Fn(&str) -> bool>, message: impl Into<String>) -> Validator {
    let message = message.into();
    Rc::new(move |v: &str| {
        if matches(v) {
            None
        } else {
            Some(message.clone())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{email, max_len, min_len, pattern, required};
    use std::rc::Rc;

    #[test]
    fn required_uses_trimmed_emptiness() {
        let validator = required("required");
        assert_eq!(validator("  "), Some("required".to_string()));
        assert_eq!(validator(" ok "), None);
    }

    #[test]
    fn length_validators_count_characters() {
        let min = min_len(2, "short");
        let max = max_len(3, "long");
        assert_eq!(min("é"), Some("short".to_string()));
        assert_eq!(min("éé"), None);
        assert_eq!(max("éééé"), Some("long".to_string()));
        assert_eq!(max("ééé"), None);
    }

    #[test]
    fn email_requires_one_at_and_a_dotted_domain() {
        let validator = email("email");
        assert_eq!(validator("ada@example.com"), None);
        assert_eq!(validator("ada@localhost"), Some("email".to_string()));
        assert_eq!(validator("@example.com"), Some("email".to_string()));
        assert_eq!(validator("a@b@c.com"), Some("email".to_string()));
    }

    #[test]
    fn pattern_uses_the_supplied_predicate() {
        let validator = pattern(Rc::new(|v| v == "ok"), "pattern");
        assert_eq!(validator("ok"), None);
        assert_eq!(validator("no"), Some("pattern".to_string()));
    }
}
