//! Inspector tree data, filtering, expansion and flattened visible rows.
//!
//! Paths identify nodes by their sibling indices (`0`, `0-1`, ...). Filtering
//! keeps branches containing a match and forces them open; without a filter,
//! only explicitly expanded branches contribute descendants.

/// One node in the inspected component tree.
#[derive(Clone, Default)]
pub struct InspectNode {
    /// Display name (component / element type).
    pub name: String,
    /// Short kind badge, e.g. "div", "signal", "view".
    pub kind: String,
    /// Optional live state summary, e.g. `open = true`.
    pub state: Option<String>,
    /// Nested children.
    pub children: Vec<InspectNode>,
}

impl InspectNode {
    /// A leaf node with a name and kind.
    pub fn new(name: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: kind.into(),
            state: None,
            children: Vec::new(),
        }
    }

    /// Attach a live-state summary.
    pub fn state(mut self, state: impl Into<String>) -> Self {
        self.state = Some(state.into());
        self
    }

    /// Append a child node.
    pub fn child(mut self, child: InspectNode) -> Self {
        self.children.push(child);
        self
    }

    /// Whether this node or any descendant matches the case-insensitive filter.
    pub fn matches(&self, needle: &str) -> bool {
        if needle.is_empty() {
            return true;
        }
        let needle = needle.to_lowercase();
        self.name.to_lowercase().contains(&needle)
            || self.children.iter().any(|child| child.matches(&needle))
    }
}

/// A configuration describing the tree to inspect.
pub struct Inspector {
    title: String,
    roots: Vec<InspectNode>,
}

/// Owned contents of an [`Inspector`] configuration.
pub struct InspectorParts {
    pub title: String,
    pub roots: Vec<InspectNode>,
}

impl Inspector {
    /// Create an inspector with a panel title and root nodes.
    pub fn new(title: impl Into<String>, roots: Vec<InspectNode>) -> Self {
        Self {
            title: title.into(),
            roots,
        }
    }

    /// Consume the configuration into its title and roots.
    pub fn into_parts(self) -> InspectorParts {
        InspectorParts {
            title: self.title,
            roots: self.roots,
        }
    }
}

/// Reactive expansion and filter state.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct InspectorState {
    expanded: Vec<String>,
    filter: String,
}

impl InspectorState {
    /// Start with every root branch expanded and no filter.
    pub fn with_roots(root_count: usize) -> Self {
        Self {
            expanded: (0..root_count).map(|index| index.to_string()).collect(),
            filter: String::new(),
        }
    }

    /// Current filter text.
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Replace the filter text.
    pub fn set_filter(&mut self, filter: impl Into<String>) {
        self.filter = filter.into();
    }

    /// Whether a path is explicitly expanded when no filter is active.
    pub fn is_expanded(&self, path: &str) -> bool {
        self.expanded.iter().any(|candidate| candidate == path)
    }

    /// Toggle a path's explicit expansion.
    pub fn toggle(&mut self, path: &str) {
        if let Some(position) = self.expanded.iter().position(|candidate| candidate == path) {
            self.expanded.remove(position);
        } else {
            self.expanded.push(path.to_string());
        }
    }

    /// Effective expansion: filtering forces matching branches open.
    pub fn is_visible_expanded(&self, path: &str) -> bool {
        !self.filter.is_empty() || self.is_expanded(path)
    }
}

/// Reactive inspector expansion/filter state and update commands.
#[derive(Clone)]
pub struct InspectorController {
    store: vgui::Store<InspectorState>,
    set_store: vgui::SetStore<InspectorState>,
}

impl InspectorController {
    /// Expand all roots and clear the filter in the current render scope.
    pub fn new(root_count: usize) -> Self {
        let (store, set_store) = vgui::create_store(InspectorState::with_roots(root_count));
        Self { store, set_store }
    }

    /// Current expansion and filter snapshot.
    pub fn snapshot(&self) -> InspectorState {
        self.store.get()
    }

    /// Replace the live filter text.
    pub fn set_filter(&self, filter: &str, cx: &mut gpui::App) {
        self.set_store.update(cx, |state| state.set_filter(filter));
    }

    /// Toggle one tree path.
    pub fn toggle(&self, path: &str, cx: &mut gpui::App) {
        self.set_store.update(cx, |state| state.toggle(path));
    }
}

/// One visible tree row.
#[derive(Clone)]
pub struct InspectorRow<'a> {
    pub node: &'a InspectNode,
    pub path: String,
    pub depth: usize,
    pub expanded: bool,
    pub has_children: bool,
}

/// Flatten the visible tree in display order.
pub fn flatten_visible<'a>(
    roots: &'a [InspectNode],
    state: &InspectorState,
) -> Vec<InspectorRow<'a>> {
    fn visit<'a>(
        node: &'a InspectNode,
        path: &str,
        depth: usize,
        state: &InspectorState,
        rows: &mut Vec<InspectorRow<'a>>,
    ) {
        if !node.matches(state.filter()) {
            return;
        }
        let has_children = !node.children.is_empty();
        let expanded = state.is_visible_expanded(path);
        rows.push(InspectorRow {
            node,
            path: path.to_string(),
            depth,
            expanded,
            has_children,
        });
        if has_children && expanded {
            for (index, child) in node.children.iter().enumerate() {
                visit(child, &format!("{path}-{index}"), depth + 1, state, rows);
            }
        }
    }

    let mut rows = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        visit(root, &index.to_string(), 0, state, &mut rows);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Vec<InspectNode> {
        vec![InspectNode::new("Root", "view").child(
            InspectNode::new("Button", "component").child(InspectNode::new("label", "text")),
        )]
    }

    #[test]
    fn roots_start_expanded_and_toggle_paths() {
        let mut state = InspectorState::with_roots(2);
        assert!(state.is_expanded("0"));
        assert!(state.is_expanded("1"));
        state.toggle("0");
        assert!(!state.is_expanded("0"));
        state.toggle("0");
        assert!(state.is_expanded("0"));
    }

    #[test]
    fn collapsed_branch_hides_descendants() {
        let tree = tree();
        let mut state = InspectorState::with_roots(1);
        state.toggle("0");
        let rows = flatten_visible(&tree, &state);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path, "0");
        assert!(!rows[0].expanded);
    }

    #[test]
    fn expanding_parent_preserves_sibling_index_paths() {
        let roots = vec![
            InspectNode::new("First", "view"),
            InspectNode::new("Second", "view").child(InspectNode::new("Child", "text")),
        ];
        let state = InspectorState::with_roots(2);
        let rows = flatten_visible(&roots, &state);
        assert_eq!(
            rows.iter().map(|row| row.path.as_str()).collect::<Vec<_>>(),
            ["0", "1", "1-0"]
        );
        assert_eq!(rows[2].depth, 1);
    }

    #[test]
    fn filtering_keeps_ancestors_and_forces_expansion() {
        let tree = tree();
        let mut state = InspectorState::with_roots(1);
        state.toggle("0");
        state.set_filter("LABEL");
        let rows = flatten_visible(&tree, &state);
        assert_eq!(
            rows.iter()
                .map(|row| row.node.name.as_str())
                .collect::<Vec<_>>(),
            ["Root", "Button", "label"]
        );
        assert!(rows.iter().all(|row| row.expanded));
    }

    #[test]
    fn unmatched_filter_hides_everything() {
        let mut state = InspectorState::with_roots(1);
        state.set_filter("missing");
        assert!(flatten_visible(&tree(), &state).is_empty());
    }
}
