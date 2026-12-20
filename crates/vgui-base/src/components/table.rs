//! Table row data, sorting, selection, column geometry and commands.
//!
//! Indices stored in [`TableState::selected`] and [`TableCellPosition::row`]
//! always refer to the original input order. Display order changes through
//! filtering, sorting and column movement without changing those identities.

use std::cmp::Ordering;
use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, Window};

/// One column definition.
#[derive(Clone, Debug)]
pub struct TableColumn {
    pub title: String,
    pub width: f32,
    pub sortable: bool,
    pub min_width: f32,
    pub resizable: bool,
    pub frozen: bool,
}

impl TableColumn {
    /// A non-sortable column with a 40px minimum width.
    pub fn new(title: impl Into<String>, width: f32) -> Self {
        Self {
            title: title.into(),
            width: width.max(40.0),
            sortable: false,
            min_width: 40.0,
            resizable: true,
            frozen: false,
        }
    }

    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width.max(0.0);
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn frozen(mut self, frozen: bool) -> Self {
        self.frozen = frozen;
        self
    }
}

/// A two-level header group. Children are original column indices and each
/// column may belong to at most one group.
#[derive(Clone, Debug, Default)]
pub struct TableColumnGroup {
    pub title: String,
    pub children: Vec<usize>,
}

impl TableColumnGroup {
    pub fn new(title: impl Into<String>, children: Vec<usize>) -> Self {
        Self {
            title: title.into(),
            children,
        }
    }
}

/// Row selection behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableSelectionMode {
    None,
    #[default]
    Single,
    Multiple,
    Cell,
    Column,
}

/// A cell identified by original row index and original column id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableCellPosition {
    pub row: usize,
    pub column: usize,
}

/// Information passed to custom cell renderers.
#[derive(Clone, Copy, Debug)]
pub struct TableCellInfo {
    pub row_index: usize,
    pub column_index: usize,
    pub selected: bool,
    pub active: bool,
}

/// Stable text access to any row representation.
pub trait TableRow: 'static {
    fn cell_text(&self, column: usize) -> String;

    fn sort_text(&self, column: usize) -> String {
        self.cell_text(column)
    }
}

impl TableRow for Vec<String> {
    fn cell_text(&self, column: usize) -> String {
        self.get(column).cloned().unwrap_or_default()
    }
}

/// Custom stable row comparator. The column is the original sorted column id.
pub type TableComparator<R> = dyn Fn(&R, &R, usize) -> Ordering;
/// Custom cell renderer.
pub type TableCellRenderer<R> = Rc<dyn Fn(&R, TableCellInfo, &mut Window, &mut App) -> AnyElement>;
/// Row activation callback, receiving the original row index.
pub type TableRowActivateHandler = Rc<dyn Fn(usize, &mut App)>;
/// Copy callback receiving tab-separated rows and newline-separated lines.
pub type TableCopyHandler = Rc<dyn Fn(String, &mut App)>;
pub type TableLoadMoreHandler = Rc<dyn Fn(&mut App)>;

/// Reactive table state observable by the host.
#[derive(Clone, Debug)]
pub struct TableState {
    pub sort_col: Option<usize>,
    pub sort_asc: bool,
    /// Selected original row indices.
    pub selected: Vec<usize>,
    /// Original row index of the active/current row.
    pub active: Option<usize>,
    /// Original row anchor for Shift range selection.
    pub anchor: Option<usize>,
    /// Current widths indexed by original column id.
    pub widths: Vec<f32>,
    /// Original column ids in display order.
    pub order: Vec<usize>,
    pub query: String,
    pub selected_cells: Vec<TableCellPosition>,
    pub selected_columns: Vec<usize>,
    pub current_cell: Option<TableCellPosition>,
    pub cell_anchor: Option<TableCellPosition>,
    /// Active display column used by Column mode and keyboard navigation.
    pub active_column: Option<usize>,
}

impl Default for TableState {
    fn default() -> Self {
        Self {
            sort_col: None,
            sort_asc: true,
            selected: Vec::new(),
            active: None,
            anchor: None,
            widths: Vec::new(),
            order: Vec::new(),
            query: String::new(),
            selected_cells: Vec::new(),
            selected_columns: Vec::new(),
            current_cell: None,
            cell_anchor: None,
            active_column: None,
        }
    }
}

impl TableState {
    pub fn is_selected(&self, row: usize) -> bool {
        self.selected.contains(&row)
    }

    pub fn is_cell_selected(&self, row: usize, column: usize) -> bool {
        self.selected_cells
            .contains(&TableCellPosition { row, column })
    }

    pub fn toggle(&mut self, row: usize) {
        if let Some(slot) = self.selected.iter().position(|r| *r == row) {
            self.selected.remove(slot);
        } else {
            self.selected.push(row);
        }
    }

    pub fn replace_selection(&mut self, rows: impl IntoIterator<Item = usize>) {
        self.selected.clear();
        for row in rows {
            if !self.selected.contains(&row) {
                self.selected.push(row);
            }
        }
    }

    pub fn toggle_sort(&mut self, column: usize) {
        match self.sort_col {
            Some(current) if current == column => {
                if self.sort_asc {
                    self.sort_asc = false;
                } else {
                    self.sort_col = None;
                    self.sort_asc = true;
                }
            }
            _ => {
                self.sort_col = Some(column);
                self.sort_asc = true;
            }
        }
    }

    /// Filter by the query across every cell, then apply the current sort.
    pub fn ordered_indices(&self, rows: &[Vec<String>]) -> Vec<usize> {
        self.display_indices(rows, &[])
    }

    /// Filter and sort generic rows.
    pub fn display_indices<R: TableRow>(&self, rows: &[R], columns: &[TableColumn]) -> Vec<usize> {
        self.display_indices_with(rows, columns, None)
    }

    pub fn display_indices_with<R: TableRow>(
        &self,
        rows: &[R],
        columns: &[TableColumn],
        compare: Option<&TableComparator<R>>,
    ) -> Vec<usize> {
        let query = self.query.to_lowercase();
        let mut order: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                query.is_empty()
                    || (0..columns.len().max(1))
                        .any(|column| row.cell_text(column).to_lowercase().contains(&query))
            })
            .map(|(index, _)| index)
            .collect();
        if let Some(column) = self.sort_col {
            let asc = self.sort_asc;
            order.sort_by(|&a, &b| {
                let ordering = if let Some(compare) = compare {
                    compare(&rows[a], &rows[b], column)
                } else {
                    rows[a].sort_text(column).cmp(&rows[b].sort_text(column))
                };
                if asc {
                    ordering
                } else {
                    ordering.reverse()
                }
            });
        }
        order
    }

    pub fn sync_columns(&mut self, columns: &[TableColumn]) {
        if self.widths.len() != columns.len() {
            self.widths = columns.iter().map(|column| column.width).collect();
        } else {
            for (width, column) in self.widths.iter_mut().zip(columns) {
                if !width.is_finite() || *width <= 0.0 {
                    *width = column.width;
                }
            }
        }
        if self.order.len() != columns.len()
            || self.order.iter().copied().any(|id| id >= columns.len())
        {
            self.order = (0..columns.len()).collect();
        }
    }

    pub fn width(&self, column: usize, columns: &[TableColumn]) -> f32 {
        self.widths
            .get(column)
            .copied()
            .unwrap_or_else(|| columns[column].width)
    }

    /// Leading contiguous frozen columns in display order.
    pub fn frozen_prefix(&self, columns: &[TableColumn]) -> usize {
        self.order
            .iter()
            .take_while(|id| columns.get(**id).is_some_and(|column| column.frozen))
            .count()
    }
}

/// Stable ordering with an optional custom comparator. `None` preserves input
/// order; default cell sorting is available through [`TableState`].
pub fn ordered_indices_for<R: TableRow>(
    rows: &[R],
    _columns: &[TableColumn],
    compare: Option<&TableComparator<R>>,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..rows.len()).collect();
    if let Some(compare) = compare {
        // The comparator receives no sort column here; callers that need one
        // use `TableState::display_indices_with`. Column 0 is the stable
        // default for this standalone ordering helper.
        order.sort_by(|&a, &b| compare(&rows[a], &rows[b], 0));
    }
    order
}

/// Clamp a resized column to its configured minimum.
pub fn clamped_width(column: &TableColumn, width: f32) -> f32 {
    width.max(column.min_width)
}

/// Select the inclusive original-index range between two display positions.
pub fn displayed_range_selection(
    order: &[usize],
    anchor_display: usize,
    current_display: usize,
) -> Vec<usize> {
    let start = anchor_display.min(current_display);
    let end = anchor_display.max(current_display);
    order
        .get(start..=end.min(order.len().saturating_sub(1)))
        .unwrap_or(&[])
        .to_vec()
}

/// Normalize a rectangle in display coordinates to original row/column cells.
pub fn cell_rectangle(
    order: &[usize],
    column_order: &[usize],
    start_row: usize,
    start_column: usize,
    end_row: usize,
    end_column: usize,
) -> Vec<TableCellPosition> {
    let row_range = start_row.min(end_row)..=start_row.max(end_row);
    let column_range = start_column.min(end_column)..=start_column.max(end_column);
    let mut cells = Vec::new();
    for display_row in row_range {
        let Some(&row) = order.get(display_row) else {
            continue;
        };
        for display_column in column_range.clone() {
            let Some(&column) = column_order.get(display_column) else {
                continue;
            };
            cells.push(TableCellPosition { row, column });
        }
    }
    cells
}

/// Whether two columns may exchange display positions without splitting a
/// group or interleaving frozen and non-frozen columns.
pub fn can_move_column(
    columns: &[TableColumn],
    groups: &[TableColumnGroup],
    from: usize,
    to: usize,
) -> bool {
    if from == to || from >= columns.len() || to >= columns.len() {
        return false;
    }
    let group = |id: usize| -> Option<usize> {
        groups.iter().position(|group| group.children.contains(&id))
    };
    if group(from) != group(to) {
        return false;
    }
    columns[from].frozen == columns[to].frozen
}

/// Move a column within its group and frozen region.
pub fn moved_column_order(
    order: &[usize],
    columns: &[TableColumn],
    groups: &[TableColumnGroup],
    from: usize,
    to: usize,
) -> Option<Vec<usize>> {
    if !can_move_column(columns, groups, from, to) {
        return None;
    }
    let mut next = order.to_vec();
    let from_position = next.iter().position(|id| *id == from)?;
    let to_position = next.iter().position(|id| *id == to)?;
    next.remove(from_position);
    next.insert(to_position, from);
    // A move must not separate grouped children by an unrelated column.
    for group in groups {
        let positions: Vec<usize> = next
            .iter()
            .enumerate()
            .filter_map(|(position, id)| group.children.contains(id).then_some(position))
            .collect();
        if let (Some(first), Some(last)) = (positions.first(), positions.last()) {
            let between = &next[*first..=*last];
            if between.iter().any(|id| !group.children.contains(id)) {
                return None;
            }
        }
    }
    let mut seen_frozen = false;
    let mut reached_scrollable = false;
    for id in &next {
        if columns[*id].frozen {
            seen_frozen = true;
            if reached_scrollable {
                return None;
            }
        } else {
            reached_scrollable = true;
        }
    }
    let _ = seen_frozen;
    Some(next)
}

/// Reactive table state and sort/selection commands.
#[derive(Clone)]
pub struct TableController {
    store: vgui::Store<TableState>,
    set_store: vgui::SetStore<TableState>,
}

impl TableController {
    /// Create persistent table state in the current render scope.
    pub fn new() -> Self {
        let (store, set_store) = vgui::create_store(TableState::default());
        Self { store, set_store }
    }

    pub fn with_state<R>(&self, f: impl FnOnce(&TableState) -> R) -> R {
        self.store.with(f)
    }

    pub fn snapshot(&self) -> TableState {
        self.store.get()
    }

    pub fn store(&self) -> vgui::Store<TableState> {
        self.store.clone()
    }

    pub fn toggle_sort(&self, column: usize, cx: &mut App) {
        self.set_store.update(cx, |state| state.toggle_sort(column));
    }

    pub fn toggle_row(&self, row: usize, cx: &mut App) {
        self.set_store.update(cx, |state| {
            state.active = Some(row);
            state.anchor = Some(row);
            state.toggle(row);
        });
    }

    /// Apply a row click. `additive` is Ctrl/Cmd; `range` is Shift.
    #[allow(clippy::too_many_arguments)]
    pub fn click_row(
        &self,
        row: usize,
        display_position: usize,
        order: &[usize],
        mode: TableSelectionMode,
        additive: bool,
        range: bool,
        cx: &mut App,
    ) {
        self.set_store.update(cx, |state| {
            let anchor_display = state
                .anchor
                .and_then(|anchor| order.iter().position(|id| *id == anchor))
                .unwrap_or(display_position);
            state.active = Some(row);
            match mode {
                TableSelectionMode::None => {}
                TableSelectionMode::Single => {
                    state.replace_selection([row]);
                    state.anchor = Some(row);
                }
                TableSelectionMode::Multiple if range => {
                    let rows = displayed_range_selection(order, anchor_display, display_position);
                    if additive {
                        for row in rows {
                            if !state.selected.contains(&row) {
                                state.selected.push(row);
                            }
                        }
                    } else {
                        state.replace_selection(rows);
                    }
                }
                TableSelectionMode::Multiple if additive => {
                    state.toggle(row);
                    state.anchor = Some(row);
                }
                TableSelectionMode::Multiple => {
                    state.toggle(row);
                    state.anchor = Some(row);
                }
                TableSelectionMode::Cell | TableSelectionMode::Column => {}
            }
        });
    }

    pub fn set_active(&self, row: Option<usize>, cx: &mut App) {
        self.set_store.update(cx, |state| state.active = row);
    }

    pub fn select_range(&self, from: usize, to: usize, order: &[usize], cx: &mut App) {
        let Some(from_position) = order.iter().position(|id| *id == from) else {
            return;
        };
        let Some(to_position) = order.iter().position(|id| *id == to) else {
            return;
        };
        let rows = displayed_range_selection(order, from_position, to_position);
        self.set_store
            .update(cx, |state| state.replace_selection(rows));
    }

    pub fn select_all(&self, order: &[usize], cx: &mut App) {
        self.set_store
            .update(cx, |state| state.replace_selection(order.iter().copied()));
    }

    pub fn clear_selection(&self, cx: &mut App) {
        self.set_store.update(cx, |state| {
            state.selected.clear();
            state.selected_cells.clear();
            state.selected_columns.clear();
            state.anchor = None;
            state.cell_anchor = None;
        });
    }

    pub fn set_query(&self, query: impl Into<String>, cx: &mut App) {
        let query = query.into();
        self.set_store.update(cx, |state| {
            if state.query != query {
                state.query = query;
                state.active = None;
                state.current_cell = None;
                state.cell_anchor = None;
            }
        });
    }

    pub fn resize_column(&self, column: usize, width: f32, cx: &mut App) {
        self.set_store.update(cx, |state| {
            if let Some(current) = state.widths.get_mut(column) {
                if width.is_finite() {
                    *current = width.max(0.0);
                }
            }
        });
    }

    pub fn finish_column_resize(&self, column: usize, width: f32, cx: &mut App) {
        self.resize_column(column, width.max(0.0), cx);
    }

    pub fn move_column(
        &self,
        from: usize,
        to: usize,
        columns: &[TableColumn],
        groups: &[TableColumnGroup],
        cx: &mut App,
    ) -> bool {
        let next = self
            .store
            .with(|state| moved_column_order(&state.order, columns, groups, from, to));
        if let Some(next) = next {
            self.set_store.update(cx, |state| state.order = next);
            true
        } else {
            false
        }
    }

    pub fn move_column_by_keyboard(
        &self,
        column: usize,
        direction: isize,
        columns: &[TableColumn],
        groups: &[TableColumnGroup],
        cx: &mut App,
    ) {
        let to = self.store.with(|state| {
            let position = state.order.iter().position(|id| *id == column)?;
            let next = position as isize + direction;
            (next >= 0).then_some(state.order.get(next as usize).copied()?)
        });
        if let Some(to) = to {
            self.move_column(column, to, columns, groups, cx);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn click_cell(
        &self,
        position: TableCellPosition,
        display_row: usize,
        display_column: usize,
        order: &[usize],
        column_order: &[usize],
        additive: bool,
        range: bool,
        cx: &mut App,
    ) {
        self.set_store.update(cx, |state| {
            let anchor = if range {
                state.cell_anchor.unwrap_or(position)
            } else {
                position
            };
            let anchor_row = order
                .iter()
                .position(|row| *row == anchor.row)
                .unwrap_or(display_row);
            let anchor_column = column_order
                .iter()
                .position(|column| *column == anchor.column)
                .unwrap_or(display_column);
            let cells = cell_rectangle(
                order,
                column_order,
                anchor_row,
                anchor_column,
                display_row,
                display_column,
            );
            if additive && !range {
                if state.selected_cells.contains(&position) {
                    state.selected_cells.retain(|cell| *cell != position);
                } else {
                    state.selected_cells.push(position);
                }
            } else {
                state.selected_cells = cells;
            }
            state.current_cell = Some(position);
            if !range {
                state.cell_anchor = Some(position);
            }
            state.active = Some(position.row);
        });
    }

    pub fn select_column(&self, column: usize, additive: bool, cx: &mut App) {
        self.set_store.update(cx, |state| {
            if additive {
                if let Some(position) = state.selected_columns.iter().position(|id| *id == column) {
                    state.selected_columns.remove(position);
                } else {
                    state.selected_columns.push(column);
                }
            } else {
                state.selected_columns = vec![column];
            }
            state.active_column = Some(column);
        });
    }
}

impl Default for TableController {
    fn default() -> Self {
        Self::new()
    }
}

/// Cell renderer with row/selection context.
pub type CellRenderer<R> = TableCellRenderer<R>;

/// A data-grid configuration.
pub struct DataTable<R: TableRow = Vec<String>> {
    pub columns: Vec<TableColumn>,
    pub rows: Vec<R>,
    pub groups: Vec<TableColumnGroup>,
    pub compare: Option<Rc<TableComparator<R>>>,
    pub render_cells: Option<TableCellRenderer<R>>,
    pub viewport_height: Option<f32>,
    pub row_height: f32,
    pub selection_mode: TableSelectionMode,
    pub on_row_activate: Option<TableRowActivateHandler>,
    pub has_more: bool,
    pub loading: bool,
    pub load_more_threshold: Option<usize>,
    pub on_load_more: Option<TableLoadMoreHandler>,
    pub on_copy: Option<TableCopyHandler>,
    pub accessibility_label: Option<SharedString>,
}

impl<R: TableRow> DataTable<R> {
    pub fn new(columns: Vec<TableColumn>, rows: Vec<R>) -> Self {
        Self {
            columns,
            rows,
            groups: Vec::new(),
            compare: None,
            render_cells: None,
            viewport_height: None,
            row_height: 30.0,
            selection_mode: TableSelectionMode::Multiple,
            on_row_activate: None,
            has_more: false,
            loading: false,
            load_more_threshold: None,
            on_load_more: None,
            on_copy: None,
            accessibility_label: None,
        }
    }

    pub fn groups(mut self, groups: Vec<TableColumnGroup>) -> Self {
        self.groups = groups;
        self
    }

    pub fn sort_by(mut self, compare: impl Fn(&R, &R, usize) -> Ordering + 'static) -> Self {
        self.compare = Some(Rc::new(compare));
        self
    }

    pub fn render_cells(
        mut self,
        renderer: impl Fn(&R, TableCellInfo, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_cells = Some(Rc::new(renderer));
        self
    }

    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = Some(height.max(0.0));
        self
    }

    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = height.max(1.0);
        self
    }

    pub fn selection_mode(mut self, mode: TableSelectionMode) -> Self {
        self.selection_mode = mode;
        self
    }

    pub fn on_row_activate(mut self, handler: impl Fn(usize, &mut App) + 'static) -> Self {
        self.on_row_activate = Some(Rc::new(handler));
        self
    }

    pub fn has_more(mut self, has_more: bool) -> Self {
        self.has_more = has_more;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn load_more_threshold(mut self, threshold: usize) -> Self {
        self.load_more_threshold = Some(threshold);
        self
    }

    pub fn on_load_more(mut self, handler: impl Fn(&mut App) + 'static) -> Self {
        self.on_load_more = Some(Rc::new(handler));
        self
    }

    pub fn on_copy(mut self, handler: impl Fn(String, &mut App) + 'static) -> Self {
        self.on_copy = Some(Rc::new(handler));
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn into_parts(self) -> (Vec<TableColumn>, Vec<R>) {
        (self.columns, self.rows)
    }
}

impl DataTable<Vec<String>> {
    /// Preserve the original simple constructor's type inference.
    pub fn strings(columns: Vec<TableColumn>, rows: Vec<Vec<String>>) -> Self {
        Self::new(columns, rows)
    }
}

/// Build tab-separated copy text for the current selection. With no explicit
/// selection, all display rows are copied.
pub fn copy_text<R: TableRow>(rows: &[R], columns: &[TableColumn], state: &TableState) -> String {
    let column_order = if state.order.is_empty() {
        (0..columns.len()).collect::<Vec<_>>()
    } else {
        state.order.clone()
    };
    match state.selection_mode_for_copy() {
        TableSelectionMode::Cell if !state.selected_cells.is_empty() => {
            let selected_rows: Vec<usize> = state
                .selected_cells
                .iter()
                .map(|cell| cell.row)
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            selected_rows
                .into_iter()
                .map(|row| {
                    column_order
                        .iter()
                        .filter(|column| state.is_cell_selected(row, **column))
                        .map(|column| rows[row].cell_text(*column))
                        .collect::<Vec<_>>()
                        .join("\t")
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        TableSelectionMode::Column if !state.selected_columns.is_empty() => rows
            .iter()
            .map(|row| {
                state
                    .selected_columns
                    .iter()
                    .map(|column| row.cell_text(*column))
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => {
            let selected: std::collections::BTreeSet<usize> =
                state.selected.iter().copied().collect();
            rows.iter()
                .enumerate()
                .filter(|(index, _)| selected.is_empty() || selected.contains(index))
                .map(|(_, row)| {
                    column_order
                        .iter()
                        .map(|column| row.cell_text(*column))
                        .collect::<Vec<_>>()
                        .join("\t")
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
    }
}

impl TableState {
    // Selection mode is supplied by DataTable during rendering; copy text uses
    // the nonempty selection shape when no mode is stored.
    fn selection_mode_for_copy(&self) -> TableSelectionMode {
        if !self.selected_cells.is_empty() {
            TableSelectionMode::Cell
        } else if !self.selected_columns.is_empty() {
            TableSelectionMode::Column
        } else {
            TableSelectionMode::Multiple
        }
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    fn columns() -> Vec<TableColumn> {
        vec![
            TableColumn::new("A", 100.0).min_width(40.0),
            TableColumn::new("B", 100.0),
            TableColumn::new("C", 100.0),
        ]
    }

    #[test]
    fn filtering_and_sorting_keep_original_indices() {
        let rows = vec![
            vec!["Carol".into(), "2".into()],
            vec!["Alice".into(), "1".into()],
            vec!["Bob".into(), "3".into()],
        ];
        let mut state = TableState::default();
        state.toggle_sort(0);
        assert_eq!(state.ordered_indices(&rows), vec![1, 2, 0]);
        state.query = "o".into();
        assert_eq!(state.ordered_indices(&rows), vec![2, 0]);
        state.sort_asc = false;
        assert_eq!(state.ordered_indices(&rows), vec![0, 2]);
    }

    #[test]
    fn shift_range_uses_display_order() {
        let order = vec![1, 2, 0];
        assert_eq!(displayed_range_selection(&order, 0, 1), vec![1, 2]);
        assert_eq!(displayed_range_selection(&order, 2, 1), vec![2, 0]);
    }

    #[test]
    fn width_clamp_and_column_move_respect_groups() {
        let columns = columns();
        assert_eq!(clamped_width(&columns[0], 1.0), 40.0);
        let groups = vec![TableColumnGroup::new("G", vec![0, 1])];
        assert!(moved_column_order(&[0, 1, 2], &columns, &groups, 0, 1).is_some());
        assert!(moved_column_order(&[0, 1, 2], &columns, &groups, 0, 2).is_none());
    }

    #[test]
    fn cell_rectangles_use_original_row_ids() {
        let cells = cell_rectangle(&[2, 0, 1], &[1, 0], 0, 0, 1, 1);
        assert_eq!(
            cells,
            vec![
                TableCellPosition { row: 2, column: 1 },
                TableCellPosition { row: 2, column: 0 },
                TableCellPosition { row: 0, column: 1 },
                TableCellPosition { row: 0, column: 0 },
            ]
        );
    }

    #[test]
    fn copy_is_tab_separated_and_column_ordered() {
        let rows = vec![vec!["a".into(), "b".into()]];
        let state = TableState {
            order: vec![1, 0],
            ..TableState::default()
        };
        assert_eq!(copy_text(&rows, &columns()[..2], &state), "b\ta");
    }
}
