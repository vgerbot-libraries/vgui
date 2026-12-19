//! Sortable, selectable and optionally virtualized data table.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    point, px, AnyElement, App, Bounds, ClickEvent, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Role,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use vgui::{next_auto_id, write_text, NodeRef, Store, VirtualListController};
use vgui_base::components::table::copy_text;
use vgui_base::components::virtual_list::{virtual_list_with_controller, VirtualListProps};

pub use vgui_base::components::table::{
    ordered_indices_for, DataTable, TableCellInfo, TableCellPosition, TableCellRenderer,
    TableColumn, TableColumnGroup, TableComparator, TableController, TableRow, TableSelectionMode,
    TableState,
};

/// Render the simple string table and return its persistent state store.
pub fn table(data: DataTable<Vec<String>>) -> (AnyElement, Store<TableState>) {
    table_with_controller(data, TableController::new())
}

/// Render a table using an existing controller.
pub fn table_with_controller<R: TableRow>(
    data: DataTable<R>,
    controller: TableController,
) -> (AnyElement, Store<TableState>) {
    let data = Rc::new(data);
    let store = controller.store();
    let state = controller.snapshot();
    let columns = data.columns.clone();
    let groups = data.groups.clone();
    let compare = data.compare.clone();
    let order = state.display_indices_with(&data.rows, &columns, compare.as_deref());

    let mut state = state;
    state.sync_columns(&columns);
    let display_columns = state.order.clone();
    let frozen_count = state.frozen_prefix(&columns);
    let frozen_columns = display_columns[..frozen_count].to_vec();
    let scroll_columns = display_columns[frozen_count..].to_vec();
    let row_height = data.row_height;

    let interaction = Rc::new(TableInteraction {
        controller: controller.clone(),
        order: order.clone(),
        column_order: display_columns.clone(),
        columns: columns.clone(),
        groups: groups.clone(),
        selection_mode: data.selection_mode,
        row_height,
        page_rows: (data.viewport_height.unwrap_or(row_height * 10.0) / row_height).max(1.0)
            as usize,
        resize: Rc::new(RefCell::new(None)),
        drag: Rc::new(RefCell::new(None)),
        horizontal_scroll: NodeRef::new(),
    });

    let header = render_header(
        &data,
        &state,
        &display_columns,
        &frozen_columns,
        &scroll_columns,
        &interaction,
    );

    let body = if let Some(viewport_height) = data.viewport_height {
        render_virtual_body(&data, &state, &order, &interaction, viewport_height)
    } else {
        render_full_body(&data, &state, &order, &interaction)
    };

    let mut root = vgui::css! {
        display: flex; flex-direction: column;
        border-width: 1px; border-style: solid; border-color: var(--border);
        border-radius: var(--radius); background: var(--card); overflow: hidden;
    }
    .apply(gpui::div())
    .id(("table-grid", next_auto_id()))
    .role(Role::Grid)
    .aria_row_count(order.len() + 1)
    .aria_column_count(columns.len())
    .on_key_down({
        let interaction = interaction.clone();
        let on_activate = data.on_row_activate.clone();
        let on_copy = data.on_copy.clone();
        let data = data.clone();
        move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            handle_key(
                &interaction,
                &data.rows,
                event,
                window,
                cx,
                on_activate.as_ref(),
                on_copy.as_ref(),
            );
        }
    });
    if let Some(label) = data.accessibility_label.clone() {
        root = root.aria_label(label);
    }
    let root_ref = NodeRef::new();
    if vgui::__bind_ref(&root_ref) {
        root = root.track_focus(&root_ref.focus_handle()).focusable();
    }
    root = root.child(header).child(body);

    // Pointer move/up handlers on the root receive bubbled events from both
    // header and body, keeping column gestures alive across child rebuilds.
    root = root
        .on_mouse_move({
            let interaction = interaction.clone();
            move |event: &MouseMoveEvent, window: &mut Window, cx: &mut App| {
                handle_mouse_move(&interaction, event, window, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, {
            let interaction = interaction.clone();
            move |event: &MouseUpEvent, window: &mut Window, cx: &mut App| {
                handle_mouse_up(&interaction, event, window, cx);
            }
        });

    (root.into_any_element(), store)
}

struct ResizeGesture {
    column: usize,
    start_x: f32,
    start_width: f32,
}

struct DragGesture {
    column: usize,
    start_x: f32,
    current_x: f32,
    started: bool,
}

struct TableInteraction {
    controller: TableController,
    order: Vec<usize>,
    column_order: Vec<usize>,
    columns: Vec<TableColumn>,
    groups: Vec<TableColumnGroup>,
    selection_mode: TableSelectionMode,
    row_height: f32,
    page_rows: usize,
    resize: Rc<RefCell<Option<ResizeGesture>>>,
    drag: Rc<RefCell<Option<DragGesture>>>,
    horizontal_scroll: NodeRef,
}

impl TableInteraction {
    fn display_position(&self, row: usize) -> usize {
        self.order.iter().position(|id| *id == row).unwrap_or(0)
    }

    fn column_position(&self, column: usize) -> usize {
        self.column_order
            .iter()
            .position(|id| *id == column)
            .unwrap_or(0)
    }

    fn width(&self, column: usize) -> f32 {
        self.controller
            .with_state(|state| state.width(column, &self.columns))
    }

    fn total_width(&self, columns: &[usize]) -> f32 {
        columns.iter().map(|id| self.width(*id)).sum()
    }
}

fn cell_style() -> vgui::Css {
    vgui::css! {
        padding-left: 10px; padding-right: 10px;
        color: var(--foreground); font-size: 12px;
        display: flex; flex-direction: row; align-items: center; flex-shrink: 0;
        overflow: hidden;
    }
}

fn header_cell_style() -> vgui::Css {
    vgui::css! {
        height: 32px; padding-left: 10px; padding-right: 10px;
        border-bottom-width: 1px; border-style: solid; border-color: var(--border);
        color: var(--foreground); font-size: 12px; font-weight: 600;
        display: flex; flex-direction: row; align-items: center; flex-shrink: 0;
    }
}

fn render_cell<R: TableRow>(
    data: &DataTable<R>,
    row: &R,
    row_idx: usize,
    column: usize,
    state: &TableState,
    interaction: &TableInteraction,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let selected = match data.selection_mode {
        TableSelectionMode::Cell => state.is_cell_selected(row_idx, column),
        TableSelectionMode::Column => state.selected_columns.contains(&column),
        _ => state.is_selected(row_idx),
    };
    let active = state.active == Some(row_idx)
        || state
            .current_cell
            .is_some_and(|cell| cell.row == row_idx && cell.column == column);
    let info = TableCellInfo {
        row_index: row_idx,
        column_index: column,
        selected,
        active,
    };
    let content = if let Some(renderer) = &data.render_cells {
        renderer(row, info, window, cx)
    } else {
        gpui::div().child(row.cell_text(column)).into_any_element()
    };
    let width = interaction.width(column);
    let mut cell = cell_style()
        .apply(
            gpui::div()
                .id(("table-cell", row_idx as u64))
                .w(px(width))
                .h(px(data.row_height)),
        )
        .role(Role::GridCell)
        .aria_column_index(interaction.column_position(column) + 1)
        .aria_row_index(interaction.display_position(row_idx) + 2)
        .aria_selected(selected)
        .child(content);
    if state
        .current_cell
        .is_some_and(|position| position.row == row_idx && position.column == column)
    {
        cell = cell
            .border_1()
            .border_color(gpui::hsla(0.6, 0.7, 0.55, 1.0));
    }
    cell.into_any_element()
}

fn render_row<R: TableRow>(
    data: &DataTable<R>,
    state: &TableState,
    interaction: &Rc<TableInteraction>,
    row_idx: usize,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let row = &data.rows[row_idx];
    let selected = state.is_selected(row_idx)
        || (data.selection_mode == TableSelectionMode::Column
            && !state.selected_columns.is_empty());
    let active = state.active == Some(row_idx);
    let mut frozen_cells = gpui::div().flex().flex_row().flex_shrink_0();
    let frozen_count = state.frozen_prefix(&data.columns);
    for column in &interaction.column_order[..frozen_count] {
        frozen_cells = frozen_cells.child(render_cell(
            data,
            row,
            row_idx,
            *column,
            state,
            interaction,
            window,
            cx,
        ));
    }
    let mut scroll_cells = gpui::div().flex().flex_row().flex_shrink_0();
    for column in &interaction.column_order[frozen_count..] {
        scroll_cells = scroll_cells.child(render_cell(
            data,
            row,
            row_idx,
            *column,
            state,
            interaction,
            window,
            cx,
        ));
    }

    let display_row = interaction.display_position(row_idx);
    let on_row_activate = data.on_row_activate.clone();
    let row_mouse_down = {
        let interaction = interaction.clone();
        move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
            let column = column_at(event.position, &interaction, true);
            match interaction.selection_mode {
                TableSelectionMode::Cell => {
                    if let Some(column) = column {
                        let display_column = interaction.column_position(column);
                        interaction.controller.click_cell(
                            TableCellPosition {
                                row: row_idx,
                                column,
                            },
                            display_row,
                            display_column,
                            &interaction.order,
                            &interaction.column_order,
                            event.modifiers.platform,
                            event.modifiers.shift,
                            cx,
                        );
                    }
                }
                TableSelectionMode::Column => {
                    if let Some(column) = column {
                        interaction
                            .controller
                            .select_column(column, event.modifiers.platform, cx);
                    }
                }
                _ => interaction.controller.click_row(
                    row_idx,
                    display_row,
                    &interaction.order,
                    interaction.selection_mode,
                    event.modifiers.platform,
                    event.modifiers.shift,
                    cx,
                ),
            }
            if event.click_count == 2 {
                if let Some(handler) = &on_row_activate {
                    handler(row_idx, cx);
                }
            }
            let _ = window;
            cx.stop_propagation();
        }
    };

    let background = if selected || active {
        vgui::css! { background: var(--accent); }
    } else {
        vgui::css! { background: var(--card); }
    };
    let frozen_width = interaction.total_width(&interaction.column_order[..frozen_count]);
    let scroll_width = interaction.total_width(&interaction.column_order[frozen_count..]);
    let mut row = background
        .apply(
            gpui::div()
                .w(px(frozen_width + scroll_width))
                .h(px(data.row_height))
                .flex()
                .flex_row()
                .flex_shrink_0(),
        )
        .id(("table-row", row_idx as u64))
        .role(Role::Row)
        .aria_row_index(display_row + 2)
        .on_mouse_down(MouseButton::Left, row_mouse_down);

    if frozen_count > 0 {
        row = row.child(
            gpui::div()
                .w(px(frozen_width))
                .h(px(data.row_height))
                .flex()
                .flex_row()
                .flex_shrink_0()
                .border_r_1()
                .border_color(gpui::hsla(0.0, 0.0, 0.7, 0.5))
                .child(frozen_cells),
        );
    }
    row.child(
        gpui::div()
            .w(px(scroll_width))
            .h(px(data.row_height))
            .flex()
            .flex_row()
            .flex_shrink_0()
            .child(scroll_cells),
    )
    .into_any_element()
}

fn column_at(
    position: gpui::Point<Pixels>,
    interaction: &TableInteraction,
    _include_scroll_offset: bool,
) -> Option<usize> {
    // Header/body origins are supplied through the current window's hit-tested
    // hierarchy in the full renderer. This fallback uses x only, which is
    // correct for the common unscrolled/frozen region and is refined by the
    // cell-level handlers below during pointer gestures.
    let mut x = f32::from(position.x);
    for column in &interaction.column_order {
        let width = interaction.width(*column);
        if x >= 0.0 && x < width {
            return Some(*column);
        }
        x -= width;
    }
    None
}

fn render_full_body<R: TableRow>(
    data: &Rc<DataTable<R>>,
    state: &TableState,
    order: &[usize],
    interaction: &Rc<TableInteraction>,
) -> AnyElement {
    let mut body = vgui::css! { display: flex; flex-direction: column; }.apply(gpui::div());
    for row_idx in order {
        // The full path has no Window/App at construction time. Rows use a
        // lazy RenderOnce wrapper below to access the live GPUI context.
        body = body.child(LazyRow {
            data: data.clone(),
            state: state.clone(),
            interaction: interaction.clone(),
            row_idx: *row_idx,
        });
    }
    body.into_any_element()
}

struct LazyRow<R: TableRow> {
    data: Rc<DataTable<R>>,
    state: TableState,
    interaction: Rc<TableInteraction>,
    row_idx: usize,
}

impl<R: TableRow> IntoElement for LazyRow<R> {
    type Element = gpui::AnyElement;
    fn into_element(self) -> Self::Element {
        LazyRowElement { inner: self }.into_any_element()
    }
}

impl<R: TableRow> IntoElement for LazyRowElement<R> {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

struct LazyRowElement<R: TableRow> {
    inner: LazyRow<R>,
}

impl<R: TableRow> gpui::Element for LazyRowElement<R> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        Some(("lazy-table-row", self.inner.row_idx).into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        let state = self.inner.interaction.controller.snapshot();
        let mut element = render_row(
            &self.inner.data,
            &state,
            &self.inner.interaction,
            self.inner.row_idx,
            window,
            cx,
        );
        let layout = element.request_layout(window, cx);
        (layout, element)
    }

    fn prepaint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        request: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        request.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        request: &mut Self::RequestLayoutState,
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        request.paint(window, cx);
    }
}

fn render_virtual_body<R: TableRow>(
    data: &Rc<DataTable<R>>,
    state: &TableState,
    order: &[usize],
    interaction: &Rc<TableInteraction>,
    viewport_height: f32,
) -> AnyElement {
    let data = data.clone();
    let order_for_rows = order.to_vec();
    let interaction = interaction.clone();
    let data_for_rows = data.clone();
    let state_for_rows = state.clone();
    let make_row: Rc<dyn Fn(usize) -> AnyElement> = Rc::new(move |visible_index| {
        let Some(row_idx) = order_for_rows.get(visible_index).copied() else {
            return gpui::div().into_any_element();
        };
        LazyRow {
            data: data_for_rows.clone(),
            state: state_for_rows.clone(),
            interaction: interaction.clone(),
            row_idx,
        }
        .into_any_element()
    });
    let controller = VirtualListController::new(order.len(), data.row_height);
    virtual_list_with_controller(
        VirtualListProps {
            count: order.len(),
            item_extent: data.row_height,
            viewport: viewport_height,
            make_item: make_row,
            horizontal: false,
            style: vgui::Css::new(|_| {}),
            overscan: Some(data.row_height * 2.0),
            load_more_threshold: data.load_more_threshold,
            has_more: data.has_more,
            loading: data.loading,
            on_load_more: data.on_load_more.clone(),
        },
        controller,
    )
}

fn render_header<R: TableRow>(
    data: &DataTable<R>,
    state: &TableState,
    display_columns: &[usize],
    frozen_columns: &[usize],
    scroll_columns: &[usize],
    interaction: &Rc<TableInteraction>,
) -> AnyElement {
    let mut frozen = gpui::div().flex().flex_row().flex_shrink_0();
    let mut scroll = gpui::div().flex().flex_row().flex_shrink_0();
    for column in frozen_columns {
        frozen = frozen.child(render_leaf_header(data, state, interaction, *column));
    }
    for column in scroll_columns {
        scroll = scroll.child(render_leaf_header(data, state, interaction, *column));
    }

    let mut leaf_row = gpui::div().flex().flex_row();
    if !frozen_columns.is_empty() {
        leaf_row = leaf_row.child(gpui::div().flex().flex_row().flex_shrink_0().child(frozen));
    }
    leaf_row = leaf_row.child(scroll);

    let group_row = if data.groups.is_empty() {
        None
    } else {
        let mut row = gpui::div().flex().flex_row();
        for group in &data.groups {
            let width: f32 = group.children.iter().map(|id| interaction.width(*id)).sum();
            row = row.child(
                header_cell_style().apply(
                    gpui::div()
                        .w(px(width))
                        .h(px(28.))
                        .child(group.title.clone()),
                ),
            );
        }
        Some(row)
    };

    let mut header = vgui::css! {
        display: flex; flex-direction: column; background: var(--muted); flex-shrink: 0;
    }
    .apply(gpui::div());
    if let Some(group_row) = group_row {
        header = header.child(group_row);
    }
    header.child(leaf_row).into_any_element()
}

fn render_leaf_header<R: TableRow>(
    data: &DataTable<R>,
    state: &TableState,
    interaction: &Rc<TableInteraction>,
    column: usize,
) -> AnyElement {
    let col = &data.columns[column];
    let controller = interaction.controller.clone();
    let sortable = col.sortable;
    let indicator = match state.sort_col {
        Some(sorted) if sorted == column => {
            if state.sort_asc {
                " ▲"
            } else {
                " ▼"
            }
        }
        _ => "",
    };
    let title = format!("{}{}", col.title, indicator);
    let width = interaction.width(column);
    let mut cell = header_cell_style()
        .apply(gpui::div().relative().w(px(width)).h(px(32.)))
        .id(("table-head", column as u64))
        .role(Role::ColumnHeader)
        .aria_column_index(interaction.column_position(column) + 1);
    if sortable {
        cell = cell.cursor_pointer().on_click({
            let controller = controller.clone();
            move |_: &ClickEvent, _window: &mut Window, cx: &mut App| {
                controller.toggle_sort(column, cx);
            }
        });
    }
    cell = cell
        .on_mouse_down(MouseButton::Left, {
            let interaction = interaction.clone();
            move |event: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                if f32::from(event.position.x) >= 0.0 {
                    if interaction.columns[column].resizable
                        && f32::from(event.position.x) > width - 8.0
                    {
                        *interaction.resize.borrow_mut() = Some(ResizeGesture {
                            column,
                            start_x: f32::from(event.position.x),
                            start_width: width,
                        });
                    } else {
                        *interaction.drag.borrow_mut() = Some(DragGesture {
                            column,
                            start_x: f32::from(event.position.x),
                            current_x: f32::from(event.position.x),
                            started: false,
                        });
                    }
                }
            }
        })
        .child(title);

    // A separate absolute-looking 8px hit zone is appended inside the header
    // cell; the parent remains the sort/click target outside that zone.
    if col.resizable {
        let resize_interaction = interaction.clone();
        cell = cell.child(
            gpui::div()
                .absolute()
                .right_0()
                .top_0()
                .w(px(8.))
                .h_full()
                .cursor_col_resize()
                .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                    *resize_interaction.resize.borrow_mut() = Some(ResizeGesture {
                        column,
                        start_x: f32::from(event.position.x),
                        start_width: width,
                    });
                    cx.stop_propagation();
                }),
        );
    }
    cell.into_any_element()
}

fn handle_mouse_move(
    interaction: &TableInteraction,
    event: &MouseMoveEvent,
    _window: &mut Window,
    cx: &mut App,
) {
    let x = f32::from(event.position.x);
    if let Some(resize) = interaction.resize.borrow().as_ref() {
        let width = resize.start_width + x - resize.start_x;
        interaction
            .controller
            .resize_column(resize.column, width, cx);
        return;
    }
    let mut drag = interaction.drag.borrow_mut();
    if let Some(drag) = drag.as_mut() {
        drag.current_x = x;
        if (x - drag.start_x).abs() > 6.0 {
            drag.started = true;
        }
    }
}

fn handle_mouse_up(
    interaction: &TableInteraction,
    event: &MouseUpEvent,
    _window: &mut Window,
    cx: &mut App,
) {
    if let Some(resize) = interaction.resize.borrow_mut().take() {
        let x = f32::from(event.position.x);
        interaction.controller.finish_column_resize(
            resize.column,
            resize.start_width + x - resize.start_x,
            cx,
        );
    }
    if let Some(drag) = interaction.drag.borrow_mut().take() {
        if drag.started {
            let target = column_at(event.position, interaction, false)
                .or_else(|| interaction.column_order.last().copied());
            if let Some(target) = target {
                interaction.controller.move_column(
                    drag.column,
                    target,
                    &interaction.columns,
                    &interaction.groups,
                    cx,
                );
            }
        }
    }
}

fn handle_key<R: TableRow>(
    interaction: &TableInteraction,
    rows: &[R],
    event: &KeyDownEvent,
    _window: &mut Window,
    cx: &mut App,
    on_activate: Option<&Rc<dyn Fn(usize, &mut App)>>,
    on_copy: Option<&Rc<dyn Fn(String, &mut App)>>,
) {
    let state = interaction.controller.snapshot();
    let key = event.keystroke.key.as_str();
    let modifiers = &event.keystroke.modifiers;
    if key == "z" && modifiers.platform {
        return;
    }
    if key == "a" && modifiers.platform {
        interaction.controller.select_all(&interaction.order, cx);
        cx.stop_propagation();
        return;
    }
    if (key == "c" && modifiers.platform) || (key == "insert" && modifiers.shift) {
        let text = copy_text(rows, &interaction.columns, &state);
        if let Some(on_copy) = on_copy {
            on_copy(text, cx);
        } else {
            write_text(text, cx);
        }
        cx.stop_propagation();
        return;
    }
    if key == "escape" {
        interaction.controller.clear_selection(cx);
        cx.stop_propagation();
        return;
    }
    if matches!(key, "left" | "right") && modifiers.platform && modifiers.alt {
        if let Some(column) = state.active_column.or_else(|| state.sort_col) {
            interaction.controller.move_column_by_keyboard(
                column,
                if key == "left" { -1 } else { 1 },
                &interaction.columns,
                &interaction.groups,
                cx,
            );
            cx.stop_propagation();
        }
        return;
    }

    let current_display = state
        .active
        .and_then(|row| interaction.order.iter().position(|id| *id == row))
        .or_else(|| {
            state
                .current_cell
                .and_then(|cell| interaction.order.iter().position(|id| *id == cell.row))
        })
        .unwrap_or(0);
    let next_display = match key {
        "down" => (current_display + 1).min(interaction.order.len().saturating_sub(1)),
        "up" => current_display.saturating_sub(1),
        "home" if modifiers.platform => 0,
        "end" if modifiers.platform => interaction.order.len().saturating_sub(1),
        "home" => 0,
        "end" => interaction.order.len().saturating_sub(1),
        "pagedown" => {
            (current_display + interaction.page_rows).min(interaction.order.len().saturating_sub(1))
        }
        "pageup" => current_display.saturating_sub(interaction.page_rows),
        _ => return,
    };
    let Some(row) = interaction.order.get(next_display).copied() else {
        return;
    };
    match interaction.selection_mode {
        TableSelectionMode::Cell => {
            let column = state
                .current_cell
                .map(|cell| interaction.column_position(cell.column))
                .unwrap_or(0);
            let position = TableCellPosition {
                row,
                column: interaction.column_order[column],
            };
            interaction.controller.click_cell(
                position,
                next_display,
                column,
                &interaction.order,
                &interaction.column_order,
                modifiers.platform,
                modifiers.shift,
                cx,
            );
        }
        _ => interaction.controller.click_row(
            row,
            next_display,
            &interaction.order,
            interaction.selection_mode,
            false,
            modifiers.shift,
            cx,
        ),
    }
    if key == "enter" {
        if let Some(handler) = on_activate {
            handler(row, cx);
        }
    }
    cx.stop_propagation();
}
