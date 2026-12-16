//! Tree data, expansion state and visible-row flattening.
//!
//! The behavior layer determines which nodes are visible and which node is
//! selected. Indentation, markers, colors and row visuals belong to the style
//! layer.

use std::rc::Rc;

use gpui::App;
use vgui::{create_store, SetStore, Store};

/// One node in a tree. Children are visible while their branch is expanded.
#[derive(Clone)]
pub struct TreeNodeData {
    pub id: u64,
    pub label: String,
    pub children: Vec<TreeNodeData>,
}

impl TreeNodeData {
    /// Leaf node (no children).
    pub fn leaf(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            children: Vec::new(),
        }
    }

    /// Branch node with the given children.
    pub fn branch(id: u64, label: impl Into<String>, children: Vec<TreeNodeData>) -> Self {
        Self {
            id,
            label: label.into(),
            children,
        }
    }

    /// Whether this node has children.
    pub fn is_branch(&self) -> bool {
        !self.children.is_empty()
    }
}

/// Row selection callback.
pub type TreeSelectHandler = Rc<dyn Fn(u64, &mut App)>;

/// Controlled row-selection state and reporting.
#[derive(Clone)]
pub struct TreeSelection {
    selected: u64,
    on_select: TreeSelectHandler,
}

impl TreeSelection {
    /// Wrap the controlled selected id and its activation callback.
    pub fn new(selected: u64, on_select: TreeSelectHandler) -> Self {
        Self {
            selected,
            on_select,
        }
    }

    /// Currently selected id; a value absent from the tree means no selection.
    pub fn selected(&self) -> u64 {
        self.selected
    }

    /// Whether `id` is the controlled selected row.
    pub fn is_selected(&self, id: u64) -> bool {
        self.selected == id
    }

    /// Report activation of row `id` to the application.
    pub fn select(&self, id: u64, cx: &mut App) {
        (self.on_select)(id, cx);
    }
}

/// A flattened visible node and its depth from the root.
#[derive(Clone, Copy)]
pub struct VisibleNode<'a> {
    pub node: &'a TreeNodeData,
    pub depth: usize,
    pub expanded: bool,
}

/// Reactive set of expanded branch ids.
#[derive(Clone)]
pub struct TreeExpansion {
    read: Store<Vec<u64>>,
    write: SetStore<Vec<u64>>,
}

impl TreeExpansion {
    /// Create an empty expansion set inside the current reactive scope.
    pub fn new() -> Self {
        let (read, write) = create_store(Vec::<u64>::new());
        Self { read, write }
    }

    /// Read a clone of the underlying expanded-id store.
    pub fn store(&self) -> Store<Vec<u64>> {
        self.read.clone()
    }

    /// Whether `id` is expanded.
    pub fn is_expanded(&self, id: u64) -> bool {
        self.read.get().contains(&id)
    }

    /// Toggle a branch's expanded state.
    pub fn toggle(&self, id: u64, cx: &mut App) {
        self.write.update(cx, |ids| {
            if let Some(pos) = ids.iter().position(|x| *x == id) {
                ids.remove(pos);
            } else {
                ids.push(id);
            }
        });
    }

    /// Flatten `nodes` in display order, descending only into expanded branches.
    pub fn visible_rows<'a>(&self, nodes: &'a [TreeNodeData]) -> Vec<VisibleNode<'a>> {
        let open = self.read.get();
        let mut rows = Vec::new();
        flatten(nodes, 0, &open, &mut rows);
        rows
    }
}

fn flatten<'a>(
    nodes: &'a [TreeNodeData],
    depth: usize,
    open: &[u64],
    rows: &mut Vec<VisibleNode<'a>>,
) {
    for node in nodes {
        let expanded = node.is_branch() && open.contains(&node.id);
        rows.push(VisibleNode {
            node,
            depth,
            expanded,
        });
        if expanded {
            flatten(&node.children, depth + 1, open, rows);
        }
    }
}

impl Default for TreeExpansion {
    fn default() -> Self {
        Self::new()
    }
}
