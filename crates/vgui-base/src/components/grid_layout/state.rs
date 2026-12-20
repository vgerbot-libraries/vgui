//! Reactive controller for a grid document and its transient interaction.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::layout::{
    move_area, normalize, resize_area, GridArea, GridCompaction, GridLayout, GridMetrics,
};
use gpui::{App, Pixels, Point};
use vgui::{create_store, NodeRef, SetStore, Store};

/// User-visible grid events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GridEvent {
    Change(GridLayout),
    Select(Option<String>),
}

/// Called when a grid layout or selection changes.
pub type GridEventHandler = Rc<dyn Fn(GridEvent, &mut App)>;
pub(crate) type EventSink = Rc<RefCell<Option<GridEventHandler>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GestureKind {
    Move,
    Resize,
}

#[derive(Clone, Debug)]
pub(crate) struct Gesture {
    pub id: String,
    pub kind: GestureKind,
    pub origin: Point<Pixels>,
    pub start: GridLayout,
    pub preview: Vec<GridArea>,
}

#[derive(Clone)]
pub(crate) struct GridState {
    pub layout: GridLayout,
    pub selected: Option<String>,
    pub keyboard_active: bool,
    pub gesture: Option<Gesture>,
    pub width: Option<f32>,
    pub root_ref: NodeRef,
    pub event_sink: EventSink,
    pub(crate) drag_enabled: Rc<Cell<bool>>,
}

impl GridState {
    fn new(layout: GridLayout) -> Self {
        let mut layout = layout;
        normalize(&mut layout);
        Self {
            layout,
            selected: None,
            keyboard_active: false,
            gesture: None,
            width: None,
            root_ref: NodeRef::new(),
            event_sink: Rc::new(RefCell::new(None)),
            drag_enabled: Rc::new(Cell::new(true)),
        }
    }
}

/// One store owns both the persisted document and transient gesture state.
#[derive(Clone)]
pub struct GridController {
    store: Store<GridState>,
    set_store: SetStore<GridState>,
}

impl GridController {
    /// Create the controller in the current VguiRoot render scope.
    pub fn new(initial: GridLayout) -> Self {
        let (store, set_store) = create_store(GridState::new(initial));
        Self { store, set_store }
    }

    pub fn snapshot(&self) -> GridLayout {
        self.store.get().layout
    }
    pub(crate) fn root_ref(&self) -> NodeRef {
        self.store.with(|state| state.root_ref.clone())
    }
    pub fn areas(&self) -> Vec<GridArea> {
        self.store.get().layout.areas
    }

    pub fn area(&self, id: &str) -> Option<GridArea> {
        self.store
            .get()
            .layout
            .areas
            .iter()
            .find(|area| area.id == id)
            .cloned()
    }

    pub fn selected_item(&self) -> Option<String> {
        self.store.get().selected
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn gesture_preview(&self) -> Option<Vec<GridArea>> {
        self.with_state(|state| {
            state
                .gesture
                .as_ref()
                .map(|gesture| gesture.preview.clone())
        })
    }

    pub(crate) fn with_state<R>(&self, f: impl FnOnce(&GridState) -> R) -> R {
        self.store.with(f)
    }

    pub(crate) fn current(&self, cx: &App) -> GridState {
        self.store.get_with(cx)
    }

    /// Replace the host-known layout. This is not a user edit and emits no event.
    pub fn set_areas(&self, areas: Vec<GridArea>, cx: &mut App) {
        self.set_store.update(cx, |state| {
            state.layout.areas = areas;
            normalize(&mut state.layout);
            state.gesture = None;
            if state
                .selected
                .as_ref()
                .is_some_and(|id| !state.layout.areas.iter().any(|area| area.id == *id))
            {
                state.selected = None;
            }
        });
    }

    pub fn set_columns(&self, columns: usize, cx: &mut App) {
        self.set_store.update(cx, |state| {
            state.layout.columns = columns.max(1);
            normalize(&mut state.layout);
            state.gesture = None;
        });
    }

    pub fn set_compaction(&self, compaction: GridCompaction, cx: &mut App) {
        self.set_store.update(cx, |state| {
            state.layout.compaction = compaction;
            normalize(&mut state.layout);
            state.gesture = None;
        });
    }

    pub fn set_prevent_collision(&self, prevent: bool, cx: &mut App) {
        self.set_store.update(cx, |state| {
            state.layout.prevent_collision = prevent;
            state.gesture = None;
        });
    }

    /// Programmatically move an area. Unlike `set_areas`, this is a command and
    /// emits one complete document when it changes.
    pub fn move_item(&self, id: &str, col: usize, row: usize, cx: &mut App) -> bool {
        let state = self.current(cx);
        let Some(areas) = move_area(&state.layout, id, col, row) else {
            return false;
        };
        self.commit_areas(areas, cx)
    }

    /// Programmatically resize an area, emitting once when it changes.
    pub fn resize_item(&self, id: &str, col_span: usize, row_span: usize, cx: &mut App) -> bool {
        let state = self.current(cx);
        let Some(areas) = resize_area(&state.layout, id, col_span, row_span) else {
            return false;
        };
        self.commit_areas(areas, cx)
    }

    /// Set selection without emitting `GridEvent::Select`.
    pub fn set_selected_item(&self, id: Option<String>, cx: &mut App) {
        self.set_store.update(cx, |state| {
            let id = id.filter(|id| state.layout.areas.iter().any(|area| area.id == *id));
            if state.selected != id {
                state.selected = id;
            }
        });
    }

    fn commit_areas(&self, areas: Vec<GridArea>, cx: &mut App) -> bool {
        let mut changed = false;
        let mut event = None;
        self.set_store.update(cx, |state| {
            if areas == state.layout.areas {
                return;
            }
            state.layout.areas = areas;
            state.gesture = None;
            changed = true;
            event = Some(GridEvent::Change(state.layout.clone()));
        });
        if let Some(event) = event {
            if let Some(on_event) = self.event_handler(cx) {
                on_event(event, cx);
            }
        }
        changed
    }

    fn event_handler(&self, cx: &App) -> Option<GridEventHandler> {
        self.current(cx).event_sink.borrow().clone()
    }

    pub(crate) fn set_event_handler(&self, handler: Option<GridEventHandler>) {
        self.store
            .with(|state| *state.event_sink.borrow_mut() = handler);
    }

    pub(crate) fn set_drag_enabled(&self, enabled: bool) {
        self.store.with(|state| state.drag_enabled.set(enabled));
    }

    pub(crate) fn select_from_user(
        &self,
        id: Option<String>,
        keyboard: bool,
        cx: &mut App,
    ) -> bool {
        let previous = self.current(cx).selected;
        let valid = id.filter(|id| {
            self.current(cx)
                .layout
                .areas
                .iter()
                .any(|area| area.id == *id)
        });
        let changed = previous != valid;
        self.set_store.update(cx, |state| {
            state.selected = valid.clone();
            state.keyboard_active = keyboard;
        });
        if changed {
            if let Some(handler) = self.event_handler(cx) {
                handler(GridEvent::Select(valid), cx);
            }
        }
        changed
    }

    pub(crate) fn begin_gesture(
        &self,
        id: &str,
        kind: GestureKind,
        origin: Point<Pixels>,
        cx: &mut App,
    ) {
        let state = self.current(cx);
        let move_allowed = kind != GestureKind::Move || state.drag_enabled.get();
        if move_allowed
            && state
                .layout
                .areas
                .iter()
                .any(|area| area.id == id && !area.locked)
        {
            self.set_store.update(cx, |state| {
                state.gesture = Some(Gesture {
                    id: id.to_string(),
                    kind,
                    origin,
                    start: state.layout.clone(),
                    preview: state.layout.areas.clone(),
                });
                state.keyboard_active = false;
            });
        }
    }

    pub(crate) fn update_pointer(
        &self,
        position: Point<Pixels>,
        metrics: GridMetrics,
        cx: &mut App,
    ) {
        let state = self.current(cx);
        let Some(gesture) = state.gesture else {
            return;
        };
        let Some(start) = gesture
            .start
            .areas
            .iter()
            .find(|area| area.id == gesture.id)
            .cloned()
        else {
            return;
        };
        let delta_x = f32::from(position.x - gesture.origin.x);
        let delta_y = f32::from(position.y - gesture.origin.y);
        let next = match gesture.kind {
            GestureKind::Move => {
                let col = metrics.column_at(metrics.left(start.col) + delta_x);
                let row = metrics.row_at(metrics.top(start.row) + delta_y);
                move_area(&gesture.start, &start.id, col, row)
            }
            GestureKind::Resize => {
                let col_span =
                    metrics.columns_spanning(metrics.span_width(start.col_span) + delta_x);
                let row_span = metrics.rows_spanning(metrics.span_height(start.row_span) + delta_y);
                resize_area(&gesture.start, &start.id, col_span, row_span)
            }
        };
        if let Some(areas) = next {
            self.set_store.update(cx, |state| {
                if let Some(gesture) = &mut state.gesture {
                    gesture.preview = areas;
                }
            });
        }
    }

    /// Release once. The callback receives at most one complete document and
    /// only when the committed areas differ from the pre-gesture document.
    pub(crate) fn end_gesture(&self, cx: &mut App) {
        let state = self.current(cx);
        let Some(gesture) = state.gesture else {
            return;
        };
        let original = gesture.start.areas;
        let preview = gesture.preview;
        self.set_store.update(cx, |state| {
            state.layout.areas = preview.clone();
            state.gesture = None;
        });
        if preview != original {
            let event = GridEvent::Change(self.snapshot());
            if let Some(handler) = self.event_handler(cx) {
                handler(event, cx);
            }
        }
    }

    /// Restore the exact document captured at gesture start and emit nothing.
    pub(crate) fn cancel_gesture(&self, cx: &mut App) -> bool {
        let state = self.current(cx);
        let Some(gesture) = state.gesture else {
            return false;
        };
        let start = gesture.start;
        self.set_store.update(cx, |state| {
            state.layout = start;
            state.gesture = None;
        });
        true
    }

    pub(crate) fn set_width(&self, width: f32, cx: &mut App) {
        let current = self.current(cx).width;
        if current.is_none_or(|old| (old - width).abs() > 0.01) {
            self.set_store.update(cx, |state| state.width = Some(width));
        }
    }

    pub(crate) fn nudge_selected(&self, col_delta: isize, row_delta: isize, cx: &mut App) -> bool {
        let state = self.current(cx);
        let Some(id) = state.selected else {
            return false;
        };
        let Some(area) = state.layout.areas.iter().find(|area| area.id == id) else {
            return false;
        };
        if area.locked {
            return false;
        }
        let (Some(col), Some(row)) = (
            area.col.checked_add_signed(col_delta),
            area.row.checked_add_signed(row_delta),
        ) else {
            return false;
        };
        self.set_store
            .update(cx, |state| state.keyboard_active = true);
        self.move_item(&id, col, row, cx)
    }

    pub(crate) fn resize_selected(&self, col_delta: isize, row_delta: isize, cx: &mut App) -> bool {
        let state = self.current(cx);
        let Some(id) = state.selected else {
            return false;
        };
        let Some(area) = state.layout.areas.iter().find(|area| area.id == id) else {
            return false;
        };
        if area.locked {
            return false;
        }
        let (Some(col_span), Some(row_span)) = (
            area.col_span.checked_add_signed(col_delta),
            area.row_span.checked_add_signed(row_delta),
        ) else {
            return false;
        };
        self.set_store
            .update(cx, |state| state.keyboard_active = true);
        self.resize_item(&id, col_span, row_span, cx)
    }

    /// Select in `(row, col)` reading order. `false` at either boundary tells
    /// the keyboard dispatcher not to handle Tab, allowing focus to leave.
    pub(crate) fn select_adjacent(
        &self,
        forward: bool,
        selectable: &std::collections::HashSet<String>,
        cx: &mut App,
    ) -> bool {
        let state = self.current(cx);
        let mut order = state
            .layout
            .areas
            .iter()
            .filter(|area| selectable.contains(&area.id))
            .cloned()
            .collect::<Vec<_>>();
        order.sort_by_key(|area| (area.row, area.col));
        if order.is_empty() {
            return false;
        }
        let current = state
            .selected
            .as_ref()
            .and_then(|id| order.iter().position(|area| area.id == *id));
        let next = match (current, forward) {
            (None, true) => 0,
            (None, false) => order.len() - 1,
            (Some(ix), true) if ix + 1 < order.len() => ix + 1,
            (Some(ix), false) if ix > 0 => ix - 1,
            (Some(_), _) => return false,
        };
        self.select_from_user(Some(order[next].id.clone()), true, cx);
        true
    }
}
