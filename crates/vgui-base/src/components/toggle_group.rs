//! Controlled toggle-group state transitions and toolbar semantics.

use gpui::{
    accesskit::Orientation, div, AnyElement, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, StatefulInteractiveElement,
};
use vgui::{next_auto_id, Css};

/// Compute the next controlled pressed vector after activating `index`.
///
/// Multi-select toggles only the activated item. Single-select clears every
/// item and selects the activated item only when it was previously clear, so
/// activating the selected item again leaves the group with no selection.
pub fn next_toggle_states(current: &[bool], index: usize, single: bool) -> Vec<bool> {
    let mut next = current.to_vec();

    if single {
        let was_pressed = next[index];
        for pressed in &mut next {
            *pressed = false;
        }
        next[index] = !was_pressed;
    } else {
        next[index] = !next[index];
    }

    next
}

/// Props for [`toggle_group`].
pub struct ToggleGroupProps {
    pub orientation: Orientation,
    pub accessibility_label: Option<SharedString>,
    pub style: Css,
    pub children: Vec<AnyElement>,
}

/// Render toggle controls as a labeled toolbar with directional orientation.
pub fn toggle_group(props: ToggleGroupProps) -> AnyElement {
    let ToggleGroupProps {
        orientation,
        accessibility_label,
        style,
        children,
    } = props;

    let root = div()
        .id(("vgui-base-toggle-group", next_auto_id()))
        .role(Role::Toolbar)
        .aria_orientation(orientation);
    let root = match accessibility_label {
        Some(label) => root.aria_label(label),
        None => root,
    };

    style.apply(root.children(children)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::next_toggle_states;

    #[test]
    fn multi_select_flips_only_the_activated_index() {
        assert_eq!(
            next_toggle_states(&[false, true, false], 0, false),
            vec![true, true, false]
        );
        assert_eq!(
            next_toggle_states(&[false, true, false], 1, false),
            vec![false, false, false]
        );
        assert_eq!(
            next_toggle_states(&[false, false, true], 2, false),
            vec![false, false, false]
        );
    }

    #[test]
    fn multi_select_preserves_the_other_items() {
        assert_eq!(
            next_toggle_states(&[true, false, true, false], 3, false),
            vec![true, false, true, true]
        );
    }

    #[test]
    fn single_select_replaces_the_previous_selection() {
        assert_eq!(
            next_toggle_states(&[true, false, false], 2, true),
            vec![false, false, true]
        );
        assert_eq!(
            next_toggle_states(&[true, true, false], 2, true),
            vec![false, false, true]
        );
        assert_eq!(
            next_toggle_states(&[false, false, false], 1, true),
            vec![false, true, false]
        );
    }

    #[test]
    fn single_select_activating_selected_item_clears_the_group() {
        assert_eq!(
            next_toggle_states(&[false, true, false], 1, true),
            vec![false, false, false]
        );
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod interaction_tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{div, IntoElement, ParentElement, Styled};

    use super::{next_toggle_states, toggle_group, ToggleGroupProps};
    use crate::components::toggle::{toggle, ToggleProps};
    use crate::state_style::StateStyles;
    use crate::test_support::run_headless;
    use vgui::css;

    #[test]
    fn click_emits_one_complete_next_pressed_vector() {
        let emissions = Rc::new(RefCell::new(Vec::<Vec<bool>>::new()));
        let rendered_emissions = emissions.clone();

        run_headless(
            move || {
                let emissions = rendered_emissions.clone();
                let pressed = Rc::new(vec![false, true]);
                let children = (0..pressed.len())
                    .map(|index| {
                        let pressed = pressed.clone();
                        let emissions = emissions.clone();
                        toggle(ToggleProps {
                            pressed: pressed[index],
                            disabled: false,
                            styles: StateStyles::default(),
                            on_toggle: Box::new(move |_, _cx| {
                                emissions
                                    .borrow_mut()
                                    .push(next_toggle_states(&pressed, index, true));
                            }),
                            children: vec![div()
                                .w(gpui::px(80.))
                                .h(gpui::px(32.))
                                .into_any_element()],
                        })
                    })
                    .collect();

                toggle_group(ToggleGroupProps {
                    orientation: gpui::accesskit::Orientation::Horizontal,
                    accessibility_label: None,
                    style: css! {
                        display: flex;
                        flex-direction: row;
                        gap: 8px;
                    },
                    children,
                })
            },
            |win| {
                win.draw();
                win.click(10., 10.);
            },
        );

        assert_eq!(&*emissions.borrow(), &[vec![true, false]]);
    }
}
