//! Validation-aware form and field wrappers.

use std::rc::Rc;

use gpui::{App, Div};
use vgui::prelude::*;
use vgui_base::components::form::{
    form as base_form, form_field as base_form_field, form_reset_button as base_form_reset_button,
    form_submit_button as base_form_submit_button, FormFieldProps, FormFieldStyles, FormProps,
    FormResetProps, FormSubmitProps, ResetHandler, SubmitHandler,
};

pub use vgui_base::components::form::{
    email, max_len, min_len, pattern, required, reset_form_errors, use_form, validate_form,
    FormController, Validator,
};

/// Validates a field value and returns its error, if invalid.
pub type FieldValidator = Rc<dyn Fn(&str) -> Option<String>>;

/// A validation form. The latest submit callback is retained across renders.
pub fn form(on_submit: Rc<dyn Fn(&mut App)>, content: impl Fn() -> Div + 'static) -> Div {
    base_form(on_submit, content)
}

/// A validation form with a reset callback. Reset clears field errors and
/// then notifies the host to restore its controlled values.
pub fn form_with_options(
    on_submit: SubmitHandler,
    on_reset: Option<ResetHandler>,
    content: impl Fn() -> Div + 'static,
) -> Div {
    vgui_base::components::form::form_with_options(
        FormProps {
            on_submit,
            on_reset,
        },
        content,
    )
}

/// One labelled, validated field.
pub fn form_field(
    label: impl Into<String>,
    control: gpui::AnyElement,
    value: String,
    validate: FieldValidator,
) -> gpui::AnyElement {
    form_field_with_id(label, control, value, validate, None)
}

/// A form field with an optional stable host identity for dynamic rows.
pub fn form_field_with_id(
    label: impl Into<String>,
    control: gpui::AnyElement,
    value: String,
    validate: FieldValidator,
    _id: Option<String>,
) -> gpui::AnyElement {
    base_form_field(FormFieldProps {
        label: label.into(),
        control,
        value,
        validate,
        styles: FormFieldStyles {
            root: css! {
                display: flex;
                flex-direction: column;
                gap: 4px;
            },
            label: css! {
                font-size: 13px;
                font-weight: 500;
                color: var(--foreground);
            },
            error: css! {
                font-size: 12px;
                color: var(--destructive);
            },
        },
    })
}

/// A button that validates the enclosing form and submits when valid.
pub fn form_submit_button(label: impl Into<String>) -> gpui::AnyElement {
    base_form_submit_button(FormSubmitProps {
        label: label.into(),
        style: css! {
            background: var(--primary);
            color: var(--primary-foreground);
            border-radius: var(--radius);
            padding-left: 14px;
            padding-right: 14px;
            padding-top: 7px;
            padding-bottom: 7px;
            cursor: pointer;
            font-size: 13px;
            text-align: center;
            border-width: 0px;
        },
    })
}

/// A reset button that clears validation errors and invokes the form's reset
/// callback. Hosts remain responsible for resetting controlled values.
pub fn form_reset_button(label: impl Into<String>) -> gpui::AnyElement {
    base_form_reset_button(FormResetProps {
        label: label.into(),
        style: css! {
            background: var(--background);
            color: var(--foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
            padding-left: 14px;
            padding-right: 14px;
            padding-top: 7px;
            padding-bottom: 7px;
            cursor: pointer;
            font-size: 13px;
            text-align: center;
        },
    })
}
