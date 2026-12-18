//! Custom window chrome: title bar, status bar, and window border.
//!
//! [`title_bar`] is a draggable bar wired to the platform window move gesture
//! (`gpui::Window::start_window_move`) with working minimize / maximize / close
//! controls. [`status_bar`] is a bottom information strip. [`window_border`]
//! frames content with the theme border for borderless (custom-decorated)
//! windows.

use gpui::AnyElement;
use vgui::css;
use vgui_base::components::window_chrome::{
    status_bar as base_status_bar, status_item as base_status_item, title_bar as base_title_bar,
    window_border as base_window_border, WindowChromeStyles,
};

pub use vgui_base::components::window_chrome::{StatusBar, TitleBarOptions};

fn chrome_styles() -> WindowChromeStyles {
    WindowChromeStyles {
        title_bar: css! {
            height: 34px;
            padding-left: 10px;
            padding-right: 10px;
            background: var(--card);
            border-bottom-width: 1px;
            border-style: solid;
            border-color: var(--border);
            color: var(--foreground);
            font-size: 13px;
        },
        controls: css! { margin-left: auto; gap: 6px; },
        caption: std::rc::Rc::new(|| {
            css! {
                width: 22px;
                height: 22px;
                border-radius: var(--radius);
                color: var(--muted-foreground);
                font-size: 12px;
                cursor: pointer;
            }
        }),
        minimize_glyph: "—",
        maximize_glyph: "□",
        close_glyph: "✕",
        status_bar: css! {
            height: 26px;
            padding-left: 10px;
            padding-right: 10px;
            gap: 12px;
            background: var(--card);
            border-top-width: 1px;
            border-style: solid;
            border-color: var(--border);
            color: var(--muted-foreground);
            font-size: 12px;
        },
        status_item: css! {},
        window_border: css! {
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
            background: var(--background);
            overflow: hidden;
        },
    }
}

/// A draggable custom title bar with native window controls.
pub fn title_bar(options: TitleBarOptions) -> AnyElement {
    base_title_bar(options, chrome_styles())
}

/// Render the bottom status bar.
pub fn status_bar(bar: StatusBar) -> AnyElement {
    let styles = chrome_styles();
    base_status_bar(bar, styles.status_bar)
}

/// One labelled status segment, e.g. "Ln 3, Col 8".
pub fn status_item(text: impl Into<String>) -> AnyElement {
    base_status_item(text, css! {})
}

/// Frame `content` with the theme border for a borderless window.
pub fn window_border(content: AnyElement) -> AnyElement {
    base_window_border(content, chrome_styles().window_border)
}
