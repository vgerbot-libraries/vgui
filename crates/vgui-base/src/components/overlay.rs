//! Headless anchored floating content.
//!
//! The open state is controlled by the caller. These primitives own the
//! conditional layer and anchor-relative positioning while the style layer
//! supplies the floating surface and typography.

use gpui::{AnyElement, Empty, InteractiveElement, ParentElement, StatefulInteractiveElement};
use vgui::{floating_at, next_auto_id, show, Css, NodeRef};

/// Props for a controlled tooltip.
pub struct TooltipProps {
    pub open: bool,
    pub anchor: NodeRef,
    pub style: Css,
    pub text: String,
}

/// Render a controlled tooltip anchored below `anchor`.
pub fn tooltip(props: TooltipProps) -> AnyElement {
    let TooltipProps {
        open,
        anchor,
        style,
        text,
    } = props;
    let content = style.apply(
        gpui::div()
            .id(("vgui-base-tooltip", next_auto_id()))
            .role(gpui::accesskit::Role::Tooltip)
            .child(text),
    );
    show(open, floating_at(&anchor, content), Empty)
}

/// Props for a controlled popover.
pub struct PopoverProps {
    pub open: bool,
    pub anchor: NodeRef,
    pub style: Css,
    pub children: Vec<AnyElement>,
}

/// Render controlled popover content anchored below `anchor`.
pub fn popover(props: PopoverProps) -> AnyElement {
    let PopoverProps {
        open,
        anchor,
        style,
        children,
    } = props;
    let content = style.apply(gpui::div().child(vgui::for_each(children, |child, _| child)));
    show(open, floating_at(&anchor, content), Empty)
}
