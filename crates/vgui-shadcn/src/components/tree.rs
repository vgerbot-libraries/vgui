//! Tree view with expand/collapse and selection.
//!
//! Callers describe the data as recursive [`TreeNodeData`] nodes. The behavior
//! layer owns expanded ids, selection reporting and visible-row flattening;
//! this module supplies indentation, chevrons, selection colors and the outer
//! surface.

use std::rc::Rc;

use gpui::{px, ClickEvent, InteractiveElement, IntoElement, ParentElement, Styled, Window};
use vgui::prelude::*;
use vgui::{next_auto_id, Css};
use vgui_base::components::tree::{TreeExpansion, TreeSelection, VisibleNode};

pub use vgui_base::components::tree::TreeNodeData;

fn chevron(open: bool) -> &'static str {
    if open {
        "\u{25BC}"
    } else {
        "\u{25B6}"
    }
}

/// One flattened visible row.
fn tree_node(
    visible: VisibleNode,
    expansion: TreeExpansion,
    selection: TreeSelection,
) -> gpui::AnyElement {
    let VisibleNode {
        node,
        depth,
        expanded: is_open,
    } = visible;
    let is_selected = selection.is_selected(node.id);
    let has_children = node.is_branch();
    let indent = 12.0 * depth as f32;

    // Chevron / leaf spacer, both as AnyElement.
    let marker: gpui::AnyElement = if has_children {
        let id = node.id;
        let btn = gpui::div()
            .id(("tree-chevron", next_auto_id()))
            .w(px(16.))
            .h(px(22.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut gpui::App| {
                expansion.toggle(id, cx);
                cx.stop_propagation();
            })
            .child(chevron(is_open));
        css! { color: var(--muted-foreground); font-size: 9px; }
            .apply(btn)
            .into_any_element()
    } else {
        gpui::div().w(px(16.)).h(px(22.)).into_any_element()
    };

    let row_id = node.id;
    let row = gpui::div()
        .id(("tree-row", next_auto_id()))
        .flex()
        .flex_row()
        .items_center()
        .h(px(26.))
        .pl(px(indent + 4.))
        .pr(px(8.))
        .cursor_pointer()
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut gpui::App| {
            selection.select(row_id, cx);
        })
        .child(marker)
        .child(gpui::div().text_size(px(13.)).child(node.label.clone()));

    let row = if is_selected {
        css! {
            background: var(--accent);
            color: var(--accent-foreground);
            border-radius: 4px;
        }
        .apply(row)
    } else {
        css! { color: var(--foreground); }.apply(row)
    };

    gpui::div().flex().flex_col().child(row).into_any_element()
}

/// Render a tree of `nodes` with expand/collapse chevrons and row selection.
///
/// `selected` is the selected node id (use a value no node has for none).
/// `on_select(node_id, cx)` fires when a row is clicked.
pub fn tree(
    nodes: Vec<TreeNodeData>,
    selected: u64,
    on_select: Rc<dyn Fn(u64, &mut gpui::App)>,
) -> gpui::AnyElement {
    let expansion = TreeExpansion::new();
    let rows = expansion.visible_rows(&nodes);
    let selection = TreeSelection::new(selected, on_select);

    let list = vgui::for_each(rows, move |row: VisibleNode, _| {
        tree_node(row, expansion.clone(), selection.clone())
    });

    let surface: Css = css! {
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
    };
    surface.apply(gpui::div().child(list)).into_any_element()
}
