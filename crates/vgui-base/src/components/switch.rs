//! Headless switch: a controlled binary toggle without presentation.
//!
//! The control owns the switch role, `aria-checked` state, keyboard focus
//! entry, disabled activation blocking and toggle reporting. Track and thumb
//! geometry and colors arrive through [`SwitchStyles`] slots; with empty
//! slots the control renders as two unstyled nested elements.

use gpui::{
    accesskit::{Role, Toggled},
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
};
use vgui::{click, next_auto_id};

use crate::state_style::StateStyles;
use crate::traits::{Disableable, Selectable};

/// Style slots for [`switch`]: one [`StateStyles`] set per structural part.
#[derive(Default)]
pub struct SwitchStyles {
    /// The track: the element carrying checked/disabled state styling.
    pub track: StateStyles,
    /// The thumb moved inside the track.
    pub thumb: StateStyles,
}

/// Requests the next checked value; the controlled value is updated by the caller.
pub type SwitchChangeHandler = Box<dyn Fn(bool, &mut App) + 'static>;

/// Props for the headless [`switch`].
pub struct SwitchProps {
    /// The application-controlled value.
    pub checked: bool,
    /// When true, activation is blocked.
    pub disabled: bool,
    pub styles: SwitchStyles,
    /// Receives the requested next value on activation. The caller remains
    /// responsible for rendering the new value back through `checked`.
    pub on_change: Option<SwitchChangeHandler>,
}

impl Disableable for SwitchProps {
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn is_disabled(&self) -> bool {
        self.disabled
    }
}

impl Selectable for SwitchProps {
    fn selected(mut self, selected: bool) -> Self {
        self.checked = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.checked
    }
}

/// Render a headless switch.
///
/// Structure: a focusable `Switch`-role track containing the thumb. All
/// visuals come from [`SwitchProps::styles`].
pub fn switch(props: SwitchProps) -> AnyElement {
    let SwitchProps {
        checked,
        disabled,
        styles,
        on_change,
    } = props;

    let SwitchStyles { track, thumb } = styles;
    let track = track.resolve_for(checked, disabled);
    let thumb = thumb.resolve_for(checked, disabled);

    let thumb_element = thumb.apply(gpui::div().id(("vgui-base-switch-thumb", next_auto_id())));
    let mut root = gpui::div()
        .id(("vgui-base-switch", next_auto_id()))
        .role(Role::Switch)
        .aria_toggled(Toggled::from(checked))
        .tab_index(0)
        .child(thumb_element);
    if disabled {
        root = root.tab_stop(false);
    }
    root = track.apply(root);

    if !disabled {
        if let Some(on_change) = on_change {
            root = root.on_click(click(move |cx| on_change(!checked, cx)));
        }
    }

    root.into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::Modifiers;

    use super::*;
    use crate::test_support::run_headless;

    fn sized_styles() -> SwitchStyles {
        // Geometry only, so the headless hit test has a target; no colors or
        // other presentation.
        let track = StateStyles {
            base: vgui::css! {
                width: 40px;
                height: 22px;
                display: flex;
                align-items: center;
            },
            ..StateStyles::default()
        };
        let thumb = StateStyles {
            base: vgui::css! {
                width: 18px;
                height: 18px;
            },
            ..StateStyles::default()
        };
        SwitchStyles { track, thumb }
    }

    fn props(checked: bool, disabled: bool, seen: Rc<Cell<Option<bool>>>) -> SwitchProps {
        SwitchProps {
            checked,
            disabled,
            styles: sized_styles(),
            on_change: Some(Box::new(move |value, _| seen.set(Some(value)))),
        }
    }

    #[test]
    fn click_reports_the_toggled_value() {
        let seen = Rc::new(Cell::new(None));
        let observed = seen.clone();
        run_headless(
            move || switch(props(false, false, seen.clone())),
            |win| {
                win.draw();
                win.click(10., 10.);
                assert_eq!(observed.get(), Some(true));
            },
        );
    }

    #[test]
    fn click_on_a_checked_switch_reports_false() {
        let seen = Rc::new(Cell::new(None));
        let observed = seen.clone();
        run_headless(
            move || switch(props(true, false, seen.clone())),
            |win| {
                win.draw();
                win.click(10., 10.);
                assert_eq!(observed.get(), Some(false));
            },
        );
    }

    #[test]
    fn disabled_blocks_activation() {
        let seen = Rc::new(Cell::new(None));
        let observed = seen.clone();
        run_headless(
            move || switch(props(false, true, seen.clone())),
            |win| {
                win.draw();
                win.click(10., 10.);
                assert_eq!(observed.get(), None);
            },
        );
    }

    #[test]
    fn draws_without_any_styles_or_handler() {
        run_headless(
            || {
                switch(SwitchProps {
                    checked: false,
                    disabled: false,
                    styles: SwitchStyles::default(),
                    on_change: None,
                })
            },
            |win| win.draw(),
        );
    }

    #[test]
    fn disabled_style_layer_merges_last() {
        let track = StateStyles {
            base: vgui::css! { opacity: 1.0; },
            selected: Some(vgui::css! { opacity: 0.8; }),
            disabled: Some(vgui::css! { opacity: 0.5; }),
            ..StateStyles::default()
        };
        let style = track
            .resolve_base()
            .refine(gpui::StyleRefinement::default());
        assert_eq!(style.opacity, Some(0.5));
    }

    #[test]
    fn focused_enter_key_toggles() {
        let seen = Rc::new(Cell::new(None));
        let observed = seen.clone();
        run_headless(
            move || switch(props(false, false, seen.clone())),
            |win| {
                win.draw();
                win.cx().update(|window, cx| window.focus_next(cx));
                win.key_down("enter", Modifiers::default());
                crate::test_support::key_up(win, "enter", Modifiers::default());
                assert_eq!(observed.get(), Some(true));
            },
        );
    }
}
