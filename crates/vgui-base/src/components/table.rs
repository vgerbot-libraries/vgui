//! Table data, sorting and selection state.
//!
//! The state is independent of the rendered columns: consumers retain a
//! reactive [`Store`](vgui::Store) of [`TableState`], while the style layer
//! owns header, cell and row rendering.

/// One column definition.
#[derive(Clone)]
pub struct TableColumn {
    /// Header title.
    pub title: String,
    /// Fixed column width in px.
    pub width: f32,
    /// Whether clicking the header sorts by this column.
    pub sortable: bool,
}

impl TableColumn {
    /// A non-sortable column.
    pub fn new(title: impl Into<String>, width: f32) -> Self {
        Self {
            title: title.into(),
            width,
            sortable: false,
        }
    }

    /// Allow header-click sorting on this column.
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }
}

/// Reactive table state observable by the host.
#[derive(Clone, Default)]
pub struct TableState {
    /// Column currently sorted, if any.
    pub sort_col: Option<usize>,
    /// Sort direction (`true` = ascending).
    pub sort_asc: bool,
    /// Selected row indices (in the original input order).
    pub selected: Vec<usize>,
}

impl TableState {
    /// Whether the original input row `row` is selected.
    pub fn is_selected(&self, row: usize) -> bool {
        self.selected.contains(&row)
    }

    /// Toggle selection of an original input row.
    pub fn toggle(&mut self, row: usize) {
        if let Some(slot) = self.selected.iter().position(|r| *r == row) {
            self.selected.remove(slot);
        } else {
            self.selected.push(row);
        }
    }

    /// Advance a header click through ascending → descending → unsorted.
    ///
    /// Selecting a different column starts a new ascending sort.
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

    /// Compute displayed row indices from the current sort.
    ///
    /// The returned indices always refer to the original `rows` order, so
    /// selection can retain original indices while the view is sorted.
    pub fn ordered_indices(&self, rows: &[Vec<String>]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..rows.len()).collect();
        if let Some(col) = self.sort_col {
            let asc = self.sort_asc;
            order.sort_by(|&a, &b| {
                let va = rows
                    .get(a)
                    .and_then(|r| r.get(col))
                    .map(String::as_str)
                    .unwrap_or("");
                let vb = rows
                    .get(b)
                    .and_then(|r| r.get(col))
                    .map(String::as_str)
                    .unwrap_or("");
                let cmp = va.cmp(vb);
                if asc {
                    cmp
                } else {
                    cmp.reverse()
                }
            });
        }
        order
    }
}

/// Reactive table state and sort/selection commands.
#[derive(Clone)]
pub struct TableController {
    store: vgui::Store<TableState>,
    set_store: vgui::SetStore<TableState>,
}

impl TableController {
    /// Create an empty sort/selection state in the current render scope.
    pub fn new() -> Self {
        let (store, set_store) = vgui::create_store(TableState::default());
        Self { store, set_store }
    }

    /// Current sort and selection snapshot.
    pub fn snapshot(&self) -> TableState {
        self.store.get()
    }

    /// Backing store returned to host readers.
    pub fn store(&self) -> vgui::Store<TableState> {
        self.store.clone()
    }

    /// Advance sorting for a header column.
    pub fn toggle_sort(&self, column: usize, cx: &mut gpui::App) {
        self.set_store.update(cx, |state| state.toggle_sort(column));
    }

    /// Toggle selection for an original input row.
    pub fn toggle_row(&self, row: usize, cx: &mut gpui::App) {
        self.set_store.update(cx, |state| state.toggle(row));
    }
}

impl Default for TableController {
    fn default() -> Self {
        Self::new()
    }
}

/// A data-grid configuration.
pub struct DataTable {
    columns: Vec<TableColumn>,
    rows: Vec<Vec<String>>,
}

impl DataTable {
    /// Start a table with the given columns and row data.
    ///
    /// Each row must have at least as many cells as there are columns.
    pub fn new(columns: Vec<TableColumn>, rows: Vec<Vec<String>>) -> Self {
        Self { columns, rows }
    }

    /// Consume the configuration into its columns and rows without copying.
    pub fn into_parts(self) -> (Vec<TableColumn>, Vec<Vec<String>>) {
        (self.columns, self.rows)
    }
}
