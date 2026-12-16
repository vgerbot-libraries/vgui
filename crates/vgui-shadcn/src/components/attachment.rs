//! File attachment display card.
//!
//! A compact row showing a file glyph, name and human-readable size, with an
//! optional upload progress bar and a remove button. Suitable for chat
//! composers and upload dropzones.

use std::rc::Rc;

use gpui::{App, IntoElement};
use vgui::css;
use vgui_base::components::attachment::{
    attachment_view as base_attachment_view, AttachmentDropzoneProps, AttachmentStyles,
    AttachmentViewProps,
};

pub use vgui_base::components::attachment::Attachment;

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
    }
}

/// Render one attachment card.
///
/// - `file` — the name/size descriptor.
/// - `progress` — `Some(0.0..=1.0)` shows a progress bar; `None` shows the
///   card as fully uploaded.
/// - `on_remove` — invoked when the remove button is pressed.
pub fn attachment_view(
    file: Attachment,
    progress: Option<f32>,
    on_remove: Rc<dyn Fn(&mut App)>,
) -> gpui::AnyElement {
    base_attachment_view(AttachmentViewProps {
        file,
        progress,
        on_remove,
        glyph: "\u{1F4CE}".to_string().into_any_element(),
        remove_icon: "\u{2715}".to_string().into_any_element(),
        styles: attachment_styles(),
    })
}

/// An upload zone styled as a dashed drop target. `children` typically hold the
/// hint text/icon; press handling for opening a file dialog is left to the
/// host platform.
pub fn attachment_dropzone(children: Vec<gpui::AnyElement>) -> gpui::AnyElement {
    vgui_base::components::attachment::attachment_dropzone(AttachmentDropzoneProps {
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
    })
}
