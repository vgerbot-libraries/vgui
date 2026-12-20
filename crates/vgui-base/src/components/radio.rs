//! Controlled radio buttons and a single-stop radio group.

use std::rc::Rc;

use gpui::{
    accesskit::{Orientation, Role, Toggled},
    AnyElement, App, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, SharedString,
    StatefulInteractiveElement, Window,
};
use vgui::{click, next_auto_id, Css, NodeRef};

use crate::state_style::StateStyles;

/// Requests selection of a radio. Activating an enabled radio sends `true`.
pub type RadioChangeHandler = Box<dyn Fn(bool, &mut App) + 'static>;
/// Called with the newly selected radio-group value.
pub type RadioGroupChangeHandler = Box<dyn Fn(String, &mut App) + 'static>;

/// Presentation slots for [`radio`] and each group option.
pub struct RadioStyles {
    pub root: StateStyles,
    /// The empty dot rendered before the radio children.
    pub dot: Css,
}

/// Props for a standalone controlled radio.
pub struct RadioProps {
    pub checked: bool,
    pub disabled: bool,
    pub accessibility_label: Option<SharedString>,
    pub styles: RadioStyles,
    pub on_change: Option<RadioChangeHandler>,
    pub children: Vec<AnyElement>,
}

#[doc(hidden)]
pub type RadioIndicatorRenderer = Rc<dyn Fn(bool) -> AnyElement>;

fn radio_root(
    checked: bool,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    styles: RadioStyles,
    children: Vec<AnyElement>,
    indicator_renderer: Option<RadioIndicatorRenderer>,
) -> gpui::Stateful<gpui::Div> {
    let root_styles = styles.root.resolve_for(checked, disabled);
    let mut indicator = gpui::div().id(("vgui-base-radio-dot", next_auto_id()));
    if let Some(render) = indicator_renderer {
        indicator = indicator.child(render(checked));
    }
    let dot = styles.dot.apply(indicator);
    let mut root = gpui::div()
        .id(("vgui-base-radio", next_auto_id()))
        .role(Role::RadioButton)
        .aria_toggled(Toggled::from(checked))
        .aria_selected(checked)
        .tab_index(0)
        .child(dot)
        .children(children);
    if let Some(label) = accessibility_label {
        root = root.aria_label(label);
    }
    if disabled {
        root = root.tab_stop(false);
    }
    root_styles.apply(root)
}

fn block_disabled_mouse_down(element: gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> {
    element.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
        cx.stop_propagation();
    })
}

/// Render a standalone controlled radio button.
pub fn radio(props: RadioProps) -> AnyElement {
    radio_with_indicator(props, None)
}

#[doc(hidden)]
pub fn radio_with_indicator(
    props: RadioProps,
    indicator_renderer: Option<RadioIndicatorRenderer>,
) -> AnyElement {
    let RadioProps {
        checked,
        disabled,
        accessibility_label,
        styles,
        on_change,
        children,
    } = props;
    let root = radio_root(
        checked,
        disabled,
        accessibility_label,
        styles,
        children,
        indicator_renderer,
    );

    if disabled {
        block_disabled_mouse_down(root).into_any_element()
    } else if let Some(on_change) = on_change {
        root.on_click(click(move |cx| on_change(true, cx)))
            .into_any_element()
    } else {
        root.into_any_element()
    }
}

/// One option in a [`radio_group`].
pub struct RadioGroupOption {
    pub value: String,
    pub label: AnyElement,
    pub disabled: bool,
}

/// Presentation for a radio group and freshly-built option styles.
pub struct RadioGroupStyles {
    pub root: Css,
    pub option: Rc<dyn Fn() -> RadioStyles>,
}

/// Props for [`radio_group`].
pub struct RadioGroupProps {
    pub value: Option<String>,
    pub options: Vec<RadioGroupOption>,
    pub disabled: bool,
    pub orientation: Orientation,
    pub accessibility_label: Option<SharedString>,
    pub styles: RadioGroupStyles,
    pub on_change: RadioGroupChangeHandler,
}

fn find_next_enabled(
    options: &[(String, bool)],
    current: Option<usize>,
    forward: bool,
) -> Option<usize> {
    if options.is_empty() {
        return None;
    }
    let start = current.unwrap_or(if forward { options.len() - 1 } else { 0 });
    for offset in 1..=options.len() {
        let index = if forward {
            (start + offset) % options.len()
        } else {
            (start + options.len() - offset % options.len()) % options.len()
        };
        if !options[index].1 {
            return Some(index);
        }
    }
    None
}

fn find_first_enabled(options: &[(String, bool)]) -> Option<usize> {
    options.iter().position(|(_, disabled)| !disabled)
}

fn find_last_enabled(options: &[(String, bool)]) -> Option<usize> {
    options.iter().rposition(|(_, disabled)| !disabled)
}

/// Render a radio group with one keyboard stop and arrow-key selection.
pub fn radio_group(props: RadioGroupProps) -> AnyElement {
    radio_group_with_indicator(props, None)
}

#[doc(hidden)]
pub fn radio_group_with_indicator(
    props: RadioGroupProps,
    indicator_renderer: Option<RadioIndicatorRenderer>,
) -> AnyElement {
    let RadioGroupProps {
        value,
        options,
        disabled,
        orientation,
        accessibility_label,
        styles,
        on_change,
    } = props;
    let RadioGroupStyles {
        root: root_style,
        option: option_styles,
    } = styles;

    let metadata: Vec<(String, bool)> = options
        .iter()
        .map(|option| (option.value.clone(), disabled || option.disabled))
        .collect();
    let on_change = Rc::new(on_change);
    let group_ref = NodeRef::new();

    let mut root = gpui::div()
        .id(("vgui-base-radio-group", next_auto_id()))
        .role(Role::RadioGroup)
        .aria_orientation(orientation)
        .tab_index(0);
    if let Some(label) = accessibility_label {
        root = root.aria_label(label);
    }
    if disabled {
        root = root.tab_stop(false);
    }
    if vgui::__bind_ref(&group_ref) {
        let handle = group_ref.focus_handle().tab_index(0).tab_stop(!disabled);
        root = root.track_focus(&handle).focusable();
    }

    if !disabled {
        let key_options = metadata.clone();
        let key_value = value.clone();
        let key_change = on_change.clone();
        root = root.on_key_down(move |event: &KeyDownEvent, _: &mut Window, cx: &mut App| {
            let current = key_value.as_ref().and_then(|value| {
                key_options
                    .iter()
                    .position(|(candidate, _)| candidate == value)
            });
            let target = match event.keystroke.key.as_str() {
                "down" | "right" => find_next_enabled(&key_options, current, true),
                "up" | "left" => find_next_enabled(&key_options, current, false),
                "home" => find_first_enabled(&key_options),
                "end" => find_last_enabled(&key_options),
                _ => return,
            };
            if let Some(index) = target {
                key_change(key_options[index].0.clone(), cx);
                cx.stop_propagation();
            }
        });
    }

    for (index, option) in options.into_iter().enumerate() {
        let option_disabled = disabled || option.disabled;
        let checked = value.as_deref() == Some(option.value.as_str());
        let option_root = radio_root(
            checked,
            option_disabled,
            None,
            option_styles(),
            vec![option.label],
            indicator_renderer.clone(),
        )
        .tab_index(0)
        .tab_stop(false)
        .aria_position_in_set(index + 1)
        .aria_size_of_set(metadata.len());

        if option_disabled {
            root = root.child(block_disabled_mouse_down(option_root));
            continue;
        }

        let option_value = option.value;
        let option_change = on_change.clone();
        let option_ref = group_ref.clone();
        let option_root = option_root.on_click(move |_, window, cx| {
            option_ref.focus(window, cx);
            option_change(option_value.clone(), cx);
        });
        root = root.child(option_root);
    }

    root_style.apply(root).into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{px, Modifiers};

    use super::*;
    use crate::test_support::run_headless;

    fn option(value: &str, disabled: bool) -> RadioGroupOption {
        RadioGroupOption {
            value: value.into(),
            label: gpui::div().into_any_element(),
            disabled,
        }
    }

    fn test_styles() -> RadioGroupStyles {
        RadioGroupStyles {
            root: Css::new(|style| {
                style.flex_direction = Some(gpui::FlexDirection::Column);
            }),
            option: Rc::new(|| RadioStyles {
                root: StateStyles {
                    base: Css::new(|style| {
                        style.size.width = Some(gpui::Length::from(px(160.)));
                        style.size.height = Some(gpui::Length::from(px(30.)));
                    }),
                    ..StateStyles::default()
                },
                dot: Css::new(|_| {}),
            }),
        }
    }

    #[test]
    fn group_arrows_skip_disabled_and_wrap_and_home_end_select_endpoints() {
        let selected = Rc::new(RefCell::new(Some("a".to_string())));
        let changes = Rc::new(RefCell::new(Vec::new()));
        let render_selected = selected.clone();
        let render_changes = changes.clone();

        run_headless(
            move || {
                let selected = render_selected.clone();
                let changes = render_changes.clone();
                let value = selected.borrow().clone();
                radio_group(RadioGroupProps {
                    value,
                    options: vec![
                        option("a", false),
                        option("b", true),
                        option("c", false),
                        option("d", true),
                    ],
                    disabled: false,
                    orientation: Orientation::Vertical,
                    accessibility_label: Some("Test group".into()),
                    styles: test_styles(),
                    on_change: Box::new(move |value, _| {
                        *selected.borrow_mut() = Some(value.clone());
                        changes.borrow_mut().push(value);
                    }),
                })
            },
            |win| {
                win.draw();
                win.cx().update(|window, cx| window.focus_next(cx));

                for key in ["down", "right"] {
                    win.key_down(key, Modifiers::default());
                    win.draw();
                }
                win.key_down("down", Modifiers::default());
                win.draw();
                win.key_down("up", Modifiers::default());
                win.draw();
                win.key_down("home", Modifiers::default());
                win.draw();
                win.key_down("end", Modifiers::default());
                win.draw();

                assert_eq!(*changes.borrow(), ["c", "a", "c", "a", "a", "c"]);
            },
        );
    }

    #[test]
    fn group_without_enabled_options_ignores_navigation() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let render_changes = changes.clone();
        run_headless(
            move || {
                let changes = render_changes.clone();
                radio_group(RadioGroupProps {
                    value: None,
                    options: vec![option("a", true), option("b", true)],
                    disabled: false,
                    orientation: Orientation::Horizontal,
                    accessibility_label: None,
                    styles: test_styles(),
                    on_change: Box::new(move |value, _| changes.borrow_mut().push(value)),
                })
            },
            |win| {
                win.draw();
                win.cx().update(|window, cx| window.focus_next(cx));
                for key in ["down", "up", "home", "end"] {
                    win.key_down(key, Modifiers::default());
                }
                assert!(changes.borrow().is_empty());
            },
        );
    }

    #[test]
    fn click_selects_enabled_option_and_disabled_option_does_not_activate() {
        let selected = Rc::new(RefCell::new(None));
        let changes = Rc::new(RefCell::new(Vec::new()));
        let render_selected = selected.clone();
        let render_changes = changes.clone();
        run_headless(
            move || {
                let selected = render_selected.clone();
                let changes = render_changes.clone();
                let value = selected.borrow().clone();
                radio_group(RadioGroupProps {
                    value,
                    options: vec![option("a", false), option("b", true), option("c", false)],
                    disabled: false,
                    orientation: Orientation::Vertical,
                    accessibility_label: None,
                    styles: test_styles(),
                    on_change: Box::new(move |value, _| {
                        *selected.borrow_mut() = Some(value.clone());
                        changes.borrow_mut().push(value);
                    }),
                })
            },
            |win| {
                win.draw();
                win.click(10., 45.);
                assert!(changes.borrow().is_empty());
                win.click(10., 75.);
                assert_eq!(*changes.borrow(), ["c"]);
            },
        );
    }

    #[test]
    fn disabled_group_blocks_pointer_and_keyboard_changes() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let render_changes = changes.clone();
        run_headless(
            move || {
                let changes = render_changes.clone();
                radio_group(RadioGroupProps {
                    value: Some("a".into()),
                    options: vec![option("a", false), option("b", false)],
                    disabled: true,
                    orientation: Orientation::Vertical,
                    accessibility_label: None,
                    styles: test_styles(),
                    on_change: Box::new(move |value, _| changes.borrow_mut().push(value)),
                })
            },
            |win| {
                win.draw();
                win.click(10., 45.);
                win.key_down("down", Modifiers::default());
                assert!(changes.borrow().is_empty());
            },
        );
    }
}
