//! Sortable, selectable data table.
//!
//! [`DataTable`] renders columns of string cells with a sticky-style header
//! row. Clicking a sortable header cycles ascending → descending → unsorted;
//! clicking a body row toggles its selection. Ordering and selection live in a
//! reactive [`Store`] that is returned alongside the element so callers can
//! read the current sort and selection. Rows are laid out with explicit
//! column widths, so arbitrary content stays aligned.

use gpui::{
    px, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::{create_store, next_auto_id, Store};

pub use vgui_base::components::table::{DataTable, TableColumn, TableState};

/// Render the table, returning the element and the backing reactive
/// [`Store`] for reading sort/selection state.
pub fn table(data: DataTable) -> (gpui::AnyElement, Store<TableState>) {
    let (columns, rows) = data.into_parts();
    let (store, set_store): (Store<TableState>, vgui::SetStore<TableState>) =
        create_store(TableState::default());
    let snap = store.get();

    let order = snap.ordered_indices(&rows);

    // ── Header ──────────────────────────────────────────────────────────
    let mut header_cells = gpui::div().flex().flex_row();
    for (ci, col) in columns.iter().enumerate() {
        let set_store = set_store.clone();
        let sortable = col.sortable;
        let indicator = match snap.sort_col {
            Some(sc) if sc == ci => {
                if snap.sort_asc {
                    " \u{25B2}"
                } else {
                    " \u{25BC}"
                }
            }
            _ => "",
        };
        let title = format!("{}{}", col.title, indicator);
        let cell = vgui::css! {
            height: 32px; padding-left: 10px; padding-right: 10px;
            border-bottom-width: 1px; border-style: solid; border-color: var(--border);
            color: var(--foreground); font-size: 12px; font-weight: 600;
            display: flex; flex-direction: row; align-items: center; flex-shrink: 0;
        }
        .apply(gpui::div().w(px(col.width)).h(px(32.)));
        let cell = if sortable {
            cell.id(("table-head", next_auto_id()))
                .cursor_pointer()
                .on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                    set_store.update(cx, |s| s.toggle_sort(ci));
                })
        } else {
            cell.id(("table-head-static", next_auto_id()))
        };
        header_cells = header_cells.child(cell.child(title));
    }
    let header = vgui::css! {
        display: flex; flex-direction: row; background: var(--muted); flex-shrink: 0;
    }
    .apply(gpui::div())
    .child(header_cells);

    // ── Body (fold rows with .child so every row keeps hit testing) ─────
    let mut body = vgui::css! { display: flex; flex-direction: column; }.apply(gpui::div());
    for row_idx in order {
        let set_store = set_store.clone();
        let selected = snap.is_selected(row_idx);
        let mut cells = gpui::div().flex().flex_row();
        for (ci, col) in columns.iter().enumerate() {
            let text = rows
                .get(row_idx)
                .and_then(|r| r.get(ci))
                .cloned()
                .unwrap_or_default();
            let cell = vgui::css! {
                padding-left: 10px; padding-right: 10px;
                color: var(--foreground); font-size: 12px;
                display: flex; flex-direction: row; align-items: center; flex-shrink: 0;
            }
            .apply(gpui::div().w(px(col.width)).h(px(30.)))
            .child(text);
            cells = cells.child(cell);
        }
        let row_bg = if selected {
            vgui::css! {
                display: flex; flex-direction: row; flex-shrink: 0;
                background: var(--accent);
            }
        } else {
            vgui::css! {
                display: flex; flex-direction: row; flex-shrink: 0;
                background: var(--card);
            }
        };
        let row = row_bg
            .apply(
                gpui::div()
                    .w(px(columns.iter().map(|c| c.width).sum::<f32>()))
                    .h(px(30.)),
            )
            .id(("table-row", next_auto_id()))
            .cursor_pointer()
            .on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                set_store.update(cx, |s| s.toggle(row_idx));
            })
            .child(cells);
        body = body.child(row);
    }

    let element = vgui::css! {
        display: flex; flex-direction: column;
        border-width: 1px; border-style: solid; border-color: var(--border);
        border-radius: var(--radius); background: var(--card); overflow: hidden;
    }
    .apply(gpui::div())
    .child(header)
    .child(body)
    .into_any_element();

    (element, store)
}
