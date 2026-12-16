//! Rich hover preview card.
//!
//! The base component owns pointer open state and anchor positioning; the
//! shadcn layer supplies the trigger wrapper and rich-card surface styling.

use vgui::prelude::*;
use vgui_base::components::hover_card::{hover_card as base_hover_card, HoverCardProps};

/// Show `card` in a floating panel whenever `trigger` is hovered.
///
/// Unlike a tooltip, the card can hold arbitrary rich content (title, body,
/// actions). It appears on pointer enter and hides on leave.
pub fn hover_card(trigger: gpui::AnyElement, card: Vec<gpui::AnyElement>) -> gpui::AnyElement {
    base_hover_card(HoverCardProps {
        trigger,
        card,
        root_style: css! {
            display: flex;
            position: relative;
        },
        card_style: css! {
            display: flex;
            flex-direction: column;
            gap: 6px;
            width: 280px;
            background: var(--popover);
            color: var(--popover-foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
            padding: 12px;
        },
    })
}
