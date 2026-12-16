//! Push/pop navigation stack.
//!
//! Unlike the URL-based [`vgui::Router`], a [`NavStack`] keeps an in-memory
//! stack of pages (history). [`NavStack::push`] opens a new page,
//! [`NavStack::pop`] returns to the previous one, and [`nav_stack`] renders the
//! page on top. Reads of the stack subscribe the render scope, so pushing or
//! popping re-renders automatically.

use gpui::AnyElement;
use vgui::css;

pub use vgui_base::components::nav_stack::NavStack;

/// Render the page on top of `stack`.
///
/// `render(page, depth)` builds the element for a page; `depth` is the current
/// stack depth (1 at the root), useful for showing a back button.
pub fn nav_stack<T, F>(stack: NavStack<T>, render: F) -> AnyElement
where
    T: Clone + PartialEq + 'static,
    F: Fn(&T, usize) -> AnyElement + 'static,
{
    vgui_base::components::nav_stack::nav_stack(stack, render)
}

/// Convenience: a back button that pops `stack`. Renders nothing (an empty
/// element) when the stack is at its root, so callers can always mount it.
pub fn nav_back_button<T: Clone + PartialEq + 'static>(
    stack: NavStack<T>,
    label: impl Into<String>,
) -> AnyElement {
    vgui_base::components::nav_stack::nav_back_button(
        stack,
        label,
        css! {
            color: var(--muted-foreground);
            font-size: 13px;
            padding: 4px 8px;
            cursor: pointer;
        },
    )
}
