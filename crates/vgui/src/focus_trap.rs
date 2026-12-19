//! Application-global registry for nested modal focus traps.
//!
//! Dialogs register their content focus handle while open. The root key
//! interceptor owns Tab and Escape dispatch so nested overlays cannot advance
//! focus twice or close more than one layer per key press.

use std::collections::HashMap;
use std::rc::Rc;

use gpui::{App, FocusHandle, Global, WeakFocusHandle, Window, WindowId};

/// Identity of one focus-trap registration in a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FocusTrapId(usize);

#[derive(Clone)]
pub(crate) struct FocusTrap {
    pub content: WeakFocusHandle,
    pub restore: Option<WeakFocusHandle>,
    pub on_close: Rc<dyn Fn(&mut App)>,
}

#[derive(Default)]
struct FocusTrapGlobal {
    next_id: usize,
    windows: HashMap<WindowId, Vec<(FocusTrapId, FocusTrap)>>,
}

impl Global for FocusTrapGlobal {}

/// A registration whose lifetime is controlled by the dialog renderer.
#[derive(Clone, Copy, Debug)]
pub struct FocusTrapRegistration {
    id: FocusTrapId,
    window: WindowId,
}

impl FocusTrapRegistration {
    pub fn id(&self) -> FocusTrapId {
        self.id
    }
}

fn window_id(window: &Window) -> WindowId {
    window.window_handle().window_id()
}

fn registry(cx: &mut App) -> &mut FocusTrapGlobal {
    cx.default_global::<FocusTrapGlobal>()
}

/// Register or replace the trap identified by `id`.
pub(crate) fn register(
    window: WindowId,
    cx: &mut App,
    id: Option<FocusTrapRegistration>,
    content: &FocusHandle,
    restore: Option<&FocusHandle>,
    on_close: Rc<dyn Fn(&mut App)>,
) -> FocusTrapRegistration {
    let global = registry(cx);
    let id = match id {
        Some(id) if id.window == window => id,
        _ => {
            let id = FocusTrapId(global.next_id);
            global.next_id += 1;
            FocusTrapRegistration { id, window }
        }
    };
    let traps = global.windows.entry(window).or_default();
    if let Some((_, trap)) = traps.iter_mut().find(|(existing, _)| *existing == id.id) {
        trap.content = content.downgrade();
        if restore.is_some() {
            trap.restore = restore.map(FocusHandle::downgrade);
        }
        trap.on_close = on_close;
    } else {
        traps.push((
            id.id,
            FocusTrap {
                content: content.downgrade(),
                restore: restore.map(FocusHandle::downgrade),
                on_close,
            },
        ));
    }
    id
}

pub(crate) fn unregister(cx: &mut App, registration: FocusTrapRegistration) {
    if !cx
        .try_global::<FocusTrapGlobal>()
        .is_some_and(|global| global.windows.contains_key(&registration.window))
    {
        return;
    }
    let global = cx.global_mut::<FocusTrapGlobal>();
    let Some(traps) = global.windows.get_mut(&registration.window) else {
        return;
    };
    traps.retain(|(id, _)| *id != registration.id);
    if traps.is_empty() {
        global.windows.remove(&registration.window);
    }
}

fn active_trap(window: &Window, cx: &App) -> Option<(FocusTrapId, FocusTrap)> {
    let global = cx.try_global::<FocusTrapGlobal>()?;
    let traps = global.windows.get(&window_id(window))?;
    let focused = window.focused(cx);
    traps
        .iter()
        .rev()
        .find(|(_, trap)| {
            trap.content.upgrade().is_some_and(|content| {
                content.contains_focused(window, cx)
                    || focused.as_ref().is_some_and(|focused| content == *focused)
            })
        })
        .or_else(|| traps.last())
        .map(|(id, trap)| (*id, trap.clone()))
}

/// Handle Tab in the deepest active modal.
pub(crate) fn handle_tab(window: &mut Window, cx: &mut App, reverse: bool) -> bool {
    let Some((_, trap)) = active_trap(window, cx) else {
        return false;
    };
    let Some(content) = trap.content.upgrade() else {
        return true;
    };

    if !content.contains_focused(window, cx) {
        content.focus(window, cx);
        cx.stop_propagation();
        return true;
    }

    if reverse {
        window.focus_prev(cx);
    } else {
        window.focus_next(cx);
    }
    if !content.contains_focused(window, cx) {
        content.focus(window, cx);
        if reverse {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
        if !content.contains_focused(window, cx) {
            content.focus(window, cx);
        }
    }
    cx.stop_propagation();
    true
}

/// Close only the topmost active trap and restore its saved focus.
pub(crate) fn handle_escape(window: &mut Window, cx: &mut App) -> bool {
    let Some((_, trap)) = active_trap(window, cx) else {
        return false;
    };
    let on_close = trap.on_close.clone();
    let restore = trap.restore.clone();
    on_close(cx);
    if let Some(restore) = restore.and_then(|handle| handle.upgrade()) {
        let window_handle = window.window_handle();
        cx.defer(move |cx| {
            let _ = window_handle.update(cx, |_, window, cx| {
                restore.focus(window, cx);
            });
        });
    }
    cx.stop_propagation();
    true
}
