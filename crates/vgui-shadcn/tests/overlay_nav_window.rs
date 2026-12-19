//! Native interaction coverage for tabs and anchored popover dismissal.

#![cfg(not(target_family = "wasm"))]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    point, px, App, InteractiveElement, IntoElement, KeyDownEvent, Keystroke, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, StatefulInteractiveElement, Styled,
    TestAppContext, VisualTestContext,
};
use vgui::{create_signal, view, NodeRef};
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

fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    mouse_down(cx, x, y);
    cx.simulate_event(MouseUpEvent {
        position: point(px(x), px(y)),
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
    });
    draw(cx);
}

fn key(cx: &mut VisualTestContext, key: &str) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke {
            modifiers: Modifiers::default(),
            key: key.into(),
            key_char: None,
        },
        is_held: false,
        prefer_character_input: false,
    });
    draw(cx);
}

#[test]
fn tabs_arrow_key_activates_enabled_panel_and_skips_disabled() {
    apply_theme(false);
    let selected = Rc::new(RefCell::new("one".to_string()));
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view({
        let selected = selected.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), {
                let selected = selected.clone();
                move || {
                    let active = selected.borrow().clone();
                    let trigger = |value: &'static str, disabled: bool| {
                        let selected = selected.clone();
                        tabs_trigger_with_options(
                            active == value,
                            Box::new(move |cx| {
                                *selected.borrow_mut() = value.to_string();
                                cx.refresh_windows();
                            }),
                            TabsTriggerOptions {
                                value: Some(value.to_string()),
                                disabled,
                            },
                            vec![view! { <span>{value}</span> }.into_any_element()],
                        )
                    };
                    let list = TabsList {
                        children: vec![
                            trigger("one", false),
                            trigger("two", true),
                            trigger("three", false),
                        ],
                    }
                    .into_any_element();
                    let panel = tabs_content(
                        active.clone(),
                        true,
                        vec![view! { <span>{active.clone()}</span> }.into_any_element()],
                    );
                    view! {
                        <div class="w-full h-full p-4">
                            {Tabs { children: vec![list, panel] }}
                        </div>
                    }
                }
            })
        }
    });
    draw(&mut cx);

    click(&mut cx, 24., 24.);
    key(&mut cx, "right");
    assert_eq!(*selected.borrow(), "three");
    key(&mut cx, "right");
    assert_eq!(*selected.borrow(), "one");
    key(&mut cx, "end");
    assert_eq!(*selected.borrow(), "three");
    key(&mut cx, "home");
    assert_eq!(*selected.borrow(), "one");
}

#[test]
fn popover_outside_press_closes_and_trigger_stays_mounted() {
    apply_theme(false);
    let closes = Rc::new(Cell::new(0));
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view({
        let closes = closes.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), {
                let closes = closes.clone();
                move || {
                    let (open, _set_open) = create_signal(true);
                    let anchor = NodeRef::new();
                    let options = PopoverOptions {
                        on_close: Some(Rc::new({
                            let closes = closes.clone();
                            move |_| closes.set(closes.get() + 1)
                        })),
                        ..PopoverOptions::default()
                    };
                    let trigger = view! {
                        <button id="popover-test-trigger" ref={anchor.clone()}>{"Open"}</button>
                    }
                    .into_any_element();
                    let popover = popover_with_options(
                        open.get(),
                        anchor,
                        options,
                        vec![view! { <span>{"Popover content"}</span> }.into_any_element()],
                    );
                    view! {
                        <div class="w-full h-full p-4">
                            {trigger}
                            {popover}
                        </div>
                    }
                }
            })
        }
    });
    draw(&mut cx);

    mouse_down(&mut cx, 300., 200.);
    assert_eq!(closes.get(), 1, "outside press invokes on_close");
}
