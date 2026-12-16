//! Dropdown and context menus.
//!
//! The headless behavior lives in `vgui-base`; this module supplies the
//! shadcn item, surface and trigger presentation.

use std::rc::Rc;

use gpui::{px, AnyElement, Styled};
use vgui::{prelude::*, Css};
use vgui_base::components::menu::{
    context_menu as base_context_menu, dropdown_menu as base_dropdown_menu, ContextMenuProps,
    DropdownMenuProps, MenuStyles,
};

pub use vgui_base::components::menu::MenuItemData;

pub(crate) fn menu_styles() -> MenuStyles {
    MenuStyles {
        panel: Rc::new(|| {
            vgui_base::state_style::chain([
                css! {
                    min-width: 160px;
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
                padding: 6px 12px;
                background: var(--popover);
                color: var(--popover-foreground);
                cursor: pointer;
                font-size: 14px;
                text-align: left;
            }
        }),
    }
}

pub(crate) fn menu_root_style() -> Css {
    css! { cursor: pointer; }
}

/// Dropdown menu opened by a left click on `trigger`. The menu is rendered in
/// a deferred panel anchored under the trigger; choosing an item invokes its
/// callback and closes the menu.
pub fn dropdown_menu(trigger: AnyElement, items: Vec<MenuItemData>) -> gpui::AnyElement {
    base_dropdown_menu(DropdownMenuProps {
        trigger,
        items,
        root: menu_root_style(),
        styles: menu_styles(),
        panel_top: px(36.),
    })
}

/// Wrap `content` so a secondary (right) click opens a context menu at the
/// cursor position with the given `items`.
pub fn context_menu(content: AnyElement, items: Vec<MenuItemData>) -> gpui::AnyElement {
    base_context_menu(ContextMenuProps {
        content,
        items,
        styles: menu_styles(),
    })
}
