//! Native-only headless test support for base components.
//!
//! Thin wrappers over [`vgui::headless`]: the in-memory window and event
//! simulation live in the framework crate, this module only re-exports them
//! and adds the render-scope entry needed by non-window construction tests.

pub use vgui::headless::{run_headless, TestWindow};

/// Dispatch a raw key-up through the existing test context.
pub fn key_up(win: &mut TestWindow<'_>, key: &str, modifiers: gpui::Modifiers) {
    win.cx().simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke {
            modifiers,
            key: key.into(),
            key_char: None,
        },
    });
}

/// Enter a vgui render scope without spinning up a window, so component
/// constructors that allocate auto ids or signals can be smoke-tested
/// directly. Pair with [`vgui::__test_exit_render_scope`] if the test needs a
/// clean scope afterwards.
pub fn render_in_scope() {
    vgui::__test_enter_render_scope();
}
