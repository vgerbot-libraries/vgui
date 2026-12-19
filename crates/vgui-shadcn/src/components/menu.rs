//! Dropdown and context menus.
//!
//! The headless behavior lives in `vgui-base`; this module supplies the
//! shadcn item, surface and trigger presentation.

use std::rc::Rc;

use gpui::{px, AnyElement, Styled};
use vgui::{prelude::*, Css};
use vgui_base::components::menu::{
    context_menu as base_context_menu, dropdown_menu as base_dropdown_menu, ContextMenuProps,
    DropdownMenuProps, IntoMenuItems, MenuStyles,
};

pub use vgui_base::components::menu::*;

use crate::components::icon::icon;

fn menu_icon(name: &str) -> AnyElement {
    icon(name).size_px(16.).into_any_element()
}

fn menu_arrow() -> AnyElement {
    icon("chevron_right").size_px(14.).into_any_element()
}

fn menu_check() -> AnyElement {
    icon("check").size_px(14.).into_any_element()
}

pub(crate) fn menu_styles() -> MenuStyles {
    MenuStyles {
        panel: Rc::new(|| {
            vgui_base::state_style::chain([
                css! {
                    min-width: 180px;
                    padding-block: 4px;
                    background: var(--popover);
                    color: var(--popover-foreground);
                    border-width: 1px;
                    border-style: solid;
                    border-color: var(--border);
                    border-radius: var(--radius);
                },
                Css::new(|style| {
                    style.box_shadow = gpui::StyleRefinement::default().shadow_md().box_shadow;
                }),
            ])
        }),
        item: Rc::new(|| {
            css! {
                display: flex;
                flex-direction: row;
                align-items: center;
                gap: 8px;
                margin-inline: 4px;
                padding: 6px 8px;
                width: 100%;
                border-radius: var(--radius);
                background: var(--popover);
                color: var(--popover-foreground);
                cursor: pointer;
                font-size: 14px;
                text-align: left;
            }
        }),
        highlighted_item: Rc::new(|| {
            css! {
                background: var(--accent);
                color: var(--accent-foreground);
            }
        }),
        disabled_item: Rc::new(|| {
            css! {
                color: var(--muted-foreground);
                cursor: not-allowed;
                opacity: 0.55;
            }
        }),
        separator: Rc::new(|| {
            css! {
                height: 1px;
                margin-block: 4px;
                margin-inline: 8px;
                width: 100%;
                background: var(--border);
            }
        }),
        shortcut: Rc::new(|| {
            css! {
                margin-left: 20px;
                color: var(--muted-foreground);
                font-size: 12px;
            }
        }),
        icon: Rc::new(|| {
            css! {
                width: 16px;
                height: 16px;
                display: flex;
                align-items: center;
                justify-content: center;
                flex-shrink: 0;
            }
        }),
        check: Rc::new(|| {
            css! {
                width: 16px;
                height: 16px;
                display: flex;
                align-items: center;
                justify-content: center;
                flex-shrink: 0;
            }
        }),
        submenu_arrow: Rc::new(|| {
            css! {
                margin-left: 12px;
                color: var(--muted-foreground);
                display: flex;
                align-items: center;
            }
        }),
        icon_renderer: Rc::new(menu_icon),
        arrow_renderer: Rc::new(menu_arrow),
        check_renderer: Rc::new(menu_check),
    }
}

pub(crate) fn menu_root_style() -> Css {
    css! { cursor: pointer; }
}

/// Dropdown menu opened by a left click on `trigger`. The menu is rendered in
/// a deferred panel anchored under the trigger; choosing an item invokes its
/// callback and closes the menu.
pub fn dropdown_menu(trigger: AnyElement, items: impl IntoMenuItems) -> gpui::AnyElement {
    base_dropdown_menu(DropdownMenuProps {
        trigger,
        items: items.into_menu_items(),
        root: menu_root_style(),
        styles: menu_styles(),
        panel_top: px(36.),
    })
}

/// Wrap `content` so a secondary (right) click opens a context menu at the
/// cursor position with the given `items`.
pub fn context_menu(content: AnyElement, items: impl IntoMenuItems) -> gpui::AnyElement {
    base_context_menu(ContextMenuProps {
        content,
        items: items.into_menu_items(),
        styles: menu_styles(),
    })
}
