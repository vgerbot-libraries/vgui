//! Native interaction tests for rich menu items and nested submenus.
//!
//! Menu rows are private implementation details of the component. Their
//! positions are therefore read from the current frame's painted backgrounds,
//! rather than duplicating layout constants in the test. The trigger itself
//! uses a debug selector for an exact anchor bounds assertion.

#![cfg(not(target_family = "wasm"))]

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    point, px, App, Bounds, InteractiveElement, IntoElement, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, ParentElement, Pixels, StatefulInteractiveElement, Styled,
    TestAppContext, VisualTestContext,
};
use vgui_base::components::menu::MenuItem;
use vgui_shadcn::prelude::*;

#[derive(Clone, Copy, Debug)]
struct RowCenter {
    x: f32,
    y: f32,
}

impl RowCenter {
    fn point(self) -> gpui::Point<Pixels> {
        point(px(self.x), px(self.y))
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn mouse_down(cx: &mut VisualTestContext, position: gpui::Point<Pixels>) {
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
}

fn mouse_up(cx: &mut VisualTestContext, position: gpui::Point<Pixels>) {
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
    });
}

fn click(cx: &mut VisualTestContext, position: gpui::Point<Pixels>) {
    mouse_down(cx, position);
    mouse_up(cx, position);
    draw(cx);
}

fn key(cx: &mut VisualTestContext, key: &str) {
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke {
            modifiers: Modifiers::default(),
            key: key.into(),
            key_char: None,
        },
        is_held: false,
        prefer_character_input: false,
    });
    draw(cx);
}

fn scaled_rows(cx: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
    let scale = cx.update(|window, _| window.scale_factor());
    cx.update(|window, _| {
        window
            .painted_quads()
            .into_iter()
            .map(|quad| {
                let bounds = quad.bounds;
                Bounds::new(
                    point(px(bounds.origin.x.0 / scale), px(bounds.origin.y.0 / scale)),
                    gpui::size(
                        px(bounds.size.width.0 / scale),
                        px(bounds.size.height.0 / scale),
                    ),
                )
            })
            .filter(|bounds| {
                // Each item paints its own background. Panel backgrounds and
                // the 16px icon boxes fall outside these dimensions.
                (120.0..=360.0).contains(&bounds.size.width.as_f32())
                    && (20.0..=48.0).contains(&bounds.size.height.as_f32())
            })
            .collect()
    })
}

/// Return row centers grouped by their physical column. The submenu surface
/// opens in a second column to the right of its parent.
fn row_columns(cx: &mut VisualTestContext) -> Vec<Vec<RowCenter>> {
    let rows = scaled_rows(cx);
    let mut columns: Vec<Vec<Bounds<Pixels>>> = Vec::new();
    for row in rows {
        let column = columns
            .iter_mut()
            .find(|column| (column[0].origin.x.as_f32() - row.origin.x.as_f32()).abs() <= 2.0);
        match column {
            Some(column) => column.push(row),
            None => columns.push(vec![row]),
        }
    }
    columns.sort_by(|a, b| {
        a[0].origin
            .x
            .as_f32()
            .partial_cmp(&b[0].origin.x.as_f32())
            .unwrap()
    });
    columns
        .into_iter()
        .map(|mut rows| {
            rows.sort_by(|a, b| {
                a.origin
                    .y
                    .as_f32()
                    .partial_cmp(&b.origin.y.as_f32())
                    .unwrap()
            });
            rows.into_iter()
                .map(|bounds| {
                    let center = bounds.center();
                    RowCenter {
                        x: center.x.as_f32(),
                        y: center.y.as_f32(),
                    }
                })
                .collect()
        })
        .collect()
}

fn top_level_rows(cx: &mut VisualTestContext) -> Vec<RowCenter> {
    let columns = row_columns(cx);
    assert!(
        !columns.is_empty(),
        "expected visible top-level menu rows; painted layout had no item backgrounds"
    );
    columns[0].clone()
}

fn child_rows(cx: &mut VisualTestContext) -> Vec<RowCenter> {
    let columns = row_columns(cx);
    assert!(
        columns.len() >= 2,
        "expected an open submenu column, got {} column(s)",
        columns.len()
    );
    columns[1].clone()
}

fn action(counter: Rc<Cell<u32>>) -> impl Fn(&mut App) + 'static {
    move |_| counter.set(counter.get() + 1)
}

#[derive(Clone)]
struct Harness {
    disabled: Rc<Cell<u32>>,
    child: Rc<Cell<u32>>,
    outside: Rc<Cell<u32>>,
}

fn harness<'a>(app: &'a mut TestAppContext) -> (Harness, &'a mut VisualTestContext) {
    apply_theme(false);
    let disabled = Rc::new(Cell::new(0));
    let child = Rc::new(Cell::new(0));
    let outside = Rc::new(Cell::new(0));
    let harness = Harness {
        disabled: disabled.clone(),
        child: child.clone(),
        outside: outside.clone(),
    };

    let (_view, cx) = app.add_window_view({
        let disabled = disabled.clone();
        let child = child.clone();
        let outside = outside.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), {
                let disabled = disabled.clone();
                let child = child.clone();
                let outside = outside.clone();
                move || {
                    let trigger = gpui::div()
                        .id("rich-menu-trigger")
                        .debug_selector(|| "rich-menu-trigger".to_string())
                        .w(px(120.))
                        .h(px(32.))
                        .child("Open");
                    let menu = dropdown_menu(
                        trigger.into_any_element(),
                        vec![
                            MenuItem::action("Disabled")
                                .id("disabled-action")
                                .disabled_state(true)
                                .on_action(action(disabled.clone())),
                            MenuItem::submenu(
                                "More",
                                vec![
                                    MenuItem::action("Child one")
                                        .id("child-one")
                                        .on_action(action(child.clone())),
                                    MenuItem::action("Child two")
                                        .id("child-two")
                                        .on_action(action(child.clone())),
                                ],
                            )
                            .id("more-submenu"),
                            MenuItem::action("Enabled")
                                .id("enabled-action")
                                .on_action(action(child.clone())),
                            MenuItem::action("Other")
                                .id("other-action")
                                .on_action(action(child.clone())),
                        ],
                    );
                    let outside_target = gpui::div()
                        .id("outside-target")
                        .debug_selector(|| "outside-target".to_string())
                        .absolute()
                        .left(px(320.))
                        .top(px(220.))
                        .w(px(120.))
                        .h(px(40.))
                        .on_click({
                            let outside = outside.clone();
                            move |_, _, _| outside.set(outside.get() + 1)
                        })
                        .child("Outside");
                    gpui::div().size_full().child(menu).child(outside_target)
                }
            })
        }
    });

    (harness, cx)
}

fn click_trigger(cx: &mut VisualTestContext) {
    let trigger = trigger_center(cx);
    click(cx, trigger);
}

fn trigger_center(cx: &mut VisualTestContext) -> gpui::Point<Pixels> {
    let bounds = cx
        .debug_bounds("rich-menu-trigger")
        .expect("rich menu trigger should have debug bounds");
    assert!(bounds.size.width > px(0.0) && bounds.size.height > px(0.0));
    bounds.center()
}

#[test]
fn disabled_item_does_not_activate_and_keyboard_skips_it() {
    let mut app = TestAppContext::single();
    let (harness, mut cx) = harness(&mut app);
    draw(&mut cx);

    let trigger = trigger_center(&mut cx);
    click(&mut cx, trigger);
    let rows = top_level_rows(&mut cx);
    assert_eq!(rows.len(), 4, "four top-level item rows should be laid out");

    // Row zero is explicitly disabled. A real press/release must not run its
    // action and must leave the menu open.
    click(&mut cx, rows[0].point());
    assert_eq!(harness.disabled.get(), 0);
    assert_eq!(harness.child.get(), 0);
    assert_eq!(top_level_rows(&mut cx).len(), 4);

    // The first Down from no highlight skips the disabled row and lands on
    // the enabled submenu at index 1. Enter then opens that submenu.
    key(&mut cx, "down");
    key(&mut cx, "enter");
    let children = child_rows(&mut cx);
    assert_eq!(children.len(), 2);
    assert_eq!(harness.disabled.get(), 0);

    // Escape closes only the deepest level. The parent and its sibling rows
    // remain mounted for a second Escape.
    key(&mut cx, "escape");
    assert_eq!(row_columns(&mut cx).len(), 1);
    assert_eq!(top_level_rows(&mut cx).len(), 4);
    key(&mut cx, "escape");
    assert!(row_columns(&mut cx).is_empty(), "second Escape closes menu");
    assert_eq!(harness.child.get(), 0);
}

#[test]
fn submenu_keyboard_selection_runs_action_once_and_closes_tree() {
    let mut app = TestAppContext::single();
    let (harness, mut cx) = harness(&mut app);
    draw(&mut cx);

    click_trigger(&mut cx);
    assert_eq!(top_level_rows(&mut cx).len(), 4);

    // Down selects "More"; Right opens it and focuses its first enabled row.
    key(&mut cx, "down");
    key(&mut cx, "right");
    assert_eq!(child_rows(&mut cx).len(), 2);
    key(&mut cx, "enter");

    assert_eq!(
        harness.child.get(),
        1,
        "child action should run exactly once"
    );
    assert_eq!(harness.disabled.get(), 0);
    assert!(
        row_columns(&mut cx).is_empty(),
        "activating a child should close the whole menu tree"
    );
}

#[test]
fn outside_press_closes_without_reopening_or_activating_target() {
    let mut app = TestAppContext::single();
    let (harness, mut cx) = harness(&mut app);
    draw(&mut cx);

    click_trigger(&mut cx);
    let stale_row = top_level_rows(&mut cx)[2];
    let outside_bounds = cx
        .debug_bounds("outside-target")
        .expect("outside target should have debug bounds");
    let outside = outside_bounds.center();

    // The outside mouse-down dismisses the popup and stops propagation. The
    // matching mouse-up must not produce a click on the underlying target.
    mouse_down(&mut cx, outside);
    draw(&mut cx);
    assert!(
        row_columns(&mut cx).is_empty(),
        "outside mouse-down should close the menu immediately"
    );
    mouse_up(&mut cx, outside);
    draw(&mut cx);
    assert!(row_columns(&mut cx).is_empty());
    assert_eq!(harness.outside.get(), 0, "closing press is consumed");

    // Releasing/clicking at the now-stale row location cannot hit an unmounted
    // menu item, and no new menu may open as a result of the outside input.
    click(&mut cx, stale_row.point());
    assert_eq!(harness.child.get(), 0);
    assert!(row_columns(&mut cx).is_empty());

    // An explicit trigger press still opens the menu again exactly once.
    click_trigger(&mut cx);
    assert_eq!(top_level_rows(&mut cx).len(), 4);
}
