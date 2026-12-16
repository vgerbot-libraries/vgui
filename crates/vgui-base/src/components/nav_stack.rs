//! Reactive push/pop navigation history.

use gpui::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Window,
};
use vgui::{create_signal, next_auto_id, Css, ReadSignal, WriteSignal};

/// Handle to a reactive page stack. Cloneable; all clones share one stack.
#[derive(Clone)]
pub struct NavStack<T: Clone + PartialEq + 'static> {
    read: ReadSignal<Vec<T>>,
    write: WriteSignal<Vec<T>>,
}

impl<T: Clone + PartialEq + 'static> NavStack<T> {
    /// Start a stack rooted at `root`.
    pub fn new(root: T) -> Self {
        let (read, write) = create_signal(vec![root]);
        Self { read, write }
    }

    /// Number of pages currently on the stack (always at least one).
    pub fn depth(&self) -> usize {
        self.read.get().len()
    }

    /// Whether there is a page to go back to.
    pub fn can_pop(&self) -> bool {
        self.read.get().len() > 1
    }

    /// The top page, if any.
    pub fn current(&self) -> Option<T> {
        self.read.get().last().cloned()
    }

    /// Push a new page on top.
    pub fn push(&self, cx: &mut App, page: T) {
        let mut pages = self.read.get();
        pages.push(page);
        self.write.set(cx, pages);
    }

    /// Pop the top page. The root page is never removed; returns the popped
    /// page when one was removed.
    pub fn pop(&self, cx: &mut App) -> Option<T> {
        let mut pages = self.read.get();
        if pages.len() <= 1 {
            return None;
        }
        let popped = pages.pop();
        self.write.set(cx, pages);
        popped
    }

    /// Collapse the stack back to a single root page.
    pub fn reset(&self, cx: &mut App, root: T) {
        self.write.set(cx, vec![root]);
    }
}

/// Render the page on top of `stack`.
pub fn nav_stack<T, F>(stack: NavStack<T>, render: F) -> AnyElement
where
    T: Clone + PartialEq + 'static,
    F: Fn(&T, usize) -> AnyElement + 'static,
{
    let pages = stack.read.get();
    let depth = pages.len();
    match pages.last() {
        Some(page) => render(page, depth),
        None => gpui::Empty.into_any_element(),
    }
}

/// Render a back button that pops `stack`, or nothing at the root.
pub fn nav_back_button<T: Clone + PartialEq + 'static>(
    stack: NavStack<T>,
    label: impl Into<String>,
    style: Css,
) -> AnyElement {
    let label: String = label.into();
    if !stack.can_pop() {
        return gpui::Empty.into_any_element();
    }
    let for_click = stack.clone();
    let button = gpui::div()
        .id(("nav-back", next_auto_id()))
        .role(gpui::accesskit::Role::Button)
        .tab_index(0)
        .on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
            for_click.pop(cx);
        })
        .child(label);
    style.apply(button).into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::test_support::run_headless;

    #[test]
    fn push_pop_and_reset_preserve_the_root() {
        let created = Rc::new(RefCell::new(None::<NavStack<u32>>));
        let render_created = created.clone();
        run_headless(
            move || {
                let stack = NavStack::new(0);
                *render_created.borrow_mut() = Some(stack.clone());
                nav_stack(stack, |page, _depth| {
                    gpui::div().child(page.to_string()).into_any_element()
                })
            },
            |win| {
                win.draw();
                let stack = created.borrow().clone().expect("stack created");
                assert_eq!(stack.depth(), 1);
                assert!(!stack.can_pop());
                assert_eq!(stack.current(), Some(0));
                assert!(win.cx().update(|_, cx| stack.pop(cx)).is_none());

                win.cx().update(|_, cx| {
                    stack.push(cx, 1);
                    stack.push(cx, 2);
                });
                assert_eq!(stack.depth(), 3);
                assert!(stack.can_pop());
                assert_eq!(stack.current(), Some(2));
                win.draw();

                let popped = win.cx().update(|_, cx| stack.pop(cx));
                assert_eq!(popped, Some(2));
                assert_eq!(stack.current(), Some(1));

                win.cx().update(|_, cx| stack.reset(cx, 9));
                assert_eq!(stack.depth(), 1);
                assert!(!stack.can_pop());
                assert_eq!(stack.current(), Some(9));
            },
        );
    }
}
