//! Command palette — a fuzzy command runner toggled with Ctrl/Cmd+K.
//!
//! Mount [`command_palette`] once near the root of a [`vgui::VguiRoot`]. The
//! base component owns filtering, cursor navigation and execution; this module
//! supplies the shadcn overlay, input and result-row styling.

use std::rc::Rc;

use gpui::AnyElement;
use gpui::Styled;
use vgui::{css, Css};
use vgui_base::components::command_palette::{
    command_palette as base_command_palette, CommandPaletteProps, CommandPaletteStyles,
};

pub use vgui_base::components::command_palette::CommandItem;

/// Mount a Ctrl/Cmd+K command palette over `commands`.
pub fn command_palette(commands: Vec<CommandItem>) -> AnyElement {
    base_command_palette(CommandPaletteProps {
        commands,
        styles: CommandPaletteStyles {
            backdrop: css! {
                padding-top: 80px;
                background: rgba(0, 0, 0, 0.45);
            },
            panel: vgui_base::state_style::chain([
                css! {
                    width: 520px;
                    background: var(--popover);
                    color: var(--popover-foreground);
                    border-width: 1px;
                    border-style: solid;
                    border-color: var(--border);
                    border-radius: var(--radius);
                },
                Css::new(|style| {
                    style.box_shadow = gpui::StyleRefinement::default().shadow_lg().box_shadow;
                }),
            ]),
            search: css! {
                width: 100%;
                height: 40px;
                padding: 8px 14px;
                background: rgba(0, 0, 0, 0);
                color: var(--popover-foreground);
                border-width: 0;
                border-style: solid;
                border-color: var(--border);
                font-size: 14px;
            },
            list: css! {
                padding-block: 4px;
                min-height: 48px;
            },
            empty: css! {
                padding: 10px 14px;
                font-size: 13px;
                color: var(--muted-foreground);
            },
            row: Rc::new(|| {
                css! {
                    padding-inline: 12px;
                    padding-block: 4px;
                    cursor: pointer;
                    font-size: 13px;
                    border-radius: var(--radius);
                    margin: 1px 6px;
                }
            }),
            row_state: Rc::new(|highlighted| {
                if highlighted {
                    css! { background: var(--accent); color: var(--accent-foreground); }
                } else {
                    css! { color: var(--popover-foreground); }
                }
            }),
        },
    })
}
