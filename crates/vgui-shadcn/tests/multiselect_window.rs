//! Native interaction tests for controlled multi-select popups, selection
//! limits and asynchronous selected-title caches.

#![cfg(not(target_family = "wasm"))]

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{px, IntoElement, ParentElement, Styled};
use vgui::headless::run_headless;
use vgui_shadcn::prelude::*;

const FIRST_OPTION_Y: f32 = 58.;
const SECOND_OPTION_Y: f32 = 90.;
const THIRD_OPTION_Y: f32 = 122.;

fn options() -> Vec<SelectItem<u8>> {
    vec![
        SelectItem::new("Alpha", 1),
        SelectItem::new("Beta", 2),
        SelectItem::new("Gamma", 3),
    ]
}

#[test]
fn clicking_options_keeps_popup_open_and_emits_each_complete_value() {
    apply_theme(false);
    let changes = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));

    run_headless(
        {
            let changes = changes.clone();
            move || {
                let (value, set_value) = vgui::create_signal(Vec::<u8>::new());
                let props = ShadcnMultiSelectProps::new(
                    options(),
                    value.get(),
                    Rc::new({
                        let changes = changes.clone();
                        move |next, cx| {
                            changes.borrow_mut().push(next.clone());
                            set_value.set(cx, next);
                        }
                    }),
                )
                .placeholder("Choose fruits")
                .accessibility_label("Fruits");
                gpui::div()
                    .w(px(400.))
                    .child(multi_select(props))
                    .into_any_element()
            }
        },
        |window| {
            window.draw();
            window.click(20., 16.);
            window.draw();

            window.click(20., FIRST_OPTION_Y);
            window.draw();
            assert_eq!(changes.borrow().last().map(Vec::as_slice), Some(&[1][..]));

            // The popup must still be open: this second option click adds 2
            // rather than being swallowed by a closed trigger.
            window.click(20., SECOND_OPTION_Y);
            window.draw();
            assert_eq!(
                changes.borrow().last().map(Vec::as_slice),
                Some(&[1, 2][..])
            );

            window.key_down("escape", gpui::Modifiers::default());
            window.draw();

            // Focus returns to the trigger; Enter reopens and Enter on the
            // highlighted selected Beta toggles it off without closing.
            window.key_down("enter", gpui::Modifiers::default());
            window.draw();
            window.key_down("enter", gpui::Modifiers::default());
            window.draw();
            assert_eq!(changes.borrow().last().map(Vec::as_slice), Some(&[1][..]));
        },
    );

    assert_eq!(&*changes.borrow(), &[vec![1], vec![1, 2], vec![1]]);
}

#[test]
fn chip_remove_emits_without_opening_the_popup() {
    apply_theme(false);
    let changes = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));

    run_headless(
        {
            let changes = changes.clone();
            move || {
                let props = ShadcnMultiSelectProps::new(
                    options(),
                    vec![1],
                    Rc::new({
                        let changes = changes.clone();
                        move |next, _cx| changes.borrow_mut().push(next)
                    }),
                )
                .render_chip(|item| gpui::div().w(px(24.)).child(item.title().to_string()));
                gpui::div()
                    .w(px(400.))
                    .child(multi_select(props))
                    .into_any_element()
            }
        },
        |window| {
            window.draw();
            // Trigger padding 12 + chip padding-left 7 + label 24 + gap 4,
            // with the 16px remove affordance centered at +8.
            window.click(55., 16.);
            window.draw();
            assert_eq!(changes.borrow().last().map(Vec::as_slice), Some(&[][..]));

            // If remove had bubbled to the trigger, the popup would be open
            // and this click would add Alpha. It must remain closed instead.
            window.click(20., FIRST_OPTION_Y);
            window.draw();
        },
    );

    assert_eq!(&*changes.borrow(), &[Vec::<u8>::new()]);
}

#[test]
fn max_selected_blocks_additions_but_allows_toggling_a_selected_option() {
    apply_theme(false);
    let changes = Rc::new(RefCell::new(Vec::<Vec<u8>>::new()));

    run_headless(
        {
            let changes = changes.clone();
            move || {
                let (value, set_value) = vgui::create_signal(vec![1u8, 2]);
                let props = ShadcnMultiSelectProps::new(
                    options(),
                    value.get(),
                    Rc::new({
                        let changes = changes.clone();
                        move |next, cx| {
                            changes.borrow_mut().push(next.clone());
                            set_value.set(cx, next);
                        }
                    }),
                )
                .max_selected(2)
                .clearable(true);
                gpui::div()
                    .w(px(400.))
                    .child(multi_select(props))
                    .into_any_element()
            }
        },
        |window| {
            window.draw();
            window.click(20., 16.);
            window.draw();

            window.click(20., THIRD_OPTION_Y);
            window.draw();
            assert!(
                changes.borrow().is_empty(),
                "a third value must not be emitted at the cap"
            );

            // Alpha is already selected, so clicking it removes it even while
            // two values occupy the selection limit.
            window.click(20., FIRST_OPTION_Y);
            window.draw();
            assert_eq!(changes.borrow().last().map(Vec::as_slice), Some(&[2][..]));

            window.click(20., THIRD_OPTION_Y);
            window.draw();
            assert_eq!(
                changes.borrow().last().map(Vec::as_slice),
                Some(&[2, 3][..]),
                "a free slot permits another addition"
            );
        },
    );
}

#[test]
fn selected_items_cache_supplies_titles_for_async_values() {
    apply_theme(false);
    let rendered_titles = Rc::new(RefCell::new(Vec::<String>::new()));

    run_headless(
        {
            let rendered_titles = rendered_titles.clone();
            move || {
                let props = ShadcnMultiSelectProps::new(
                    Vec::<SelectItem<u32>>::new(),
                    vec![42],
                    Rc::new(|_, _| {}),
                )
                .selected_items(vec![SelectItem::new("Loaded asynchronously", 42)])
                .load_state(SelectLoadState::Loading)
                .render_chip({
                    let rendered_titles = rendered_titles.clone();
                    move |item| {
                        rendered_titles.borrow_mut().push(item.title().to_string());
                        gpui::div().child(item.title().to_string())
                    }
                });
                gpui::div()
                    .w(px(400.))
                    .child(multi_select(props))
                    .into_any_element()
            }
        },
        |window| {
            window.draw();
            window.draw();
        },
    );

    assert!(
        rendered_titles
            .borrow()
            .iter()
            .any(|title| title == "Loaded asynchronously"),
        "selected value absent from current items should use cached title; saw {:?}",
        &*rendered_titles.borrow()
    );
}
