//! shadcn-styled composable messages and virtual transcripts.

use std::rc::Rc;

use gpui::{
    px, AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use vgui::css;
use vgui_base::components::message::{Message as BaseMessage, MessageScrollerProps};

pub use vgui_base::components::message::{
    message_avatar, message_content, message_footer, message_header, MessageAlignment,
    MessageAvatar, MessageContent, MessageFooter, MessageGroup, MessageHeader, MessageRowRenderer,
    MessageScroller, MessageScrollerState, MessageStyles,
};

fn styles() -> MessageStyles {
    MessageStyles {
        row: css! {
            display: flex;
            flex-direction: row;
            align-items: flex-end;
            gap: 8px;
            width: 100%;
            min-width: 0px;
        },
        body: css! {
            display: flex;
            flex-direction: column;
            gap: 4px;
            min-width: 0px;
            max-width: 80%;
        },
        avatar: css! {
            display: flex;
            flex: none;
            align-items: center;
            justify-content: center;
            width: 32px;
            height: 32px;
            overflow: hidden;
            border-radius: 999px;
            background: var(--muted);
            color: var(--muted-foreground);
            font-size: 12px;
            font-weight: 600;
        },
        header: css! {
            width: 100%;
            min-width: 0px;
            font-size: 11px;
            color: var(--muted-foreground);
        },
        content: css! {
            min-width: 0px;
            max-width: 100%;
        },
        footer: css! {
            width: 100%;
            min-width: 0px;
            font-size: 11px;
            color: var(--muted-foreground);
        },
        group: css! {
            display: flex;
            flex-direction: column;
            gap: 8px;
            min-width: 0px;
        },
    }
}

/// Styled composable message row.
#[derive(gpui::IntoElement)]
pub struct Message {
    inner: BaseMessage,
}

impl Message {
    pub fn new() -> Self {
        Self {
            inner: BaseMessage::new().styles(styles()),
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.inner = self.inner.id(id);
        self
    }

    pub fn role(mut self, role: Role) -> Self {
        self.inner = self.inner.role(role);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.inner = self.inner.accessibility_label(label);
        self
    }

    pub fn alignment(mut self, alignment: MessageAlignment) -> Self {
        self.inner = self.inner.alignment(alignment);
        self
    }

    pub fn avatar(mut self, avatar: impl IntoElement) -> Self {
        self.inner = self.inner.avatar(avatar);
        self
    }

    pub fn avatar_slot(mut self, avatar: MessageAvatar) -> Self {
        self.inner = self.inner.avatar_slot(avatar);
        self
    }

    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.inner = self.inner.header(header);
        self
    }

    pub fn header_slot(mut self, header: MessageHeader) -> Self {
        self.inner = self.inner.header_slot(header);
        self
    }

    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.inner = self.inner.content(content);
        self
    }

    pub fn content_slot(mut self, content: MessageContent) -> Self {
        self.inner = self.inner.content_slot(content);
        self
    }

    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.inner = self.inner.footer(footer);
        self
    }

    pub fn footer_slot(mut self, footer: MessageFooter) -> Self {
        self.inner = self.inner.footer_slot(footer);
        self
    }
}

impl Default for Message {
    fn default() -> Self {
        Self::new()
    }
}

impl gpui::RenderOnce for Message {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        self.inner
    }
}

/// Render a styled message.
pub fn message(message: Message) -> AnyElement {
    message.into_any_element()
}

/// Create a leading-aligned message with body content.
pub fn message_start(content: impl IntoElement) -> Message {
    Message::new()
        .alignment(MessageAlignment::Start)
        .content(content)
}

/// Create a trailing-aligned message with body content.
pub fn message_end(content: impl IntoElement) -> Message {
    Message::new()
        .alignment(MessageAlignment::End)
        .content(content)
}

/// Default jump-to-latest control.
pub fn jump_to_latest(on_click: Rc<dyn Fn(&mut App)>) -> AnyElement {
    let mut button = gpui::div()
        .id(("message-jump-latest", vgui::next_auto_id()))
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(999.0))
        .cursor_pointer()
        .bg(vgui::__var_color(
            "--background",
            Some(gpui::hsla(0.0, 0.0, 1.0, 1.0)),
        ))
        .border_1()
        .border_color(vgui::__var_color(
            "--border",
            Some(gpui::hsla(0.0, 0.0, 0.85, 1.0)),
        ))
        .text_xs()
        .child("Jump to latest");
    button = button.on_click(move |_event, _window, cx| on_click(cx));
    button.into_any_element()
}

/// Render the full virtual transcript with a default jump-to-latest button.
pub fn message_scroller_with(
    state: Entity<MessageScrollerState>,
    render_row: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
) -> AnyElement {
    let jump_state = state.clone();
    let renderer: MessageRowRenderer = Rc::new(render_row);
    let jump = jump_to_latest(Rc::new(move |cx| {
        jump_state.update(cx, |state, cx| state.scroll_to_end(cx));
    }));
    let scroller = vgui_base::components::message::message_scroller(MessageScrollerProps {
        state,
        render_row: renderer,
        style: css! {
            width: 100%;
            height: 100%;
            min-height: 0px;
            background: var(--background);
        },
        row_style: css! {
            width: 100%;
            min-width: 0px;
            padding-left: 12px;
            padding-right: 12px;
            padding-top: 8px;
        },
        jump_to_latest: Some(jump),
    });
    scroller.into_any_element()
}

/// Render a message group with shadcn spacing.
pub fn message_group(children: impl IntoIterator<Item = AnyElement>) -> AnyElement {
    vgui_base::components::message::message_group(children, styles().group).into_any_element()
}

/// Render a message group with shadcn spacing.
pub fn styled_message_group(children: Vec<AnyElement>) -> AnyElement {
    message_group(children)
}
