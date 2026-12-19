#![cfg(not(target_family = "wasm"))]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    point, px, AppContext, Context, Entity, IntoElement, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, Render, TestAppContext, VisualTestContext, Window,
};
use vgui_shadcn::prelude::*;

struct Root;

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, x: f32, y: f32, modifiers: Modifiers) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, modifiers);
    cx.simulate_click(point(px(x), px(y)), modifiers);
    cx.run_until_parked();
}

fn with_diff(old: &str, new: &str, body: impl FnOnce(&mut VisualTestContext, Entity<DiffState>)) {
    apply_theme(false);
    let mut app = TestAppContext::single();
    let state = app.update(|cx| cx.new(|cx| DiffState::new(old, new, cx)));
    let state_for_root = state.clone();
    let (_view, cx) = app.add_window_view(move |window, cx| {
        let state = state_for_root.clone();
        vgui::VguiRoot::new(cx, window.window_handle(), move || {
            diff_viewer_props(DiffViewerProps::new(state.clone()).height(180.))
        })
    });
    draw(cx);
    body(cx, state);
}

#[test]
fn large_diff_materializes_only_visible_rows() {
    let old = (0..20_000)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut new_lines = (0..20_000)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>();
    new_lines[9_000] = "changed".to_string();
    let new = new_lines.join("\n");

    with_diff(&old, &new, |cx, state| {
        cx.update(|_, cx| state.read(cx).take_rendered_rows());
        draw(cx);
        let rendered = cx.update(|_, cx| state.read(cx).take_rendered_rows());
        assert!(
            rendered < 40,
            "only the viewport and overdraw should render, got {rendered}"
        );
        assert_eq!(cx.read(|app| state.read(app).rows().len()), 20_000);
    });
}

#[test]
fn line_click_uses_its_own_side_and_alt_requests_annotation() {
    let clicked = Rc::new(RefCell::new(Vec::<DiffLinePosition>::new()));
    let annotations = Rc::new(Cell::new(0usize));
    let clicked_for_state = clicked.clone();
    let annotations_for_state = annotations.clone();
    with_diff("old\n", "new\n", |cx, state| {
        cx.update(|_, cx| {
            state.update(cx, |state, _| {
                let clicked = clicked_for_state.clone();
                state.on_line_click(move |position, _| clicked.borrow_mut().push(position));
                let annotations = annotations_for_state.clone();
                state.on_add_annotation(move |_, _| annotations.set(annotations.get() + 1));
            });
        });
        draw(cx);

        // First source row begins below the 34px header. Both split cells are
        // present; a unified row reports only the side being displayed.
        click(cx, 30., 48., Modifiers::default());
        let positions = clicked.borrow().clone();
        assert_eq!(positions.len(), 1);
        assert_eq!(positions[0].side, DiffSide::Old);
        assert_eq!(positions[0].line, 1);

        click(
            cx,
            30.,
            48.,
            Modifiers {
                alt: true,
                ..Default::default()
            },
        );
        assert_eq!(annotations.get(), 1);
    });
}

#[test]
fn context_fold_expands_and_layout_toggles() {
    let old = (0..30)
        .map(|i| format!("line{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let new = old.replace("line15", "changed");
    with_diff(&old, &new, |cx, state| {
        let initial_items = cx.read(|app| state.read(app).view_items().len());
        assert!(initial_items < 30);
        let fold = cx.read(|app| {
            state
                .read(app)
                .view_items()
                .iter()
                .find_map(|item| match item {
                    DiffViewItem::Fold { start, len } => Some((*start, *len)),
                    _ => None,
                })
                .expect("collapsed unchanged region")
        });
        cx.update(|_, cx| state.update(cx, |state, cx| state.toggle_fold(fold.0, cx)));
        draw(cx);
        assert!(cx.read(|app| state.read(app).view_items().len()) > initial_items);

        cx.update(|_, cx| state.update(cx, |state, cx| state.set_layout(DiffLayout::Split, cx)));
        draw(cx);
        assert_eq!(cx.read(|app| state.read(app).layout()), DiffLayout::Split);
        cx.update(|_, cx| state.update(cx, |state, cx| state.expand_all(cx)));
        assert_eq!(cx.read(|app| state.read(app).view_items().len()), 30);
    });
}

#[test]
fn annotations_are_inserted_below_target_row() {
    with_diff("one\ntwo", "one\nchanged", |cx, state| {
        let position = DiffLinePosition::new(DiffSide::New, 2);
        cx.update(|_, cx| {
            state.update(cx, |state, cx| {
                state.add_annotation(DiffAnnotation::new(position.clone(), "review"), cx)
            })
        });
        let annotation_rows = cx.read(|app| {
            state
                .read(app)
                .view_items()
                .iter()
                .filter(|item| matches!(item, DiffViewItem::Annotation(p) if *p == position))
                .count()
        });
        assert_eq!(annotation_rows, 1);
    });
}
