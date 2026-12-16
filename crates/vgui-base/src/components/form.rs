//! Validation registry, form submission scope and built-in validators.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AnyElement, App, Div, InteractiveElement, IntoElement, ParentElement, Styled};
use vgui::{
    create_signal, form_scope, provide_context, use_context, Context, Css, ReadSignal, WriteSignal,
};

use super::button::{button, ButtonProps, ButtonStyles};

/// A field validator returning an error message, or `None` when valid.
pub type Validator = Rc<dyn Fn(&str) -> Option<String>>;

struct FieldEntry {
    validate: Rc<dyn Fn() -> Option<String>>,
    set_error: WriteSignal<Option<String>>,
}

/// Shared validation registry and submit action for one form.
///
/// Fields repopulate the registry on each render; submit evaluates the
/// current set.
#[derive(Clone)]
pub struct FormController {
    fields: Rc<RefCell<Vec<FieldEntry>>>,
    on_submit: Rc<dyn Fn(&mut App)>,
}

thread_local! {
    static ACTIVE_FORM: RefCell<Option<FormController>> = const { RefCell::new(None) };
}

impl FormController {
    fn new(on_submit: Rc<dyn Fn(&mut App)>) -> Self {
        Self {
            fields: Rc::new(RefCell::new(Vec::new())),
            on_submit,
        }
    }

    fn validate(&self, cx: &mut App) -> bool {
        let mut valid = true;
        for entry in self.fields.borrow().iter() {
            let error = (entry.validate)();
            if error.is_some() {
                valid = false;
            }
            entry.set_error.set(cx, error);
        }
        valid
    }

    fn submit(&self, cx: &mut App) {
        if self.validate(cx) {
            (self.on_submit)(cx);
        }
    }
}

static FORM_CONTROLLER: Context<FormController> = Context::new();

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

/// A validation form. `on_submit` runs only when every field is valid, when
/// submitted through [`form_submit_button`] or the Enter-key form scope.
pub fn form(on_submit: Rc<dyn Fn(&mut App)>, content: impl Fn() -> Div + 'static) -> Div {
    let controller = FormController::new(on_submit);
    ACTIVE_FORM.with(|active| *active.borrow_mut() = Some(controller.clone()));
    let key_controller = controller.clone();

    form_scope(
        Some(Box::new(move |cx: &mut App| {
            if key_controller.validate(cx) {
                (key_controller.on_submit)(cx);
            }
        })),
        None,
        move || {
            controller.fields.borrow_mut().clear();
            let _guard = provide_context(&FORM_CONTROLLER, controller.clone());
            content()
        },
    )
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
        controller.fields.borrow_mut().push(FieldEntry {
            validate: Rc::new(move || validate(&value)),
            set_error: set_error.clone(),
        });
    }
    let current: ReadSignal<Option<String>> = error;
    let message = current.get();

    vgui::view! {
        <div style={root}>
            <label style={label_style}>{label}</label>
            {control}
            {match message {
                Some(message) => vgui::view! {
                    <span style={error_style}>{message}</span>
                },
                None => vgui::view! { <span></span> },
            }}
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
