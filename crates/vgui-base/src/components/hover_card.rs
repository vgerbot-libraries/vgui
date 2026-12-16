//! Headless hover-triggered anchored card behavior.

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, Window,
};
use vgui::{create_signal, floating_at, next_auto_id, Css, NodeRef};

/// Props for [`hover_card`].
pub struct HoverCardProps {
    pub trigger: AnyElement,
    pub card: Vec<AnyElement>,
    /// Style for the hover and anchor wrapper.
    pub root_style: Css,
    /// Style for the floating card surface.
    pub card_style: Css,
}

/// Wrap a trigger with pointer-enter/leave open state and an anchored card.
pub fn hover_card(props: HoverCardProps) -> AnyElement {
    let HoverCardProps {
        trigger,
        card,
        root_style,
        card_style,
    } = props;

    let (open, set_open) = create_signal(false);
    let anchor = NodeRef::new();
    let is_open = open.get();

    let mut root = gpui::div()
        .id(("base-hover-card", next_auto_id()))
        .child(trigger);
    if vgui::__bind_ref(&anchor) {
        root = root
            .track_focus(&anchor.focus_handle())
            .track_scroll(&anchor.scroll_handle());
    }
    root = root.on_hover(move |hovered: &bool, _window: &mut Window, cx: &mut App| {
        set_open.set(cx, *hovered);
    });
    let mut root = root_style.apply(root).into_any_element();

    if is_open {
        let panel = floating_at(
            &anchor,
            card_style.apply(gpui::div().child(vgui::for_each(card, |child, _| child))),
        );
        root = gpui::div()
            .relative()
            .child(root)
            .child(panel)
            .into_any_element();
    }

    root
}
