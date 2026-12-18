//! Dockable panels: nested resizable splits and tabbed panels.
//!
//! A [`DockArea`] lays out a tree of [`DockNode`]s over a fixed-size region:
//! leaves are tabbed [`PanelView`] stacks, and internal nodes split their area
//! horizontally or vertically at a draggable divider. Dividers use the same
//! delta-based pointer capture as [`crate::components::resizable`]; the tree
//! shape is fixed after construction, while the split ratios and active tab
//! are reactive and persist across re-renders.
//!
//! Edge panels (left/right/bottom sidebars) are just splits composed around a
//! centre leaf — use [`DockNode::split_horizontal`] / [`DockNode::split_vertical`].
//!
//! ```ignore
//! let area = dock_area(
//!     DockNode::split_horizontal(
//!         DockNode::leaf(vec![PanelView::new("Files", Rc::new(|| files()))]),
//!         DockNode::leaf(vec![PanelView::new("Editor", Rc::new(|| editor()))]),
//!         0.25,
//!     ),
//!     800.,
//!     600.,
//! );
//! let el: AnyElement = dock(area);
//! ```

use std::rc::Rc;

use gpui::{
    div, px, AnyElement, App, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, Window,
};
use vgui::{__var_color, next_auto_id, NodeRef};
use vgui_base::components::dock::{split_geometry, DockSplit, DockTabs, HANDLE, TAB_H};

pub use vgui_base::components::dock::{
    dock_area, DockArea, DockAreaParts, DockNode, PanelBody, PanelView,
};

/// The dock widget (the active renderer of a [`DockArea`]).
pub struct Dock;

/// Render a [`DockArea`] to an interactive element.
pub fn dock(area: DockArea) -> AnyElement {
    let area = area.into_parts();
    let root_ref = NodeRef::new();
    let root = render_node(&area.root, 0., 0., area.width, area.height, true, &root_ref);
    vgui::view! { <div ref={root_ref}>{root}</div> }.into_any_element()
}

fn render_node(
    node: &Rc<DockNode>,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    height: f32,
    root: bool,
    root_ref: &NodeRef,
) -> AnyElement {
    match node.as_ref() {
        DockNode::Leaf { panels, active } => render_leaf(panels, *active, width, height),
        DockNode::Split {
            horizontal,
            ratio,
            a,
            b,
        } => {
            // Per-node reactive ratio, seeded on first render and retained in
            // the scope slot on later renders (traversal order is stable
            // because the tree shape is fixed).
            let split = DockSplit::new(*ratio);

            let extent = if *horizontal { width } else { height };
            let origin = if *horizontal { origin_x } else { origin_y };
            let geo = split_geometry(0., extent, split.ratio());

            let on_down = split.clone();
            let on_move = split.clone();
            let on_up = split.clone();
            let horiz = *horizontal;
            let node_origin = origin;
            let down_ref = root_ref.clone();
            let move_ref = root_ref.clone();

            let mut split_el = div()
                .id(("dock-split", next_auto_id()))
                .relative()
                .flex()
                .w(px(width))
                .h(px(height))
                .on_mouse_down(
                    MouseButton::Left,
                    move |ev, _w: &mut Window, cx: &mut App| {
                        let position = if horiz {
                            f32::from(ev.position.x - down_ref.bounds().origin.x) - node_origin
                        } else {
                            f32::from(ev.position.y - down_ref.bounds().origin.y) - node_origin
                        };
                        on_down.mouse_down_at(position, geo, cx);
                    },
                )
                .on_mouse_move(move |ev, _w: &mut Window, cx: &mut App| {
                    if ev.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    let position = if horiz {
                        f32::from(ev.position.x - move_ref.bounds().origin.x) - node_origin
                    } else {
                        f32::from(ev.position.y - move_ref.bounds().origin.y) - node_origin
                    };
                    on_move.mouse_move_at(position, extent, cx);
                })
                .on_mouse_up(
                    MouseButton::Left,
                    move |ev, w: &mut Window, cx: &mut App| {
                        on_up.mouse_up(ev, w, cx);
                    },
                );
            split_el = if *horizontal {
                split_el.flex_row()
            } else {
                split_el.flex_col()
            };
            if root {
                split_el = split_el
                    .border_1()
                    .border_color(__var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.))));
            }

            let (a_w, a_h) = if *horizontal {
                (geo.first, height)
            } else {
                (width, geo.first)
            };
            split_el = split_el.child(render_node(
                a, origin_x, origin_y, a_w, a_h, false, root_ref,
            ));

            // Visual divider (pointer logic lives on the split root).
            let mut handle_el = div().flex_shrink_0();
            handle_el = if *horizontal {
                handle_el.w(px(HANDLE)).h_full().cursor_col_resize()
            } else {
                handle_el.h(px(HANDLE)).w_full().cursor_row_resize()
            };
            handle_el = vgui::css! {
                background: var(--border);
            }
            .apply(handle_el);
            split_el = split_el.child(handle_el);

            let (b_x, b_y, b_w, b_h) = if *horizontal {
                (origin_x + geo.second_origin, origin_y, geo.second, height)
            } else {
                (origin_x, origin_y + geo.second_origin, width, geo.second)
            };
            split_el = split_el.child(render_node(b, b_x, b_y, b_w, b_h, false, root_ref));

            split_el.into_any_element()
        }
    }
}

fn render_leaf(
    panels: &[Rc<PanelView>],
    initial_active: usize,
    width: f32,
    height: f32,
) -> AnyElement {
    let tabs = DockTabs::new(initial_active, panels.len());

    let border = __var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.)));
    let fg = __var_color("--foreground", Some(gpui::hsla(0., 0., 0.1, 1.)));
    let muted = __var_color("--muted-foreground", Some(gpui::hsla(0., 0., 0.4, 1.)));

    let mut leaf = div()
        .relative()
        .flex()
        .flex_col()
        .w(px(width))
        .h(px(height))
        .overflow_hidden();

    // Tab bar: fixed-width tabs so each is a reliable hit target.
    let mut tab_bar = div()
        .flex()
        .flex_row()
        .h(px(TAB_H))
        .w_full()
        .flex_shrink_0();
    for (i, panel) in panels.iter().enumerate() {
        let is_active = i == tabs.active();
        let tab_tabs = tabs.clone();
        let (bg, color, weight) = if is_active {
            (
                __var_color("--background", Some(gpui::hsla(0., 0., 1., 1.))),
                fg,
                FontWeight::SEMIBOLD,
            )
        } else {
            (
                __var_color("--muted", Some(gpui::hsla(0., 0., 0.95, 1.))),
                muted,
                FontWeight::NORMAL,
            )
        };
        let tab = div()
            .id(("dock-tab", next_auto_id()))
            .w(px(108.))
            .h(px(TAB_H))
            .flex()
            .items_center()
            .px_2()
            .bg(bg)
            .text_color(color)
            .font_weight(weight)
            .border_b_1()
            .border_color(if is_active {
                __var_color("--primary", Some(gpui::hsla(0.6, 0.6, 0.45, 1.)))
            } else {
                border
            })
            .on_click(move |_ev, _w: &mut Window, cx: &mut App| tab_tabs.select(i, cx))
            .child(panel.title.clone());
        tab_bar = tab_bar.child(tab);
    }
    leaf = leaf.child(tab_bar);

    // Active panel body.
    let active = tabs.active();
    let body_h = (height - TAB_H).max(0.);
    if let Some(panel) = panels.get(active) {
        let body = div()
            .flex_1()
            .w_full()
            .h(px(body_h))
            .overflow_hidden()
            .child((panel.body)());
        leaf = leaf.child(body);
    }

    leaf.into_any_element()
}
