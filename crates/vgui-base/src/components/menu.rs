//! Headless dropdown, context and application menus.
//!
//! The base layer owns open state, cursor positioning, item dismissal and
//! command routing. Menu surfaces, rows and triggers receive all visual
//! properties through [`Css`] style factories.

use std::rc::Rc;

use gpui::{
    deferred, px, AnyElement, App, ClickEvent, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Point, StatefulInteractiveElement, Styled, Window,
};
use vgui::{create_signal, floating, next_auto_id, Css};

/// Callback invoked when a menu item is chosen.
pub type MenuItemAction = Rc<dyn Fn(&mut App)>;
/// One menu entry: `(label, callback run when picked)`.
pub type MenuItemData = (String, MenuItemAction);
/// Factory for a reusable menu surface, row or trigger style.
pub type MenuCss = Rc<dyn Fn() -> Css>;

type MenuItems = Rc<Vec<MenuItemData>>;
type DismissMenu = Rc<dyn Fn(&mut App)>;

/// Presentation slots shared by dropdown and context menus.
#[derive(Clone)]
pub struct MenuStyles {
    pub panel: MenuCss,
    pub item: MenuCss,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for MenuStyles {
    fn default() -> Self {
        Self {
            panel: Rc::new(empty_css),
            item: Rc::new(empty_css),
        }
    }
}

/// Props for [`dropdown_menu`].
pub struct DropdownMenuProps {
    pub trigger: AnyElement,
    pub items: Vec<MenuItemData>,
    /// Style for the positioned wrapper around the trigger and panel.
    pub root: Css,
    pub styles: MenuStyles,
    /// Offset from the wrapper top to the absolutely positioned panel.
    pub panel_top: Pixels,
}

/// Props for [`context_menu`].
pub struct ContextMenuProps {
    pub content: AnyElement,
    pub items: Vec<MenuItemData>,
    pub styles: MenuStyles,
}

/// One top-level menu in a [`menu_bar`].
pub struct MenuEntry {
    pub title: String,
    pub items: Vec<MenuItemData>,
}

impl MenuEntry {
    pub fn new(title: impl Into<String>, items: Vec<MenuItemData>) -> Self {
        Self {
            title: title.into(),
            items,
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

fn menu_row(
    id: &'static str,
    label: String,
    action: MenuItemAction,
    dismiss: DismissMenu,
    style: Css,
) -> AnyElement {
    let row = gpui::div()
        .id((id, next_auto_id()))
        .w_full()
        .on_click(move |_: &ClickEvent, _window: &mut Window, cx: &mut App| {
            action(cx);
            dismiss(cx);
        })
        .child(label);
    style.apply(row).into_any_element()
}

fn menu_panel(
    id: &'static str,
    items: MenuItems,
    dismiss: DismissMenu,
    anchored: bool,
    styles: &MenuStyles,
    panel_top: Pixels,
) -> AnyElement {
    let dismiss_out = dismiss.clone();
    let mut panel = gpui::div().id((id, next_auto_id()));
    if anchored {
        panel = panel.absolute().top(panel_top).left_0();
    }
    panel = (styles.panel)().apply(panel).on_mouse_down_out(
        move |_: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
            dismiss_out(cx);
            cx.stop_propagation();
        },
    );

    for (label, action) in items.iter() {
        panel = panel.child(menu_row(
            "menu-item",
            label.clone(),
            action.clone(),
            dismiss.clone(),
            (styles.item)(),
        ));
    }
    panel.into_any_element()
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
    let items: MenuItems = Rc::new(items);
    let (open_read, open_write) = create_signal(false);

    let toggle_read = open_read.clone();
    let toggle_write = open_write.clone();
    let is_open = open_read.get();

    let mut root = gpui::div()
        .id(("dropdown-menu", next_auto_id()))
        .relative()
        .on_mouse_down(
            MouseButton::Left,
            move |_: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                toggle_write.set(cx, !toggle_read.get());
                cx.stop_propagation();
            },
        )
        .child(trigger);
    root = root_style.apply(root);

    if is_open {
        let dismiss: DismissMenu = Rc::new(move |cx| open_write.set(cx, false));
        root = root.child(deferred(menu_panel(
            "dropdown-panel",
            items,
            dismiss,
            true,
            &styles,
            panel_top,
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
    let items: MenuItems = Rc::new(items);
    let (open_read, open_write) = create_signal(false);
    let (pos_read, pos_write) = create_signal::<Point<Pixels>>(Point::new(px(0.), px(0.)));

    let is_open = open_read.get();
    let position = pos_read.get();
    let open_write_handler = open_write.clone();

    let mut root = gpui::div()
        .id(("context-menu", next_auto_id()))
        .relative()
        .on_aux_click(vgui::__dom_contextmenu(
            move |ev: &vgui::PointerEvent, _window: &mut Window, cx: &mut App| {
                pos_write.set(
                    cx,
                    Point::new(px(ev.client_x as f32), px(ev.client_y as f32)),
                );
                open_write_handler.set(cx, true);
                cx.stop_propagation();
            },
        ))
        .child(content);

    if is_open {
        let dismiss: DismissMenu = Rc::new(move |cx| open_write.set(cx, false));
        root = root.child(floating(
            position,
            menu_panel("context-panel", items, dismiss, false, &styles, px(0.)),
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

    let (active_read, active_write) = create_signal::<Option<usize>>(None);
    let active = active_read.get();

    let mut bar = gpui::div().flex().flex_row().items_center().w_full();
    bar = bar_style.apply(bar);

    for (index, menu) in menus.into_iter().enumerate() {
        let toggle_read = active_read.clone();
        let toggle_write = active_write.clone();
        let is_open = active == Some(index);
        let mut root = gpui::div()
            .id(("menu-bar-entry", next_auto_id()))
            .relative()
            .on_mouse_down(
                MouseButton::Left,
                move |_: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                    toggle_write.set(
                        cx,
                        if toggle_read.get() == Some(index) {
                            None
                        } else {
                            Some(index)
                        },
                    );
                    cx.stop_propagation();
                },
            )
            .child((trigger_style)().apply(gpui::div().child(menu.title)));

        if is_open {
            root = root.child(deferred(menu_panel(
                "dropdown-panel",
                Rc::new(menu.items),
                Rc::new({
                    let active_read = active_read.clone();
                    let active_write = active_write.clone();
                    move |cx: &mut App| {
                        if active_read.get() == Some(index) {
                            active_write.set(cx, None);
                        }
                    }
                }),
                true,
                &menu_styles,
                panel_top,
            )));
        }
        bar = bar.child(root);
    }

    bar.into_any_element()
}
