//! Headless drawer behavior built on the modal dialog primitive.

use gpui::{AnyElement, App, IntoElement, ParentElement};
use vgui::Css;

use super::dialog::{dialog, DialogProps};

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
    let DrawerProps {
        open,
        on_close,
        children,
        panel_style,
    } = props;
    let content = panel_style.apply(gpui::div().child(vgui::for_each(children, |child, _| child)));
    dialog(DialogProps {
        open,
        on_close,
        content: content.into_any_element(),
    })
}
