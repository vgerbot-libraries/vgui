//! Themed virtualized tree with keyboard navigation and optional custom rows.

use std::rc::Rc;

use gpui::{
    px, AnyElement, App, ClickEvent, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, Role, StatefulInteractiveElement, Styled, Window,
};
use vgui::prelude::*;
use vgui::{next_auto_id, Css, NodeRef, VirtualListController};
use vgui_base::components::tree::{
    tree_accessible_name, TreeController, TreeExpansion, TreeRow, TreeSelection, TreeToggleHandler,
};
use vgui_base::components::virtual_list::{virtual_list_with_controller, VirtualListProps};

pub use vgui_base::components::tree::TreeNodeData;

/// Custom row renderer: node, selected, expanded.
pub type TreeRowRenderer = Rc<dyn Fn(&TreeNodeData, bool, bool) -> AnyElement>;

fn chevron(open: bool) -> &'static str {
    if open {
        "▼"
    } else {
        "▶"
    }
}

#[derive(gpui::IntoElement)]
struct TreeItem {
    node: TreeNodeData,
    row: TreeRow,
    selected: bool,
    controller: TreeController,
    selection: TreeSelection,
    on_toggle: Option<TreeToggleHandler>,
    renderer: Option<TreeRowRenderer>,
}

impl RenderOnce for TreeItem {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let TreeItem {
            node,
            row,
            selected: is_selected,
            controller,
            selection,
            on_toggle,
            renderer,
        } = self;
        let id = node.id;
        let expanded = row.expanded;
        let has_children = row.has_children;
        let indent = 14.0 * row.depth as f32;
        let expansion = controller.expansion.clone();
        let marker: AnyElement = if has_children {
            gpui::div()
                .id(("tree-toggle", id))
                .w(px(16.))
                .h(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .child(chevron(expanded))
                .on_click(move |_event: &ClickEvent, _window, cx| {
                    cx.stop_propagation();
                    let next = !expanded;
                    expansion.set_expanded(id, next, cx);
                    if let Some(on_toggle) = &on_toggle {
                        on_toggle(id, next, cx);
                    }
                })
                .into_any_element()
        } else {
            gpui::div().w(px(16.)).h(px(22.)).into_any_element()
        };
        let content = match renderer {
            Some(renderer) => renderer(&node, is_selected, expanded),
            None => gpui::div()
                .text_size(px(13.))
                .child(node.label.clone())
                .into_any_element(),
        };
        let mut tree_row = gpui::div()
            .id(("tree-row", id))
            .flex()
            .flex_row()
            .items_center()
            .h(px(26.))
            .pl(px(indent + 4.))
            .pr(px(8.))
            .cursor_pointer()
            .role(Role::TreeItem)
            .aria_level(row.depth + 1)
            .aria_position_in_set(row.position_in_set)
            .aria_size_of_set(row.set_size)
            .aria_selected(is_selected)
            .aria_expanded(has_children.then_some(expanded).unwrap_or(false))
            .aria_label(tree_accessible_name(&node))
            .on_click(move |_: &ClickEvent, _window: &mut Window, cx: &mut App| {
                if node.disabled {
                    return;
                }
                controller.set_focused(Some(id), cx);
                selection.select(id, cx);
            })
            .child(marker)
            .child(content);
        if row.disabled {
            tree_row = tree_row.opacity(0.45);
        }
        if is_selected {
            css! { background: var(--accent); color: var(--accent-foreground); }
                .apply(tree_row)
                .into_any_element()
        } else {
            css! { color: var(--foreground); }
                .apply(tree_row)
                .into_any_element()
        }
    }
}

fn surface() -> Css {
    css! {
        display: flex;
        flex-direction: column;
        background: var(--popover);
        color: var(--popover-foreground);
        border-width: 1px;
        border-style: solid;
        border-color: var(--border);
        border-radius: var(--radius);
        padding: 4px;
        min-width: 160px;
    }
}

fn render_tree(
    nodes: Vec<TreeNodeData>,
    selected: u64,
    on_select: Rc<dyn Fn(u64, &mut App)>,
    controller: Option<TreeController>,
    renderer: Option<TreeRowRenderer>,
    viewport_height: Option<f32>,
    on_toggle: Option<TreeToggleHandler>,
) -> AnyElement {
    let expansion = TreeExpansion::new();
    let controller = controller.unwrap_or_else(|| TreeController::new(expansion));
    let rows = controller.expansion.flatten_rows(&nodes);
    let selection = TreeSelection::new(selected, on_select);
    let viewport_ref = NodeRef::new();
    let virtual_controller = VirtualListController::new(rows.len(), 26.0);

    let make_item: Rc<dyn Fn(usize) -> AnyElement> = {
        let nodes = nodes.clone();
        let rows = rows.clone();
        let controller = controller.clone();
        let selection = selection.clone();
        let renderer = renderer.clone();
        let on_toggle = on_toggle.clone();
        Rc::new(move |index| {
            let Some(row) = rows.get(index).cloned() else {
                return gpui::div().into_any_element();
            };
            fn find<'a>(nodes: &'a [TreeNodeData], id: u64) -> Option<&'a TreeNodeData> {
                for node in nodes {
                    if node.id == id {
                        return Some(node);
                    }
                    if let Some(found) = find(&node.children, id) {
                        return Some(found);
                    }
                }
                None
            }
            let Some(node) = find(&nodes, row.id).cloned() else {
                return gpui::div().into_any_element();
            };
            let node_id = node.id;
            TreeItem {
                node,
                row,
                selected: selection.is_selected(node_id),
                controller: controller.clone(),
                selection: selection.clone(),
                on_toggle: on_toggle.clone(),
                renderer: renderer.clone(),
            }
            .into_any_element()
        })
    };

    let body = if let Some(height) = viewport_height {
        virtual_list_with_controller(
            VirtualListProps {
                count: rows.len(),
                item_extent: 26.0,
                viewport: height,
                make_item,
                horizontal: false,
                style: Css::new(|style| {
                    style.size.width = Some(gpui::relative(1.0).into());
                }),
                overscan: Some(52.0),
                load_more_threshold: None,
                has_more: false,
                loading: false,
                on_load_more: None,
            },
            virtual_controller,
        )
    } else {
        let mut column = gpui::div().flex().flex_col();
        for index in 0..rows.len() {
            column = column.child(make_item(index));
        }
        column.into_any_element()
    };

    let key_rows = rows.clone();
    let key_controller = controller.clone();
    let mut root = gpui::div()
        .id(("tree-root", next_auto_id()))
        .role(Role::Tree)
        .on_key_down(
            move |event: &KeyDownEvent, _window: &mut Window, cx: &mut App| {
                if key_controller
                    .handle_key(
                        &event.keystroke.key,
                        &key_rows,
                        &selection,
                        on_toggle.as_ref(),
                        cx,
                    )
                    .is_some()
                {
                    cx.stop_propagation();
                }
            },
        )
        .child(body);
    if vgui::__bind_ref(&viewport_ref) {
        root = root.track_focus(&viewport_ref.focus_handle()).focusable();
    }
    surface().apply(root).into_any_element()
}

/// Render a tree with the original simple controlled-selection API.
pub fn tree(
    nodes: Vec<TreeNodeData>,
    selected: u64,
    on_select: Rc<dyn Fn(u64, &mut gpui::App)>,
) -> gpui::AnyElement {
    render_tree(nodes, selected, on_select, None, None, None, None)
}

/// Tree with a custom row renderer.
pub fn tree_with_renderer(
    nodes: Vec<TreeNodeData>,
    selected: u64,
    on_select: Rc<dyn Fn(u64, &mut App)>,
    renderer: TreeRowRenderer,
) -> AnyElement {
    render_tree(nodes, selected, on_select, None, Some(renderer), None, None)
}

/// Virtualized tree with a persistent expansion/focus controller.
pub fn tree_virtual(
    nodes: Vec<TreeNodeData>,
    selected: u64,
    on_select: Rc<dyn Fn(u64, &mut App)>,
    controller: TreeController,
    viewport_height: f32,
    on_toggle: Option<TreeToggleHandler>,
) -> AnyElement {
    render_tree(
        nodes,
        selected,
        on_select,
        Some(controller),
        None,
        Some(viewport_height),
        on_toggle,
    )
}
