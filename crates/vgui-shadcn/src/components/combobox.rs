//! Searchable free-text combo box.
//!
//! A text field with a drop-down list that filters its options as the user
//! types. Unlike a strict `select`, the value is free-form: the user may pick
//! a filtered option (which fills the box) or type an arbitrary value. Both
//! publish through `on_change`.

use std::rc::Rc;

use gpui::{AnyElement, Refineable, StyleRefinement, Styled};
use vgui::{css, Css};
use vgui_base::components::combobox::{
    combobox as base_combobox, ComboboxChangeHandler, ComboboxProps as BaseComboboxProps,
    ComboboxStyles,
};
use vgui_base::state_style::chain;

/// Controlled-ish combo box.
///
/// - `options` — selectable suggestions.
/// - `initial` — starting text (may be empty or a non-option value).
/// - `placeholder` — hint shown while empty.
/// - `on_change(text, cx)` — fired on every edit and on option pick.
pub fn combobox(
    options: Vec<String>,
    initial: impl Into<String>,
    placeholder: impl Into<String>,
    on_change: ComboboxChangeHandler,
) -> AnyElement {
    let option = Rc::new(|highlighted: bool| {
        let layout = css! {
            padding: 4px 12px;
            cursor: pointer;
            font-size: 13px;
        };
        if highlighted {
            chain([
                layout,
                css! {
                    background: var(--accent);
                    color: var(--accent-foreground);
                },
            ])
        } else {
            layout
        }
    });

    let styles = ComboboxStyles {
        root: css! {
            width: 240px;
        },
        field: css! {
            width: 100%;
            height: 36px;
            padding: 4px 12px;
            background: var(--background);
            color: var(--foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--input);
            border-radius: var(--radius);
        },
        list: chain([
            css! {
                top: 40px;
                padding-top: 4px;
                padding-bottom: 4px;
                background: var(--popover);
                color: var(--popover-foreground);
                border-width: 1px;
                border-style: solid;
                border-color: var(--border);
                border-radius: var(--radius);
            },
            dynamic(|| StyleRefinement::default().shadow_md()),
        ]),
        option,
    };

    base_combobox(BaseComboboxProps {
        options,
        initial: initial.into(),
        placeholder: placeholder.into(),
        on_change,
        styles,
    })
}

fn dynamic(build: impl Fn() -> StyleRefinement + 'static) -> Css {
    Css::new(move |target| {
        let refinement = build();
        target.refine(&refinement);
    })
}
