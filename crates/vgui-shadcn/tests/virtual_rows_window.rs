#![cfg(not(target_family = "wasm"))]

use std::rc::Rc;

use gpui::{px, IntoElement, ParentElement, Styled};
use vgui::headless::{assert_rendered_rows, run_headless};
use vgui_shadcn::prelude::*;

fn strings(value: impl Into<String>) -> Vec<String> {
    vec![value.into()]
}

#[test]
fn hundred_thousand_row_table_materializes_only_the_viewport() {
    apply_theme(false);
    run_headless(
        || {
            let rows = (0..100_000)
                .map(|index| strings(format!("Row {index}")))
                .collect();
            let data = DataTable::new(vec![TableColumn::new("Name", 240.0)], rows)
                .viewport_height(400.0)
                .row_height(30.0);
            let (table, _state) = table(data);
            table
        },
        |win| {
            win.draw();
            assert_rendered_rows(25);
        },
    );
}

#[test]
fn large_virtual_list_materializes_only_the_visible_window() {
    apply_theme(false);
    run_headless(
        || {
            v_virtual_list(
                10_000,
                32.0,
                192.0,
                Rc::new(|index| {
                    gpui::div()
                        .h(px(32.0))
                        .child(format!("Row {index}"))
                        .into_any_element()
                }),
            )
        },
        |win| {
            win.draw();
            assert_rendered_rows(13);
        },
    );
}
