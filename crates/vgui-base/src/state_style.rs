//! Semantic-state style slots and their fixed merge order.
//!
//! Every base control receives its presentation through [`StateStyles`]. The
//! base crate's defaults are all empty: a control with no injected styles
//! renders structurally but carries zero visual styling.
//!
//! Merge order is fixed for every control, mirroring `gpui-base`'s
//! `resolve_style`:
//!
//! 1. `base` — the control's resting style,
//! 2. value states (`selected`, then runtime `hover`/`active`/`focus` layers
//!    supplied to gpui's element-state hooks),
//! 3. `disabled` — always merged last so it wins over every earlier layer.
//!
//! Layers are [`vgui::Css`] closures built on gpui's field-level
//! `StyleRefinement` merge: a layer only overrides the properties it actually
//! sets, so an empty or partial layer never erases earlier styling.

use gpui::{StatefulInteractiveElement, Styled};
use vgui::Css;

/// Compose several [`Css`] layers into one, applying them in order.
///
/// Each layer keeps its `FnOnce` semantics: the returned closure owns all
/// layer closures and invokes them once, threading the refined style through.
pub fn chain(layers: impl IntoIterator<Item = Css>) -> Css {
    let layers: Vec<Css> = layers.into_iter().collect();
    Css::new(move |style| {
        for layer in layers.clone() {
            let previous = std::mem::take(style);
            *style = layer.clone().refine(previous);
        }
    })
}

/// The semantic style slots of a control. All fields default to absent.
pub struct StateStyles {
    /// Resting style, always applied.
    pub base: Css,
    pub hover: Option<Css>,
    pub active: Option<Css>,
    pub selected: Option<Css>,
    pub focus: Option<Css>,
    /// Merged last, overriding every earlier layer when the control is disabled.
    pub disabled: Option<Css>,
}

impl Default for StateStyles {
    fn default() -> Self {
        Self {
            base: Css::new(|_| {}),
            hover: None,
            active: None,
            selected: None,
            focus: None,
            disabled: None,
        }
    }
}

/// Runtime element-state layers, ready for the `view!` `hover`/`active`/
/// `focus` attributes or gpui's equivalent element hooks.
pub struct ResolvedStyles {
    /// Merged static layers: `base` → `selected` → `disabled`.
    pub base: Css,
    pub hover: Option<Css>,
    pub active: Option<Css>,
    pub focus: Option<Css>,
}

impl ResolvedStyles {
    /// Apply all layers to a stateful element.
    ///
    /// `base` is applied immediately; `hover`/`active`/`focus` register
    /// gpui element-state hooks so they only apply while that state is live.
    /// Every styled part of a base control carries an id, so elements here
    /// are always stateful and the `active` hook is available.
    pub fn apply<E>(self, element: E) -> E
    where
        E: StatefulInteractiveElement + Styled,
    {
        let ResolvedStyles {
            base,
            hover,
            active,
            focus,
        } = self;
        let mut element = base.apply(element);
        if let Some(hover) = hover {
            element = element.hover(move |style| hover.refine(style));
        }
        if let Some(active) = active {
            element = element.active(move |style| active.refine(style));
        }
        if let Some(focus) = focus {
            element = element.focus(move |style| focus.refine(style));
        }
        element
    }
}

impl StateStyles {
    /// Drop value-state slots that do not match the control's current state.
    ///
    /// `selected` and `disabled` are active-only layers: an unchecked control
    /// must not render its checked styling, and an enabled control must not
    /// carry the disabled layer. `hover`/`active`/`focus` are runtime element
    /// states and pass through untouched.
    #[must_use]
    pub fn for_state(mut self, selected: bool, disabled: bool) -> Self {
        if !selected {
            self.selected = None;
        }
        if !disabled {
            self.disabled = None;
        }
        self
    }

    /// Resolve for a concrete control state.
    ///
    /// Inactive `selected`/`disabled` layers are dropped, and while disabled
    /// the runtime `hover`/`active` layers are suppressed so a disabled
    /// control cannot light up under the pointer. `focus` remains available
    /// for accessibility.
    pub fn resolve_for(self, selected: bool, disabled: bool) -> ResolvedStyles {
        let mut styles = self.for_state(selected, disabled);
        if disabled {
            styles.hover = None;
            styles.active = None;
        }
        styles.resolve()
    }

    /// Merge the static layers in fixed order: `base` → `selected` →
    /// `disabled` last.
    pub fn resolve_base(self) -> Css {
        chain(
            [self.base]
                .into_iter()
                .chain(self.selected)
                .chain(self.disabled),
        )
    }

    /// Resolve every slot. Static value states fold into `base` in the fixed
    /// order; interactive states stay separate so gpui applies them only while
    /// the element is actually hovered/pressed/focused.
    pub fn resolve(self) -> ResolvedStyles {
        let StateStyles {
            base,
            hover,
            active,
            selected,
            focus,
            disabled,
        } = self;
        ResolvedStyles {
            base: chain([base].into_iter().chain(selected).chain(disabled)),
            hover,
            active,
            focus,
        }
    }

    pub fn resolve_hover(self) -> Option<Css> {
        self.hover
    }

    pub fn resolve_active(self) -> Option<Css> {
        self.active
    }

    pub fn resolve_focus(self) -> Option<Css> {
        self.focus
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::StyleRefinement;

    fn resolve(styles: StateStyles) -> StyleRefinement {
        styles.resolve_base().refine(StyleRefinement::default())
    }

    #[test]
    fn empty_defaults_leave_everything_unset() {
        let resolved = resolve(StateStyles::default());
        assert_eq!(resolved.opacity, None);
    }

    #[test]
    fn base_style_is_the_baseline_when_no_state_is_active() {
        let styles = StateStyles {
            base: vgui::css! { opacity: 0.9; },
            ..StateStyles::default()
        };
        assert_eq!(resolve(styles).opacity, Some(0.9));
    }

    #[test]
    fn selected_overrides_the_base_layer() {
        let styles = StateStyles {
            base: vgui::css! { opacity: 0.9; },
            selected: Some(vgui::css! { opacity: 0.8; }),
            ..StateStyles::default()
        };
        assert_eq!(resolve(styles).opacity, Some(0.8));
    }

    #[test]
    fn disabled_is_merged_last_and_wins_over_selected() {
        let styles = StateStyles {
            base: vgui::css! { opacity: 0.9; },
            selected: Some(vgui::css! { opacity: 0.8; }),
            disabled: Some(vgui::css! { opacity: 0.5; }),
            ..StateStyles::default()
        };
        assert_eq!(resolve(styles).opacity, Some(0.5));
    }

    #[test]
    fn layers_only_override_the_properties_they_set() {
        let styles = StateStyles {
            base: vgui::css! {
                opacity: 0.9;
                gap: 8px;
            },
            disabled: Some(vgui::css! { opacity: 0.5; }),
            ..StateStyles::default()
        };
        let resolved = resolve(styles);
        assert_eq!(resolved.opacity, Some(0.5));
        assert!(resolved.gap.is_some());
    }

    #[test]
    fn resolve_keeps_interactive_layers_separate() {
        let styles = StateStyles {
            base: vgui::css! { opacity: 1.0; },
            hover: Some(vgui::css! { opacity: 0.9; }),
            active: Some(vgui::css! { opacity: 0.8; }),
            focus: Some(vgui::css! { opacity: 0.7; }),
            ..StateStyles::default()
        };
        let resolved = styles.resolve();
        assert!(resolved.hover.is_some());
        assert!(resolved.active.is_some());
        assert!(resolved.focus.is_some());
        assert_eq!(
            resolved.base.refine(StyleRefinement::default()).opacity,
            Some(1.0)
        );
    }

    #[test]
    fn resolve_for_drops_inactive_value_states() {
        let styles = StateStyles {
            base: vgui::css! { opacity: 1.0; },
            selected: Some(vgui::css! { opacity: 0.8; }),
            disabled: Some(vgui::css! { opacity: 0.5; }),
            ..StateStyles::default()
        };
        let resolved = styles.resolve_for(false, false);
        assert_eq!(
            resolved.base.refine(StyleRefinement::default()).opacity,
            Some(1.0)
        );
    }

    #[test]
    fn resolve_for_merges_selected_when_active() {
        let styles = StateStyles {
            base: vgui::css! { opacity: 1.0; },
            selected: Some(vgui::css! { opacity: 0.8; }),
            ..StateStyles::default()
        };
        let resolved = styles.resolve_for(true, false);
        assert_eq!(
            resolved.base.refine(StyleRefinement::default()).opacity,
            Some(0.8)
        );
    }

    #[test]
    fn resolve_for_suppresses_hover_and_active_while_disabled() {
        let styles = StateStyles {
            hover: Some(vgui::css! { opacity: 0.9; }),
            active: Some(vgui::css! { opacity: 0.8; }),
            focus: Some(vgui::css! { opacity: 0.7; }),
            ..StateStyles::default()
        };
        let resolved = styles.resolve_for(false, true);
        assert!(resolved.hover.is_none());
        assert!(resolved.active.is_none());
        assert!(resolved.focus.is_some());
    }
}
