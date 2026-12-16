//! Searchable free-text combo box behavior.
//!
//! The control owns the text and popup signals, case-insensitive option
//! filtering, edit and selection reporting, press dismissal, ids and row
//! structure. All dimensions, colors, typography, surface effects and option
//! highlight styling arrive through [`ComboboxStyles`].

use std::rc::Rc;

use gpui::{
    deferred, AnyElement, App, ClickEvent, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, StatefulInteractiveElement, Styled, Window,
};
use vgui::{create_signal, input_cb, next_auto_id, Css};

const MAX_MATCHES: usize = 8;

/// Publishes either free-form text or a picked option.
pub type ComboboxChangeHandler = Rc<dyn Fn(String, &mut App)>;
/// Builds an option row's default or highlighted presentation.
pub type ComboboxOptionStyle = Rc<dyn Fn(bool) -> Css>;

fn empty_css() -> Css {
    Css::new(|_| {})
}

/// Presentation slots for [`combobox`].
pub struct ComboboxStyles {
    /// Root geometry and any outer presentation.
    pub root: Css,
    /// The free-form text input.
    pub field: Css,
    /// The deferred suggestion surface.
    pub list: Css,
    /// Builds default (`false`) and highlighted (`true`) row styles.
    pub option: ComboboxOptionStyle,
}

impl Default for ComboboxStyles {
    fn default() -> Self {
        Self {
            root: empty_css(),
            field: empty_css(),
            list: empty_css(),
            option: Rc::new(|_| empty_css()),
        }
    }
}

/// Props for the headless [`combobox`].
pub struct ComboboxProps {
    pub options: Vec<String>,
    pub initial: String,
    pub placeholder: String,
    pub on_change: ComboboxChangeHandler,
    pub styles: ComboboxStyles,
}

/// Filter options by case-insensitive substring and retain at most eight.
fn filtered_options(options: &[String], query: &str) -> Vec<String> {
    let query = query.to_lowercase();
    options
        .iter()
        .filter(|option| option.to_lowercase().contains(&query))
        .take(MAX_MATCHES)
        .cloned()
        .collect()
}

/// Render a headless combo box.
///
/// Editing publishes every raw input value and opens the suggestion list.
/// Picking an option publishes that option, closes the list and replaces the
/// text. Pressing the root opens the list; pressing outside an open panel
/// closes it.
pub fn combobox(props: ComboboxProps) -> AnyElement {
    let ComboboxProps {
        options,
        initial,
        placeholder,
        on_change,
        styles,
    } = props;
    let ComboboxStyles {
        root: root_style,
        field: field_style,
        list: list_style,
        option: option_style,
    } = styles;

    let (text, set_text) = create_signal(initial);
    let (open, set_open) = create_signal(false);

    let current = text.get();
    let is_open = open.get();

    let mut root = gpui::div()
        .id(("combobox", next_auto_id()))
        .relative()
        .on_mouse_down(MouseButton::Left, {
            let set_open = set_open.clone();
            move |_: &MouseDownEvent, _w: &mut Window, cx: &mut App| {
                set_open.set(cx, true);
                cx.stop_propagation();
            }
        });
    root = root_style.apply(root);

    let edit_cb = {
        let set_text = set_text.clone();
        let set_open = set_open.clone();
        let on_change = on_change.clone();
        input_cb(move |raw, cx| {
            set_text.set(cx, raw.to_string());
            set_open.set(cx, true);
            on_change(raw.to_string(), cx);
        })
    };

    let field = vgui::view! {
        <input
            type="text"
            value={current.clone()}
            placeholder={placeholder}
            style={field_style}
            on:input={edit_cb}
        />
    };
    root = root.child(field);

    if is_open {
        let matches = filtered_options(&options, &current);

        if !matches.is_empty() {
            let dismiss = set_open.clone();
            let mut panel = gpui::div()
                .id(("combobox-panel", next_auto_id()))
                .absolute()
                .left_0()
                .right_0()
                .on_mouse_down_out(move |_: &MouseDownEvent, _w: &mut Window, cx: &mut App| {
                    dismiss.set(cx, false);
                    cx.stop_propagation();
                });
            panel = list_style.apply(panel);

            for option in matches {
                let set_text = set_text.clone();
                let set_open = set_open.clone();
                let on_change = on_change.clone();
                let picked = option.clone();
                let mut row = gpui::div()
                    .id(("combobox-option", next_auto_id()))
                    .w_full()
                    .on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                        set_text.set(cx, picked.clone());
                        set_open.set(cx, false);
                        on_change(picked.clone(), cx);
                    })
                    .child(option.clone());
                row = option_style(false).apply(row);
                row = row.hover({
                    let option_style = option_style.clone();
                    move |style| option_style(true).refine(style)
                });
                panel = panel.child(row);
            }
            root = root.child(deferred(panel));
        }
    }

    root.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::filtered_options;

    fn options(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    #[test]
    fn filters_by_case_insensitive_substring() {
        let options = options(&["Alpha", "Beta", "Gamma", "alphabet"]);
        assert_eq!(
            filtered_options(&options, "ALPHA"),
            vec!["Alpha".to_string(), "alphabet".to_string()]
        );
        assert_eq!(filtered_options(&options, "eta"), vec!["Beta".to_string()]);
    }

    #[test]
    fn empty_query_matches_from_the_start_and_limits_results() {
        let options: Vec<String> = (0..12).map(|index| format!("option{index}")).collect();
        let matches = filtered_options(&options, "");
        assert_eq!(matches.len(), 8);
        assert_eq!(matches.first().map(String::as_str), Some("option0"));
        assert_eq!(matches.last().map(String::as_str), Some("option7"));
    }

    #[test]
    fn unmatched_query_has_no_matches() {
        let options = options(&["Alpha", "Beta"]);
        assert!(filtered_options(&options, "delta").is_empty());
    }
}
