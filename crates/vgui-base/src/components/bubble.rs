//! Chat transcript structure: message side alignment and a scrolling list.

use std::rc::Rc;

use gpui::{
    AnyElement, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
};
use vgui::{next_auto_id, Css};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BubbleSide {
    /// Sent by the local user (right-aligned, emphasized).
    Sent,
    /// Received from a peer (left-aligned, neutral).
    Received,
}

/// One chat message in the simple bubble transcript.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatMessage {
    /// Display name of the author.
    pub author: String,
    /// Message body.
    pub text: String,
    /// Free-form timestamp label (e.g. `"10:32"`).
    pub time: String,
    /// Sent vs received, controlling alignment and color.
    pub side: BubbleSide,
}

impl ChatMessage {
    /// Build a message.
    pub fn new(
        author: impl Into<String>,
        text: impl Into<String>,
        time: impl Into<String>,
        side: BubbleSide,
    ) -> Self {
        Self {
            author: author.into(),
            text: text.into(),
            time: time.into(),
            side,
        }
    }
}

/// Factory for one presentation layer; called once per rendered message.
pub type BubbleCss = Rc<dyn Fn() -> Css>;

/// Visual slots for a message and its transcript.
#[derive(Clone)]
pub struct BubbleStyles {
    /// Outer row, including bottom spacing.
    pub row: BubbleCss,
    /// Message column, including its maximum width.
    pub column: BubbleCss,
    /// Author and timestamp line.
    pub meta: BubbleCss,
    /// Sent-message body.
    pub body_sent: BubbleCss,
    /// Received-message body.
    pub body_received: BubbleCss,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for BubbleStyles {
    fn default() -> Self {
        Self {
            row: Rc::new(empty_css),
            column: Rc::new(empty_css),
            meta: Rc::new(empty_css),
            body_sent: Rc::new(empty_css),
            body_received: Rc::new(empty_css),
        }
    }
}

/// Props for [`bubble`].
pub struct BubbleProps {
    pub message: ChatMessage,
    pub styles: BubbleStyles,
}

/// Render one message, aligned according to [`BubbleSide`].
pub fn bubble(props: BubbleProps) -> AnyElement {
    render_bubble(props.message, &props.styles)
}

fn render_bubble(message: ChatMessage, styles: &BubbleStyles) -> AnyElement {
    let ChatMessage {
        author,
        text,
        time,
        side,
    } = message;
    let sent = side == BubbleSide::Sent;

    let mut row = gpui::div().w_full().flex().flex_row();
    row = if sent {
        row.justify_end()
    } else {
        row.justify_start()
    };
    row = (styles.row)().apply(row);

    let mut column = gpui::div().flex().flex_col();
    column = if sent {
        column.items_end()
    } else {
        column.items_start()
    };
    column = (styles.column)().apply(column);

    let meta = (styles.meta)().apply(gpui::div().child(format!("{author}  ·  {time}")));
    column = column.child(meta);

    let body_style = if sent {
        &styles.body_sent
    } else {
        &styles.body_received
    };
    let body = body_style().apply(gpui::div().child(text));
    column = column.child(body);

    row.child(column).into_any_element()
}

/// Props for [`message_scroller`].
pub struct MessageScrollerProps {
    pub messages: Vec<ChatMessage>,
    pub bubble: BubbleStyles,
    /// Scrolling-surface padding and background.
    pub scroller: Css,
}

/// Render a scrolling transcript, newest last.
pub fn message_scroller(props: MessageScrollerProps) -> AnyElement {
    let MessageScrollerProps {
        messages,
        bubble: bubble_styles,
        scroller,
    } = props;
    let mut list = gpui::div()
        .id(("base-message-scroller", next_auto_id()))
        .flex()
        .flex_col()
        .w_full()
        .h_full()
        .overflow_y_scroll();
    for message in messages {
        list = list.child(render_bubble(message, &bubble_styles));
    }
    scroller.apply(list).into_any_element()
}
