//! Composable chat rows and entity-backed virtual transcript state.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    div, list, px, AnyElement, App, Context, ElementId, Entity, FollowMode, InteractiveElement,
    IntoElement, ListAlignment, ListOffset, ListState, ParentElement, Pixels, Role, SharedString,
    StatefulInteractiveElement, Styled, Window,
};

/// Horizontal alignment of a message row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageAlignment {
    /// Leading edge (received messages in LTR).
    #[default]
    Start,
    /// Trailing edge (sent messages in LTR).
    End,
}

/// Visual slots used by the composable message row.
#[derive(Clone)]
pub struct MessageStyles {
    pub row: vgui::Css,
    pub body: vgui::Css,
    pub avatar: vgui::Css,
    pub header: vgui::Css,
    pub content: vgui::Css,
    pub footer: vgui::Css,
    pub group: vgui::Css,
}

impl Default for MessageStyles {
    fn default() -> Self {
        Self {
            row: vgui::Css::new(|_| {}),
            body: vgui::Css::new(|_| {}),
            avatar: vgui::Css::new(|_| {}),
            header: vgui::Css::new(|_| {}),
            content: vgui::Css::new(|_| {}),
            footer: vgui::Css::new(|_| {}),
            group: vgui::Css::new(|_| {}),
        }
    }
}

/// A named message slot.
#[derive(gpui::IntoElement)]
pub struct MessagePart {
    children: Vec<AnyElement>,
}

impl MessagePart {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
        }
    }
}

impl Default for MessagePart {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for MessagePart {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl gpui::RenderOnce for MessagePart {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div().children(self.children)
    }
}

/// Avatar slot.
pub type MessageAvatar = MessagePart;
/// Header slot.
pub type MessageHeader = MessagePart;
/// Content slot.
pub type MessageContent = MessagePart;
/// Footer slot.
pub type MessageFooter = MessagePart;

/// Composable message row with named avatar, header, content, and footer slots.
#[derive(gpui::IntoElement)]
pub struct Message {
    id: Option<ElementId>,
    alignment: MessageAlignment,
    role: Option<Role>,
    accessibility_label: Option<SharedString>,
    avatar: Option<MessageAvatar>,
    header: Option<MessageHeader>,
    content: Option<MessageContent>,
    footer: Option<MessageFooter>,
    styles: MessageStyles,
}

impl Message {
    /// Create a leading-aligned message.
    pub fn new() -> Self {
        Self {
            id: None,
            alignment: MessageAlignment::Start,
            role: None,
            accessibility_label: None,
            avatar: None,
            header: None,
            content: None,
            footer: None,
            styles: MessageStyles::default(),
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn alignment(mut self, alignment: MessageAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Set the avatar, wrapping arbitrary element content in the slot.
    pub fn avatar(mut self, avatar: impl IntoElement) -> Self {
        let mut slot = MessageAvatar::new();
        slot = slot.child(avatar);
        self.avatar = Some(slot);
        self
    }

    /// Set a fully configured avatar slot.
    pub fn avatar_slot(mut self, avatar: MessageAvatar) -> Self {
        self.avatar = Some(avatar);
        self
    }

    /// Set the header, wrapping arbitrary element content in the slot.
    pub fn header(mut self, header: impl IntoElement) -> Self {
        let mut slot = MessageHeader::new();
        slot = slot.child(header);
        self.header = Some(slot);
        self
    }

    /// Set a fully configured header slot.
    pub fn header_slot(mut self, header: MessageHeader) -> Self {
        self.header = Some(header);
        self
    }

    /// Set the body, wrapping arbitrary element content in the slot.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        let mut slot = MessageContent::new();
        slot = slot.child(content);
        self.content = Some(slot);
        self
    }

    /// Set a fully configured content slot.
    pub fn content_slot(mut self, content: MessageContent) -> Self {
        self.content = Some(content);
        self
    }

    /// Set the footer, wrapping arbitrary element content in the slot.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        let mut slot = MessageFooter::new();
        slot = slot.child(footer);
        self.footer = Some(slot);
        self
    }

    /// Set a fully configured footer slot.
    pub fn footer_slot(mut self, footer: MessageFooter) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Replace the visual slot styles.
    pub fn styles(mut self, styles: MessageStyles) -> Self {
        self.styles = styles;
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
        let end = self.alignment == MessageAlignment::End;
        let styles = self.styles;

        let mut body = div()
            .min_w_0()
            .max_w_full()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .items_start();
        if end {
            body = body.items_end();
        }
        if let Some(header) = self.header {
            body = body.child(styles.header.clone().apply(div().child(header)));
        }
        if let Some(content) = self.content {
            body = body.child(styles.content.clone().apply(div().child(content)));
        }
        if let Some(footer) = self.footer {
            body = body.child(styles.footer.clone().apply(div().child(footer)));
        }
        let body = styles.body.apply(body);

        let mut row = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .items_end()
            .gap(px(8.0));
        row = if end {
            row.flex_row_reverse()
        } else {
            row.justify_start()
        };
        if let Some(avatar) = self.avatar {
            row = row.child(styles.avatar.apply(message_avatar(avatar)));
        }
        row = row.child(body);
        let row = styles.row.apply(row);

        if let Some(id) = self.id {
            let mut row = row.id(id);
            if let Some(role) = self.role {
                row = row.role(role);
            }
            if let Some(label) = self.accessibility_label {
                row = row.aria_label(label);
            }
            row.into_any_element()
        } else {
            row.into_any_element()
        }
    }
}

/// Avatar layout around a message avatar slot.
pub fn message_avatar(content: impl IntoElement) -> gpui::Div {
    div()
        .flex_none()
        .w(px(32.0))
        .h(px(32.0))
        .flex()
        .items_center()
        .justify_center()
        .child(content)
}

/// Sender and timestamp layout.
pub fn message_header(content: impl IntoElement) -> gpui::Div {
    div().w_full().min_w_0().text_xs().child(content)
}

/// Body layout; accepts markdown, attachments, reactions, or a bubble.
pub fn message_content(content: impl IntoElement) -> gpui::Div {
    div().min_w_0().max_w_full().child(content)
}

/// Delivery state, reactions, and actions layout.
pub fn message_footer(content: impl IntoElement) -> gpui::Div {
    div().w_full().min_w_0().text_xs().child(content)
}

/// Vertical group of consecutive messages.
#[derive(gpui::IntoElement)]
pub struct MessageGroup {
    children: Vec<AnyElement>,
    style: vgui::Css,
}

impl MessageGroup {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            style: vgui::Css::new(|_| {}),
        }
    }

    pub fn style(mut self, style: vgui::Css) -> Self {
        self.style = style;
        self
    }
}

impl Default for MessageGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for MessageGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl gpui::RenderOnce for MessageGroup {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        self.style.apply(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .children(self.children),
        )
    }
}

/// Render a vertical message group with an explicit style.
pub fn message_group(
    children: impl IntoIterator<Item = AnyElement>,
    style: vgui::Css,
) -> MessageGroup {
    MessageGroup {
        children: children.into_iter().collect(),
        style,
    }
}

/// Entity-owned virtual-list state for a transcript.
///
/// Message data stays with the caller; only row count, measurement, and scroll
/// position live here.
pub struct MessageScrollerState {
    list_state: ListState,
    uniform_item_height: Option<Pixels>,
    last_anchor: Option<ListOffset>,
    reported_scrolled_up: Cell<bool>,
}

impl MessageScrollerState {
    /// Construct for `item_count` rows with tail following enabled.
    pub fn new(item_count: usize, cx: &mut Context<Self>) -> Self {
        let list_state = ListState::new(item_count, ListAlignment::Top, px(400.0));
        list_state.set_follow_mode(FollowMode::Tail);
        let weak = cx.weak_entity();
        list_state.set_scroll_handler(move |_, _, cx| {
            let weak = weak.clone();
            cx.defer(move |cx| {
                if let Some(state) = weak.upgrade() {
                    let changed = state.read(cx).scroll_flags_changed();
                    if changed {
                        state.update(cx, |_, cx| cx.notify());
                        cx.refresh_windows();
                    }
                }
            });
        });
        Self {
            list_state,
            uniform_item_height: None,
            last_anchor: None,
            reported_scrolled_up: Cell::new(false),
        }
    }

    /// Estimate unmeasured rows at `height` until real measurements arrive.
    pub fn with_uniform_item_height(mut self, height: Pixels) -> Self {
        self.uniform_item_height = Some(height);
        self.list_state = self.list_state.clone().with_uniform_item_height(height);
        self
    }

    /// Underlying GPUI list state for the renderer and scrollbar adapter.
    pub fn list_state(&self) -> ListState {
        self.list_state.clone()
    }

    /// Current row count.
    pub fn item_count(&self) -> usize {
        self.list_state.item_count()
    }

    /// Whether the reader has moved away from the latest content.
    pub fn is_scrolled_up(&self) -> bool {
        let max = self.list_state.max_offset_for_scrollbar().y;
        max > px(0.0)
            && !self.list_state.is_following_tail()
            && self.list_state.is_scrolled_to_end() != Some(true)
    }

    /// Whether tail following is currently engaged.
    pub fn is_following_tail(&self) -> bool {
        self.list_state.is_following_tail()
    }

    /// Top row and pixel offset into it.
    pub fn logical_scroll_top(&self) -> ListOffset {
        self.list_state.logical_scroll_top()
    }

    /// Replace all rows and resume tail following.
    pub fn reset(&mut self, item_count: usize, cx: &mut Context<Self>) {
        if let Some(height) = self.uniform_item_height {
            self.list_state
                .reset_with_uniform_height(item_count, height);
        } else {
            self.list_state.reset(item_count);
        }
        self.last_anchor = None;
        self.reported_scrolled_up.set(false);
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.list_state.scroll_to_end();
        cx.notify();
        cx.refresh_windows();
    }

    /// Replace `old_range` with `count` rows. Returns false for an invalid range.
    pub fn splice(
        &mut self,
        old_range: Range<usize>,
        count: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        if old_range.start > old_range.end || old_range.end > self.item_count() {
            return false;
        }
        let following = self.list_state.is_following_tail();
        let anchor = self.list_state.logical_scroll_top();
        let old_count = self.item_count();
        let removed = old_range.end - old_range.start;
        let inserting_before_anchor = old_range.end <= anchor.item_ix && count != removed;

        self.list_state.splice(old_range.clone(), count);

        if let Some(height) = self.uniform_item_height {
            if count > 0 {
                self.list_state = self.list_state.clone().with_uniform_item_height(height);
            }
        }

        // GPUI shifts an existing logical anchor across a preceding splice,
        // but explicitly restoring it also preserves the in-row pixel offset.
        if inserting_before_anchor && !following {
            let target = ListOffset {
                item_ix: anchor.item_ix - removed + count,
                offset_in_item: anchor.offset_in_item,
            };
            self.list_state.scroll_to(target);
            self.last_anchor = Some(target);
        } else if old_range.contains(&anchor.item_ix) && removed == count {
            self.list_state.scroll_to(anchor);
        }

        // Streaming content and first/last-row padding can change heights.
        let new_count = self.item_count();
        let first = old_range.start.min(new_count);
        let end = (old_range.start + count).min(new_count);
        if first < end {
            self.list_state.remeasure_items(first..end);
        }
        if old_range.start > 0 && old_range.start - 1 < new_count {
            self.list_state
                .remeasure_items(old_range.start - 1..old_range.start);
        }
        if new_count > 0 {
            self.list_state.remeasure_items(new_count - 1..new_count);
        }

        if following && old_range.end == old_count {
            self.list_state.set_follow_mode(FollowMode::Tail);
            self.list_state.scroll_to_end();
        }
        cx.notify();
        cx.refresh_windows();
        true
    }

    /// Append `count` rows.
    pub fn append(&mut self, count: usize, cx: &mut Context<Self>) -> bool {
        let end = self.item_count();
        self.splice(end..end, count, cx)
    }

    /// Prepend `count` rows while preserving the visible message.
    pub fn prepend(&mut self, count: usize, cx: &mut Context<Self>) -> bool {
        self.splice(0..0, count, cx)
    }

    /// Remeasure all rows while preserving proportional position.
    pub fn remeasure(&mut self, cx: &mut Context<Self>) {
        self.list_state.remeasure();
        cx.notify();
        cx.refresh_windows();
    }

    /// Remeasure rows in `range`.
    pub fn remeasure_items(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> bool {
        if range.start > range.end || range.end > self.item_count() {
            return false;
        }
        self.list_state.remeasure_items(range);
        cx.notify();
        cx.refresh_windows();
        true
    }

    /// Scroll to the top of row `index`.
    pub fn scroll_to_item(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        self.scroll_to_offset(
            ListOffset {
                item_ix: index,
                offset_in_item: px(0.0),
            },
            cx,
        )
    }

    /// Restore a saved logical scroll offset.
    pub fn scroll_to_offset(&mut self, offset: ListOffset, cx: &mut Context<Self>) -> bool {
        if offset.item_ix >= self.item_count() {
            return false;
        }
        self.list_state.scroll_to(offset);
        self.last_anchor = Some(offset);
        cx.notify();
        cx.refresh_windows();
        true
    }

    /// Re-engage tail following and jump to the latest row.
    pub fn scroll_to_end(&mut self, cx: &mut Context<Self>) {
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.list_state.scroll_to_end();
        cx.notify();
        cx.refresh_windows();
    }

    /// The anchor restored by the latest preceding splice.
    pub fn restored_anchor(&self) -> Option<ListOffset> {
        self.last_anchor
    }

    fn scroll_flags_changed(&self) -> bool {
        let now = self.is_scrolled_up();
        self.reported_scrolled_up.replace(now) != now
    }
}

/// Row renderer used by [`message_scroller`].
pub type MessageRowRenderer = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// Props for the virtual transcript.
pub struct MessageScrollerProps {
    pub state: Entity<MessageScrollerState>,
    pub render_row: MessageRowRenderer,
    pub style: vgui::Css,
    pub row_style: vgui::Css,
    pub jump_to_latest: Option<AnyElement>,
}

/// A render-once virtual transcript.
#[derive(gpui::IntoElement)]
pub struct MessageScroller {
    props: MessageScrollerProps,
}

impl gpui::RenderOnce for MessageScroller {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let MessageScrollerProps {
            state,
            render_row,
            style,
            row_style,
            jump_to_latest,
        } = self.props;
        let list_state = state.read(cx).list_state();
        let item_count = list_state.item_count();
        let show_jump = state.read(cx).is_scrolled_up();

        let list = list(list_state, move |index, window, cx| {
            let mut row = div().w_full().min_w_0();
            if index + 1 == item_count {
                row = row.pb(px(8.0));
            }
            row_style
                .clone()
                .apply(row.child(render_row(index, window, cx)))
                .into_any_element()
        })
        .w_full()
        .h_full();

        let mut viewport = div()
            .id(("chat-transcript", vgui::next_auto_id()))
            .relative()
            .w_full()
            .h_full()
            .min_h_0()
            .overflow_hidden()
            .role(Role::Log)
            .child(list);
        if show_jump {
            if let Some(jump) = jump_to_latest {
                viewport = viewport.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px(8.0))
                        .flex()
                        .justify_center()
                        .child(jump),
                );
            }
        }
        style.apply(viewport)
    }
}

/// Create a virtualized transcript.
pub fn message_scroller(props: MessageScrollerProps) -> MessageScroller {
    MessageScroller { props }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use gpui::{AppContext, TestAppContext};

    #[test]
    fn append_prepend_splice_and_validation_update_count() {
        let app = TestAppContext::single();
        let entity = app.update(|cx| cx.new(|cx| MessageScrollerState::new(2, cx)));

        app.update(|cx| {
            entity.update(cx, |state, cx| {
                assert_eq!(state.item_count(), 2);
                assert!(state.append(3, cx));
                assert_eq!(state.item_count(), 5);
                assert!(state.prepend(2, cx));
                assert_eq!(state.item_count(), 7);
                assert!(state.splice(1..3, 1, cx));
                assert_eq!(state.item_count(), 6);
                #[allow(clippy::reversed_empty_ranges)]
                let reversed = 4..2;
                assert!(!state.splice(reversed, 1, cx));
                assert!(!state.splice(100..101, 1, cx));
                assert_eq!(state.item_count(), 6);
                assert!(state.remeasure_items(0..6, cx));
                assert!(!state.remeasure_items(0..7, cx));
                state.remeasure(cx);
                state.reset(4, cx);
                assert_eq!(state.item_count(), 4);
            });
        });
    }

    #[test]
    fn append_follows_tail_only_while_following() {
        let app = TestAppContext::single();
        let entity = app.update(|cx| cx.new(|cx| MessageScrollerState::new(3, cx)));

        app.update(|cx| {
            entity.update(cx, |state, cx| {
                assert!(state.is_following_tail());
                assert!(state.append(2, cx));
                assert_eq!(state.item_count(), 5);
                assert_eq!(state.logical_scroll_top().item_ix, 5);
                assert!(state.is_following_tail());

                assert!(state.scroll_to_item(1, cx));
                assert!(!state.is_following_tail());
                let anchor = state.logical_scroll_top();
                assert!(state.append(2, cx));
                assert_eq!(state.item_count(), 7);
                assert!(!state.is_following_tail());
                assert_eq!(state.logical_scroll_top().item_ix, anchor.item_ix);
                assert_eq!(
                    state.logical_scroll_top().offset_in_item,
                    anchor.offset_in_item
                );

                state.scroll_to_end(cx);
                assert!(state.is_following_tail());
                assert!(state.append(1, cx));
                assert_eq!(state.logical_scroll_top().item_ix, 8);
            });
        });
    }

    #[test]
    fn splice_before_anchor_adjusts_for_removed_and_inserted_rows() {
        let app = TestAppContext::single();
        let entity = app.update(|cx| cx.new(|cx| MessageScrollerState::new(8, cx)));

        app.update(|cx| {
            entity.update(cx, |state, cx| {
                assert!(state.scroll_to_offset(
                    ListOffset {
                        item_ix: 5,
                        offset_in_item: px(9.0),
                    },
                    cx
                ));
                assert!(state.splice(1..3, 0, cx));
                assert_eq!(state.item_count(), 6);
                let restored = state.restored_anchor().expect("removal anchor");
                assert_eq!(restored.item_ix, 3);
                assert_eq!(restored.offset_in_item, px(9.0));
                assert_eq!(state.logical_scroll_top().item_ix, 3);

                assert!(!state.splice(0..7, 1, cx));
                assert_eq!(state.item_count(), 6);
            });
        });
    }

    #[test]
    fn prepend_restores_logical_anchor_and_streaming_splice_remeasures() {
        let app = TestAppContext::single();
        let entity = app.update(|cx| cx.new(|cx| MessageScrollerState::new(8, cx)));

        app.update(|cx| {
            entity.update(cx, |state, cx| {
                let anchor = ListOffset {
                    item_ix: 5,
                    offset_in_item: px(12.0),
                };
                assert!(state.scroll_to_offset(anchor, cx));
                assert!(!state.is_following_tail());
                assert!(state.prepend(3, cx));
                let restored = state.restored_anchor().expect("prepend anchor");
                assert_eq!(restored.item_ix, 8);
                assert_eq!(restored.offset_in_item, px(12.0));
                assert_eq!(state.logical_scroll_top().item_ix, 8);

                assert!(state.splice(8..9, 1, cx));
                assert_eq!(state.item_count(), 11);
                assert!(state.scroll_to_item(10, cx));
                assert!(!state.scroll_to_item(11, cx));
                state.scroll_to_end(cx);
                assert!(state.is_following_tail());
            });
        });
    }
}
