//! Anchored floating content with controlled or trigger-owned visibility.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Empty, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::{
    create_signal, floating_at, floating_at_with_options, next_auto_id, show, Css, NodeRef,
    Placement,
};

/// Called when dismissible overlay content requests closure.
pub type OverlayCloseHandler = Rc<dyn Fn(&mut App)>;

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

/// Render a hover-controlled tooltip around `trigger`.
pub fn hover_tooltip(trigger: AnyElement, text: String, style: Css) -> AnyElement {
    let (open, set_open) = create_signal(false);
    let (identity, _) = create_signal(Rc::new(()));
    let anchor = NodeRef::new();
    let is_open = open.get();

    let mut root = gpui::div()
        .id(("vgui-hover-tooltip", Rc::as_ptr(&identity.get()) as u64))
        .child(trigger);
    if vgui::__bind_ref(&anchor) {
        root = root
            .track_focus(&anchor.focus_handle())
            .track_scroll(&anchor.scroll_handle());
    }
    root = root.on_hover(move |hovered: &bool, _window: &mut Window, cx: &mut App| {
        set_open.set(cx, *hovered);
    });
    gpui::div()
        .relative()
        .child(root)
        .child(show(
            is_open,
            floating_at(
                &anchor,
                style.apply(
                    gpui::div()
                        .id(("vgui-hover-tooltip-content", next_auto_id()))
                        .role(gpui::accesskit::Role::Tooltip)
                        .child(text),
                ),
            ),
            Empty,
        ))
        .into_any_element()
}

/// Optional dismissal and focus behavior for a popover.
#[derive(Clone)]
pub struct PopoverOptions {
    pub placement: Placement,
    /// Called for an outside mouse press or Escape when enabled.
    pub on_close: Option<OverlayCloseHandler>,
    pub close_on_escape: bool,
    /// Return focus to the anchor after dismissal.
    pub restore_focus: bool,
}

impl Default for PopoverOptions {
    fn default() -> Self {
        Self {
            placement: Placement::BottomStart,
            on_close: None,
            close_on_escape: true,
            restore_focus: true,
        }
    }
}

/// Props for a controlled popover.
pub struct PopoverProps {
    pub open: bool,
    pub anchor: NodeRef,
    pub style: Css,
    pub children: Vec<AnyElement>,
    pub options: PopoverOptions,
}

/// Render controlled popover content anchored to `anchor`.
pub fn popover(props: PopoverProps) -> AnyElement {
    let PopoverProps {
        open,
        anchor,
        style,
        children,
        options,
    } = props;
    let PopoverOptions {
        placement,
        on_close,
        close_on_escape,
        restore_focus,
    } = options;
    let mut content = gpui::div()
        .id(("vgui-base-popover", next_auto_id()))
        .child(vgui::for_each(children, |child, _| child));
    if let Some(on_close) = on_close {
        let outside_close = on_close.clone();
        content = content.on_mouse_down_out(move |_, _, cx| outside_close(cx));
        if close_on_escape {
            let escape_close = on_close;
            let escape_anchor = anchor.clone();
            content = content.on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    escape_close(cx);
                    if restore_focus {
                        escape_anchor.focus_handle().focus(window, cx);
                    }
                    cx.stop_propagation();
                }
            });
        }
    }
    let content = style.apply(content);
    let floating = floating_at_with_options(
        &anchor,
        content,
        vgui::FloatingOptions {
            placement,
            ..vgui::FloatingOptions::default()
        },
    );
    show(
        open,
        floating.unwrap_or_else(|| Empty.into_any_element()),
        Empty,
    )
}

/// Wrap a trigger with click-controlled popover visibility.
pub fn popover_trigger(
    trigger: AnyElement,
    content: Vec<AnyElement>,
    style: Css,
    options: PopoverOptions,
) -> AnyElement {
    let (open, set_open) = create_signal(false);
    let (identity, _) = create_signal(Rc::new(()));
    let anchor = NodeRef::new();
    let is_open = open.get();
    let trigger_anchor = anchor.clone();
    let toggle_open = set_open.clone();

    let mut trigger_wrapper = gpui::div()
        .id(("vgui-popover-trigger", Rc::as_ptr(&identity.get()) as u64))
        .child(trigger)
        .on_click(move |_event, _window, cx| {
            toggle_open.update(cx, |open| *open = !*open);
        });
    if vgui::__bind_ref(&trigger_anchor) {
        trigger_wrapper = trigger_wrapper
            .track_focus(&trigger_anchor.focus_handle())
            .track_scroll(&trigger_anchor.scroll_handle());
    }
    let trigger_wrapper = trigger_wrapper.into_any_element();

    let on_close = options.on_close.clone();
    let close_options = PopoverOptions {
        on_close: Some(Rc::new(move |cx| {
            set_open.set(cx, false);
            if let Some(on_close) = on_close.as_ref() {
                on_close(cx);
            }
        })),
        ..options
    };
    gpui::div()
        .relative()
        .child(trigger_wrapper)
        .child(popover(PopoverProps {
            open: is_open,
            anchor,
            style,
            children: content,
            options: close_options,
        }))
        .into_any_element()
}
