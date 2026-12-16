//! Headless accordion with controlled open indices and conditional panels.

use std::rc::Rc;

use gpui::{
    accesskit::Role, AnyElement, App, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
};
use vgui::{click, next_auto_id, Css};

use crate::state_style::StateStyles;

/// One accordion section.
pub struct AccordionItem {
    pub title: AnyElement,
    pub content: AnyElement,
    pub disabled: bool,
}

/// Receives the complete next set of open item indices.
pub type OpenChangeHandler = Box<dyn Fn(Vec<usize>, &mut App) + 'static>;

/// Style factories are called once per rendered part so non-cloneable CSS
/// closures can be supplied independently to every item.
pub struct AccordionStyles {
    pub root: Css,
    pub item: Rc<dyn Fn() -> Css>,
    pub trigger: Rc<dyn Fn() -> StateStyles>,
    pub panel: Rc<dyn Fn() -> Css>,
}

/// Props for [`accordion`].
pub struct AccordionProps {
    pub items: Vec<AccordionItem>,
    pub open: Vec<usize>,
    pub multiple: bool,
    pub disabled: bool,
    pub heading_level: usize,
    pub styles: AccordionStyles,
    pub on_open_change: OpenChangeHandler,
}

/// Compute the next sorted, deduplicated set of open indices.
pub fn next_open_indices(open: &[usize], index: usize, multiple: bool) -> Vec<usize> {
    let mut next = if open.contains(&index) {
        open.iter().copied().filter(|i| *i != index).collect()
    } else if multiple {
        let mut next = open.to_vec();
        next.push(index);
        next
    } else {
        vec![index]
    };

    next.sort_unstable();
    next.dedup();
    next
}

/// Render a controlled accordion.
pub fn accordion(props: AccordionProps) -> AnyElement {
    let AccordionProps {
        items,
        open,
        multiple,
        disabled,
        heading_level,
        styles,
        on_open_change,
    } = props;
    let AccordionStyles {
        root,
        item,
        trigger,
        panel,
    } = styles;
    let on_open_change = Rc::new(on_open_change);

    let mut root_element = root.apply(
        gpui::div()
            .id(("vgui-base-accordion", next_auto_id()))
            .role(Role::Group)
            .flex()
            .flex_col(),
    );

    for (index, accordion_item) in items.into_iter().enumerate() {
        let is_open = open.contains(&index);
        let item_disabled = disabled || accordion_item.disabled;

        let mut trigger_element = gpui::div()
            .id(("vgui-base-accordion-trigger", next_auto_id()))
            .role(Role::Button)
            .aria_expanded(is_open)
            .tab_index(0)
            .child(accordion_item.title);
        if item_disabled {
            trigger_element = trigger_element.tab_stop(false);
        }

        let trigger_styles = (trigger)().resolve_for(is_open, item_disabled);
        trigger_element = trigger_styles.apply(trigger_element);

        if item_disabled {
            trigger_element = trigger_element.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            });
        } else {
            let next_open = next_open_indices(&open, index, multiple);
            let on_open_change = on_open_change.clone();
            trigger_element = trigger_element.on_click(click(move |cx| {
                on_open_change(next_open.clone(), cx);
            }));
        }

        let heading = gpui::div()
            .id(("vgui-base-accordion-heading", next_auto_id()))
            .role(Role::Heading)
            .aria_level(heading_level)
            .child(trigger_element);
        let mut item_element = (item)().apply(gpui::div().flex().flex_col().child(heading));

        if is_open {
            let panel =
                (panel)().apply(gpui::div().flex().flex_col().child(accordion_item.content));
            item_element = item_element.child(panel);
        }

        root_element = root_element.child(item_element);
    }

    root_element.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::next_open_indices;

    #[test]
    fn single_open_replaces_the_current_index() {
        assert_eq!(next_open_indices(&[0, 2], 1, false), vec![1]);
    }

    #[test]
    fn multiple_open_preserves_existing_indices() {
        assert_eq!(next_open_indices(&[2, 0], 1, true), vec![0, 1, 2]);
    }

    #[test]
    fn activating_an_open_index_removes_it() {
        assert_eq!(next_open_indices(&[0, 2], 2, true), vec![0]);
        assert!(next_open_indices(&[1], 1, false).is_empty());
    }

    #[test]
    fn result_is_sorted_and_deduplicated() {
        assert_eq!(next_open_indices(&[2, 0, 2], 1, true), vec![0, 1, 2]);
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod interaction_tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use gpui::{IntoElement, Styled};
    use vgui::Css;

    use super::*;
    use crate::test_support::run_headless;

    fn trigger_styles() -> StateStyles {
        StateStyles {
            base: vgui::css! {
                width: 120px;
                height: 30px;
            },
            ..StateStyles::default()
        }
    }

    fn props(disabled: bool, seen: Rc<RefCell<Vec<Vec<usize>>>>) -> AccordionProps {
        AccordionProps {
            items: vec![AccordionItem {
                title: gpui::div().child("one").into_any_element(),
                content: gpui::div().child("content").into_any_element(),
                disabled: false,
            }],
            open: Vec::new(),
            multiple: false,
            disabled,
            heading_level: 3,
            styles: AccordionStyles {
                root: Css::new(|_| {}),
                item: Rc::new(|| Css::new(|_| {})),
                trigger: Rc::new(trigger_styles),
                panel: Rc::new(|| Css::new(|_| {})),
            },
            on_open_change: Box::new(move |open, _| seen.borrow_mut().push(open)),
        }
    }

    #[test]
    fn clicking_a_trigger_reports_the_next_open_indices() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let observed = seen.clone();
        run_headless(
            move || accordion(props(false, seen.clone())),
            |win| {
                win.draw();
                win.click(10., 10.);
                assert_eq!(observed.borrow().as_slice(), &[vec![0]]);
            },
        );
    }

    #[test]
    fn disabled_accordion_blocks_trigger_activation() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let observed = seen.clone();
        run_headless(
            move || accordion(props(true, seen.clone())),
            |win| {
                win.draw();
                win.click(10., 10.);
                assert!(observed.borrow().is_empty());
            },
        );
    }

    #[test]
    fn trigger_supports_keyboard_activation() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let observed = seen.clone();
        run_headless(
            move || accordion(props(false, seen.clone())),
            |win| {
                win.draw();
                win.cx().update(|window, cx| window.focus_next(cx));
                win.key_down("enter", gpui::Modifiers::default());
                crate::test_support::key_up(win, "enter", gpui::Modifiers::default());
                assert_eq!(observed.borrow().as_slice(), &[vec![0]]);
            },
        );
    }

    #[test]
    fn panel_is_mounted_only_while_an_index_is_open() {
        let open = Rc::new(RefCell::new(Vec::new()));
        let panel_clicks = Rc::new(Cell::new(0));
        let render_open = open.clone();
        let render_clicks = panel_clicks.clone();

        run_headless(
            move || {
                let mut props = props(false, Rc::new(RefCell::new(Vec::new())));
                props.open = render_open.borrow().clone();
                props.items[0].content = gpui::div()
                    .id(("accordion-panel-probe", 0u64))
                    .w(gpui::px(120.))
                    .h(gpui::px(30.))
                    .on_click({
                        let panel_clicks = render_clicks.clone();
                        move |_: &gpui::ClickEvent, _, _| {
                            panel_clicks.set(panel_clicks.get() + 1);
                        }
                    })
                    .into_any_element();
                let set_open = render_open.clone();
                props.on_open_change = Box::new(move |next, _| {
                    *set_open.borrow_mut() = next;
                });
                accordion(props)
            },
            |win| {
                win.draw();
                win.click(10., 45.);
                assert_eq!(panel_clicks.get(), 0);

                win.click(10., 10.);
                win.draw();
                win.click(10., 45.);
                assert_eq!(panel_clicks.get(), 1);
            },
        );
    }
}
