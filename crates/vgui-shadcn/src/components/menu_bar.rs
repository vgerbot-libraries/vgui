//! Application menu bar.
//!
//! A horizontal bar of named top-level menus (File, Edit, View…), each opening
//! a dropdown of items. Open-index coordination and item routing are owned by
//! `vgui-base`.

use gpui::{px, AnyElement, IntoElement};
use std::rc::Rc;
use vgui::prelude::*;
use vgui_base::components::menu::{menu_bar as base_menu_bar, MenuBarProps, MenuBarStyles};

pub use vgui_base::components::menu::MenuEntry;

use crate::components::menu::menu_styles;

/// A horizontal application menu bar.
///
/// Each entry's title acts as the trigger for a dropdown; pressing a title
/// opens its panel and choosing an item runs its callback.
pub fn menu_bar(menus: Vec<MenuEntry>) -> AnyElement {
    base_menu_bar(MenuBarProps {
        menus,
        styles: MenuBarStyles {
            bar: css! {
                height: 32px;
                padding-inline: 4px;
                background: var(--muted);
                border-bottom-width: 1px;
                border-style: solid;
                border-color: var(--border);
            },
            trigger: Rc::new(|| {
                css! {
                    padding: 4px 10px;
                    font-size: 13px;
                    color: var(--foreground);
                    cursor: pointer;
                    border-radius: var(--radius);
                }
            }),
            menu: menu_styles(),
        },
        panel_top: px(36.),
    })
    .into_any_element()
}
