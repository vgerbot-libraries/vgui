//! Native pointer and keyboard tests for the editable grid.

#![cfg(not(target_family = "wasm"))]

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    point, px, App, IntoElement, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Styled, TestAppContext, VisualTestContext,
};
use vgui_shadcn::prelude::*;

const WIDTH: f32 = 600.0;
const COLUMNS: usize = 4;
const ROW_HEIGHT: f32 = 40.0;
const GAP: f32 = 8.0;

fn metrics() -> GridMetrics {
    GridMetrics::new(WIDTH, COLUMNS, ROW_HEIGHT, GAP, GAP)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.run_until_parked();
}

fn mouse_down(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>) {
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    draw(cx);
}

fn mouse_move(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>) {
    cx.simulate_event(MouseMoveEvent {
        position,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    });
    draw(cx);
}

fn mouse_up(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>) {
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
    });
    draw(cx);
}

fn key(cx: &mut VisualTestContext, key: &str, modifiers: Modifiers) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke {
            modifiers,
            key: key.into(),
            key_char: None,
        },
        is_held: false,
        prefer_character_input: false,
    });
    draw(cx);
}

fn area(id: &str, col: usize, row: usize, col_span: usize, row_span: usize) -> GridArea {
    GridArea::new(id, col, row)
        .col_span(col_span)
        .row_span(row_span)
}

fn layout_document(areas: Vec<GridArea>) -> GridLayout {
    let mut layout = GridLayout::new(COLUMNS);
    layout.compaction = GridCompaction::None;
    layout.areas = areas;
    layout
}

struct Harness {
    controller: GridController,
    events: Rc<RefCell<Vec<GridEvent>>>,
}

fn with_grid(areas: Vec<GridArea>, test: impl FnOnce(&mut VisualTestContext, Harness)) {
    apply_theme(false);
    let mut app = TestAppContext::single();
    let controller_slot = Rc::new(RefCell::new(None::<GridController>));
    let events = Rc::new(RefCell::new(Vec::<GridEvent>::new()));

    let (_view, mut cx) = app.add_window_view({
        let controller_slot = controller_slot.clone();
        let events = events.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), {
                let controller_slot = controller_slot.clone();
                let events = events.clone();
                let areas = areas.clone();
                move || {
                    let controller = GridController::new(layout_document(areas.clone()));
                    *controller_slot.borrow_mut() = Some(controller.clone());
                    let event_log = events.clone();
                    let mut props = grid_layout_props(
                        controller.clone(),
                        vec![
                            GridItem::new(
                                "a",
                                gpui::div().size_full().child("a").into_any_element(),
                            ),
                            GridItem::new(
                                "b",
                                gpui::div().size_full().child("b").into_any_element(),
                            ),
                        ],
                    );
                    props.row_height = ROW_HEIGHT;
                    props.column_gap = GAP;
                    props.row_gap = GAP;
                    props.on_event = Some(Rc::new(move |event, _cx: &mut App| {
                        event_log.borrow_mut().push(event);
                    }));
                    gpui::div().w(px(WIDTH)).child(grid_layout(props))
                }
            })
        }
    });
    draw(&mut cx);
    draw(&mut cx);

    let controller = controller_slot
        .borrow()
        .clone()
        .expect("grid controller created during render");
    test(&mut cx, Harness { controller, events });
}

fn change_count(events: &[GridEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, GridEvent::Change(_)))
        .count()
}

fn item_point(
    metrics: GridMetrics,
    area: &GridArea,
    dx: f32,
    dy: f32,
) -> gpui::Point<gpui::Pixels> {
    point(
        px(metrics.left(area.col) + dx),
        px(metrics.top(area.row) + dy),
    )
}

#[test]
fn pointer_move_commits_exact_cells_once_on_release() {
    with_grid(
        vec![area("a", 0, 0, 2, 1), area("b", 2, 0, 2, 2)],
        |cx, h| {
            let metrics = metrics();
            let start = h.controller.area("a").unwrap();
            let grab = point(px(24.0), px(12.0));
            let press = item_point(metrics, &start, grab.x.into(), grab.y.into());
            mouse_down(cx, press);
            assert!(
                h.controller.gesture_preview().is_some(),
                "pointer down should begin a move gesture"
            );
            let target = area("a", 1, 4, 2, 1);
            let moved = item_point(metrics, &target, 24.0, 12.0);
            mouse_move(cx, moved);

            let final_target = area("a", 2, 4, 2, 1);
            let final_position = item_point(metrics, &final_target, 24.0, 12.0);
            mouse_move(cx, final_position);

            assert_eq!(h.controller.area("a").unwrap(), start);
            assert_eq!(change_count(&h.events.borrow()), 0);

            mouse_up(cx, final_position);
            let released = h.controller.area("a").unwrap();
            assert_eq!((released.col, released.row), (2, 4));
            assert_eq!((released.col_span, released.row_span), (2, 1));
            assert_eq!(change_count(&h.events.borrow()), 1);
            let events = h.events.borrow();
            let Some(GridEvent::Change(document)) = events.last() else {
                panic!("expected one change event");
            };
            assert_eq!(document, &h.controller.snapshot());
            assert!(document.areas.iter().any(|area| area.id == "b"));
            drop(events);

            mouse_up(cx, final_position);
            assert_eq!(change_count(&h.events.borrow()), 1);
        },
    );
}

#[test]
fn pointer_resize_commits_exact_spans_once_on_release() {
    with_grid(
        vec![area("a", 0, 0, 2, 1), area("b", 3, 0, 1, 1)],
        |cx, h| {
            let metrics = metrics();
            let start = h.controller.area("a").unwrap();
            let press = point(
                px(metrics.left(start.col) + metrics.span_width(start.col_span) - 9.0),
                px(metrics.top(start.row) + metrics.span_height(start.row_span) - 9.0),
            );
            mouse_down(cx, press);

            let desired = area("a", 0, 0, 3, 2);
            let moved = point(
                press.x
                    + px(metrics.span_width(desired.col_span) - metrics.span_width(start.col_span)),
                press.y
                    + px(
                        metrics.span_height(desired.row_span) - metrics.span_height(start.row_span)
                    ),
            );
            mouse_move(cx, moved);
            assert_eq!(h.controller.area("a").unwrap().col_span, 2);
            assert_eq!(
                h.controller
                    .gesture_preview()
                    .and_then(|areas| areas.into_iter().find(|area| area.id == "a"))
                    .map(|area| (area.col_span, area.row_span)),
                Some((3, 2))
            );
            assert_eq!(change_count(&h.events.borrow()), 0);

            mouse_up(cx, moved);
            let released = h.controller.area("a").unwrap();
            assert_eq!((released.col_span, released.row_span), (3, 2));
            assert_eq!(change_count(&h.events.borrow()), 1);
        },
    );
}

#[test]
fn escape_restores_the_layout_captured_at_drag_start() {
    with_grid(
        vec![area("a", 0, 0, 2, 1), area("b", 2, 0, 2, 2)],
        |cx, h| {
            let metrics = metrics();
            let start = h.controller.snapshot();
            let a = h.controller.area("a").unwrap();
            let press = item_point(metrics, &a, 24.0, 12.0);
            mouse_down(cx, press);
            let target = area("a", 1, 2, 2, 1);
            let moved = item_point(metrics, &target, 24.0, 12.0);
            mouse_move(cx, moved);

            key(cx, "escape", Modifiers::default());
            assert_eq!(h.controller.snapshot(), start);

            mouse_up(cx, moved);
            assert_eq!(h.controller.snapshot(), start);
            assert_eq!(change_count(&h.events.borrow()), 0);
        },
    );
}

#[test]
fn keyboard_moves_resizes_tabs_and_stops_at_order_boundaries() {
    with_grid(
        vec![area("a", 0, 0, 1, 1), area("b", 0, 2, 1, 1)],
        |cx, h| {
            let metrics = metrics();
            let a = h.controller.area("a").unwrap();
            let press = item_point(metrics, &a, 20.0, 20.0);
            mouse_down(cx, press);
            mouse_up(cx, press);
            assert_eq!(h.controller.selected_item().as_deref(), Some("a"));
            assert_eq!(change_count(&h.events.borrow()), 0);

            key(cx, "right", Modifiers::default());
            assert_eq!(h.controller.area("a").unwrap().col, 1);
            key(
                cx,
                "down",
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
            );
            assert_eq!(h.controller.area("a").unwrap().row_span, 2);
            assert_eq!(change_count(&h.events.borrow()), 2);

            key(cx, "tab", Modifiers::default());
            assert_eq!(h.controller.selected_item().as_deref(), Some("b"));
            key(cx, "tab", Modifiers::default());
            assert_eq!(h.controller.selected_item().as_deref(), Some("b"));

            let b = h.controller.area("b").unwrap();
            let press_b = item_point(metrics, &b, 20.0, 20.0);
            mouse_down(cx, press_b);
            mouse_up(cx, press_b);
            key(
                cx,
                "tab",
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
            );
            assert_eq!(h.controller.selected_item().as_deref(), Some("a"));
            key(
                cx,
                "tab",
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
            );
            assert_eq!(h.controller.selected_item().as_deref(), Some("a"));

            let committed = h.controller.snapshot();
            key(cx, "escape", Modifiers::default());
            assert_eq!(h.controller.snapshot(), committed);
            assert_eq!(change_count(&h.events.borrow()), 2);
        },
    );
}

#[test]
fn mouse_up_without_a_final_move_commits_at_release_position() {
    with_grid(
        vec![area("a", 0, 0, 1, 1), area("b", 2, 0, 1, 1)],
        |cx, h| {
            let metrics = metrics();
            let a = h.controller.area("a").unwrap();
            let press = item_point(metrics, &a, 20.0, 20.0);
            mouse_down(cx, press);

            let target = area("a", 2, 2, 1, 1);
            let released_at = item_point(metrics, &target, 20.0, 20.0);
            mouse_up(cx, released_at);

            let released = h.controller.area("a").unwrap();
            assert_eq!((released.col, released.row), (2, 2));
            assert_eq!(change_count(&h.events.borrow()), 1);
        },
    );
}
