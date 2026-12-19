//! Headless drawer behavior built on the modal dialog primitive.

use gpui::{AnyElement, App, IntoElement, ParentElement};
use vgui::{dialog_with_options, Css, DialogAlignment, DialogOptions};

use super::dialog::{dialog, DialogProps};

/// The edge of the window from which a drawer enters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawerSide {
    #[default]
    Right,
    Left,
    Top,
    Bottom,
}

impl DrawerSide {
    /// Backdrop alignment that pins the drawer to this edge.
    pub fn alignment(self) -> DialogAlignment {
        match self {
            Self::Left => DialogAlignment::Start,
            Self::Right => DialogAlignment::End,
            Self::Top => DialogAlignment::Top,
            Self::Bottom => DialogAlignment::Bottom,
        }
    }

    /// Whether this edge uses the full window height and a fixed width.
    pub fn is_vertical_edge(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// Props for [`drawer`].
pub struct DrawerProps {
    pub open: bool,
    pub on_close: Box<dyn Fn(&mut App) + 'static>,
    pub children: Vec<AnyElement>,
    /// Panel surface and layout supplied by the style layer.
    pub panel_style: Css,
}

/// Render a modal drawer. Escape, backdrop dismissal and focus restoration
/// are provided by the framework dialog behavior.
pub fn drawer(props: DrawerProps) -> AnyElement {
    drawer_with_side(props, DrawerSide::Right)
}

/// Render a drawer pinned to `side`.
pub fn drawer_side(
    open: bool,
    on_close: Box<dyn Fn(&mut App) + 'static>,
    side: DrawerSide,
    children: Vec<AnyElement>,
) -> AnyElement {
    drawer_with_side(
        DrawerProps {
            open,
            on_close,
            children,
            panel_style: Css::new(|_| {}),
        },
        side,
    )
}

/// Render a drawer with an explicit edge while retaining the style-layer
/// panel surface from [`DrawerProps`].
pub fn drawer_with_side(props: DrawerProps, side: DrawerSide) -> AnyElement {
    let DrawerProps {
        open,
        on_close,
        children,
        panel_style,
    } = props;
    let content = panel_style.apply(gpui::div().child(vgui::for_each(children, |child, _| child)));
    dialog_with_options(
        open,
        on_close,
        content,
        DialogOptions {
            alignment: side.alignment(),
            ..DialogOptions::default()
        },
    )
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn drawer_sides_map_to_edge_alignment() {
        assert_eq!(DrawerSide::Left.alignment(), DialogAlignment::Start);
        assert_eq!(DrawerSide::Right.alignment(), DialogAlignment::End);
        assert_eq!(DrawerSide::Top.alignment(), DialogAlignment::Top);
        assert_eq!(DrawerSide::Bottom.alignment(), DialogAlignment::Bottom);
        assert!(DrawerSide::Left.is_vertical_edge());
        assert!(DrawerSide::Right.is_vertical_edge());
        assert!(!DrawerSide::Top.is_vertical_edge());
        assert!(!DrawerSide::Bottom.is_vertical_edge());
        assert_eq!(DrawerSide::default(), DrawerSide::Right);
    }
}
