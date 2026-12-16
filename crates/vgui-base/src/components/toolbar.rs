//! Headless toolbar row and separator structure.
//!
//! Toolbar layout and all surface styling come from [`ToolbarProps::style`]
//! and [`ToolbarSeparatorProps::style`].

use gpui::{AnyElement, IntoElement, ParentElement};
use vgui::{for_each, Css};

/// Props for the headless [`toolbar`].
pub struct ToolbarProps {
    pub children: Vec<AnyElement>,
    pub style: Css,
}

/// Props for the headless [`toolbar_separator`].
pub struct ToolbarSeparatorProps {
    pub style: Css,
}

/// Render a toolbar containing its controls.
pub fn toolbar(props: ToolbarProps) -> AnyElement {
    let ToolbarProps { children, style } = props;
    style
        .apply(gpui::div().child(for_each(children, |child, _| child)))
        .into_any_element()
}

/// Render a separator between toolbar groups.
pub fn toolbar_separator(props: ToolbarSeparatorProps) -> AnyElement {
    props.style.apply(gpui::div()).into_any_element()
}
