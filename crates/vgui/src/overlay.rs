use gpui::prelude::FluentBuilder;
use gpui::{
    anchored, deferred, Anchor, Display, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, Point, StatefulInteractiveElement, Styled,
};
use std::sync::Arc;

/// Per-dialog-instance focus state, cached in a reactive scope slot via
/// `get_or_create_slot`. Stored as `Arc` so deferred callbacks can capture
/// clones and read/mutate the shared state.
struct DialogFocusState {
    content_handle: FocusHandle,
    registration: std::cell::RefCell<Option<crate::focus_trap::FocusTrapRegistration>>,
    saved_focus: std::cell::RefCell<Option<FocusHandle>>,
    was_open: std::cell::RefCell<bool>,
}

/// Render `content` on a floating layer drawn after all non-deferred ancestors.
///
/// `priority` controls stacking relative to other deferred elements: higher
/// values paint on top. This is the base "portal" primitive — `dialog` and
/// `floating` wrap it with higher-level behavior.
pub fn portal(content: impl gpui::IntoElement, priority: usize) -> gpui::AnyElement {
    deferred(content).priority(priority).into_any_element()
}

/// Semantic and dismissal behavior for a modal dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogAlignment {
    #[default]
    Center,
    Start,
    End,
    Top,
    Bottom,
}

#[derive(Clone, Copy)]
pub struct DialogOptions {
    pub role: gpui::accesskit::Role,
    pub close_on_escape: bool,
    pub close_on_backdrop: bool,
    pub alignment: DialogAlignment,
}

impl Default for DialogOptions {
    fn default() -> Self {
        Self {
            role: gpui::accesskit::Role::Dialog,
            close_on_escape: true,
            close_on_backdrop: true,
            alignment: DialogAlignment::Center,
        }
    }
}

/// Render a modal dialog overlay with focus trap and focus restore.
///
/// When `open` is false, returns a hidden element with no layout impact.
/// When `open` is true, paints a full-screen semi-transparent backdrop on a
/// deferred layer (priority 100) above all non-deferred content. The backdrop
/// occludes mouse events so they never reach elements behind it.
///
/// **Focus management:**
/// - On open, the previously focused element is saved and focus moves into the
///   dialog content.
/// - Tab/Shift+Tab cycle within the dialog content (focus trap); focus cannot
///   escape to background elements.
/// - On close (Escape, click-outside, or `on_close`), focus is restored to the
///   saved element.
pub fn dialog(
    open: bool,
    on_close: impl Fn(&mut gpui::App) + 'static,
    content: impl gpui::IntoElement,
) -> gpui::AnyElement {
    dialog_with_options(open, on_close, content, DialogOptions::default())
}

/// Render a modal dialog with explicit role and dismissal behavior.
pub fn dialog_with_options(
    open: bool,
    on_close: impl Fn(&mut gpui::App) + 'static,
    content: impl gpui::IntoElement,
    options: DialogOptions,
) -> gpui::AnyElement {
    let state = crate::reactive::get_or_create_slot(|cx| {
        #[allow(clippy::arc_with_non_send_sync)]
        Arc::new(DialogFocusState {
            content_handle: cx.focus_handle(),
            registration: std::cell::RefCell::new(None),
            saved_focus: std::cell::RefCell::new(None),
            was_open: std::cell::RefCell::new(false),
        })
    });

    // Render-time focus changes are deferred until after the update cycle.
    let was_open = *state.was_open.borrow();
    if open && !was_open {
        *state.was_open.borrow_mut() = true;
        crate::reactive::with_root_cx(|cx| {
            let entity_id = cx.entity_id();
            let state = state.clone();
            cx.defer(move |cx| {
                cx.with_window(entity_id, |window, cx| {
                    *state.saved_focus.borrow_mut() = window.focused(cx);
                    window.focus(&state.content_handle, cx);
                });
            });
        });
    } else if !open && was_open {
        *state.was_open.borrow_mut() = false;
        if let Some(registration) = state.registration.borrow_mut().take() {
            crate::reactive::with_root_cx(|cx| {
                crate::focus_trap::unregister(cx, registration);
            });
        }
        crate::reactive::with_root_cx(|cx| {
            let entity_id = cx.entity_id();
            let state = state.clone();
            cx.defer(move |cx| {
                cx.with_window(entity_id, |window, cx| {
                    if let Some(saved) = state.saved_focus.borrow().as_ref() {
                        window.focus(saved, cx);
                    }
                });
            });
        });
    }

    if !open {
        let mut el = gpui::div();
        el.style().display = Some(Display::None);
        return el.into_any_element();
    }

    let on_close = Arc::new(on_close);
    let content_handle = state.content_handle.clone();
    let window = crate::reactive::get_window_handle()
        .expect("dialog must render in a window")
        .window_id();
    let restore = state.saved_focus.borrow().clone();
    let close_on_escape = options.close_on_escape;
    let escape_close = {
        let on_close = on_close.clone();
        std::rc::Rc::new(move |cx: &mut gpui::App| {
            if close_on_escape {
                on_close(cx);
            }
        })
    };
    let registration = crate::reactive::with_root_cx(|cx| {
        crate::focus_trap::register(
            window,
            cx,
            *state.registration.borrow(),
            &content_handle,
            restore.as_ref(),
            escape_close,
        )
    });
    *state.registration.borrow_mut() = Some(registration);

    deferred(
        anchored().position(Point::default()).child(
            gpui::div()
                .id("vgui-dialog-backdrop")
                .size_full()
                .bg(gpui::hsla(0., 0., 0., 0.5))
                .flex()
                .when(options.alignment == DialogAlignment::Center, |el| {
                    el.items_center().justify_center()
                })
                .when(options.alignment == DialogAlignment::Start, |el| {
                    el.items_start().justify_start()
                })
                .when(options.alignment == DialogAlignment::End, |el| {
                    el.items_end().justify_end()
                })
                .when(options.alignment == DialogAlignment::Top, |el| {
                    el.items_center().justify_start()
                })
                .when(options.alignment == DialogAlignment::Bottom, |el| {
                    el.items_center().justify_end()
                })
                .occlude()
                .child({
                    let mut dialog_content = gpui::div()
                        .id("vgui-dialog-content")
                        .role(options.role)
                        .track_focus(&content_handle);
                    if options.close_on_backdrop {
                        let on_close = on_close.clone();
                        dialog_content =
                            dialog_content.on_mouse_down_out(move |_, _, cx| on_close(cx));
                    }
                    dialog_content.child(content)
                }),
        ),
    )
    .priority(100)
    .into_any_element()
}

/// Render a positioned floating element at a window-coordinate point.
///
/// Uses `anchored()` for overflow-aware placement: if the content would extend
/// past the window edge, it snaps inside with an 8px margin. Paints on a
/// deferred layer at priority 50 (below `dialog`'s 100). No built-in dismissal
/// — add `on:mouse_down_out` to the content for click-outside behavior.
/// Preferred side and alignment for a floating layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Placement {
    #[default]
    BottomStart,
    BottomEnd,
    TopStart,
    TopEnd,
    LeftStart,
    RightStart,
}

/// Shared positioning and stacking options for floating content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingOptions {
    pub placement: Placement,
    pub offset: Point<Pixels>,
    pub margin: Pixels,
    pub priority: usize,
}

impl Default for FloatingOptions {
    fn default() -> Self {
        Self {
            placement: Placement::BottomStart,
            offset: Point {
                x: gpui::px(0.),
                y: gpui::px(4.),
            },
            margin: gpui::px(8.),
            priority: 50,
        }
    }
}

fn placement_anchor(placement: Placement) -> Anchor {
    match placement {
        Placement::BottomStart => Anchor::TopLeft,
        Placement::BottomEnd => Anchor::TopRight,
        Placement::TopStart => Anchor::BottomLeft,
        Placement::TopEnd => Anchor::BottomRight,
        Placement::LeftStart => Anchor::TopRight,
        Placement::RightStart => Anchor::TopLeft,
    }
}

/// Render floating content at a window point with explicit placement options.
pub fn floating_with_options(
    position: Point<Pixels>,
    content: impl gpui::IntoElement,
    options: FloatingOptions,
) -> gpui::AnyElement {
    deferred(
        anchored()
            .position(position)
            .anchor(placement_anchor(options.placement))
            .offset(options.offset)
            .snap_to_window_with_margin(options.margin)
            .child(content),
    )
    .priority(options.priority)
    .into_any_element()
}

/// Render floating content below a point using the default placement.
pub fn floating(position: Point<Pixels>, content: impl gpui::IntoElement) -> gpui::AnyElement {
    floating_with_options(position, content, FloatingOptions::default())
}

/// Position floating content relative to a bound anchor.
///
/// Returns `None` before the anchor's first bounds are available; callers must
/// keep rendering their trigger and retry on the next frame.
pub fn floating_at_with_options(
    anchor: &crate::NodeRef,
    content: impl gpui::IntoElement,
    options: FloatingOptions,
) -> Option<gpui::AnyElement> {
    if !anchor.is_bound() {
        return None;
    }
    let bounds = anchor.bounds();
    let point = match options.placement {
        Placement::BottomStart | Placement::BottomEnd => Point {
            x: if options.placement == Placement::BottomEnd {
                bounds.origin.x + bounds.size.width
            } else {
                bounds.origin.x
            },
            y: bounds.origin.y + bounds.size.height,
        },
        Placement::TopStart | Placement::TopEnd => Point {
            x: if options.placement == Placement::TopEnd {
                bounds.origin.x + bounds.size.width
            } else {
                bounds.origin.x
            },
            y: bounds.origin.y,
        },
        Placement::LeftStart => bounds.origin,
        Placement::RightStart => Point {
            x: bounds.origin.x + bounds.size.width,
            y: bounds.origin.y,
        },
    };
    Some(floating_with_options(point, content, options))
}

/// Render a floating element anchored below a [`crate::NodeRef`].
pub fn floating_at(anchor: &crate::NodeRef, content: impl gpui::IntoElement) -> gpui::AnyElement {
    if !anchor.is_bound() {
        return floating(Point::default(), content);
    }
    floating_at_with_options(anchor, content, FloatingOptions::default())
        .expect("bound anchor became unavailable")
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use gpui::{
        div, px, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, Keystroke, Modifiers,
        ParentElement, StatefulInteractiveElement, Styled, TestAppContext,
    };
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    /// Modal dialog focus management: opening moves focus off a background
    /// element, Escape requests close, and closing restores focus to the
    /// element focused before the dialog opened.
    #[test]
    fn dialog_moves_focus_in_and_restores_on_close() {
        let mut app = TestAppContext::single();
        let open = Rc::new(Cell::new(false));
        let closed = Rc::new(Cell::new(false));
        let outside_h: Rc<RefCell<Option<FocusHandle>>> = Rc::new(RefCell::new(None));

        let (o, oh, c_close) = (open.clone(), outside_h.clone(), closed.clone());
        let (_view, cx) = app.add_window_view(|window, cx| {
            let outside = cx.focus_handle();
            *oh.borrow_mut() = Some(outside.clone());
            crate::VguiRoot::new(cx, window.window_handle(), move || {
                let (outside, o, c_close) = (outside.clone(), o.clone(), c_close.clone());
                div()
                    .child(
                        div()
                            .id("background")
                            .track_focus(&outside)
                            .w(px(10.))
                            .h(px(10.)),
                    )
                    .child(dialog(
                        o.get(),
                        move |_| c_close.set(true),
                        div().id("dialog-body").w(px(10.)).h(px(10.)),
                    ))
                    .into_any_element()
            })
        });

        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
        };
        draw(cx);

        let outside = outside_h.borrow().as_ref().unwrap().clone();

        cx.update(|window, cx| {
            outside.focus(window, cx);
            assert!(
                outside.is_focused(window),
                "precondition: background focused"
            );
            open.set(true);
        });
        // Two passes plus a deferred-callback pump so the open transition's
        // `cx.defer` focus move executes.
        draw(cx);
        cx.update(|_, _| {});
        draw(cx);
        cx.update(|window, _cx| {
            assert!(
                !outside.is_focused(window),
                "opening the dialog must move focus off the background"
            );
        });

        // Escape while open requests dismissal through on_close.
        cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke {
                modifiers: Modifiers::default(),
                key: "escape".into(),
                key_char: None,
            },
            is_held: false,
            prefer_character_input: false,
        });
        assert!(closed.get(), "Escape must call on_close");

        // Closing restores focus to the saved background element.
        open.set(false);
        draw(cx);
        cx.update(|_, _| {});
        draw(cx);
        cx.update(|window, _cx| {
            assert!(
                outside.is_focused(window),
                "closing must restore focus to the previously focused element"
            );
        });
    }

    #[test]
    fn alert_dialog_disables_backdrop_close_but_allows_escape() {
        let mut app = TestAppContext::single();
        let closed = Rc::new(Cell::new(0u32));
        let outside_clicks = Rc::new(Cell::new(0u32));
        let (c_close, c_outside) = (closed.clone(), outside_clicks.clone());
        let (_view, cx) = app.add_window_view(|window, cx| {
            crate::VguiRoot::new(cx, window.window_handle(), move || {
                let (c_close, c_outside) = (c_close.clone(), c_outside.clone());
                div()
                    .size_full()
                    .id("alert-test-root")
                    .on_click(move |_, _, _| c_outside.set(c_outside.get() + 1))
                    .child(dialog_with_options(
                        true,
                        move |_| c_close.set(c_close.get() + 1),
                        div().id("alert-body").w(px(100.)).h(px(60.)),
                        DialogOptions {
                            role: gpui::accesskit::Role::AlertDialog,
                            close_on_escape: true,
                            close_on_backdrop: false,
                            alignment: DialogAlignment::Center,
                        },
                    ))
                    .into_any_element()
            })
        });

        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.simulate_event(gpui::MouseDownEvent {
            position: gpui::point(px(5.), px(5.)),
            modifiers: Modifiers::default(),
            button: gpui::MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        });
        assert_eq!(closed.get(), 0, "backdrop press must not close alert");

        cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke {
                modifiers: Modifiers::default(),
                key: "escape".into(),
                key_char: None,
            },
            is_held: false,
            prefer_character_input: false,
        });
        assert_eq!(closed.get(), 1, "Escape closes exactly once");
    }
}
