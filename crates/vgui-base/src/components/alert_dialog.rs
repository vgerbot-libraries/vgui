//! Modal alert dialog semantics with backdrop dismissal disabled.

use gpui::{accesskit::Role, AnyElement, App};
use vgui::{dialog_with_options, DialogOptions};
/// Props for [`alert_dialog`].
pub struct AlertDialogProps {
    pub open: bool,
    pub on_close: Box<dyn Fn(&mut App) + 'static>,
    pub content: AnyElement,
}

/// Render an alert dialog. Escape requests closure; pressing outside the
/// content does not dismiss it.
pub fn alert_dialog(props: AlertDialogProps) -> AnyElement {
    dialog_with_options(
        props.open,
        props.on_close,
        props.content,
        DialogOptions {
            role: Role::AlertDialog,
            close_on_escape: true,
            close_on_backdrop: false,
            alignment: vgui::DialogAlignment::Center,
        },
    )
}
