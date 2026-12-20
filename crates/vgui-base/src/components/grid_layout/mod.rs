//! Absolute cell-grid layout with pointer and keyboard editing.
//!
//! The persisted document contains only cell positions and spans. Pixel frames
//! are derived from the measured surface width, row height and gaps.

mod layout;
mod state;

use std::rc::Rc;

use gpui::{
    point, px, AnyElement, App, ElementId, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Role,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::{Css, NodeRef};

pub use layout::{
    grid_rows, move_area, normalize, reflowed, resize_area, GridArea, GridCompaction, GridLayout,
    GridMetrics,
};
pub use state::{GridController, GridEvent, GridEventHandler};

use state::GestureKind;

/// One rendered child paired with its stable area id.
pub struct GridItem {
    pub id: String,
    pub child: AnyElement,
    pub accessibility_label: Option<String>,
    pub drag_handle_only: bool,
}

impl GridItem {
    pub fn new(id: impl Into<String>, child: AnyElement) -> Self {
        Self {
            id: id.into(),
            child,
            accessibility_label: None,
            drag_handle_only: false,
        }
    }

    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn drag_handle_only(mut self, handle_only: bool) -> Self {
        self.drag_handle_only = handle_only;
        self
    }
}

/// Presentation slots. Structural absolute positioning is not overridable.
pub struct GridStyles {
    pub root: Css,
    pub item: Css,
    pub selected: Css,
    pub dragging: Css,
    pub placeholder: Css,
    pub resize_handle: Css,
}

fn empty() -> Css {
    Css::new(|_| {})
}

impl Default for GridStyles {
    fn default() -> Self {
        Self {
            root: empty(),
            item: empty(),
            selected: empty(),
            dragging: empty(),
            placeholder: empty(),
            resize_handle: empty(),
        }
    }
}

/// Props for [`grid_layout`].
pub struct GridLayoutProps {
    pub controller: GridController,
    pub items: Vec<GridItem>,
    pub row_height: f32,
    pub column_gap: f32,
    pub row_gap: f32,
    pub draggable: bool,
    pub resizable: bool,
    pub reflow_columns: Option<usize>,
    pub accessibility_label: String,
    pub on_event: Option<GridEventHandler>,
    pub styles: GridStyles,
}

impl GridLayoutProps {
    pub fn new(controller: GridController, items: Vec<GridItem>) -> Self {
        Self {
            controller,
            items,
            row_height: 40.0,
            column_gap: 8.0,
            row_gap: 8.0,
            draggable: true,
            resizable: true,
            reflow_columns: None,
            accessibility_label: "Grid layout".to_string(),
            on_event: None,
            styles: GridStyles::default(),
        }
    }
}

/// Render the grid. Areas without items remain in the document; items without
/// areas are not drawn. Reflow is a display clone and disables all edits.
pub fn grid_layout(props: GridLayoutProps) -> AnyElement {
    let GridLayoutProps {
        controller,
        items,
        row_height,
        column_gap,
        row_gap,
        draggable,
        resizable,
        reflow_columns,
        accessibility_label,
        on_event,
        styles,
    } = props;

    controller.set_event_handler(on_event);
    controller.set_drag_enabled(reflow_columns.is_none() && draggable);
    let state = controller.with_state(|state| state.clone());
    let stored = &state.layout;
    let read_only = reflow_columns.is_some();
    let columns = reflow_columns.unwrap_or(stored.columns).max(1);
    let displayed = match reflow_columns {
        Some(columns) => reflowed(&stored.areas, columns),
        None => state
            .gesture
            .as_ref()
            .map(|gesture| gesture.preview.clone())
            .unwrap_or_else(|| stored.areas.clone()),
    };
    let rows = grid_rows(&displayed);
    let width = state.width.unwrap_or(0.0).max(0.0);
    let metrics = GridMetrics::new(width, columns, row_height, column_gap, row_gap);
    let height = metrics.surface_height(&displayed);
    let selected = state.selected.clone();
    let selectable = Rc::new(
        items
            .iter()
            .filter(|item| displayed.iter().any(|area| area.id == item.id))
            .map(|item| item.id.clone())
            .collect::<std::collections::HashSet<_>>(),
    );
    let active = state.gesture.as_ref().map(|gesture| gesture.id.clone());
    let root_ref = controller.root_ref();
    let rooted = vgui::__bind_ref(&root_ref);
    let grid_id = grid_element_id(&controller);

    let key_controller = controller.clone();
    let mut surface = gpui::div()
        .id(grid_id.clone())
        .role(Role::Grid)
        .aria_label(accessibility_label)
        .relative()
        .w_full()
        .h(px(height))
        .on_key_down(move |event: &KeyDownEvent, _window, cx| {
            let key = event.keystroke.key.as_str();
            let shift = event.keystroke.modifiers.shift;
            if key == "escape" {
                if key_controller.cancel_gesture(cx) {
                    cx.stop_propagation();
                }
                return;
            }
            if key == "tab" {
                if key_controller.select_adjacent(!shift, &selectable, cx) {
                    cx.stop_propagation();
                }
                return;
            }
            if read_only {
                return;
            }
            let (dx, dy) = match key {
                "left" => (-1, 0),
                "right" => (1, 0),
                "up" => (0, -1),
                "down" => (0, 1),
                _ => return,
            };
            let handled = if shift {
                key_controller.resize_selected(dx, dy, cx)
            } else {
                key_controller.nudge_selected(dx, dy, cx)
            };
            if handled {
                cx.stop_propagation();
            }
        });
    if rooted {
        surface = surface
            .track_focus(&root_ref.focus_handle().tab_index(0).tab_stop(true))
            .track_scroll(&root_ref.scroll_handle())
            .focusable();
    }

    let measure_controller = controller.clone();
    surface = surface.child(
        gpui::div()
            .absolute()
            .left_0()
            .top_0()
            .w_full()
            .h(px(1.0))
            .on_children_prepainted(move |bounds, _window, cx| {
                if let Some(bound) = bounds.first() {
                    measure_controller.set_width(f32::from(bound.size.width), cx);
                }
            })
            .child(gpui::div().w_full().h(px(1.0))),
    );

    if state.gesture.is_some() && !read_only {
        if let Some(gesture) = &state.gesture {
            if let Some(area) = displayed.iter().find(|area| area.id == gesture.id) {
                surface = surface.child(
                    styles
                        .placeholder
                        .apply(gpui::div().absolute())
                        .left(px(metrics.left(area.col)))
                        .top(px(metrics.top(area.row)))
                        .w(px(metrics.span_width(area.col_span)))
                        .h(px(metrics.span_height(area.row_span))),
                );
            }
        }
    }

    for item in items {
        let Some(area) = displayed.iter().find(|area| area.id == item.id) else {
            continue;
        };
        let x = metrics.left(area.col);
        let y = metrics.top(area.row);
        let width = metrics.span_width(area.col_span);
        let height = metrics.span_height(area.row_span);
        let is_selected = selected.as_ref() == Some(&item.id);
        let is_dragging = active.as_ref() == Some(&item.id);
        let can_move = !read_only && draggable && !area.locked && !item.drag_handle_only;
        let can_resize = !read_only && resizable && !area.locked;

        let down_controller = controller.clone();
        let down_id = item.id.clone();
        let down_root = root_ref.clone();
        let item_id: ElementId = (grid_id.clone(), item.id.clone()).into();
        let mut item_el = gpui::div()
            .id(item_id.clone())
            .role(Role::GridCell)
            .aria_selected(is_selected)
            .aria_row_index(area.row + 1)
            .aria_column_index(area.col + 1)
            .aria_row_count(rows)
            .aria_column_count(columns)
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx| {
                    press(&down_controller, &down_root, &down_id, window, cx);
                    if can_move {
                        begin_move(&down_controller, &down_root, &down_id, event.position, cx);
                        cx.stop_propagation();
                    }
                },
            );
        if let Some(label) = item.accessibility_label {
            item_el = item_el.aria_label(label);
        }
        if can_move {
            item_el = item_el.cursor_grab();
        }
        item_el = styles.item.clone().apply(item_el);
        if is_selected {
            item_el = styles.selected.clone().apply(item_el);
        }
        if is_dragging {
            item_el = styles.dragging.clone().apply(item_el.cursor_grabbing());
        }
        item_el = item_el.child(item.child);

        if can_resize {
            let resize_controller = controller.clone();
            let resize_id = item.id.clone();
            let resize_root = root_ref.clone();
            let handle = gpui::div()
                .id((item_id, "resize"))
                .absolute()
                .right_0()
                .bottom_0()
                .w(px(18.0))
                .h(px(18.0))
                .cursor_nwse_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    move |event: &MouseDownEvent, window, cx| {
                        press(&resize_controller, &resize_root, &resize_id, window, cx);
                        let local = surface_origin(&resize_root, event.position);
                        resize_controller.begin_gesture(
                            &resize_id,
                            GestureKind::Resize,
                            point(px(f32::from(local.x)), px(f32::from(local.y))),
                            cx,
                        );
                        cx.stop_propagation();
                    },
                );
            item_el = item_el.child(styles.resize_handle.clone().apply(handle));
        }
        surface = surface.child(item_el);
    }

    if state.gesture.is_some() && !read_only {
        let viewport_width = vgui::get_viewport_width().unwrap_or(width);
        let viewport_height = vgui::get_viewport_height().unwrap_or(height);
        if viewport_width > 0.0 && viewport_height > 0.0 {
            let move_controller = controller.clone();
            let up_controller = controller.clone();
            let move_root = root_ref.clone();
            let up_root = root_ref.clone();
            let out_controller = controller.clone();
            let layer = gpui::div()
                .w(px(viewport_width))
                .h(px(viewport_height))
                .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    let width = if move_root.is_bound() {
                        f32::from(move_root.bounds().size.width)
                    } else {
                        0.0
                    };
                    let metrics = GridMetrics::new(width, columns, row_height, column_gap, row_gap);
                    let origin = surface_origin(&move_root, event.position);
                    move_controller.update_pointer(origin, metrics, cx);
                    cx.stop_propagation();
                })
                .on_mouse_up(
                    MouseButton::Left,
                    move |event: &MouseUpEvent, _window, cx| {
                        let width = if up_root.is_bound() {
                            f32::from(up_root.bounds().size.width)
                        } else {
                            0.0
                        };
                        let metrics =
                            GridMetrics::new(width, columns, row_height, column_gap, row_gap);
                        let origin = surface_origin(&up_root, event.position);
                        up_controller.update_pointer(origin, metrics, cx);
                        up_controller.end_gesture(cx);
                        cx.stop_propagation();
                    },
                )
                .on_mouse_up_out(MouseButton::Left, move |_event, _window, cx| {
                    out_controller.end_gesture(cx);
                });
            surface = surface.child(
                gpui::anchored()
                    .position(point(px(0.0), px(0.0)))
                    .anchor(gpui::Anchor::TopLeft)
                    .snap_to_window()
                    .child(layer),
            );
        }
    }

    styles.root.apply(surface).into_any_element()
}

/// A drag surface for [`GridItem::drag_handle_only`]. Attach it to the visible
/// header or grip inside the item; the rest of the child keeps pointer events.
pub fn grid_drag_handle(
    controller: &GridController,
    id: impl Into<String>,
    child: impl IntoElement,
) -> AnyElement {
    let controller = controller.clone();
    let id = id.into();
    let root = controller.root_ref();
    let item_id: ElementId = (grid_element_id(&controller), id.clone()).into();
    let handle_id: ElementId = (item_id, "drag").into();
    gpui::div()
        .id(handle_id)
        .cursor_grab()
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                let allowed = controller
                    .current(cx)
                    .layout
                    .areas
                    .iter()
                    .any(|area| area.id == id && !area.locked);
                if !allowed {
                    return;
                }
                press(&controller, &root, &id, window, cx);
                begin_move(&controller, &root, &id, event.position, cx);
                cx.stop_propagation();
            },
        )
        .child(child)
        .into_any_element()
}

fn press(controller: &GridController, root: &NodeRef, id: &str, window: &mut Window, cx: &mut App) {
    controller.select_from_user(Some(id.to_string()), false, cx);
    if root.is_bound() {
        root.focus(window, cx);
    }
}

fn grid_element_id(controller: &GridController) -> ElementId {
    let instance = controller.with_state(|state| Rc::as_ptr(&state.event_sink) as u64);
    ("grid-layout", instance).into()
}

fn begin_move(
    controller: &GridController,
    root: &NodeRef,
    id: &str,
    position: gpui::Point<Pixels>,
    cx: &mut App,
) {
    let local = surface_origin(root, position);
    controller.begin_gesture(
        id,
        GestureKind::Move,
        point(px(f32::from(local.x)), px(f32::from(local.y))),
        cx,
    );
}

fn surface_origin(root: &NodeRef, position: gpui::Point<Pixels>) -> gpui::Point<Pixels> {
    if root.is_bound() {
        let bounds = root.bounds();
        point(position.x - bounds.origin.x, position.y - bounds.origin.y)
    } else {
        position
    }
}
