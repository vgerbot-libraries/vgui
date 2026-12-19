//! Tree data, controlled expansion/selection and keyboard navigation.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{App, SharedString};
use vgui::{create_store, SetStore, Store};

/// One node in a tree. Children are visible while their branch is expanded.
#[derive(Clone, Debug)]
pub struct TreeNodeData {
    pub id: u64,
    pub label: String,
    pub children: Vec<TreeNodeData>,
    pub disabled: bool,
}

impl TreeNodeData {
    pub fn leaf(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            children: Vec::new(),
            disabled: false,
        }
    }

    pub fn branch(id: u64, label: impl Into<String>, children: Vec<TreeNodeData>) -> Self {
        Self {
            id,
            label: label.into(),
            children,
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn is_branch(&self) -> bool {
        !self.children.is_empty()
    }
}

pub type TreeSelectHandler = Rc<dyn Fn(u64, &mut App)>;
pub type TreeToggleHandler = Rc<dyn Fn(u64, bool, &mut App)>;

/// Controlled row-selection state and reporting.
#[derive(Clone)]
pub struct TreeSelection {
    selected: u64,
    on_select: TreeSelectHandler,
}

impl TreeSelection {
    pub fn new(selected: u64, on_select: TreeSelectHandler) -> Self {
        Self {
            selected,
            on_select,
        }
    }

    pub fn selected(&self) -> u64 {
        self.selected
    }

    pub fn is_selected(&self, id: u64) -> bool {
        self.selected == id
    }

    pub fn select(&self, id: u64, cx: &mut App) {
        (self.on_select)(id, cx);
    }
}

/// A flattened visible node borrowing the source tree.
#[derive(Clone, Copy)]
pub struct VisibleNode<'a> {
    pub node: &'a TreeNodeData,
    pub depth: usize,
    pub expanded: bool,
}

/// An owned visible-row identity for virtualized rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow {
    pub id: u64,
    pub depth: usize,
    pub expanded: bool,
    pub has_children: bool,
    pub row_index: usize,
    pub disabled: bool,
    pub position_in_set: usize,
    pub set_size: usize,
}

/// Reactive set of expanded branch ids.
#[derive(Clone)]
pub struct TreeExpansion {
    read: Store<Vec<u64>>,
    write: SetStore<Vec<u64>>,
}

impl TreeExpansion {
    pub fn new() -> Self {
        let (read, write) = create_store(Vec::<u64>::new());
        Self { read, write }
    }

    pub fn store(&self) -> Store<Vec<u64>> {
        self.read.clone()
    }

    pub fn is_expanded(&self, id: u64) -> bool {
        self.read.get().contains(&id)
    }

    pub fn set_expanded(&self, id: u64, expanded: bool, cx: &mut App) {
        self.write.update(cx, |ids| {
            let position = ids.iter().position(|x| *x == id);
            match (position, expanded) {
                (Some(position), false) => {
                    ids.remove(position);
                }
                (None, true) => ids.push(id),
                _ => {}
            }
        });
    }

    pub fn toggle(&self, id: u64, cx: &mut App) {
        let expanded = self.is_expanded(id);
        self.set_expanded(id, !expanded, cx);
    }

    pub fn visible_rows<'a>(&self, nodes: &'a [TreeNodeData]) -> Vec<VisibleNode<'a>> {
        let open = self.read.get();
        let mut rows = Vec::new();
        flatten(nodes, 0, &open, &mut rows);
        rows
    }

    /// Build virtual rows and per-parent sibling positions for ARIA.
    pub fn flatten_rows(&self, nodes: &[TreeNodeData]) -> Vec<TreeRow> {
        let open = self.read.get();
        flatten_rows_with(nodes, &open)
    }
}

fn flatten_rows_with(nodes: &[TreeNodeData], open: &[u64]) -> Vec<TreeRow> {
    let mut rows = Vec::new();
    flatten_owned(nodes, 0, open, &mut rows);

    // Key by depth and parent id. A stack records the current ancestor
    // chain while walking display order, including collapsed branches.
    let mut ancestors: Vec<(usize, u64)> = Vec::new();
    let mut groups: HashMap<(usize, Option<u64>), Vec<usize>> = HashMap::new();
    for (index, row) in rows.iter().enumerate() {
        while ancestors
            .last()
            .is_some_and(|(depth, _)| *depth >= row.depth)
        {
            ancestors.pop();
        }
        let parent = ancestors.last().map(|(_, id)| *id);
        groups.entry((row.depth, parent)).or_default().push(index);
        ancestors.push((row.depth, row.id));
    }
    for indices in groups.values() {
        let size = indices.len();
        for (position, index) in indices.iter().enumerate() {
            rows[*index].position_in_set = position + 1;
            rows[*index].set_size = size;
        }
    }
    rows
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

fn flatten_owned(nodes: &[TreeNodeData], depth: usize, open: &[u64], rows: &mut Vec<TreeRow>) {
    for node in nodes {
        let expanded = node.is_branch() && open.contains(&node.id);
        rows.push(TreeRow {
            id: node.id,
            depth,
            expanded,
            has_children: node.is_branch(),
            row_index: rows.len(),
            disabled: node.disabled,
            position_in_set: 1,
            set_size: 1,
        });
        if expanded {
            flatten_owned(&node.children, depth + 1, open, rows);
        }
    }
}

impl Default for TreeExpansion {
    fn default() -> Self {
        Self::new()
    }
}

/// Persistent tree focus id and expansion state.
#[derive(Clone)]
pub struct TreeController {
    pub expansion: TreeExpansion,
    focus: Store<Option<u64>>,
    set_focus: SetStore<Option<u64>>,
}

impl TreeController {
    pub fn new(expansion: TreeExpansion) -> Self {
        let (focus, set_focus) = create_store(None);
        Self {
            expansion,
            focus,
            set_focus,
        }
    }

    pub fn focused(&self) -> Option<u64> {
        self.focus.get()
    }

    pub fn set_focused(&self, id: Option<u64>, cx: &mut App) {
        self.set_focus.set(cx, id);
    }

    /// Apply Up/Down/Left/Right/Home/End/Enter/Space semantics.
    pub fn handle_key(
        &self,
        key: &str,
        rows: &[TreeRow],
        selection: &TreeSelection,
        on_toggle: Option<&TreeToggleHandler>,
        cx: &mut App,
    ) -> Option<u64> {
        if rows.is_empty() {
            return None;
        }
        let current_id = self
            .focused()
            .filter(|id| rows.iter().any(|row| row.id == *id))
            .or_else(|| Some(selection.selected()))
            .filter(|id| rows.iter().any(|row| row.id == *id))
            .unwrap_or(rows[0].id);
        let position = rows.iter().position(|row| row.id == current_id)?;
        let row = rows[position].clone();
        let mut next = position;
        match key {
            "down" => next = (position + 1).min(rows.len() - 1),
            "up" => next = position.saturating_sub(1),
            "home" => next = 0,
            "end" => next = rows.len() - 1,
            "right" => {
                if row.has_children && !row.expanded && !row.disabled {
                    self.expansion.set_expanded(row.id, true, cx);
                    if let Some(on_toggle) = on_toggle {
                        on_toggle(row.id, true, cx);
                    }
                } else if row.expanded {
                    next = (position + 1).min(rows.len() - 1);
                }
            }
            "left" => {
                if row.expanded && !row.disabled {
                    self.expansion.set_expanded(row.id, false, cx);
                    if let Some(on_toggle) = on_toggle {
                        on_toggle(row.id, false, cx);
                    }
                } else if let Some(parent) = parent_id(rows, position) {
                    next = rows.iter().position(|candidate| candidate.id == parent)?;
                }
            }
            "enter" | "space" | " " => {
                if !row.disabled {
                    selection.select(row.id, cx);
                    if row.has_children {
                        let expanded = !row.expanded;
                        self.expansion.set_expanded(row.id, expanded, cx);
                        if let Some(on_toggle) = on_toggle {
                            on_toggle(row.id, expanded, cx);
                        }
                    }
                }
                return Some(row.id);
            }
            _ => return None,
        }
        let id = rows[next].id;
        if !rows[next].disabled || matches!(key, "right" | "left") {
            self.set_focused(Some(id), cx);
            return Some(id);
        }
        None
    }
}

/// Id of the nearest preceding row at a smaller depth.
pub fn parent_id(rows: &[TreeRow], position: usize) -> Option<u64> {
    let depth = rows.get(position)?.depth;
    rows[..position]
        .iter()
        .rev()
        .find(|row| row.depth < depth)
        .map(|row| row.id)
}

/// Collect all ids, useful for host-driven asynchronous children.
pub fn node_ids(nodes: &[TreeNodeData]) -> HashSet<u64> {
    fn visit(nodes: &[TreeNodeData], ids: &mut HashSet<u64>) {
        for node in nodes {
            ids.insert(node.id);
            visit(&node.children, ids);
        }
    }
    let mut ids = HashSet::new();
    visit(nodes, &mut ids);
    ids
}

pub fn tree_accessible_name(node: &TreeNodeData) -> SharedString {
    SharedString::from(node.label.clone())
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    fn sample() -> Vec<TreeNodeData> {
        vec![
            TreeNodeData::branch(
                1,
                "one",
                vec![TreeNodeData::leaf(2, "two"), TreeNodeData::leaf(3, "three")],
            ),
            TreeNodeData::leaf(4, "four"),
        ]
    }

    #[test]
    fn flattening_starts_with_collapsed_roots() {
        let rows = flatten_rows_with(&sample(), &[]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, 1);
        assert_eq!(rows[1].id, 4);
        assert_eq!(rows[0].position_in_set, 1);
        assert_eq!(rows[0].set_size, 2);
        assert_eq!(rows[1].position_in_set, 2);
    }

    #[test]
    fn parent_lookup_skips_expanded_descendants() {
        let rows = vec![
            TreeRow {
                id: 1,
                depth: 0,
                expanded: true,
                has_children: true,
                row_index: 0,
                disabled: false,
                position_in_set: 1,
                set_size: 1,
            },
            TreeRow {
                id: 2,
                depth: 1,
                expanded: false,
                has_children: false,
                row_index: 1,
                disabled: false,
                position_in_set: 1,
                set_size: 2,
            },
        ];
        assert_eq!(parent_id(&rows, 1), Some(1));
        assert_eq!(parent_id(&rows, 0), None);
    }
}
