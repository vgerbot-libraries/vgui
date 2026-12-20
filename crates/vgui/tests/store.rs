//! Integration tests for `create_store` / `Store` / `SetStore`.
//!
//! Drives a GPUI test window through multiple store updates and verifies
//! that `Store::select` provides fine-grained reactivity: a selector only
//! changes value when its slice actually changes, even though every store
//! write triggers a re-render.

#![cfg(not(target_family = "wasm"))]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{TestAppContext, VisualTestContext};
use vgui::prelude::*;
use vgui::VguiRoot;

#[derive(Clone, PartialEq, Default)]
struct AppState {
    count: i32,
    name: String,
    flag: bool,
}

struct Harness {
    set_store: Option<SetStore<AppState>>,
    last_count: i32,
    last_name: String,
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[test]
fn store_select_filters_unchanged_slices() {
    let harness = Rc::new(RefCell::new(Harness {
        set_store: None,
        last_count: 0,
        last_name: String::new(),
    }));
    let armed = Rc::new(Cell::new(false));
    let results = Rc::new(RefCell::new(Vec::new()));

    let h_render = harness.clone();
    let armed_r = armed.clone();
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|window, cx| {
        VguiRoot::new(cx, window.window_handle(), move || {
            let (store, set_store) = create_store(AppState::default());
            let count_sig = store.select(|s| s.count);
            let name_sig = store.select(|s| s.name.clone());

            {
                let mut h = h_render.borrow_mut();
                if h.set_store.is_none() {
                    h.set_store = Some(set_store.clone());
                }
            }

            if armed_r.get() {
                let mut h = h_render.borrow_mut();
                h.last_count = count_sig.get();
                h.last_name = name_sig.get();
            }

            view! { <div>{format!("{} {}", count_sig.get(), name_sig.get())}</div> }
        })
    });

    draw(cx);
    armed.set(true);

    for update in [
        StoreUpdate::Count,
        StoreUpdate::Name,
        StoreUpdate::Both,
        StoreUpdate::Flag,
    ] {
        cx.update(|_, cx| {
            let store = harness.borrow().set_store.clone();
            if let Some(ss) = store {
                match update {
                    StoreUpdate::Count => ss.update(cx, |s| s.count = 42),
                    StoreUpdate::Name => ss.update(cx, |s| s.name = "hello".to_string()),
                    StoreUpdate::Both => ss.update(cx, |s| {
                        s.count = 99;
                        s.name = "world".to_string();
                    }),
                    StoreUpdate::Flag => ss.update(cx, |s| s.flag = true),
                }
            }
        });
        draw(cx);
        let h = harness.borrow();
        results
            .borrow_mut()
            .push((h.last_count, h.last_name.clone()));
    }

    harness.borrow_mut().set_store = None;
    app.quit();

    let r = results.borrow();
    assert_eq!(r.len(), 4, "expected 4 snapshots, got {r:?}");
    assert_eq!(r[0].0, 42, "count should be 42 after step 1");
    assert_eq!(r[0].1, "", "name should still be empty after step 1");
    assert_eq!(
        r[1].0, 42,
        "count should still be 42 after name-only update (fine-grained)"
    );
    assert_eq!(r[1].1, "hello", "name should be 'hello' after step 2");
    assert_eq!(r[2].0, 99, "count should be 99 after step 3");
    assert_eq!(r[2].1, "world", "name should be 'world' after step 3");
    assert_eq!(
        r[3].0, 99,
        "count should still be 99 after flag-only update"
    );
    assert_eq!(
        r[3].1, "world",
        "name should still be 'world' after flag-only update"
    );
}

#[derive(Clone, Copy)]
enum StoreUpdate {
    Count,
    Name,
    Both,
    Flag,
}

#[test]
fn store_get_and_with_read_state() {
    let harness = Rc::new(RefCell::new(Harness {
        set_store: None,
        last_count: 0,
        last_name: String::new(),
    }));
    let armed = Rc::new(Cell::new(false));
    let results = Rc::new(RefCell::new(Vec::new()));

    let h_render = harness.clone();
    let armed_r = armed.clone();
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|window, cx| {
        VguiRoot::new(cx, window.window_handle(), move || {
            let (store, set_store) = create_store(AppState {
                count: 7,
                name: "init".to_string(),
                flag: false,
            });

            {
                let mut h = h_render.borrow_mut();
                if h.set_store.is_none() {
                    h.set_store = Some(set_store.clone());
                }
            }

            let via_get = store.get().count;
            let via_with = store.with(|s| s.name.clone());

            if armed_r.get() {
                let mut h = h_render.borrow_mut();
                h.last_count = via_get;
                h.last_name = via_with.clone();
            }

            view! { <div>{format!("{} {}", via_get, via_with)}</div> }
        })
    });

    draw(cx);
    armed.set(true);

    cx.update(|_, cx| {
        let store = harness.borrow().set_store.clone();
        if let Some(ss) = store {
            ss.update(cx, |_s| {});
        }
    });
    draw(cx);
    {
        let h = harness.borrow();
        results
            .borrow_mut()
            .push((h.last_count, h.last_name.clone()));
    }

    cx.update(|_, cx| {
        let store = harness.borrow().set_store.clone();
        if let Some(ss) = store {
            ss.set(
                cx,
                AppState {
                    count: 100,
                    name: "replaced".to_string(),
                    flag: true,
                },
            );
        }
    });
    draw(cx);
    {
        let h = harness.borrow();
        results
            .borrow_mut()
            .push((h.last_count, h.last_name.clone()));
    }

    harness.borrow_mut().set_store = None;
    app.quit();

    let r = results.borrow();
    assert_eq!(r.len(), 2, "expected 2 snapshots, got {r:?}");
    assert_eq!(r[0].0, 7, "initial count via get() should be 7");
    assert_eq!(r[0].1, "init", "initial name via with() should be 'init'");
    assert_eq!(r[1].0, 100, "count should be 100 after set()");
    assert_eq!(r[1].1, "replaced", "name should be 'replaced' after set()");
}
