//! Native interaction tests for stable dock instances.

#![cfg(not(target_family = "wasm"))]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    point, px, App, IntoElement, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, TestAppContext, VisualTestContext,
};
use vgui_shadcn::prelude::*;

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.run_until_parked();
}

fn mouse_down(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_event(MouseDownEvent {
        position: point(px(x), px(y)),
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    draw(cx);
}

fn mouse_up(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_event(MouseUpEvent {
        position: point(px(x), px(y)),
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
    });
    draw(cx);
}

fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    mouse_down(cx, x, y);
    mouse_up(cx, x, y);
}

fn drag(cx: &mut VisualTestContext, x0: f32, y0: f32, x1: f32, y1: f32) {
    mouse_down(cx, x0, y0);
    cx.simulate_event(MouseMoveEvent {
        position: point(px(x1), px(y1)),
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    });
    draw(cx);
    mouse_up(cx, x1, y1);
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

fn test_layout(with_edge: bool) -> DockLayout {
    let center = DockNode::horizontal(
        "root",
        DockNode::leaf(
            "left-leaf",
            vec![
                DockPanelState::new("p1", "alpha"),
                DockPanelState::new("p2", "beta"),
            ],
        ),
        DockNode::leaf("right-leaf", vec![DockPanelState::new("p3", "gamma")]),
        0.5,
    );
    let mut layout = DockLayout::new(center);
    if with_edge {
        layout.left = EdgeDock::open(DockNode::leaf(
            "edge-leaf",
            vec![DockPanelState::new("edge-panel", "edge")],
        ));
    }
    layout
}

fn registry() -> DockPanelRegistry {
    let mut registry = DockPanelRegistry::new();
    for name in ["alpha", "beta", "gamma", "edge"] {
        registry.register(name, move |context: DockPanelBuildContext, _, _| {
            let id = context.id;
            PanelView::new(
                name,
                Rc::new(move || gpui::div().child(format!("{name}:{id}")).into_any_element()),
            )
        });
    }
    registry
}

struct Harness {
    controller: DockController,
    changes: Rc<Cell<usize>>,
    detached: Rc<RefCell<Vec<String>>>,
}

fn update(cx: &mut VisualTestContext, f: impl FnOnce(&mut App)) {
    cx.update(|_window, app| f(app));
}

fn mount(layout: DockLayout, test: impl FnOnce(&mut VisualTestContext, Harness)) {
    apply_theme(false);
    let mut app = TestAppContext::single();
    let slot = Rc::new(RefCell::new(None::<DockController>));
    let changes = Rc::new(Cell::new(0usize));
    let detached = Rc::new(RefCell::new(Vec::<String>::new()));
    let (_view, mut cx) = app.add_window_view({
        let slot = slot.clone();
        let changes = changes.clone();
        let detached = detached.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), {
                let slot = slot.clone();
                let changes = changes.clone();
                let detached = detached.clone();
                move || {
                    let controller = DockController::new(layout.clone());
                    *slot.borrow_mut() = Some(controller.clone());
                    let change_count = changes.clone();
                    let detach_ids = detached.clone();
                    let area = dock_area(controller.clone(), registry(), 600.0, 360.0)
                        .on_change(move |_, _| change_count.set(change_count.get() + 1))
                        .on_detach_request(move |id, _| detach_ids.borrow_mut().push(id));
                    dock(area)
                }
            })
        }
    });
    draw(&mut cx);
    let controller = slot.borrow().clone().expect("controller created");
    test(
        &mut cx,
        Harness {
            controller,
            changes,
            detached,
        },
    );
}

#[test]
fn close_button_removes_only_instance_and_persists_once() {
    mount(test_layout(false), |cx, harness| {
        // The active first tab is p1; its close control is at the tab's right edge.
        click(cx, 96., 15.);
        let layout = harness.controller.snapshot();
        assert!(layout.panel("p1").is_none());
        assert!(layout.panel("p2").is_some());
        assert!(layout.panel("p3").is_some());
        assert_eq!(harness.changes.get(), 1);

        // p2 becomes active and occupies the first tab slot.
        click(cx, 96., 15.);
        let layout = harness.controller.snapshot();
        assert!(layout.panel("p2").is_none());
        assert!(layout.panel("p3").is_some());
        assert_eq!(harness.changes.get(), 2);
    });
}

#[test]
fn dragging_tab_to_other_leaf_moves_panel_instance() {
    mount(test_layout(false), |cx, harness| {
        drag(cx, 50., 15., 450., 150.);
        let layout = harness.controller.snapshot();
        assert_eq!(
            layout
                .panels()
                .iter()
                .filter(|panel| panel.id == "p1")
                .count(),
            1
        );
        let right = find_leaf(&layout, "right-leaf")
            .and_then(leaf_panels)
            .unwrap();
        assert!(right.iter().any(|panel| panel.id == "p1"));
        assert_eq!(harness.changes.get(), 1);
        let json = harness.controller.to_json_string().unwrap();
        let restored = DockLayout::from_json_str(&json).unwrap();
        assert_eq!(restored, layout);
    });
}

#[test]
fn edge_open_close_and_zoom_are_transient() {
    mount(test_layout(true), |cx, harness| {
        assert_eq!(harness.controller.snapshot().left.root.is_some(), true);
        assert_eq!(harness.changes.get(), 0);

        let size = harness.controller.snapshot().left.size;
        click(cx, 96., 15.);
        let layout = harness.controller.snapshot();
        assert!(!layout.left.open);
        assert!(layout.left.root.is_none());
        assert_eq!(layout.left.size, size);

        click(cx, 11., 180.);
        assert!(harness.controller.snapshot().left.open);
        assert!(harness.controller.snapshot().left.root.is_some());

        update(cx, |app| {
            assert!(harness.controller.toggle_zoom("left-leaf", app));
        });
        draw(cx);
        assert_eq!(
            harness.controller.zoomed_leaf().as_deref(),
            Some("left-leaf")
        );
        update(cx, |app| harness.controller.exit_zoom(app));
        draw(cx);
        assert_eq!(harness.controller.zoomed_leaf(), None);
        assert_eq!(harness.changes.get(), 1, "only close is a document change");
    });
}
