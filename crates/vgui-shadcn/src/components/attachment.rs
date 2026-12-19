//! File attachment cards, lists and external-path dropzones.

use std::rc::Rc;

use gpui::{App, ExternalPaths, IntoElement};
use vgui::css;
use vgui_base::components::attachment::{
    attachment_card as base_attachment_card, attachment_dropzone as base_attachment_dropzone,
    attachment_list as base_attachment_list, attachment_view as base_attachment_view,
    AttachmentCardProps, AttachmentDropzoneProps, AttachmentListProps, AttachmentStyles,
    AttachmentViewProps,
};

pub use vgui_base::components::attachment::{Attachment, AttachmentHandler, AttachmentStatus};

fn attachment_styles() -> AttachmentStyles {
    AttachmentStyles {
        card: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            gap: 8px;
            width: 280px;
            padding-left: 12px;
            padding-right: 12px;
            padding-top: 8px;
            padding-bottom: 8px;
            background: var(--muted);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
        },
        glyph: css! {
            font-size: 18px;
            color: var(--muted-foreground);
        },
        meta: css! {
            display: flex;
            flex-direction: column;
            gap: 4px;
            flex: 1;
            min-width: 0px;
        },
        name: css! {
            font-size: 13px;
            color: var(--foreground);
            overflow: hidden;
            white-space: nowrap;
        },
        size: css! {
            font-size: 11px;
            color: var(--muted-foreground);
        },
        status: css! {
            font-size: 11px;
            color: var(--muted-foreground);
        },
        progress_track: css! {
            height: 4px;
            width: 200px;
            border-radius: 9999px;
            background: var(--border);
            overflow: hidden;
        },
        progress_fill: css! {
            height: 4px;
            border-radius: 9999px;
            background: var(--primary);
        },
        remove: css! {
            cursor: pointer;
            padding-left: 4px;
            padding-right: 4px;
            font-size: 14px;
            color: var(--muted-foreground);
        },
        action: css! {
            cursor: pointer;
            padding-left: 4px;
            padding-right: 4px;
            font-size: 11px;
            color: var(--primary);
        },
    }
}

fn glyph() -> gpui::AnyElement {
    "\u{1F4CE}".to_string().into_any_element()
}

fn remove_icon() -> gpui::AnyElement {
    "\u{2715}".to_string().into_any_element()
}

/// Render one attachment card. `None` progress maps to Complete and
/// `Some(progress)` maps to Uploading.
pub fn attachment_view(
    file: Attachment,
    progress: Option<f32>,
    on_remove: Rc<dyn Fn(&mut App)>,
) -> gpui::AnyElement {
    base_attachment_view(AttachmentViewProps {
        file,
        progress,
        on_remove,
        glyph: glyph(),
        remove_icon: remove_icon(),
        styles: attachment_styles(),
    })
}

/// Render a status-bearing card with optional open/retry/cancel/remove actions.
pub fn attachment_card(
    file: Attachment,
    status: AttachmentStatus,
    on_remove: Option<AttachmentHandler>,
) -> gpui::AnyElement {
    base_attachment_card(AttachmentCardProps {
        file,
        status,
        on_remove,
        on_retry: None,
        on_cancel: None,
        on_open: None,
        glyph: glyph(),
        remove_icon: remove_icon(),
        retry_icon: Some("Retry".to_string().into_any_element()),
        cancel_icon: Some("Cancel".to_string().into_any_element()),
        styles: attachment_styles(),
    })
}

/// Full attachment card entry point with all id-captured callbacks.
pub fn attachment_card_with_actions(
    file: Attachment,
    status: AttachmentStatus,
    on_remove: Option<AttachmentHandler>,
    on_retry: Option<AttachmentHandler>,
    on_cancel: Option<AttachmentHandler>,
    on_open: Option<AttachmentHandler>,
) -> gpui::AnyElement {
    base_attachment_card(AttachmentCardProps {
        file,
        status,
        on_remove,
        on_retry,
        on_cancel,
        on_open,
        glyph: glyph(),
        remove_icon: remove_icon(),
        retry_icon: Some("Retry".to_string().into_any_element()),
        cancel_icon: Some("Cancel".to_string().into_any_element()),
        styles: attachment_styles(),
    })
}

/// Render a vertical attachment list. All callbacks receive the stable
/// attachment id.
pub fn attachment_list(
    attachments: Vec<(Attachment, AttachmentStatus)>,
    on_remove: Option<AttachmentHandler>,
) -> gpui::AnyElement {
    base_attachment_list(AttachmentListProps {
        attachments,
        on_remove,
        on_retry: None,
        on_cancel: None,
        on_open: None,
        glyph: Rc::new(|_| glyph()),
        remove_icon: Rc::new(remove_icon),
        retry_icon: Some(Rc::new(|| "Retry".to_string().into_any_element())),
        cancel_icon: Some(Rc::new(|| "Cancel".to_string().into_any_element())),
        styles: Rc::new(attachment_styles),
        gap: 8.0,
    })
}

/// Full list entry point with all action callbacks.
pub fn attachment_list_with_actions(
    attachments: Vec<(Attachment, AttachmentStatus)>,
    on_remove: Option<AttachmentHandler>,
    on_retry: Option<AttachmentHandler>,
    on_cancel: Option<AttachmentHandler>,
    on_open: Option<AttachmentHandler>,
) -> gpui::AnyElement {
    base_attachment_list(AttachmentListProps {
        attachments,
        on_remove,
        on_retry,
        on_cancel,
        on_open,
        glyph: Rc::new(|_| glyph()),
        remove_icon: Rc::new(remove_icon),
        retry_icon: Some(Rc::new(|| "Retry".to_string().into_any_element())),
        cancel_icon: Some(Rc::new(|| "Cancel".to_string().into_any_element())),
        styles: Rc::new(attachment_styles),
        gap: 8.0,
    })
}

/// An upload zone styled as a dashed drop target. External paths are forwarded
/// unchanged; no filesystem access or upload is performed by the component.
pub fn attachment_dropzone(children: Vec<gpui::AnyElement>) -> gpui::AnyElement {
    attachment_dropzone_with_paths(children, None)
}

/// Dropzone with an external-path callback.
pub fn attachment_dropzone_with_paths(
    children: Vec<gpui::AnyElement>,
    on_external_paths: Option<Rc<dyn Fn(ExternalPaths, &mut App)>>,
) -> gpui::AnyElement {
    base_attachment_dropzone(AttachmentDropzoneProps {
        children,
        style: css! {
            display: flex;
            flex-direction: column;
            align-items: center;
            justify-content: center;
            gap: 8px;
            width: 100%;
            padding-top: 24px;
            padding-bottom: 24px;
            border-width: 1px;
            border-style: dashed;
            border-color: var(--border);
            border-radius: var(--radius);
            color: var(--muted-foreground);
            background: var(--muted);
        },
        on_external_paths,
    })
}
