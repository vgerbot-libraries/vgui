//! Window chrome state and platform window-control wiring.

use std::rc::Rc;

use gpui::{
    div, AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::{next_auto_id, Css};

/// Configuration for [`title_bar`].
pub struct TitleBarOptions {
    /// Window title shown in the centre (or left when no controls).
    pub title: String,
    /// Show the minimize button.
    pub minimizable: bool,
    /// Show the maximize / restore button.
    pub maximizable: bool,
    /// Show the close button.
    pub closable: bool,
}

impl TitleBarOptions {
    /// A title bar showing the title and all three window controls.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            minimizable: true,
            maximizable: true,
            closable: true,
        }
    }
}

/// Creates the style for one window caption button.
pub type CaptionStyleFactory = Rc<dyn Fn() -> Css>;

/// Visual slots and platform glyphs for window chrome.
pub struct WindowChromeStyles {
    pub title_bar: Css,
    pub controls: Css,
    pub caption: CaptionStyleFactory,
    pub minimize_glyph: &'static str,
    pub maximize_glyph: &'static str,
    pub close_glyph: &'static str,
    pub status_bar: Css,
    pub status_item: Css,
    pub window_border: Css,
}

/// Render a draggable title bar with platform window controls.
pub fn title_bar(options: TitleBarOptions, styles: WindowChromeStyles) -> AnyElement {
    let TitleBarOptions {
        title,
        minimizable,
        maximizable,
        closable,
    } = options;
    let WindowChromeStyles {
        title_bar,
        controls,
        caption,
        ..
    } = styles;

    let mut bar = div()
        .id(("title-bar", next_auto_id()))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .on_mouse_down(
            gpui::MouseButton::Left,
            move |_ev, window: &mut Window, _cx| {
                window.start_window_move();
            },
        );
    bar = title_bar.apply(bar);

    let mut controls_row = div().flex().flex_row().items_center();
    controls_row = controls.apply(controls_row);
    if minimizable {
        controls_row = controls_row.child(caption_button(
            styles.minimize_glyph,
            caption(),
            |window, _cx| {
                window.minimize_window();
            },
        ));
    }
    if maximizable {
        controls_row = controls_row.child(caption_button(
            styles.maximize_glyph,
            caption(),
            |window, _cx| {
                window.toggle_fullscreen();
            },
        ));
    }
    if closable {
        controls_row = controls_row.child(caption_button(
            styles.close_glyph,
            caption(),
            |window, _cx| {
                window.remove_window();
            },
        ));
    }

    bar.child(div().flex().items_center().child(title))
        .child(controls_row)
        .into_any_element()
}

fn caption_button(
    glyph: &'static str,
    style: Css,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let action = Rc::new(action);
    let click_action = action.clone();
    let button = div()
        .id((glyph, next_auto_id()))
        .flex()
        .items_center()
        .justify_center()
        .on_click(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            click_action(window, cx);
        });
    style.apply(button).child(glyph).into_any_element()
}

pub struct StatusBar {
    left: Vec<AnyElement>,
    center: Vec<AnyElement>,
    right: Vec<AnyElement>,
}

impl StatusBar {
    /// Create an empty status bar.
    pub fn new() -> Self {
        Self {
            left: Vec::new(),
            center: Vec::new(),
            right: Vec::new(),
        }
    }

    /// Append one item to the center region.
    pub fn item(mut self, item: AnyElement) -> Self {
        self.center.push(item);
        self
    }

    /// Append one item to the leading region.
    pub fn left(mut self, item: AnyElement) -> Self {
        self.left.push(item);
        self
    }

    /// Append one item to the trailing region.
    pub fn right(mut self, item: AnyElement) -> Self {
        self.right.push(item);
        self
    }
}

impl Default for StatusBar {
    fn default() -> Self {
        Self::new()
    }
}

fn status_region(
    items: Vec<AnyElement>,
    center: bool,
    justify: gpui::JustifyContent,
) -> AnyElement {
    let mut region = div().flex().flex_row().items_center().gap_2();
    if center {
        region = region.flex_1();
    } else {
        region = region.overflow_hidden();
    }
    region.style().justify_content = Some(justify);
    for item in items {
        region = region.child(item);
    }
    region.into_any_element()
}

/// Render the bottom status bar.
pub fn status_bar(bar: StatusBar, style: Css) -> AnyElement {
    let mut row = div().flex().flex_row().items_center().w_full();
    row = style.apply(row);
    let has_left = !bar.left.is_empty();
    let has_right = !bar.right.is_empty();
    let justify = if has_left && has_right {
        gpui::JustifyContent::Center
    } else if has_left {
        gpui::JustifyContent::FlexEnd
    } else {
        gpui::JustifyContent::FlexStart
    };
    row.child(status_region(
        bar.left,
        false,
        gpui::JustifyContent::FlexStart,
    ))
    .child(status_region(bar.center, true, justify))
    .child(status_region(
        bar.right,
        false,
        gpui::JustifyContent::FlexStart,
    ))
    .into_any_element()
}

/// Render one labelled status segment.
pub fn status_item(text: impl Into<String>, style: Css) -> AnyElement {
    let item = div().flex().items_center().h_full().child(text.into());
    style.apply(item).into_any_element()
}

/// Frame content with the supplied border surface style.
pub fn window_border(content: AnyElement, style: Css) -> AnyElement {
    let frame = style.apply(div().flex().flex_col().w_full().h_full());
    frame.child(content).into_any_element()
}
