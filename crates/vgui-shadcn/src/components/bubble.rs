//! Chat message bubbles and a scrolling message list.

use std::rc::Rc;

use gpui::{px, AnyElement, Styled};
use vgui::css;
use vgui_base::components::bubble::{
    bubble as base_bubble, message_scroller as base_message_scroller, BubbleProps, BubbleStyles,
    MessageScrollerProps,
};

pub use vgui_base::components::bubble::{BubbleSide, Message};

fn bubble_styles() -> BubbleStyles {
    BubbleStyles {
        row: Rc::new(|| css! { margin-bottom: 8px; }),
        column: Rc::new(|| {
            vgui::Css::new(|s| {
                let refined = gpui::StyleRefinement::default().max_w(px(360.));
                gpui::Refineable::refine(s, &refined);
            })
        }),
        meta: Rc::new(|| {
            css! {
                font-size: 11px;
                color: var(--muted-foreground);
                margin-bottom: 2px;
            }
        }),
        body_sent: Rc::new(|| {
            css! {
                padding-left: 12px;
                padding-right: 12px;
                padding-top: 8px;
                padding-bottom: 8px;
                background: var(--primary);
                color: var(--primary-foreground);
                border-radius: var(--radius);
                font-size: 13px;
            }
        }),
        body_received: Rc::new(|| {
            css! {
                padding-left: 12px;
                padding-right: 12px;
                padding-top: 8px;
                padding-bottom: 8px;
                background: var(--muted);
                color: var(--foreground);
                border-radius: var(--radius);
                font-size: 13px;
            }
        }),
    }
}

/// Render a single chat [`Message`] as a bubble.
pub fn bubble(message: Message) -> AnyElement {
    base_bubble(BubbleProps {
        message,
        styles: bubble_styles(),
    })
}

/// A scrolling transcript of [`Message`]s, newest last.
pub fn message_scroller(messages: Vec<Message>) -> AnyElement {
    base_message_scroller(MessageScrollerProps {
        messages,
        bubble: bubble_styles(),
        scroller: css! {
            padding-left: 12px;
            padding-right: 12px;
            padding-top: 8px;
            padding-bottom: 8px;
            background: var(--background);
        },
    })
}
