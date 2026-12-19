#![cfg(not(target_family = "wasm"))]

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, Modifiers, Render, TestAppContext,
    VisualTestContext, Window,
};
use vgui_base::components::code_editor::{EditorState, Language};
use vgui_shadcn::components::code_editor::{editable_code_editor, EditorProps};

struct Root;

struct Harness<'a> {
    state: Entity<EditorState>,
    window: gpui::AnyWindowHandle,
    cx: &'a mut VisualTestContext,
}

impl Harness<'_> {
    fn text(&self) -> String {
        self.cx.read(|cx| self.state.read(cx).text())
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        self.cx.simulate_keystrokes(&keystroke_text(key, modifiers));
        self.cx.run_until_parked();
    }

    fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn ctrl(&mut self, key: &str) {
        self.key(
            key,
            Modifiers {
                control: true,
                ..Default::default()
            },
        );
    }
}

fn with_editor(text: &str, body: impl FnOnce(&mut Harness<'_>)) {
    let mut app = TestAppContext::single();
    let state = app.update(|cx| cx.new(|cx| EditorState::new(cx).with_text(text)));
    let state_for_root = state.clone();
    let (_view, cx) = app.add_window_view(move |window, cx| {
        let state = state_for_root.clone();
        vgui::VguiRoot::new(cx, window.window_handle(), move || {
            editable_code_editor(EditorProps::new(state.clone()).language(Language::Rust))
        })
    });
    let window = cx.windows()[0];
    cx.update(|window, cx| {
        let focus = state.read(cx).focus_handle().clone();
        focus.focus(window, cx);
    });
    cx.run_until_parked();
    body(&mut Harness { state, window, cx });
}

#[test]
fn keyboard_editing_undo_redo_and_find_next() {
    with_editor("one one\nthree", |h| {
        h.ctrl("a");
        h.type_text("abc");
        assert_eq!(h.text(), "abc");
        h.ctrl("z");
        assert_eq!(h.text(), "one one\nthree");
        h.key(
            "z",
            Modifiers {
                control: true,
                shift: true,
                ..Default::default()
            },
        );
        assert_eq!(h.text(), "abc");

        h.ctrl("z");
        h.ctrl("f");
        h.type_text("one");
        h.key("enter", Modifiers::default());
        let current = h.cx.read(|cx| h.state.read(cx).search.current);
        assert_eq!(current, Some(1));
        h.ctrl("h");
        h.type_text("two");
        h.key("enter", Modifiers::default());
        h.key("escape", Modifiers::default());
        h.ctrl("a");
        h.type_text("done");
        assert_eq!(h.text(), "done");
    });
}

#[test]
fn replace_all_and_multicursor_are_single_undo_steps() {
    with_editor("a a a", |h| {
        h.state.update(h.cx, |state, cx| {
            state.set_query("a", cx);
            state.search.replacement = "b".into();
            state.replace_all(cx);
        });
        assert_eq!(h.text(), "b b b");
        h.ctrl("z");
        assert_eq!(h.text(), "a a a");
        h.ctrl("y");
        assert_eq!(h.text(), "b b b");

        h.state.update(h.cx, |state, _| {
            state.selections = vec![
                vgui_base::components::code_editor::Selection::caret(0),
                vgui_base::components::code_editor::Selection::caret(2),
            ];
        });
        h.type_text("X");
        assert_eq!(h.text(), "Xb Xb b");
        h.ctrl("z");
        assert_eq!(h.text(), "b b b");
    });
}

fn keystroke_text(key: &str, modifiers: Modifiers) -> String {
    let mut prefix = String::new();
    if modifiers.control {
        prefix.push_str("ctrl-");
    }
    if modifiers.platform {
        prefix.push_str("cmd-");
    }
    if modifiers.shift {
        prefix.push_str("shift-");
    }
    if modifiers.alt {
        prefix.push_str("alt-");
    }
    format!("{prefix}{key}")
}
