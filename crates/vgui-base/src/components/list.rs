//! Delegate-based lists with sections, asynchronous search debouncing,
//! keyboard navigation and near-end loading.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    px, AnyElement, App, AppContext, Entity, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Task, Window,
};
use vgui::{
    create_store, input_cb, next_auto_id, set_timeout, NodeRef, SetStore, Store, TextInput,
    TextInputProps, TextKind, TimeoutHandle, VirtualListController,
};

use super::virtual_list::{virtual_list_with_controller, LoadMoreHandler, VirtualListProps};

/// A section/item pair using stable section and item indices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Per-row interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListItemState {
    pub selected: bool,
    pub highlighted: bool,
    pub disabled: bool,
}

/// Persistent query and selection state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListState {
    pub query: String,
    pub selected: Option<IndexPath>,
    pub highlighted: Option<IndexPath>,
}

/// Visual slots supplied by the style layer.
#[derive(Clone)]
pub struct ListStyles {
    pub viewport: vgui::Css,
    pub row: vgui::Css,
    pub selected: vgui::Css,
    pub highlighted: vgui::Css,
    pub disabled: vgui::Css,
    pub header: vgui::Css,
    pub search: vgui::Css,
}

impl Default for ListStyles {
    fn default() -> Self {
        Self {
            viewport: vgui::Css::new(|_| {}),
            row: vgui::Css::new(|_| {}),
            selected: vgui::Css::new(|_| {}),
            highlighted: vgui::Css::new(|_| {}),
            disabled: vgui::Css::new(|style| style.opacity = Some(0.45)),
            header: vgui::Css::new(|_| {}),
            search: vgui::Css::new(|_| {}),
        }
    }
}

/// Data and behavior delegate for a list.
pub trait ListDelegate: 'static {
    fn sections_count(&self, _cx: &App) -> usize {
        1
    }

    fn items_count(&self, section: usize, cx: &App) -> usize;

    fn render_item(
        &self,
        ix: IndexPath,
        state: ListItemState,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement;

    fn item_disabled(&self, _ix: IndexPath, _cx: &App) -> bool {
        false
    }

    fn item_accessibility_label(&self, _ix: IndexPath, _cx: &App) -> Option<SharedString> {
        None
    }

    fn render_section_header(
        &self,
        _section: usize,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<AnyElement> {
        None
    }

    fn render_empty(&self, _window: &mut Window, _cx: &mut App) -> AnyElement {
        gpui::div().into_any_element()
    }

    fn set_selected_index(&self, _ix: Option<IndexPath>, _cx: &mut App) {}

    fn confirm(&self, _ix: IndexPath, _secondary: bool, _cx: &mut App) {}

    fn cancel(&self, _cx: &mut App) {}

    fn has_more(&self, _cx: &App) -> bool {
        false
    }

    fn load_more_threshold(&self) -> usize {
        20
    }

    fn load_more(&self, _cx: &mut App) {}
}

/// Optional asynchronous search behavior. The returned task is owned by the
/// controller and dropped when a newer search replaces it.
pub trait AsyncSearchDelegate: ListDelegate {
    fn perform_search(&self, query: &str, cx: &mut App) -> Task<()> {
        let _ = (query, cx);
        Task::ready(())
    }
}

struct SearchRuntime {
    task: Option<Task<()>>,
    debounce: Option<TimeoutHandle>,
    generation: u64,
}

struct ListRuntime {
    viewport: NodeRef,
    #[allow(dead_code)]
    search_input: Entity<TextInput>,
    virtual_controller: VirtualListController,
    search: SearchRuntime,
}

/// Persistent list controller.
#[derive(Clone)]
pub struct ListController {
    store: Store<ListState>,
    set_store: SetStore<ListState>,
    runtime: Rc<RefCell<ListRuntime>>,
}

impl ListController {
    /// Create state in the current render scope.
    pub fn new(estimated_row_height: f32) -> Self {
        let (store, set_store) = create_store(ListState::default());
        let search_input = vgui::__with_root_cx(|cx| cx.new(|cx| TextInput::new(cx)));
        let virtual_controller = VirtualListController::new(0, estimated_row_height);
        Self {
            store,
            set_store,
            runtime: Rc::new(RefCell::new(ListRuntime {
                viewport: NodeRef::new(),
                search_input,
                virtual_controller,
                search: SearchRuntime {
                    task: None,
                    debounce: None,
                    generation: 0,
                },
            })),
        }
    }

    pub fn snapshot(&self) -> ListState {
        self.store.get()
    }

    pub fn store(&self) -> Store<ListState> {
        self.store.clone()
    }

    /// Update query and debounce `perform_search` by 200ms. A new generation
    /// drops both the pending timer and the previous in-flight task.
    pub fn search<D: AsyncSearchDelegate>(&self, query: String, delegate: Rc<D>, cx: &mut App) {
        self.set_store.update(cx, |state| {
            state.query = query.clone();
            state.highlighted = None;
        });
        let mut runtime = self.runtime.borrow_mut();
        runtime.search.generation = runtime.search.generation.wrapping_add(1);
        let generation = runtime.search.generation;
        runtime.search.task = None;
        if let Some(mut pending) = runtime.search.debounce.take() {
            pending.clear();
        }
        let controller = self.clone();
        runtime.search.debounce = Some(set_timeout(
            move |cx| {
                cx.update(|cx| {
                    let task = delegate.perform_search(&query, cx);
                    let mut runtime = controller.runtime.borrow_mut();
                    if runtime.search.generation == generation {
                        runtime.search.task = Some(task);
                    }
                });
            },
            Duration::from_millis(200),
        ));
    }

    /// Replace the in-flight task directly (used by tests and custom hosts).
    pub fn replace_search_task(&self, task: Task<()>) {
        self.runtime.borrow_mut().search.task = Some(task);
    }

    pub fn clear_search_task(&self) {
        self.runtime.borrow_mut().search.task = None;
    }

    pub fn set_highlighted(&self, path: Option<IndexPath>, cx: &mut App) {
        self.set_store.update(cx, |state| state.highlighted = path);
    }

    pub fn select(&self, path: Option<IndexPath>, cx: &mut App) {
        self.set_store.update(cx, |state| {
            state.selected = path;
            state.highlighted = path;
        });
    }

    pub fn virtual_controller(&self) -> VirtualListController {
        self.runtime.borrow().virtual_controller.clone()
    }
}

/// Flat visible-row descriptor.
#[derive(Clone, Debug)]
pub enum ListRow {
    Header { section: usize },
    Item(IndexPath),
    Loading,
}

/// Flatten sections into header/item rows. Filtering is performed by the host
/// delegate for the current query; IndexPaths always retain section/item ids.
pub fn flatten_rows<D: ListDelegate>(delegate: &D, cx: &App) -> Vec<ListRow> {
    let mut rows = Vec::new();
    for section in 0..delegate.sections_count(cx) {
        let count = delegate.items_count(section, cx);
        if count == 0 {
            continue;
        }
        rows.push(ListRow::Header { section });
        for item in 0..count {
            rows.push(ListRow::Item(IndexPath::new(section, item)));
        }
    }
    rows
}

/// Move the highlight by one item, skipping disabled rows.
pub fn moved_highlight(
    rows: &[ListRow],
    current: Option<IndexPath>,
    forward: bool,
    disabled: impl Fn(IndexPath) -> bool,
) -> Option<IndexPath> {
    let items: Vec<IndexPath> = rows
        .iter()
        .filter_map(|row| match row {
            ListRow::Item(path) => Some(*path),
            _ => None,
        })
        .collect();
    if items.is_empty() {
        return None;
    }
    let position = current.and_then(|current| items.iter().position(|path| *path == current));
    let mut next = match position {
        Some(position) if forward => (position + 1).min(items.len() - 1),
        Some(position) => position.saturating_sub(1),
        None if forward => 0,
        None => items.len() - 1,
    };
    for _ in 0..items.len() {
        let path = items[next];
        if !disabled(path) {
            return Some(path);
        }
        next = if forward {
            (next + 1) % items.len()
        } else {
            (next + items.len() - 1) % items.len()
        };
    }
    None
}

/// Props for [`list`].
pub struct ListProps<D: ListDelegate> {
    pub delegate: Rc<D>,
    pub controller: ListController,
    pub viewport_height: f32,
    pub row_height: f32,
    pub loading: bool,
    pub accessibility_label: Option<SharedString>,
    pub styles: ListStyles,
}

/// Searchable list props.
pub struct SearchableListProps<D: AsyncSearchDelegate> {
    pub list: ListProps<D>,
    pub search_placeholder: SharedString,
    pub show_search: bool,
}

fn list_key_down<D: ListDelegate>(
    delegate: &Rc<D>,
    controller: &ListController,
    rows: &Rc<Vec<ListRow>>,
    viewport_height: f32,
    event: &KeyDownEvent,
    cx: &mut App,
) {
    let current = controller.snapshot().highlighted;
    match event.keystroke.key.as_str() {
        "down" | "up" => {
            let forward = event.keystroke.key == "down";
            let next = moved_highlight(rows, current, forward, |path| {
                delegate.item_disabled(path, cx)
            });
            controller.set_highlighted(next, cx);
            if let Some(path) = next {
                let row = rows
                    .iter()
                    .position(|row| matches!(row, ListRow::Item(candidate) if *candidate == path));
                if let Some(row) = row {
                    controller
                        .virtual_controller()
                        .scroll_to_index(row, viewport_height, cx);
                }
            }
        }
        "home" | "end" => {
            let items: Vec<IndexPath> = rows
                .iter()
                .filter_map(|row| match row {
                    ListRow::Item(path) => Some(*path),
                    _ => None,
                })
                .collect();
            let path = if event.keystroke.key == "home" {
                items.first().copied()
            } else {
                items.last().copied()
            };
            controller.set_highlighted(path, cx);
        }
        "enter" => {
            if let Some(path) = current.filter(|path| !delegate.item_disabled(*path, cx)) {
                controller.select(Some(path), cx);
                delegate.set_selected_index(Some(path), cx);
                delegate.confirm(path, event.keystroke.modifiers.secondary(), cx);
            }
        }
        "escape" => delegate.cancel(cx),
        _ => return,
    }
    cx.stop_propagation();
}

#[derive(gpui::IntoElement)]
struct LazyItem<D: ListDelegate> {
    delegate: Rc<D>,
    controller: ListController,
    path: IndexPath,
    row_height: f32,
    styles: ListStyles,
}

impl<D: ListDelegate> RenderOnce for LazyItem<D> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.controller.snapshot();
        let selected = state.selected == Some(self.path);
        let highlighted = state.highlighted == Some(self.path);
        let disabled = self.delegate.item_disabled(self.path, cx);
        let item_state = ListItemState {
            selected,
            highlighted,
            disabled,
        };
        let content = self.delegate.render_item(self.path, item_state, window, cx);
        let delegate = self.delegate.clone();
        let controller = self.controller.clone();
        let path = self.path;
        let mut row = gpui::div()
            .id(("list-item", next_auto_id()))
            .w_full()
            .h(px(self.row_height))
            .flex()
            .flex_row()
            .items_center()
            .role(Role::ListBoxOption)
            .aria_selected(selected)
            .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                if delegate.item_disabled(path, cx) {
                    return;
                }
                controller.select(Some(path), cx);
                delegate.set_selected_index(Some(path), cx);
                delegate.confirm(path, event.modifiers.secondary(), cx);
                cx.stop_propagation();
            });
        if let Some(label) = self.delegate.item_accessibility_label(path, cx) {
            row = row.aria_label(label);
        }
        row = if disabled {
            self.styles.disabled.clone().apply(row)
        } else if selected {
            self.styles.selected.clone().apply(row)
        } else if highlighted {
            self.styles.highlighted.clone().apply(row)
        } else {
            self.styles.row.clone().apply(row)
        };
        row.child(content)
    }
}

#[derive(gpui::IntoElement)]
struct LazyHeader<D: ListDelegate> {
    delegate: Rc<D>,
    section: usize,
    styles: ListStyles,
}

impl<D: ListDelegate> RenderOnce for LazyHeader<D> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let content = self
            .delegate
            .render_section_header(self.section, window, cx)
            .unwrap_or_else(|| {
                gpui::div()
                    .child(format!("Section {}", self.section + 1))
                    .into_any_element()
            });
        self.styles.header.clone().apply(
            gpui::div()
                .id(("list-section", self.section))
                .w_full()
                .role(Role::RowGroup)
                .child(content),
        )
    }
}

fn render_list<D: ListDelegate>(
    props: ListProps<D>,
    query_input: Option<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ListProps {
        delegate,
        controller,
        viewport_height,
        row_height,
        loading,
        accessibility_label,
        styles,
    } = props;
    let rows = Rc::new(flatten_rows(delegate.as_ref(), cx));
    if rows.is_empty() && !loading {
        let mut root = gpui::div().flex().flex_col().w_full();
        if let Some(input) = query_input {
            root = root.child(input);
        }
        return root
            .child(delegate.render_empty(window, cx))
            .into_any_element();
    }

    let item_count = rows.len() + usize::from(loading);
    let virtual_controller = controller.virtual_controller();
    virtual_controller.resize(item_count, cx);

    let render_delegate = delegate.clone();
    let render_controller = controller.clone();
    let render_rows = rows.clone();
    let render_styles = styles.clone();
    let make_item: Rc<dyn Fn(usize) -> AnyElement> = Rc::new(move |index| {
        let Some(row) = render_rows.get(index).cloned() else {
            if loading && index + 1 >= item_count {
                return gpui::div()
                    .h(px(row_height))
                    .child("Loading…")
                    .into_any_element();
            }
            return gpui::div().into_any_element();
        };
        match row {
            ListRow::Header { section } => LazyHeader {
                delegate: render_delegate.clone(),
                section,
                styles: render_styles.clone(),
            }
            .into_any_element(),
            ListRow::Item(path) => LazyItem {
                delegate: render_delegate.clone(),
                controller: render_controller.clone(),
                path,
                row_height,
                styles: render_styles.clone(),
            }
            .into_any_element(),
            ListRow::Loading => gpui::div().child("Loading…").into_any_element(),
        }
    });

    let load_delegate = delegate.clone();
    let on_load_more: LoadMoreHandler = Rc::new(move |cx| load_delegate.load_more(cx));
    let list = virtual_list_with_controller(
        VirtualListProps {
            count: item_count,
            item_extent: row_height,
            viewport: viewport_height,
            make_item,
            horizontal: false,
            style: styles.viewport.clone(),
            overscan: Some(row_height * 2.0),
            load_more_threshold: Some(delegate.load_more_threshold()),
            has_more: delegate.has_more(cx),
            loading,
            on_load_more: Some(on_load_more),
        },
        virtual_controller,
    );

    let key_delegate = delegate.clone();
    let key_controller = controller.clone();
    let mut viewport = gpui::div()
        .id(("list-viewport", next_auto_id()))
        .role(Role::ListBox)
        .aria_label(accessibility_label.unwrap_or_else(|| SharedString::from("List")))
        .on_key_down(move |event, _window, cx| {
            list_key_down(
                &key_delegate,
                &key_controller,
                &rows,
                viewport_height,
                event,
                cx,
            )
        })
        .child(list);
    let viewport_ref = controller.runtime.borrow().viewport.clone();
    if vgui::__bind_ref(&viewport_ref) {
        viewport = viewport
            .track_focus(&viewport_ref.focus_handle())
            .focusable();
    }
    let mut root = gpui::div().flex().flex_col().w_full();
    if let Some(input) = query_input {
        root = root.child(input);
    }
    root.child(viewport).into_any_element()
}

/// Render a delegate list.
pub fn list<D: ListDelegate>(
    props: ListProps<D>,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, ListController) {
    let controller = props.controller.clone();
    (render_list(props, None, window, cx), controller)
}

/// Render a searchable list. Query updates debounce asynchronous search for
/// 200ms; every replacement drops the previous task.
pub fn searchable_list<D: AsyncSearchDelegate>(
    props: SearchableListProps<D>,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, ListController) {
    let SearchableListProps {
        list: mut props,
        search_placeholder,
        show_search,
    } = props;
    let controller = props.controller.clone();
    let delegate = props.delegate.clone();
    let query = controller.snapshot().query;
    let input = if show_search {
        Some(
            vgui::text_input(TextInputProps {
                kind: TextKind::Search,
                multiline: false,
                value: query,
                placeholder: Some(search_placeholder),
                disabled: false,
                readonly: false,
                min: None,
                max: None,
                step: None,
                on_input: Some(input_cb({
                    let controller = controller.clone();
                    move |value, cx| {
                        controller.search(value.to_string(), delegate.clone(), cx);
                    }
                })),
                on_change: None,
                style: Some(props.styles.search.clone()),
                class: None,
                id: None,
                tabindex: None,
                required: false,
                pattern: None,
                minlength: None,
                maxlength: None,
                list: None,
                rows: None,
                aria: Default::default(),
                role: None,
            })
            .into_any_element(),
        )
    } else {
        None
    };
    let element = render_list(props, input, window, cx);
    (element, controller)
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn highlight_skips_disabled_items() {
        let rows = (0..3)
            .map(|item| ListRow::Item(IndexPath::new(0, item)))
            .collect::<Vec<_>>();
        assert_eq!(
            moved_highlight(&rows, None, true, |path| path.item == 1),
            Some(IndexPath::new(0, 0))
        );
        assert_eq!(
            moved_highlight(&rows, Some(IndexPath::new(0, 0)), true, |path| {
                path.item == 1
            }),
            Some(IndexPath::new(0, 2))
        );
    }
}
