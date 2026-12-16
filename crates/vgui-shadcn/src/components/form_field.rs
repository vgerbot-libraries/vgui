//! Validation-aware form and field wrappers.
//!
//! [`form`] creates a [`FormController`], provides it to descendants through
//! context during construction, and exposes [`form_submit_button`] which runs
//! every registered validator and only then invokes the submit callback.
//! [`form_field`] registers a validator against the controller and shows
//! inline error text. [`validate_form`] imperatively validates the active
//! form. Built-in validators ([`required`], [`min_len`], [`max_len`],
//! [`email`], [`pattern`]) cover the common cases.

use std::rc::Rc;

use gpui::{App, Div};
use vgui::prelude::*;
use vgui_base::components::form::{
    form as base_form, form_field as base_form_field,
    form_submit_button as base_form_submit_button, FormFieldProps, FormFieldStyles,
    FormSubmitProps,
};

pub use vgui_base::components::form::{
    email, max_len, min_len, pattern, required, validate_form, FormController, Validator,
};

/// A validation form. `on_submit` runs only when every field is valid, when
/// the form is submitted via [`form_submit_button`] (or the Enter key on a
/// single-line input). Build the [`form_field`]s and a submit button inside
/// `content`.
pub fn form(on_submit: Rc<dyn Fn(&mut App)>, content: impl Fn() -> Div + 'static) -> Div {
    base_form(on_submit, content)
}

/// One labelled, validated field. `control` is the input element; `value` is
/// the current text the validator inspects. Shows inline error text below.
pub fn form_field(
    label: impl Into<String>,
    control: gpui::AnyElement,
    value: String,
    validate: Rc<dyn Fn(&str) -> Option<String>>,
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

/// A button that validates the enclosing [`form`] and submits when valid.
/// Must be constructed inside `form`'s content (it snapshots the controller
/// through context).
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
