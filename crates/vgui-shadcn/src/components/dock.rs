//! Dock workspaces with persistent layouts, tabs, splits, edges and zoom.
//!
//! Panel instance ids are stable across renders; only factory-created bodies
//! are rebuilt. Recursive nodes do not create reactive slots or signals.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    div, point, prelude::FluentBuilder, px, AnyElement, App, ClickEvent, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Role, StatefulInteractiveElement, Styled, Window,
};
use vgui::NodeRef;
use vgui_base::components::dock::{
    split_geometry, DockDirection, DockDropPosition, DockRegion, LeafHit, PanelState, TabHit,
    HANDLE, TAB_H,
};

pub use vgui_base::components::dock::{
    clamp_active, clamp_ratio, find_leaf, leaf_panels, sanitize_ratio, DockController, DockLayout,
    DockNode, DockPanelRegistry, DockRuntime as DockState, EdgeDock, PanelBody,
    PanelBuildContext as DockPanelBuildContext, PanelState as DockPanelState, PanelView,
    SplitGeometry, DEFAULT_EDGE_SIZE, MIN_RATIO,
};

const TAB_W: f32 = 108.0;
const RAIL: f32 = 22.0;

/// A dock controller, its instance registry and the fixed region it fills.
pub struct DockArea {
    pub controller: DockController,
    pub registry: DockPanelRegistry,
    pub width: f32,
    pub height: f32,
}

impl DockArea {
    /// Register a persistence callback for user-initiated document changes.
    pub fn on_change(self, handler: impl Fn(DockLayout, &mut App) + 'static) -> Self {
        self.controller.clone().on_change(handler);
        self
    }

    /// Request an OS/window detach for one panel instance.
    pub fn on_detach_request(self, handler: impl Fn(String, &mut App) + 'static) -> Self {
        self.controller.clone().on_detach_request(handler);
        self
    }
}

/// Build a dock area descriptor.
pub fn dock_area(
    controller: DockController,
    registry: DockPanelRegistry,
    width: f32,
    height: f32,
) -> DockArea {
    DockArea {
        controller,
        registry,
        width,
        height,
    }
}

#[derive(Clone)]
struct RenderContext {
    controller: DockController,
    registry: DockPanelRegistry,
    hits: Rc<RefCell<Vec<LeafHit>>>,
}

/// Render a [`DockArea`].
pub fn dock(area: DockArea) -> impl IntoElement {
    DockRenderer { area }
}

#[derive(IntoElement)]
struct DockRenderer {
    area: DockArea,
}

impl gpui::RenderOnce for DockRenderer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        render_dock(self.area, window, cx)
    }
}

fn render_dock(area: DockArea, window: &mut Window, cx: &mut App) -> AnyElement {
    let DockArea {
        controller,
        registry,
        width,
        height,
    } = area;
    let mut state = controller.with_state(|state| state.clone());
    state.hits.borrow_mut().clear();
    let root_ref = controller.focus();
    let rooted = vgui::__bind_ref(&root_ref);
    let context = RenderContext {
        controller: controller.clone(),
        registry,
        hits: Rc::new(RefCell::new(Vec::new())),
    };

    let border = color("--border", 0.85);
    let mut root = div()
        .id(controller.root_element_id())
        .relative()
        .w(px(width.max(0.0)))
        .h(px(height.max(0.0)))
        .overflow_hidden()
        .bg(color("--background", 1.0));
    if rooted {
        root = root
            .track_focus(&root_ref.focus_handle().tab_index(0).tab_stop(true))
            .track_scroll(&root_ref.scroll_handle())
            .focusable();
    }

    if let Some(leaf_id) = state.zoomed_leaf.clone() {
        if let Some(node) = find_leaf(&state.layout, &leaf_id) {
            root = root.child(render_node(
                node,
                DockRegion::Center,
                0.0,
                0.0,
                width,
                height,
                0.0,
                0.0,
                &context,
                window,
                cx,
            ));
        }
    } else {
        let left = edge_visible(&state.layout, DockRegion::Left);
        let right = edge_visible(&state.layout, DockRegion::Right);
        let bottom = edge_visible(&state.layout, DockRegion::Bottom);
        let left_size = if left {
            state.layout.left.size.clamp(120.0, width.max(120.0) * 0.45)
        } else if state.edge_rails.contains(&DockRegion::Left) {
            RAIL
        } else {
            0.0
        };
        let right_size = if right {
            state
                .layout
                .right
                .size
                .clamp(120.0, width.max(120.0) * 0.45)
        } else if state.edge_rails.contains(&DockRegion::Right) {
            RAIL
        } else {
            0.0
        };
        let bottom_size = if bottom {
            state
                .layout
                .bottom
                .size
                .clamp(120.0, height.max(120.0) * 0.45)
        } else if state.edge_rails.contains(&DockRegion::Bottom) {
            RAIL
        } else {
            0.0
        };
        let center_x = left_size;
        let center_w = (width - left_size - right_size).max(0.0);
        let center_h = (height - bottom_size).max(0.0);

        if let Some(node) = state.layout.center.as_deref() {
            root = root.child(render_node(
                node,
                DockRegion::Center,
                center_x,
                0.0,
                center_w,
                center_h,
                0.0,
                0.0,
                &context,
                window,
                cx,
            ));
        } else {
            root = root.child(
                div()
                    .absolute()
                    .left(px(center_x))
                    .top_0()
                    .w(px(center_w))
                    .h(px(center_h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(color("--muted-foreground", 0.45))
                    .child("No center panels"),
            );
        }

        if left {
            if let Some(node) = state.layout.left.root.as_deref() {
                root = root.child(render_node(
                    node,
                    DockRegion::Left,
                    0.0,
                    0.0,
                    left_size,
                    height,
                    0.0,
                    0.0,
                    &context,
                    window,
                    cx,
                ));
            }
            root = root.child(render_edge_divider(
                DockRegion::Left,
                left_size,
                0.0,
                height,
                &context,
            ));
        } else if state.edge_rails.contains(&DockRegion::Left) {
            root = root.child(render_rail(DockRegion::Left, left_size, height, &context));
        }

        if right {
            if let Some(node) = state.layout.right.root.as_deref() {
                root = root.child(render_node(
                    node,
                    DockRegion::Right,
                    width - right_size,
                    0.0,
                    right_size,
                    height,
                    0.0,
                    0.0,
                    &context,
                    window,
                    cx,
                ));
            }
            root = root.child(render_edge_divider(
                DockRegion::Right,
                width - right_size,
                0.0,
                height,
                &context,
            ));
        } else if state.edge_rails.contains(&DockRegion::Right) {
            root = root.child(render_rail(DockRegion::Right, right_size, height, &context));
        }

        if bottom {
            if let Some(node) = state.layout.bottom.root.as_deref() {
                root = root.child(render_node(
                    node,
                    DockRegion::Bottom,
                    center_x,
                    height - bottom_size,
                    center_w,
                    bottom_size,
                    0.0,
                    0.0,
                    &context,
                    window,
                    cx,
                ));
            }
            root = root.child(render_edge_divider(
                DockRegion::Bottom,
                center_x,
                height - bottom_size,
                center_w,
                &context,
            ));
        } else if state.edge_rails.contains(&DockRegion::Bottom) {
            root = root.child(render_rail(DockRegion::Bottom, center_w, RAIL, &context));
        }
    }

    if let Some((leaf_id, position)) = state.drop_target.clone() {
        if state.drag.is_some() {
            if let Some(hit) = context
                .hits
                .borrow()
                .iter()
                .find(|hit| hit.leaf_id == leaf_id)
                .cloned()
            {
                root = root.child(drop_overlay(&hit, position, border));
            }
        }
    }
    if let Some((leaf_id, index)) = state.tab_insert.clone() {
        if state.drag.is_some() {
            if let Some(hit) = context
                .hits
                .borrow()
                .iter()
                .find(|hit| hit.leaf_id == leaf_id)
                .cloned()
            {
                let x = hit.x + index.min(hit.tabs.len()) as f32 * TAB_W;
                root = root.child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(hit.y))
                        .w(px(3.0))
                        .h(px(TAB_H))
                        .bg(color("--primary", 0.55)),
                );
            }
        }
    }

    let move_context = context.clone();
    let up_context = context.clone();
    let out_context = context.clone();
    let key_context = context.clone();
    let root_ref_move = root_ref.clone();
    let root_ref_up = root_ref.clone();
    root = root
        .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
            handle_move(&move_context, event, &root_ref_move, cx);
        })
        .on_mouse_up(MouseButton::Left, move |_event, _window, cx| {
            finish_pointer(&up_context, false, cx);
        })
        .on_mouse_up_out(MouseButton::Left, move |_event, _window, cx| {
            finish_pointer(&out_context, true, cx);
        })
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            handle_root_key(&key_context, event, window, cx);
        });

    controller.set_leaf_hits(context.hits.borrow().clone());
    controller.prune_panel_views();
    root.into_any_element()
}

fn edge_visible(layout: &DockLayout, region: DockRegion) -> bool {
    layout
        .edge(region)
        .is_some_and(|edge| edge.open && edge.root.is_some())
}

fn color(name: &str, fallback: f32) -> gpui::Hsla {
    vgui::__var_color(name, Some(gpui::hsla(0.0, 0.0, fallback, 1.0)))
}

fn render_node(
    node: &DockNode,
    region: DockRegion,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    parent_x: f32,
    parent_y: f32,
    context: &RenderContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match node {
        DockNode::Leaf { id, panels, active } => render_leaf(
            id,
            region,
            panels,
            *active,
            x,
            y,
            width,
            height,
            x - parent_x,
            y - parent_y,
            context,
            window,
            cx,
        ),
        DockNode::Split {
            id,
            direction,
            ratio,
            first,
            second,
        } => {
            let horizontal = *direction == DockDirection::Horizontal;
            let extent = if horizontal { width } else { height };
            let geometry = split_geometry(0.0, extent, *ratio);
            let (first_w, first_h) = if horizontal {
                (geometry.first, height)
            } else {
                (width, geometry.first)
            };
            let (second_x, second_y, second_w, second_h) = if horizontal {
                (x + geometry.second_origin, y, geometry.second, height)
            } else {
                (x, y + geometry.second_origin, width, geometry.second)
            };
            let mut split = div()
                .absolute()
                .left(px(x - parent_x))
                .top(px(y - parent_y))
                .w(px(width))
                .h(px(height));
            split = split.child(render_node(
                first, region, x, y, first_w, first_h, x, y, context, window, cx,
            ));
            split = split.child(render_node(
                second, region, second_x, second_y, second_w, second_h, x, y, context, window, cx,
            ));
            let handle_x = if horizontal { geometry.first } else { 0.0 };
            let handle_y = if horizontal { 0.0 } else { geometry.first };
            let handle = div()
                .id(format!("dock-divider:{id}"))
                .absolute()
                .left(px(handle_x))
                .top(px(handle_y))
                .when(horizontal, |el| {
                    el.w(px(HANDLE)).h(px(height)).cursor_col_resize()
                })
                .when(!horizontal, |el| {
                    el.w(px(width)).h(px(HANDLE)).cursor_row_resize()
                })
                .bg(color("--border", 0.85));
            let down_context = context.clone();
            let split_id = id.clone();
            let down = move |event: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                if event.button != MouseButton::Left {
                    return;
                }
                let position = if horizontal {
                    f32::from(event.position.x) - x
                } else {
                    f32::from(event.position.y) - y
                };
                down_context
                    .controller
                    .begin_split(&split_id, position, extent, x, cx);
                down_context
                    .controller
                    .set_focused_split(Some(split_id.clone()), cx);
                cx.stop_propagation();
            };
            let key_context = context.clone();
            let key_id = id.clone();
            let handle = handle
                .focusable()
                .on_mouse_down(MouseButton::Left, down)
                .on_key_down(move |event: &KeyDownEvent, _window, cx| {
                    let key = event.keystroke.key.as_str();
                    let positive = match key {
                        "left" if horizontal => Some(false),
                        "right" if horizontal => Some(true),
                        "up" if !horizontal => Some(false),
                        "down" if !horizontal => Some(true),
                        "home" => Some(false),
                        "end" => Some(true),
                        _ => None,
                    };
                    if let Some(forward) = positive {
                        let step = if event.keystroke.modifiers.shift {
                            0.10
                        } else {
                            0.02
                        };
                        let delta = if forward { step } else { -step };
                        key_context.controller.nudge_split(&key_id, delta, cx);
                        key_context
                            .controller
                            .set_focused_split(Some(key_id.clone()), cx);
                        cx.stop_propagation();
                    } else if key == "escape" {
                        key_context.controller.finish_split(true, cx);
                        cx.stop_propagation();
                    }
                });
            split = split.child(handle);
            split.into_any_element()
        }
    }
}

fn render_leaf(
    leaf_id: &str,
    region: DockRegion,
    panels: &[PanelState],
    active: usize,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    paint_x: f32,
    paint_y: f32,
    context: &RenderContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let active = active.min(panels.len().saturating_sub(1));
    let active_panel = panels.get(active);
    context.hits.borrow_mut().push(LeafHit {
        leaf_id: leaf_id.to_string(),
        region,
        x,
        y,
        width,
        height,
        tabs: panels
            .iter()
            .enumerate()
            .map(|(index, panel)| TabHit {
                panel_id: panel.id.clone(),
                index,
                x: x + index as f32 * TAB_W,
                y,
                width: TAB_W,
                height: TAB_H,
            })
            .collect(),
    });

    let border = color("--border", 0.85);
    let mut leaf = div()
        .absolute()
        .left(px(paint_x))
        .top(px(paint_y))
        .w(px(width))
        .h(px(height))
        .flex()
        .flex_col()
        .overflow_hidden()
        .border_1()
        .border_color(border)
        .id(format!("dock-leaf:{leaf_id}"))
        .role(Role::TabPanel);

    let mut tab_bar = div()
        .relative()
        .w_full()
        .h(px(TAB_H))
        .flex()
        .flex_row()
        .flex_shrink_0()
        .bg(color("--muted", 0.95))
        .id(format!("dock-tabs:{leaf_id}"))
        .role(Role::TabList);
    for (index, panel) in panels.iter().enumerate() {
        let selected = index == active;
        let controller = context.controller.clone();
        let panel_id = panel.id.clone();
        let region = region;
        let tab_leaf = leaf_id.to_string();
        let tab_focus = controller.tab_focus(&panel_id, cx);
        let mut tab = div()
            .id(format!("dock-tab:{panel_id}"))
            .track_focus(&tab_focus)
            .focusable()
            .w(px(TAB_W))
            .h(px(TAB_H))
            .flex()
            .flex_row()
            .items_center()
            .px_2()
            .pr_1()
            .bg(if selected {
                color("--background", 1.0)
            } else {
                color("--muted", 0.95)
            })
            .text_color(if selected {
                color("--foreground", 0.1)
            } else {
                color("--muted-foreground", 0.4)
            })
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .border_b_1()
            .border_color(if selected {
                color("--primary", 0.6)
            } else {
                border
            })
            .role(Role::Tab)
            .aria_selected(selected);
        let click_controller = controller.clone();
        let click_panel = panel_id.clone();
        let click_leaf = tab_leaf.clone();
        tab = tab.on_click(move |event: &ClickEvent, _window, cx| {
            click_controller.select_panel(&click_panel, cx);
            click_controller.set_active_leaf(&click_leaf, cx);
            if event.click_count() >= 2 {
                click_controller.toggle_zoom(&click_leaf, cx);
            }
        });
        let down_controller = controller.clone();
        let down_panel = panel_id.clone();
        let down_leaf = tab_leaf.clone();
        let down =
            move |event: &MouseDownEvent, root_origin: gpui::Point<gpui::Pixels>, cx: &mut App| {
                if event.button == MouseButton::Left {
                    down_controller.select_panel(&down_panel, cx);
                    down_controller.set_active_leaf(&down_leaf, cx);
                    down_controller.begin_drag(
                        &down_panel,
                        region,
                        f32::from(event.position.x - root_origin.x),
                        f32::from(event.position.y - root_origin.y),
                        cx,
                    );
                }
            };
        let down_root = controller.focus();
        tab = tab.on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            let origin = root_origin(&down_root);
            down(event, origin, cx);
        });
        let key_controller = controller.clone();
        let key_panel = panel_id.clone();
        let key_leaf = tab_leaf.clone();
        tab = tab.on_key_down(move |event: &KeyDownEvent, window, cx| {
            handle_tab_key(&key_controller, &key_leaf, &key_panel, event, window, cx);
        });

        let title = context
            .controller
            .panel_view(panel, &context.registry, window, cx)
            .map(|view| view.title.clone())
            .unwrap_or_else(|| format!("Unavailable: {}", panel.name));
        tab = tab.child(
            div()
                .flex_1()
                .overflow_hidden()
                .text_ellipsis()
                .child(title.to_string()),
        );

        if selected {
            let detach_controller = controller.clone();
            let detach_panel = panel_id.clone();
            tab = tab.child(
                div()
                    .id(format!("dock-detach:{panel_id}"))
                    .w(px(16.0))
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(color("--muted-foreground", 0.45))
                    .aria_label("Detach panel")
                    .on_click(move |_event, _window, cx| {
                        detach_controller.detach_requested(&detach_panel, cx);
                        cx.stop_propagation();
                    })
                    .child("↗"),
            );
        }

        let closable = context
            .controller
            .panel_view(panel, &context.registry, window, cx)
            .is_none_or(|view| view.closable);
        if closable {
            let close_controller = controller.clone();
            let close_panel = panel_id.clone();
            tab = tab.child(
                div()
                    .id(format!("dock-close:{panel_id}"))
                    .w(px(16.0))
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(color("--muted-foreground", 0.45))
                    .aria_label("Close panel")
                    .on_mouse_down(MouseButton::Left, |event, _window, cx| {
                        cx.stop_propagation();
                    })
                    .on_mouse_up(MouseButton::Left, move |_event, _window, cx| {
                        close_controller.close_panel(&close_panel, cx);
                        cx.stop_propagation();
                    })
                    .child("×"),
            );
        }
        tab_bar = tab_bar.child(tab);
    }
    leaf = leaf.child(tab_bar);

    let body_h = (height - TAB_H - 2.0).max(0.0);
    if let Some(panel) = active_panel {
        let view = context
            .controller
            .panel_view(panel, &context.registry, window, cx);
        let body = if let Some(view) = view {
            (view.body)()
        } else {
            div()
                .w_full()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(color("--muted-foreground", 0.45))
                .child(format!("Unavailable: {}", panel.name))
                .into_any_element()
        };
        leaf = leaf.child(div().w_full().h(px(body_h)).overflow_hidden().child(body));
    } else {
        leaf = leaf.child(
            div()
                .w_full()
                .h(px(body_h))
                .flex()
                .items_center()
                .justify_center()
                .text_color(color("--muted-foreground", 0.45))
                .child("Drop panels here"),
        );
    }
    leaf.into_any_element()
}

fn render_edge_divider(
    region: DockRegion,
    x: f32,
    y: f32,
    extent: f32,
    context: &RenderContext,
) -> AnyElement {
    let horizontal = region == DockRegion::Bottom;
    let controller = context.controller.clone();
    let down_controller = controller.clone();
    div()
        .id(format!("dock-edge-resize:{}", region_name(region)))
        .absolute()
        .left(px(x))
        .top(px(y))
        .when(horizontal, |el| {
            el.w(px(extent)).h(px(HANDLE)).cursor_row_resize()
        })
        .when(!horizontal, |el| {
            el.w(px(HANDLE)).h(px(extent)).cursor_col_resize()
        })
        .bg(color("--border", 0.85))
        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            let position = if horizontal {
                f32::from(event.position.y)
            } else {
                f32::from(event.position.x)
            };
            down_controller.begin_edge(region, position, cx);
            down_controller.set_focused_edge(Some(region), cx);
            cx.stop_propagation();
        })
        .on_key_down(move |event: &KeyDownEvent, _window, cx| {
            let key = event.keystroke.key.as_str();
            let positive = match (region, key) {
                (DockRegion::Left, "right") => Some(true),
                (DockRegion::Left, "left") => Some(false),
                (DockRegion::Right, "left") => Some(true),
                (DockRegion::Right, "right") => Some(false),
                (DockRegion::Bottom, "up") => Some(true),
                (DockRegion::Bottom, "down") => Some(false),
                _ => None,
            };
            if let Some(increase) = positive {
                let delta = if event.keystroke.modifiers.shift {
                    100.0
                } else {
                    20.0
                };
                let delta = if increase { delta } else { -delta };
                let current = controller.with_state(|state| {
                    state
                        .layout
                        .edge(region)
                        .map(|edge| edge.size)
                        .unwrap_or(DEFAULT_EDGE_SIZE)
                });
                controller.set_edge_size(region, current + delta, cx);
                controller.set_focused_edge(Some(region), cx);
                cx.stop_propagation();
            }
        })
        .into_any_element()
}

fn render_rail(region: DockRegion, width: f32, height: f32, context: &RenderContext) -> AnyElement {
    let (x, y, w, h) = match region {
        DockRegion::Left => (0.0, 0.0, RAIL, height),
        DockRegion::Right => (width - RAIL, 0.0, RAIL, height),
        DockRegion::Bottom => (0.0, height - RAIL, width, RAIL),
        DockRegion::Center => unreachable!(),
    };
    let controller = context.controller.clone();
    div()
        .id(format!("dock-edge-open:{}", region_name(region)))
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w))
        .h(px(h))
        .flex()
        .items_center()
        .justify_center()
        .bg(color("--muted", 0.95))
        .text_color(color("--muted-foreground", 0.4))
        .cursor_pointer()
        .on_mouse_up(MouseButton::Left, move |_event, _window, cx| {
            controller.set_edge_open(region, true, cx);
            cx.stop_propagation();
        })
        .child(match region {
            DockRegion::Left => "›",
            DockRegion::Right => "‹",
            DockRegion::Bottom => "⌃",
            DockRegion::Center => "",
        })
        .into_any_element()
}

fn drop_overlay(hit: &LeafHit, position: DockDropPosition, border: gpui::Hsla) -> AnyElement {
    let (x, y, w, h) = match position {
        DockDropPosition::Center => (
            hit.x + 8.0,
            hit.y + TAB_H + 8.0,
            hit.width - 16.0,
            hit.height - TAB_H - 16.0,
        ),
        DockDropPosition::Left => (hit.x, hit.y + TAB_H, hit.width * 0.5, hit.height - TAB_H),
        DockDropPosition::Right => (
            hit.x + hit.width * 0.5,
            hit.y + TAB_H,
            hit.width * 0.5,
            hit.height - TAB_H,
        ),
        DockDropPosition::Top => (hit.x, hit.y + TAB_H, hit.width, (hit.height - TAB_H) * 0.5),
        DockDropPosition::Bottom => (
            hit.x,
            hit.y + TAB_H + (hit.height - TAB_H) * 0.5,
            hit.width,
            (hit.height - TAB_H) * 0.5,
        ),
    };
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w.max(0.0)))
        .h(px(h.max(0.0)))
        .bg(gpui::hsla(0.6, 0.7, 0.55, 0.22))
        .border_2()
        .border_color(border)
        .child(
            div()
                .w_full()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(color("--foreground", 0.1))
                .child(match position {
                    DockDropPosition::Center => "Move here",
                    DockDropPosition::Left => "Split left",
                    DockDropPosition::Right => "Split right",
                    DockDropPosition::Top => "Split above",
                    DockDropPosition::Bottom => "Split below",
                }),
        )
        .into_any_element()
}

fn region_name(region: DockRegion) -> &'static str {
    match region {
        DockRegion::Center => "center",
        DockRegion::Left => "left",
        DockRegion::Right => "right",
        DockRegion::Bottom => "bottom",
    }
}

fn root_origin(root_ref: &NodeRef) -> gpui::Point<gpui::Pixels> {
    if root_ref.is_bound() {
        root_ref.bounds().origin
    } else {
        point(px(0.0), px(0.0))
    }
}

fn handle_move(context: &RenderContext, event: &MouseMoveEvent, root_ref: &NodeRef, cx: &mut App) {
    let controller = &context.controller;
    if controller.with_state(|state| state.split.is_some()) {
        let Some(gesture) = controller.with_state(|state| state.split.clone()) else {
            return;
        };
        let origin = root_origin(root_ref);
        let position = if matches!(
            gesture_node_direction(controller, &gesture.node_id),
            Some(DockDirection::Horizontal)
        ) {
            f32::from(event.position.x - origin.x) - gesture.node_origin
        } else {
            f32::from(event.position.y - origin.y) - gesture.node_origin
        };
        controller.preview_split(position, gesture.extent, cx);
        return;
    }
    if controller.with_state(|state| state.edge.is_some()) {
        let region = controller.with_state(|state| state.edge.as_ref().map(|edge| edge.region));
        if let Some(region) = region {
            let position = if region == DockRegion::Bottom {
                f32::from(event.position.y)
            } else {
                f32::from(event.position.x)
            };
            controller.preview_edge(position, cx);
        }
        return;
    }
    let Some((start_x, start_y, active)) = controller.drag_start() else {
        return;
    };
    let origin = if root_ref.is_bound() {
        root_ref.bounds().origin
    } else {
        point(px(0.0), px(0.0))
    };
    let x = f32::from(event.position.x - origin.x);
    let y = f32::from(event.position.y - origin.y);
    if !active && ((x - start_x).abs() + (y - start_y).abs() > 4.0) {
        controller.activate_drag(cx);
    }
    if !controller.dragging_panel().is_some() {
        return;
    }
    let Some(hit) = controller.hit_test(x, y) else {
        controller.update_drop(None, cx);
        controller.update_tab_insert(None, cx);
        return;
    };
    match hit {
        vgui_base::components::dock::DockHit::Tab { leaf_id, index } => {
            controller.update_drop(None, cx);
            controller.update_tab_insert(Some((leaf_id, index)), cx);
        }
        vgui_base::components::dock::DockHit::Drop { leaf_id, position } => {
            controller.update_tab_insert(None, cx);
            controller.update_drop(Some((leaf_id, position)), cx);
        }
    }
}

fn gesture_node_direction(controller: &DockController, id: &str) -> Option<DockDirection> {
    controller.with_state(|state| {
        vgui_base::components::dock::regions(&state.layout)
            .into_iter()
            .find_map(|region| {
                state
                    .layout
                    .root(region)
                    .and_then(|root| node_direction(root, id))
            })
    })
}

fn node_direction(node: &DockNode, id: &str) -> Option<DockDirection> {
    match node {
        DockNode::Leaf { .. } => None,
        DockNode::Split {
            id: node_id,
            direction,
            first,
            second,
            ..
        } => {
            if node_id == id {
                Some(*direction)
            } else {
                node_direction(first, id).or_else(|| node_direction(second, id))
            }
        }
    }
}

fn finish_pointer(context: &RenderContext, outside: bool, cx: &mut App) {
    let controller = &context.controller;
    if controller.with_state(|state| state.split.is_some()) {
        controller.finish_split(outside || false, cx);
        return;
    }
    if controller.with_state(|state| state.edge.is_some()) {
        controller.finish_edge(false, cx);
        return;
    }
    if controller.dragging_panel().is_some() {
        if !outside {
            controller.finish_drag(cx);
        } else {
            controller.cancel_drag(cx);
        }
    }
}

fn handle_tab_key(
    controller: &DockController,
    leaf_id: &str,
    panel_id: &str,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let key = event.keystroke.key.as_str();
    let modifiers = &event.keystroke.modifiers;
    let panels = controller.with_state(|state| {
        find_leaf(&state.layout, leaf_id)
            .and_then(leaf_panels)
            .map(<[PanelState]>::to_vec)
    });
    let Some(panels) = panels else { return };
    let index = panels
        .iter()
        .position(|panel| panel.id == panel_id)
        .unwrap_or(0);
    match key {
        "left" | "right" if modifiers.alt && modifiers.secondary() => {
            let direction = DockDirection::Horizontal;
            let forward = key == "right";
            move_to_neighbor(controller, leaf_id, panel_id, direction, forward, cx);
        }
        "up" | "down" if modifiers.alt && modifiers.secondary() => {
            move_to_neighbor(
                controller,
                leaf_id,
                panel_id,
                DockDirection::Vertical,
                key == "down",
                cx,
            );
        }
        "left" | "right" if modifiers.alt => {
            let target = if key == "right" {
                (index + 1).min(panels.len() - 1)
            } else {
                index.saturating_sub(1)
            };
            controller.reorder_panel(panel_id, leaf_id, target, cx);
            cx.stop_propagation();
        }
        "left" | "right" => {
            let target = if key == "right" {
                (index + 1).min(panels.len() - 1)
            } else {
                index.saturating_sub(1)
            };
            if let Some(panel) = panels.get(target) {
                let id = panel.id.clone();
                controller.select_panel(&id, cx);
                controller.tab_focus(&id, cx).focus(window, cx);
            }
            cx.stop_propagation();
        }
        "home" | "end" => {
            let target = if key == "home" { 0 } else { panels.len() - 1 };
            if let Some(panel) = panels.get(target) {
                let id = panel.id.clone();
                controller.select_panel(&id, cx);
                controller.tab_focus(&id, cx).focus(window, cx);
            }
            cx.stop_propagation();
        }
        "delete" | "backspace" => {
            controller.close_panel(panel_id, cx);
            cx.stop_propagation();
        }
        "f6" => {
            cycle_leaf(controller, leaf_id, !modifiers.shift, window, cx);
            cx.stop_propagation();
        }
        "escape" => {
            controller.cancel_drag(cx);
            controller.exit_zoom(cx);
            cx.stop_propagation();
        }
        _ => {}
    }
}

fn handle_root_key(
    context: &RenderContext,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let controller = &context.controller;
    let key = event.keystroke.key.as_str();
    if key == "escape" && controller.zoomed_leaf().is_some() {
        controller.exit_zoom(cx);
        cx.stop_propagation();
        return;
    }
    if key == "f6" {
        let current = controller
            .active_leaf()
            .or_else(|| context.hits.borrow().first().map(|hit| hit.leaf_id.clone()));
        if let Some(current) = current {
            cycle_leaf(
                controller,
                &current,
                !event.keystroke.modifiers.shift,
                window,
                cx,
            );
            cx.stop_propagation();
        }
    }
}

fn cycle_leaf(
    controller: &DockController,
    current: &str,
    forward: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let leaves: Vec<String> = controller.with_state(|state| {
        let mut leaves: Vec<(f32, f32, String)> = state
            .hits
            .borrow()
            .iter()
            .map(|hit| (hit.y, hit.x, hit.leaf_id.clone()))
            .collect();
        leaves.sort_by(|a, b| {
            (a.0, a.1)
                .partial_cmp(&(b.0, b.1))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        leaves.into_iter().map(|(_, _, id)| id).collect()
    });
    if leaves.is_empty() {
        return;
    }
    let index = leaves.iter().position(|id| id == current).unwrap_or(0);
    let next = if forward {
        (index + 1) % leaves.len()
    } else {
        (index + leaves.len() - 1) % leaves.len()
    };
    let leaf = leaves[next].clone();
    controller.set_active_leaf(&leaf, cx);
    if let Some(panel) = controller.with_state(|state| {
        find_leaf(&state.layout, &leaf)
            .and_then(leaf_panels)
            .and_then(|panels| {
                let active = match find_leaf(&state.layout, &leaf) {
                    Some(DockNode::Leaf { active, .. }) => *active,
                    _ => 0,
                };
                panels
                    .get(active.min(panels.len().saturating_sub(1)))
                    .map(|panel| panel.id.clone())
            })
    }) {
        controller.tab_focus(&panel, cx).focus(window, cx);
    }
}

fn move_to_neighbor(
    controller: &DockController,
    leaf_id: &str,
    panel_id: &str,
    direction: DockDirection,
    forward: bool,
    cx: &mut App,
) {
    if let Some(neighbor) = controller.neighbor_leaf(leaf_id, direction, forward) {
        controller.move_panel(panel_id, &neighbor, DockDropPosition::Center, cx);
    }
}
