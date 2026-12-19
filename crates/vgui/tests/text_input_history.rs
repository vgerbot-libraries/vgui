#![cfg(not(target_family = "wasm"))]

use gpui::{
    div, AppContext, Context, Entity, EntityInputHandler, Focusable, IntoElement, Modifiers,
    ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window,
};
use vgui::{TextInput, TextInputProps, TextKind};

fn props(value: &str, multiline: bool) -> TextInputProps {
    TextInputProps {
        kind: TextKind::Text,
        multiline,
        value: value.into(),
        placeholder: None,
        disabled: false,
        readonly: false,
        min: None,
        max: None,
        step: None,
        on_input: None,
        on_change: None,
        style: None,
        class: None,
        id: None,
        tabindex: None,
        required: false,
        pattern: None,
        minlength: None,
        maxlength: None,
        list: None,
        rows: None,
        aria: Default::default(),
        role: None,
    }
}

struct Root {
    input: Entity<TextInput>,
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.input.clone())
    }
}

struct Harness<'a> {
    input: Entity<TextInput>,
    window: gpui::AnyWindowHandle,
    cx: &'a mut VisualTestContext,
}

impl Harness<'_> {
    fn text(&self) -> String {
        self.cx
            .read_entity(&self.input, |input, _| input.text().to_string())
    }

    fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        self.cx.simulate_keystrokes(&keystroke_text(key, modifiers));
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

    fn shift(&mut self, key: &str) {
        self.key(
            key,
            Modifiers {
                shift: true,
                ..Default::default()
            },
        );
    }

    fn undo(&mut self) {
        self.ctrl("z");
    }

    fn redo(&mut self) {
        self.key(
            "z",
            Modifiers {
                control: true,
                shift: true,
                ..Default::default()
            },
        );
    }

    fn update<R>(&mut self, f: impl FnOnce(&mut TextInput, &mut Context<TextInput>) -> R) -> R {
        self.input.update(self.cx, f)
    }

    fn update_window<R>(
        &mut self,
        f: impl FnOnce(&mut TextInput, &mut Window, &mut Context<TextInput>) -> R,
    ) -> R {
        let input = self.input.clone();
        self.cx
            .update_window(self.window, move |_, window, cx| {
                input.update(cx, |input, cx| f(input, window, cx))
            })
            .unwrap()
    }
}

fn with_harness(value: &str, multiline: bool, body: impl FnOnce(&mut Harness<'_>)) {
    let mut app = TestAppContext::single();
    let (root, cx) = app.add_window_view(|_, cx| Root {
        input: cx.new(|cx| {
            let mut input = TextInput::new(cx);
            input.sync_from_props(props(value, multiline), cx);
            input
        }),
    });
    let input = cx.read_entity(&root, |root, _| root.input.clone());
    let window = cx.windows()[0];
    cx.update(|window, cx| {
        let focus = input.read(cx).focus_handle(cx);
        focus.focus(window, cx);
    });
    cx.run_until_parked();
    body(&mut Harness { input, window, cx });
}

#[test]
fn continuous_typing_coalesces_and_movement_starts_a_new_group() {
    with_harness("", false, |h| {
        h.type_text("abc");
        assert_eq!(h.text(), "abc");
        h.undo();
        assert_eq!(h.text(), "");
        h.redo();
        assert_eq!(h.text(), "abc");

        h.ctrl("left");
        h.type_text("X");
        assert_eq!(h.text(), "Xabc");
        h.undo();
        assert_eq!(h.text(), "abc");
        h.undo();
        assert_eq!(h.text(), "");
    });
}

#[test]
fn undo_then_new_edit_clears_redo_and_redo_restores_selection() {
    with_harness("", false, |h| {
        h.type_text("one");
        h.undo();
        h.type_text("two");
        h.redo();
        assert_eq!(h.text(), "two");
        h.undo();
        assert_eq!(h.text(), "");
        h.redo();
        assert_eq!(h.text(), "two");

        h.key("home", Modifiers::default());
        h.shift("right");
        h.shift("right");
        let (anchor, cursor) = h.update(|input, _| (input.anchor_offset(), input.cursor_offset()));
        assert_eq!((anchor, cursor), (0, 2));
        h.type_text("Z");
        assert_eq!(h.text(), "Zo");
        h.undo();
        assert_eq!(h.text(), "two");
        let range = h.update(|input, _| input.selection_range());
        assert_eq!(range, 0..2);
    });
}

#[test]
fn repeated_shift_navigation_keeps_original_anchor() {
    with_harness("abcd", false, |h| {
        h.ctrl("a");
        h.key("left", Modifiers::default());
        h.shift("right");
        h.shift("right");
        h.shift("left");
        let (anchor, cursor, range) = h.update(|input, _| {
            (
                input.anchor_offset(),
                input.cursor_offset(),
                input.selection_range(),
            )
        });
        assert_eq!(anchor, 0);
        assert_eq!(cursor, 1);
        assert_eq!(range, 0..1);
    });
}

#[test]
fn emoji_ime_selection_uses_utf8_boundaries() {
    with_harness("😀a", false, |h| {
        h.update_window(|input, window, cx| {
            input.replace_text_in_range(Some(0..0), "", window, cx);
            input.replace_and_mark_text_in_range(None, "🙂", Some(0..2), window, cx);
        });
        assert_eq!(h.text(), "🙂😀a");
        let range = h.update(|input, _| input.selection_range());
        assert_eq!(range, 0..4);
    });
}

#[test]
fn external_reset_clears_history_and_maxlength_still_applies() {
    with_harness("abc", false, |h| {
        h.type_text("d");
        h.undo();
        assert_eq!(h.text(), "abc");

        h.update(|input, cx| {
            let mut next = props("external", false);
            next.value = "external".into();
            input.sync_from_props(next, cx);
        });
        h.undo();
        assert_eq!(h.text(), "external");

        h.update_window(|input, window, cx| {
            let mut next = props("external", false);
            next.maxlength = Some(9);
            input.sync_from_props(next, cx);
            let end = input.text().len();
            input.replace_text_in_range(Some(end..end), "", window, cx);
        });
        h.type_text("123");
        assert_eq!(h.text(), "external1");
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
