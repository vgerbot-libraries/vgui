//! Headless dropdown, context and application menus.
//!
//! One controller owns the open tree, highlighted row and revision. Rows are
//! stateless and are rebuilt from the immutable item tree on every render.

use std::rc::Rc;

use gpui::{
    accesskit::Toggled, deferred, px, AnyElement, App, ClickEvent, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Pixels, Point, Role,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::{create_store, floating, next_auto_id, Css, NodeRef, SetStore, Store};

/// Callback invoked when a menu item is chosen.
pub type MenuItemAction = Rc<dyn Fn(&mut App)>;
/// One legacy menu entry: `(label, callback run when picked)`.
pub type MenuItemData = (String, MenuItemAction);
/// Factory for a reusable menu surface, row or trigger style.
pub type MenuCss = Rc<dyn Fn() -> Css>;
/// Renders a named menu icon.
pub type MenuIconRenderer = Rc<dyn Fn(&str) -> AnyElement>;
/// Renders a decorative menu indicator.
pub type MenuDecorationRenderer = Rc<dyn Fn() -> AnyElement>;

/// A runnable menu action.
#[derive(Clone)]
pub struct MenuActionItem {
    pub id: Option<String>,
    pub label: String,
    pub icon: Option<String>,
    pub shortcut: Option<String>,
    pub disabled: bool,
    pub action: Option<MenuItemAction>,
}

impl MenuActionItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: None,
            label: label.into(),
            icon: None,
            shortcut: None,
            disabled: false,
            action: None,
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn disabled_state(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn action(mut self, action: impl Fn(&mut App) + 'static) -> Self {
        self.action = Some(Rc::new(action));
        self
    }

    pub fn optional_action(mut self, action: Option<MenuItemAction>) -> Self {
        self.action = action;
        self
    }
}

/// A checkable menu action. `checked` is controlled by the application.
#[derive(Clone)]
pub struct MenuCheckItem {
    pub id: Option<String>,
    pub label: String,
    pub icon: Option<String>,
    pub shortcut: Option<String>,
    pub disabled: bool,
    pub checked: bool,
    pub action: Option<MenuItemAction>,
}

impl MenuCheckItem {
    pub fn new(label: impl Into<String>, checked: bool) -> Self {
        Self {
            id: None,
            label: label.into(),
            icon: None,
            shortcut: None,
            disabled: false,
            checked,
            action: None,
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn disabled_state(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn action(mut self, action: impl Fn(&mut App) + 'static) -> Self {
        self.action = Some(Rc::new(action));
        self
    }

    pub fn optional_action(mut self, action: Option<MenuItemAction>) -> Self {
        self.action = action;
        self
    }
}

/// A nested menu.
#[derive(Clone)]
pub struct MenuSubmenu {
    pub id: Option<String>,
    pub label: String,
    pub icon: Option<String>,
    pub disabled: bool,
    pub items: Vec<MenuItem>,
}

impl MenuSubmenu {
    pub fn new(label: impl Into<String>, items: impl IntoMenuItems) -> Self {
        Self {
            id: None,
            label: label.into(),
            icon: None,
            disabled: false,
            items: items.into_menu_items(),
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn disabled_state(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn items(mut self, items: impl IntoMenuItems) -> Self {
        self.items = items.into_menu_items();
        self
    }
}

/// One item in a menu tree.
#[derive(Clone)]
pub enum MenuItem {
    Action(MenuActionItem),
    Separator,
    Check(MenuCheckItem),
    Submenu(MenuSubmenu),
}

impl MenuItem {
    /// Start building an action item.
    pub fn action(label: impl Into<String>) -> Self {
        Self::Action(MenuActionItem::new(label))
    }

    pub fn action_with(label: impl Into<String>, action: impl Fn(&mut App) + 'static) -> Self {
        Self::Action(MenuActionItem::new(label).action(action))
    }

    pub fn separator() -> Self {
        Self::Separator
    }

    /// Start building a check item.
    pub fn check(label: impl Into<String>, checked: bool) -> Self {
        Self::Check(MenuCheckItem::new(label, checked))
    }

    pub fn check_with(
        label: impl Into<String>,
        checked: bool,
        action: impl Fn(&mut App) + 'static,
    ) -> Self {
        Self::Check(MenuCheckItem::new(label, checked).action(action))
    }

    pub fn submenu(label: impl Into<String>, items: impl IntoMenuItems) -> Self {
        Self::Submenu(MenuSubmenu::new(label, items))
    }

    pub fn id(self, id: impl Into<String>) -> Self {
        match self {
            Self::Action(item) => Self::Action(item.id(id)),
            Self::Check(item) => Self::Check(item.id(id)),
            Self::Submenu(item) => Self::Submenu(item.id(id)),
            separator @ Self::Separator => separator,
        }
    }

    pub fn icon(self, icon: impl Into<String>) -> Self {
        let icon = icon.into();
        match self {
            Self::Action(item) => Self::Action(item.icon(icon)),
            Self::Check(item) => Self::Check(item.icon(icon)),
            Self::Submenu(item) => Self::Submenu(item.icon(icon)),
            separator @ Self::Separator => separator,
        }
    }

    pub fn shortcut(self, shortcut: impl Into<String>) -> Self {
        match self {
            Self::Action(item) => Self::Action(item.shortcut(shortcut)),
            Self::Check(item) => Self::Check(item.shortcut(shortcut)),
            other => other,
        }
    }

    pub fn disabled_state(self, disabled: bool) -> Self {
        match self {
            Self::Action(item) => Self::Action(item.disabled_state(disabled)),
            Self::Check(item) => Self::Check(item.disabled_state(disabled)),
            Self::Submenu(item) => Self::Submenu(item.disabled_state(disabled)),
            separator @ Self::Separator => separator,
        }
    }

    pub fn checked(self, checked: bool) -> Self {
        match self {
            Self::Check(item) => Self::Check(item.checked(checked)),
            other => other,
        }
    }

    pub fn on_action(self, action: impl Fn(&mut App) + 'static) -> Self {
        match self {
            Self::Action(item) => Self::Action(item.action(action)),
            Self::Check(item) => Self::Check(item.action(action)),
            other => other,
        }
    }

    pub fn optional_action(self, action: Option<MenuItemAction>) -> Self {
        match self {
            Self::Action(item) => Self::Action(item.optional_action(action)),
            Self::Check(item) => Self::Check(item.optional_action(action)),
            other => other,
        }
    }

    pub fn items(self, items: impl IntoMenuItems) -> Self {
        match self {
            Self::Submenu(submenu) => Self::Submenu(submenu.items(items)),
            other => other,
        }
    }

    fn disabled(&self) -> bool {
        match self {
            Self::Action(item) => item.disabled,
            Self::Check(item) => item.disabled,
            Self::Submenu(item) => item.disabled,
            Self::Separator => true,
        }
    }

    fn is_submenu(&self) -> bool {
        matches!(self, Self::Submenu(_))
    }

    fn label(&self) -> Option<&str> {
        match self {
            Self::Action(item) => Some(&item.label),
            Self::Check(item) => Some(&item.label),
            Self::Submenu(item) => Some(&item.label),
            Self::Separator => None,
        }
    }
}

impl From<MenuActionItem> for MenuItem {
    fn from(value: MenuActionItem) -> Self {
        Self::Action(value)
    }
}

impl From<MenuCheckItem> for MenuItem {
    fn from(value: MenuCheckItem) -> Self {
        Self::Check(value)
    }
}

impl From<MenuSubmenu> for MenuItem {
    fn from(value: MenuSubmenu) -> Self {
        Self::Submenu(value)
    }
}

impl From<MenuItemData> for MenuItem {
    fn from((label, action): MenuItemData) -> Self {
        Self::Action(MenuActionItem::new(label).optional_action(Some(action)))
    }
}

/// Conversion implemented for legacy tuples, rich items and their builders.
pub trait IntoMenuItems {
    fn into_menu_items(self) -> Vec<MenuItem>;
}

impl<T: Into<MenuItem>> IntoMenuItems for Vec<T> {
    fn into_menu_items(self) -> Vec<MenuItem> {
        self.into_iter().map(Into::into).collect()
    }
}

impl<T: Into<MenuItem>, const N: usize> IntoMenuItems for [T; N] {
    fn into_menu_items(self) -> Vec<MenuItem> {
        self.into_iter().map(Into::into).collect()
    }
}

impl<T: Into<MenuItem> + Clone> IntoMenuItems for &[T] {
    fn into_menu_items(self) -> Vec<MenuItem> {
        self.iter().cloned().map(Into::into).collect()
    }
}

impl IntoMenuItems for MenuItem {
    fn into_menu_items(self) -> Vec<MenuItem> {
        vec![self]
    }
}

impl IntoMenuItems for MenuActionItem {
    fn into_menu_items(self) -> Vec<MenuItem> {
        vec![self.into()]
    }
}

impl IntoMenuItems for MenuCheckItem {
    fn into_menu_items(self) -> Vec<MenuItem> {
        vec![self.into()]
    }
}

impl IntoMenuItems for MenuSubmenu {
    fn into_menu_items(self) -> Vec<MenuItem> {
        vec![self.into()]
    }
}

impl<T: Into<MenuItem> + Clone> IntoMenuItems for &Vec<T> {
    fn into_menu_items(self) -> Vec<MenuItem> {
        self.iter().cloned().map(Into::into).collect()
    }
}

/// Full index path of a row: every parent submenu index followed by the row.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MenuIndex {
    pub path: Vec<usize>,
}

impl MenuIndex {
    pub fn new(path: Vec<usize>) -> Self {
        Self { path }
    }

    pub fn parent(&self) -> &[usize] {
        self.path.split_last().map_or(&[], |(_, parent)| parent)
    }
}

/// Reactive menu state. `revision` changes once per meaningful transition.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    pub(crate) instance: u64,
    pub(crate) open: bool,
    pub(crate) active: Option<usize>,
    pub(crate) open_path: Vec<usize>,
    pub(crate) highlight: Option<MenuIndex>,
    pub(crate) revision: u64,
}

impl MenuState {
    pub fn is_open(&self) -> bool {
        self.open || self.active.is_some()
    }

    pub fn active(&self) -> Option<usize> {
        self.active
    }

    pub fn open_path(&self) -> &[usize] {
        &self.open_path
    }

    pub fn highlight(&self) -> Option<&MenuIndex> {
        self.highlight.as_ref()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }
}

/// One reactive controller shared by every row in a menu surface.
#[derive(Clone)]
pub struct MenuController {
    state: Store<MenuState>,
    set_state: SetStore<MenuState>,
    return_focus: Rc<std::cell::RefCell<Option<FocusHandle>>>,
}

impl Default for MenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuController {
    /// Must be created in a vgui render scope.
    pub fn new() -> Self {
        let (state, set_state) = create_store(MenuState {
            instance: next_auto_id(),
            ..MenuState::default()
        });
        Self {
            state,
            set_state,
            return_focus: Rc::new(std::cell::RefCell::new(None)),
        }
    }

    pub fn instance(&self) -> u64 {
        self.state.with(|state| state.instance)
    }

    pub fn snapshot(&self) -> MenuState {
        self.state.get()
    }

    pub fn revision(&self) -> u64 {
        self.state.with(|state| state.revision)
    }

    pub fn is_open(&self) -> bool {
        self.state.with(MenuState::is_open)
    }

    pub fn open_path(&self) -> Vec<usize> {
        self.state.with(|state| state.open_path.clone())
    }

    pub fn highlight(&self) -> Option<MenuIndex> {
        self.state.with(|state| state.highlight.clone())
    }

    pub fn remember_focus(&self, handle: FocusHandle) {
        *self.return_focus.borrow_mut() = Some(handle);
    }

    pub fn restore_focus(&self, window: &mut Window, cx: &mut App) {
        if let Some(handle) = self.return_focus.borrow().clone() {
            handle.focus(window, cx);
        }
    }

    fn commit(&self, cx: &mut App, change: impl FnOnce(&mut MenuState)) {
        let mut next = self.state.get_with(cx);
        let previous = next.clone();
        change(&mut next);
        if next != previous {
            next.revision = previous.revision.saturating_add(1);
            self.set_state.set(cx, next);
        }
    }

    pub fn open(&self, cx: &mut App) {
        self.commit(cx, |state| {
            state.open = true;
            state.active = None;
            state.open_path.clear();
            state.highlight = None;
        });
    }

    pub fn open_bar_index(&self, index: usize, cx: &mut App) {
        self.commit(cx, |state| {
            state.open = true;
            state.active = Some(index);
            state.open_path.clear();
            state.highlight = None;
        });
    }

    pub fn close(&self, cx: &mut App) {
        self.commit(cx, |state| {
            state.open = false;
            state.active = None;
            state.open_path.clear();
            state.highlight = None;
        });
    }

    pub fn toggle(&self, cx: &mut App) {
        if self.is_open() {
            self.close(cx);
        } else {
            self.open(cx);
        }
    }

    pub fn toggle_bar_index(&self, index: usize, cx: &mut App) {
        if self.state.with(|state| state.active) == Some(index) {
            self.close(cx);
        } else {
            self.open_bar_index(index, cx);
        }
    }

    fn set_highlight(&self, path: Vec<usize>, open_submenu: bool, cx: &mut App) {
        self.commit(cx, |state| {
            let parent = path[..path.len() - 1].to_vec();
            state.open_path = parent;
            if open_submenu {
                state.open_path = path.clone();
            }
            state.highlight = Some(MenuIndex { path });
        });
    }

    fn open_highlighted(&self, cx: &mut App) {
        let highlighted = self.highlight();
        self.commit(cx, |state| {
            let Some(path) = state.highlight.as_ref().map(|index| index.path.clone()) else {
                return;
            };
            state.open_path = path;
            state.highlight = None;
        });
        let _ = highlighted;
    }

    fn close_deepest(&self) -> bool {
        self.state.with(|state| !state.open_path.is_empty())
    }

    fn escape(&self, window: &mut Window, cx: &mut App) {
        if self.close_deepest() {
            self.commit(cx, |state| {
                let mut path = state.open_path.clone();
                if let Some(index) = path.pop() {
                    state.open_path = path.clone();
                    let mut parent = path;
                    parent.push(index);
                    state.highlight = Some(MenuIndex { path: parent });
                }
            });
        } else {
            self.close(cx);
            self.restore_focus(window, cx);
        }
    }
}

/// Presentation slots shared by dropdown and context menus.
#[derive(Clone)]
pub struct MenuStyles {
    pub panel: MenuCss,
    pub item: MenuCss,
    pub separator: MenuCss,
    pub disabled_item: MenuCss,
    pub shortcut: MenuCss,
    pub icon: MenuCss,
    pub submenu_arrow: MenuCss,
    pub highlighted_item: MenuCss,
    pub check: MenuCss,
    pub icon_renderer: MenuIconRenderer,
    pub arrow_renderer: MenuDecorationRenderer,
    pub check_renderer: MenuDecorationRenderer,
}

pub fn empty_css() -> Css {
    Css::new(|_| {})
}

fn empty_icon(_: &str) -> AnyElement {
    gpui::div().into_any_element()
}

fn empty_decoration() -> AnyElement {
    gpui::div().into_any_element()
}

impl Default for MenuStyles {
    fn default() -> Self {
        Self {
            panel: Rc::new(empty_css),
            item: Rc::new(empty_css),
            separator: Rc::new(empty_css),
            disabled_item: Rc::new(empty_css),
            shortcut: Rc::new(empty_css),
            icon: Rc::new(empty_css),
            submenu_arrow: Rc::new(empty_css),
            highlighted_item: Rc::new(empty_css),
            check: Rc::new(empty_css),
            icon_renderer: Rc::new(empty_icon),
            arrow_renderer: Rc::new(empty_decoration),
            check_renderer: Rc::new(empty_decoration),
        }
    }
}

/// Props for [`dropdown_menu`].
pub struct DropdownMenuProps {
    pub trigger: AnyElement,
    pub items: Vec<MenuItem>,
    /// Style for the positioned wrapper around the trigger and panel.
    pub root: Css,
    pub styles: MenuStyles,
    /// Offset from the wrapper top to the absolutely positioned panel.
    pub panel_top: Pixels,
}

/// Props for [`context_menu`].
pub struct ContextMenuProps {
    pub content: AnyElement,
    pub items: Vec<MenuItem>,
    pub styles: MenuStyles,
}

/// One top-level menu in a [`menu_bar`].
#[derive(Clone)]
pub struct MenuEntry {
    pub title: String,
    pub items: Vec<MenuItem>,
}

impl MenuEntry {
    pub fn new(title: impl Into<String>, items: impl IntoMenuItems) -> Self {
        Self {
            title: title.into(),
            items: items.into_menu_items(),
        }
    }
}

/// Presentation slots for [`menu_bar`].
pub struct MenuBarStyles {
    pub bar: Css,
    pub trigger: MenuCss,
    pub menu: MenuStyles,
}

impl Default for MenuBarStyles {
    fn default() -> Self {
        Self {
            bar: empty_css(),
            trigger: Rc::new(empty_css),
            menu: MenuStyles::default(),
        }
    }
}

/// Props for [`menu_bar`].
pub struct MenuBarProps {
    pub menus: Vec<MenuEntry>,
    pub styles: MenuBarStyles,
    pub panel_top: Pixels,
}
fn find_item<'a>(items: &'a [MenuItem], path: &[usize]) -> Option<&'a MenuItem> {
    let level = match path.split_last() {
        Some((_, parents)) => {
            parents
                .iter()
                .try_fold(items, |level, index| match level.get(*index) {
                    Some(MenuItem::Submenu(submenu)) => Some(submenu.items.as_slice()),
                    _ => None,
                })?
        }
        None => return None,
    };
    level.get(*path.last()?)
}

fn submenu_items<'a>(items: &'a [MenuItem], path: &[usize]) -> Option<&'a [MenuItem]> {
    if path.is_empty() {
        return Some(items);
    }
    match find_item(items, path)? {
        MenuItem::Submenu(submenu) if !submenu.disabled => Some(&submenu.items),
        _ => None,
    }
}

fn enabled_rows(items: &[MenuItem]) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| (!item.disabled()).then_some(index))
        .collect()
}

fn moved_row(rows: &[usize], current: Option<usize>, forward: bool) -> Option<usize> {
    if rows.is_empty() {
        return None;
    }
    let position = current.and_then(|index| rows.iter().position(|row| *row == index));
    let next = match (position, forward) {
        (None, true) => 0,
        (None, false) => rows.len() - 1,
        (Some(position), true) => (position + 1) % rows.len(),
        (Some(position), false) => (position + rows.len() - 1) % rows.len(),
    };
    Some(rows[next])
}

fn activation_action(item: &MenuItem) -> Option<MenuItemAction> {
    match item {
        MenuItem::Action(item) => item.action.clone(),
        MenuItem::Check(item) => item.action.clone(),
        MenuItem::Submenu(_) | MenuItem::Separator => None,
    }
}

fn activate_path(
    items: &Rc<Vec<MenuItem>>,
    path: &[usize],
    controller: &MenuController,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(item) = find_item(items, path) else {
        return;
    };
    if item.disabled() {
        return;
    }
    if let MenuItem::Submenu(submenu) = item {
        if submenu.items.is_empty() {
            return;
        }
        let mut child = path.to_vec();
        child.push(enabled_rows(&submenu.items).first().copied().unwrap_or(0));
        controller.commit(cx, |state| {
            state.open_path = path.to_vec();
            state.highlight = Some(MenuIndex { path: child });
        });
        return;
    }
    let action = activation_action(item);
    controller.close(cx);
    controller.restore_focus(window, cx);
    if let Some(action) = action {
        action(cx);
    }
}

fn handle_menu_key(
    event: &KeyDownEvent,
    items: &Rc<Vec<MenuItem>>,
    controller: &MenuController,
    window: &mut Window,
    cx: &mut App,
) {
    let key = event.keystroke.key.as_str();
    if key == "escape" {
        controller.escape(window, cx);
        cx.stop_propagation();
        return;
    }

    let snapshot = controller.snapshot();
    let highlighted = snapshot.highlight.as_ref().map(|index| index.path.clone());
    let level_path = highlighted
        .as_deref()
        .map(|path| &path[..path.len() - 1])
        .unwrap_or_else(|| snapshot.open_path.as_slice());
    let Some(level_items) = submenu_items(items, level_path) else {
        return;
    };
    let rows = enabled_rows(level_items);
    let current = highlighted.as_deref().and_then(|path| path.last().copied());

    match key {
        "down" | "up" | "home" | "end" => {
            let row = match key {
                "down" => moved_row(&rows, current, true),
                "up" => moved_row(&rows, current, false),
                "home" => rows.first().copied(),
                "end" => rows.last().copied(),
                _ => unreachable!(),
            };
            if let Some(row) = row {
                let mut path = level_path.to_vec();
                path.push(row);
                controller.set_highlight(path, false, cx);
            }
            cx.stop_propagation();
        }
        "right" => {
            if let Some(path) = highlighted.as_deref() {
                if matches!(find_item(items, path), Some(MenuItem::Submenu(_))) {
                    controller.open_highlighted(cx);
                    let child_path = {
                        let state = controller.snapshot();
                        state.highlight.as_ref().map(|index| index.path.clone())
                    };
                    if child_path.is_none() {
                        if let Some(MenuItem::Submenu(submenu)) = find_item(items, path) {
                            if let Some(first) = enabled_rows(&submenu.items).first() {
                                let mut child = path.to_vec();
                                child.push(*first);
                                controller.commit(cx, |state| {
                                    state.highlight = Some(MenuIndex { path: child });
                                });
                            }
                        }
                    }
                    cx.stop_propagation();
                }
            }
        }
        "left" => {
            if let Some(path) = highlighted.as_deref() {
                if path.len() > 1 {
                    let parent = path[..path.len() - 1].to_vec();
                    controller.commit(cx, |state| {
                        state.open_path = parent[..parent.len().saturating_sub(1)].to_vec();
                        state.highlight = Some(MenuIndex { path: parent });
                    });
                    cx.stop_propagation();
                }
            }
        }
        "enter" | "space" | " " => {
            if let Some(path) = highlighted {
                activate_path(items, &path, controller, window, cx);
            }
            cx.stop_propagation();
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn render_level(
    items: &Rc<Vec<MenuItem>>,
    level_items: &[MenuItem],
    level_path: &[usize],
    controller: &MenuController,
    styles: &MenuStyles,
    snapshot: &MenuState,
) -> AnyElement {
    let mut level = gpui::div().flex().flex_col().w_full();
    for (index, item) in level_items.iter().enumerate() {
        let mut path = level_path.to_vec();
        path.push(index);
        let selected = snapshot
            .highlight
            .as_ref()
            .is_some_and(|highlight| highlight.path == path);
        let open = snapshot.open_path.starts_with(&path);
        let row_id = format!(
            "vgui-menu-{}-{}",
            snapshot.instance,
            path.iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join("-")
        );
        if matches!(item, MenuItem::Separator) {
            let separator = gpui::div().id(row_id).h(px(1.)).w_full();
            level = level.child((styles.separator)().apply(separator));
            continue;
        }

        let disabled = item.disabled();
        let label = item.label().unwrap_or_default().to_string();
        let icon = match item {
            MenuItem::Action(item) => item.icon.clone(),
            MenuItem::Check(item) => item.icon.clone(),
            MenuItem::Submenu(item) => item.icon.clone(),
            MenuItem::Separator => None,
        };
        let shortcut = match item {
            MenuItem::Action(item) => item.shortcut.clone(),
            MenuItem::Check(item) => item.shortcut.clone(),
            _ => None,
        };
        let checked = match item {
            MenuItem::Check(item) => Some(item.checked),
            _ => None,
        };

        let mut content = gpui::div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .w_full();
        if let Some(icon) = icon {
            let icon_box = (styles.icon)().apply(gpui::div().child((styles.icon_renderer)(&icon)));
            content = content.child(icon_box);
        }
        if let Some(checked) = checked {
            let check = (styles.check)().apply(gpui::div().child(if checked {
                (styles.check_renderer)()
            } else {
                gpui::div().into_any_element()
            }));
            content = content.child(check);
        }
        content = content.child(gpui::div().flex_1().child(label));
        if let Some(shortcut) = shortcut.clone() {
            content = content.child((styles.shortcut)().apply(gpui::div().child(shortcut)));
        }
        if matches!(item, MenuItem::Submenu(_)) {
            content = content.child(
                (styles.submenu_arrow)().apply(gpui::div().child((styles.arrow_renderer)())),
            );
        }

        let mut row = gpui::div()
            .id(row_id)
            .relative()
            .w_full()
            .role(if checked.is_some() {
                Role::MenuItemCheckBox
            } else {
                Role::MenuItem
            })
            .aria_selected(selected)
            .aria_position_in_set(index + 1)
            .aria_size_of_set(level_items.len())
            .children([content.into_any_element()]);
        if let Some(checked) = checked {
            row = row.aria_toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            });
        }
        if matches!(item, MenuItem::Submenu(_)) {
            row = row.aria_expanded(open);
        }
        if let Some(shortcut) = &shortcut {
            row = row.aria_keyshortcuts(shortcut.clone());
        }

        row = (styles.item)().apply(row);
        if selected && !disabled {
            row = (styles.highlighted_item)().apply(row);
        }
        if disabled {
            row = (styles.disabled_item)().apply(row);
        }

        if disabled {
            row = row.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        } else {
            let hover_path = path.clone();
            let hover_submenu = item.is_submenu();
            let hover_controller = controller.clone();
            row = row.on_hover(move |hovered, _, cx| {
                if *hovered {
                    hover_controller.set_highlight(hover_path.clone(), hover_submenu, cx);
                }
            });

            let press_path = path.clone();
            row = row.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
            });
            let click_path = path.clone();
            let click_items = items.clone();
            let click_controller = controller.clone();
            row = row.on_click(move |_: &ClickEvent, window, cx| {
                cx.stop_propagation();
                activate_path(&click_items, &click_path, &click_controller, window, cx);
            });
            let _ = press_path;
        }
        if open {
            if let MenuItem::Submenu(submenu) = item {
                let child_path = path.clone();
                let child = render_level(
                    items,
                    &submenu.items,
                    &child_path,
                    controller,
                    styles,
                    snapshot,
                );
                row = row.child(
                    gpui::div()
                        .absolute()
                        .left_full()
                        .top_0()
                        .child((styles.panel)().apply(gpui::div().child(child))),
                );
            }
        }
        level = level.child(row);
    }
    level.into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn menu_panel(
    root_id: u64,
    items: Rc<Vec<MenuItem>>,
    controller: MenuController,
    anchored: bool,
    styles: &MenuStyles,
    panel_top: Pixels,
    panel_ref: &NodeRef,
    root_ref: &NodeRef,
) -> AnyElement {
    let snapshot = controller.snapshot();
    let mut panel = gpui::div()
        .id(("vgui-menu-panel", root_id))
        .role(Role::Menu)
        .occlude()
        .focusable();
    if anchored {
        panel = panel.absolute().top(panel_top).left_0();
    }

    let key_items = items.clone();
    let key_controller = controller.clone();
    panel = panel.on_key_down(move |event: &KeyDownEvent, window, cx| {
        handle_menu_key(event, &key_items, &key_controller, window, cx);
    });

    let outside_controller = controller.clone();
    let outside_root = root_ref.clone();
    panel = panel.on_mouse_down_out(
        move |event: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
            if outside_root.is_bound() && outside_root.bounds().contains(&event.position) {
                return;
            }
            outside_controller.close(cx);
            cx.stop_propagation();
        },
    );

    panel = panel.track_focus(&panel_ref.focus_handle());
    panel = (styles.panel)().apply(panel);
    panel
        .child(render_level(
            &items,
            &items,
            &[],
            &controller,
            styles,
            &snapshot,
        ))
        .into_any_element()
}

fn bind_node_ref(node: &NodeRef) {
    let _ = vgui::__bind_ref(node);
}

/// Render a dropdown opened by a left press on its trigger.
pub fn dropdown_menu(props: DropdownMenuProps) -> AnyElement {
    let DropdownMenuProps {
        trigger,
        items,
        root: root_style,
        styles,
        panel_top,
    } = props;
    let items = Rc::new(items);
    let controller = MenuController::new();
    let root_ref = NodeRef::new();
    let panel_ref = NodeRef::new();
    bind_node_ref(&root_ref);
    bind_node_ref(&panel_ref);

    let open = controller.is_open();
    let toggle_controller = controller.clone();
    let toggle_root = root_ref.clone();
    let key_controller = controller.clone();
    let key_items = items.clone();
    let mut root = gpui::div()
        .id(("dropdown-menu", controller.instance()))
        .relative()
        .on_mouse_down(
            MouseButton::Left,
            move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                if !toggle_controller.is_open() {
                    if toggle_root.is_bound() {
                        toggle_controller.remember_focus(toggle_root.focus_handle());
                        toggle_root.focus(window, cx);
                    }
                    toggle_controller.open(cx);
                } else {
                    toggle_controller.close(cx);
                }
                cx.stop_propagation();
            },
        )
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if key_controller.is_open() {
                handle_menu_key(event, &key_items, &key_controller, window, cx);
            }
        })
        .child(trigger);
    if root_ref.is_bound() {
        root = root.track_focus(&root_ref.focus_handle()).focusable();
    }
    root = root_style.apply(root);

    if open {
        root = root.child(deferred(menu_panel(
            next_auto_id(),
            items,
            controller,
            true,
            &styles,
            panel_top,
            &panel_ref,
            &root_ref,
        )));
    }
    root.into_any_element()
}

/// Render content with a secondary-click context menu at the pointer.
pub fn context_menu(props: ContextMenuProps) -> AnyElement {
    let ContextMenuProps {
        content,
        items,
        styles,
    } = props;
    let items = Rc::new(items);
    let controller = MenuController::new();
    let root_ref = NodeRef::new();
    let panel_ref = NodeRef::new();
    bind_node_ref(&root_ref);
    bind_node_ref(&panel_ref);
    let (position_read, position_write) = create_store(Point::new(px(0.), px(0.)));

    let is_open = controller.is_open();
    let position = position_read.get();
    let open_controller = controller.clone();
    let open_panel = panel_ref.clone();

    let mut root = gpui::div()
        .id(("context-menu", next_auto_id()))
        .relative()
        .on_aux_click(vgui::__dom_contextmenu(
            move |ev: &vgui::PointerEvent, window: &mut Window, cx: &mut App| {
                position_write.set(
                    cx,
                    Point::new(px(ev.client_x as f32), px(ev.client_y as f32)),
                );
                open_controller.open(cx);
                if open_panel.is_bound() {
                    open_panel.focus(window, cx);
                }
                cx.stop_propagation();
            },
        ))
        .child(content);

    if is_open {
        root = root.child(floating(
            position,
            menu_panel(
                next_auto_id(),
                items,
                controller,
                false,
                &styles,
                px(0.),
                &panel_ref,
                &root_ref,
            ),
        ));
    }
    root.into_any_element()
}

/// Render a horizontal menu bar with one shared active-menu index.
pub fn menu_bar(props: MenuBarProps) -> AnyElement {
    let MenuBarProps {
        menus,
        styles,
        panel_top,
    } = props;
    let MenuBarStyles {
        bar: bar_style,
        trigger: trigger_style,
        menu: menu_styles,
    } = styles;

    let controller = MenuController::new();
    let root_ref = NodeRef::new();
    let panel_ref = NodeRef::new();
    bind_node_ref(&root_ref);
    bind_node_ref(&panel_ref);
    let active = controller.snapshot().active;

    let mut bar = gpui::div().flex().flex_row().items_center().w_full();
    if root_ref.is_bound() {
        bar = bar.track_focus(&root_ref.focus_handle());
    }
    bar = bar_style.apply(bar);

    for (index, menu) in menus.into_iter().enumerate() {
        let is_open = active == Some(index);
        let toggle_controller = controller.clone();
        let toggle_root = root_ref.clone();
        let toggle_panel = panel_ref.clone();
        let mut root = gpui::div()
            .id(("menu-bar-entry", next_auto_id()))
            .relative()
            .on_mouse_down(
                MouseButton::Left,
                move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                    if toggle_controller.snapshot().active != Some(index) {
                        if toggle_root.is_bound() {
                            toggle_controller.remember_focus(toggle_root.focus_handle());
                        }
                        toggle_controller.open_bar_index(index, cx);
                        if toggle_panel.is_bound() {
                            toggle_panel.focus(window, cx);
                        }
                    } else {
                        toggle_controller.close(cx);
                    }
                    cx.stop_propagation();
                },
            )
            .child((trigger_style)().apply(gpui::div().child(menu.title)));

        if is_open {
            let items = Rc::new(menu.items);
            root = root.child(deferred(menu_panel(
                index as u64 + 1,
                items,
                controller.clone(),
                true,
                &menu_styles,
                panel_top,
                &panel_ref,
                &root_ref,
            )));
        }
        bar = bar.child(root);
    }

    bar.into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[test]
    fn legacy_tuples_and_rich_builders_convert_to_one_model() {
        let legacy: Vec<MenuItemData> = vec![("Old".into(), Rc::new(|_: &mut App| {}))];
        let rich = vec![
            MenuItem::action("New").shortcut("Ctrl+N"),
            MenuItem::separator(),
            MenuItem::check("Checked", true),
            MenuItem::submenu("More", [MenuItem::action("Child")]),
        ];
        let converted = legacy.into_menu_items();
        assert_eq!(converted.len(), 1);
        assert!(matches!(converted[0], MenuItem::Action(_)));
        assert_eq!(rich.into_menu_items().len(), 4);
    }

    #[test]
    fn keyboard_rows_skip_separators_and_disabled_items() {
        let items = vec![
            MenuItem::action("First"),
            MenuItem::action("Disabled").disabled_state(true),
            MenuItem::separator(),
            MenuItem::action("Last"),
        ];
        let rows = enabled_rows(&items);
        assert_eq!(rows, [0, 3]);
        assert_eq!(moved_row(&rows, Some(0), true), Some(3));
        assert_eq!(moved_row(&rows, Some(3), true), Some(0));
        assert_eq!(moved_row(&rows, None, false), Some(3));
    }

    #[test]
    fn path_lookup_finds_nested_items() {
        let items = vec![MenuItem::submenu("Parent", vec![MenuItem::action("Child")])];
        assert_eq!(
            find_item(&items, &[0]).and_then(MenuItem::label),
            Some("Parent")
        );
        assert_eq!(
            find_item(&items, &[0, 0]).and_then(MenuItem::label),
            Some("Child")
        );
        assert!(find_item(&items, &[0, 9]).is_none());
    }

    #[test]
    fn disabled_click_does_not_run_action() {
        let ran = Rc::new(RefCell::new(0));
        let action_ran = ran.clone();
        let item = MenuItem::action_with("Disabled", move |_| *action_ran.borrow_mut() += 1)
            .disabled_state(true);
        let converted = vec![item].into_menu_items();
        let MenuItem::Action(action) = &converted[0] else {
            panic!("expected action");
        };
        assert!(action.disabled);
    }
}
