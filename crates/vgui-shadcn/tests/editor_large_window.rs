#![cfg(not(target_family = "wasm"))]

use gpui::{AppContext, TestAppContext};
use vgui_shadcn::prelude::*;

#[test]
fn ten_thousand_line_editor_materializes_only_visible_rows() {
    apply_theme(false);
    let mut app = TestAppContext::single();
    let source = (0..10_000)
        .map(|line| format!("fn value_{line}() {{}}"))
        .collect::<Vec<_>>()
        .join("\n");
    let state = app.update(|cx| code_editor_entity(cx, source));
    let (_view, mut cx) = app.add_window_view({
        let state = state.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), move || {
                editable_code_editor(EditorProps::new(state.clone()).height(400.0))
            })
        }
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let rendered = cx.read(|cx| state.read(cx).take_rendered_lines());
    assert!(rendered > 0, "editor rows should be materialized");
    assert!(
        rendered < 45,
        "expected viewport-bounded rows, got {rendered}"
    );
}

fn code_editor_entity(cx: &mut gpui::App, source: String) -> gpui::Entity<EditorState> {
    cx.new(|cx| {
        EditorState::new(cx)
            .with_text(source)
            .with_language(Language::Rust)
    })
}
