//! Attachment data, upload status and removal/retry behavior.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ExternalPaths, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::{next_auto_id, Css};

/// Data describing one attached file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    /// Stable host identity used to capture per-card callbacks.
    pub id: String,
    /// File name shown on the card.
    pub name: String,
    /// File size in bytes (rendered compactly).
    pub size_bytes: u64,
    /// Host-provided MIME type; the component does not infer it from disk.
    pub mime_type: Option<String>,
}

impl Attachment {
    /// Build an attachment descriptor. The name is also the initial id for
    /// compatibility with callers that do not need a separate stable key.
    pub fn new(name: impl Into<String>, size_bytes: u64) -> Self {
        let name = name.into();
        Self {
            id: name.clone(),
            name,
            size_bytes,
            mime_type: None,
        }
    }

    /// Set a stable identity distinct from the display name.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    /// Set host-known MIME metadata.
    pub fn mime_type(mut self, mime_type: impl Into<String>) -> Self {
        self.mime_type = Some(mime_type.into());
        self
    }
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

/// Upload lifecycle state supplied by the host.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum AttachmentStatus {
    /// The file is ready but has not started uploading.
    #[default]
    Ready,
    /// Upload progress in the inclusive `0..=1` range.
    Uploading { progress: f32 },
    /// The upload completed successfully.
    Complete,
    /// The upload failed with a host-provided message.
    Error { message: String },
}

impl AttachmentStatus {
    /// Map the legacy optional progress value: `None` means complete and
    /// `Some(progress)` means uploading.
    pub fn from_legacy_progress(progress: Option<f32>) -> Self {
        match progress {
            Some(progress) => Self::Uploading {
                progress: progress.clamp(0.0, 1.0),
            },
            None => Self::Complete,
        }
    }

    /// Normalized progress for rendering, when uploading.
    pub fn progress(&self) -> Option<f32> {
        match self {
            Self::Uploading { progress } => Some(progress.clamp(0.0, 1.0)),
            _ => None,
        }
    }

    /// Whether retry is meaningful for this status.
    pub fn can_retry(&self) -> bool {
        matches!(self, Self::Error { .. })
    }

    /// Whether cancellation is meaningful for this status.
    pub fn can_cancel(&self) -> bool {
        matches!(self, Self::Uploading { .. })
    }
}

/// Click callback for an attachment control.
pub type AttachmentHandler = Rc<dyn Fn(&str, &mut App)>;
/// Click callback for the legacy remove control (no id argument).
pub type AttachmentRemoveHandler = Rc<dyn Fn(&mut App)>;
/// Called with paths dropped or selected through the external file picker.
pub type ExternalPathsHandler = Rc<dyn Fn(ExternalPaths, &mut App)>;

/// Visual slots for an attachment card.
pub struct AttachmentStyles {
    pub card: Css,
    pub glyph: Css,
    pub meta: Css,
    pub name: Css,
    pub size: Css,
    pub status: Css,
    pub progress_track: Css,
    pub progress_fill: Css,
    pub remove: Css,
    pub action: Css,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for AttachmentStyles {
    fn default() -> Self {
        Self {
            card: empty_css(),
            glyph: empty_css(),
            meta: empty_css(),
            name: empty_css(),
            size: empty_css(),
            status: empty_css(),
            progress_track: empty_css(),
            progress_fill: empty_css(),
            remove: empty_css(),
            action: empty_css(),
        }
    }
}

/// Props for [`attachment_card`].
pub struct AttachmentCardProps {
    pub file: Attachment,
    pub status: AttachmentStatus,
    pub on_remove: Option<AttachmentHandler>,
    pub on_retry: Option<AttachmentHandler>,
    pub on_cancel: Option<AttachmentHandler>,
    pub on_open: Option<AttachmentHandler>,
    /// Presentation-owned file glyph.
    pub glyph: AnyElement,
    /// Presentation-owned remove icon.
    pub remove_icon: AnyElement,
    /// Optional presentation-owned retry icon/content.
    pub retry_icon: Option<AnyElement>,
    /// Optional presentation-owned cancel icon/content.
    pub cancel_icon: Option<AnyElement>,
    pub styles: AttachmentStyles,
}

fn control(
    id: &str,
    class: &'static str,
    style: Css,
    accessibility_label: &'static str,
    content: AnyElement,
    handler: Option<AttachmentHandler>,
) -> AnyElement {
    let id = id.to_string();
    let id_hash = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut hasher);
        hasher.finish() as usize
    };
    let mut element = style.apply(
        gpui::div()
            .id((class, id_hash))
            .aria_label(accessibility_label)
            .child(content),
    );
    if let Some(handler) = handler {
        element = element.on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
            handler(&id, cx);
        });
    }
    element.into_any_element()
}

/// Render one attachment card and forward id-captured control activation.
pub fn attachment_card(props: AttachmentCardProps) -> AnyElement {
    let AttachmentCardProps {
        file,
        status,
        on_remove,
        on_retry,
        on_cancel,
        on_open,
        glyph,
        remove_icon,
        retry_icon,
        cancel_icon,
        styles,
    } = props;
    let Attachment {
        id,
        name,
        size_bytes,
        mime_type: _,
    } = file;
    let AttachmentStyles {
        card: card_style,
        glyph: glyph_style,
        meta: meta_style,
        name: name_style,
        size: size_style,
        status: status_style,
        progress_track,
        progress_fill,
        remove: remove_style,
        action: action_style,
    } = styles;

    let mut card = card_style.apply(gpui::div());
    card = card.child(glyph_style.apply(gpui::div().child(glyph)));

    let mut meta = meta_style.apply(gpui::div());
    let name_element = name_style.apply(gpui::div().child(name.clone()));
    if let Some(on_open) = on_open.clone() {
        let open_id = id.clone();
        meta = meta.child(
            name_element
                .id(("attachment-open-name", next_auto_id()))
                .cursor_pointer()
                .on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                    on_open(&open_id, cx);
                }),
        );
    } else {
        meta = meta.child(name_element);
    }

    match &status {
        AttachmentStatus::Uploading { progress } => {
            let fraction = progress.clamp(0.0, 1.0);
            let fill = progress_fill.apply(gpui::div().w(gpui::relative(fraction)));
            meta = meta.child(progress_track.apply(gpui::div().child(fill)));
            meta = meta
                .child(status_style.apply(gpui::div().child(format!("{:.0}%", fraction * 100.0))));
        }
        AttachmentStatus::Error { message } => {
            meta = meta.child(status_style.apply(gpui::div().child(message.clone())));
        }
        AttachmentStatus::Ready | AttachmentStatus::Complete => {
            meta = meta.child(size_style.apply(gpui::div().child(human_size(size_bytes))));
            if status == AttachmentStatus::Complete {
                meta = meta.child(status_style.apply(gpui::div().child("Uploaded")));
            }
        }
    }
    card = card.child(meta);

    if status.can_retry() {
        if let Some(on_retry) = on_retry {
            card = card.child(control(
                &id,
                "attachment-retry",
                action_style.clone(),
                "Retry upload",
                retry_icon.unwrap_or_else(|| "Retry".to_string().into_any_element()),
                Some(on_retry),
            ));
        }
    }
    if status.can_cancel() {
        if let Some(on_cancel) = on_cancel {
            card = card.child(control(
                &id,
                "attachment-cancel",
                action_style.clone(),
                "Cancel upload",
                cancel_icon.unwrap_or_else(|| "Cancel".to_string().into_any_element()),
                Some(on_cancel),
            ));
        }
    }
    if let Some(on_remove) = on_remove {
        card = card.child(control(
            &id,
            "attachment-remove",
            remove_style,
            "Remove attachment",
            remove_icon,
            Some(on_remove),
        ));
    }
    card.into_any_element()
}

/// Props for [`attachment_view`].
pub struct AttachmentViewProps {
    pub file: Attachment,
    pub progress: Option<f32>,
    pub on_remove: AttachmentRemoveHandler,
    /// Presentation-owned file glyph.
    pub glyph: AnyElement,
    /// Presentation-owned remove icon.
    pub remove_icon: AnyElement,
    pub styles: AttachmentStyles,
}

/// Render the legacy attachment API. `Some(progress)` maps to Uploading and
/// `None` maps to Complete; removal keeps the original no-id callback.
pub fn attachment_view(props: AttachmentViewProps) -> AnyElement {
    let AttachmentViewProps {
        file,
        progress,
        on_remove,
        glyph,
        remove_icon,
        styles,
    } = props;
    let status = AttachmentStatus::from_legacy_progress(progress);
    let handler: AttachmentHandler = Rc::new(move |_id, cx| on_remove(cx));
    attachment_card(AttachmentCardProps {
        file,
        status,
        on_remove: Some(handler),
        on_retry: None,
        on_cancel: None,
        on_open: None,
        glyph,
        remove_icon,
        retry_icon: None,
        cancel_icon: None,
        styles,
    })
}

/// Props for [`attachment_list`].
pub struct AttachmentListProps {
    pub attachments: Vec<(Attachment, AttachmentStatus)>,
    pub on_remove: Option<AttachmentHandler>,
    pub on_retry: Option<AttachmentHandler>,
    pub on_cancel: Option<AttachmentHandler>,
    pub on_open: Option<AttachmentHandler>,
    pub glyph: Rc<dyn Fn(&Attachment) -> AnyElement>,
    pub remove_icon: Rc<dyn Fn() -> AnyElement>,
    pub retry_icon: Option<Rc<dyn Fn() -> AnyElement>>,
    pub cancel_icon: Option<Rc<dyn Fn() -> AnyElement>>,
    pub styles: Rc<dyn Fn() -> AttachmentStyles>,
    pub gap: f32,
}

/// Render a vertical list of attachments. Each callback receives the stable
/// id from its own [`Attachment`].
pub fn attachment_list(props: AttachmentListProps) -> AnyElement {
    let AttachmentListProps {
        attachments,
        on_remove,
        on_retry,
        on_cancel,
        on_open,
        glyph,
        remove_icon,
        retry_icon,
        cancel_icon,
        styles,
        gap,
    } = props;
    let mut list = gpui::div().flex().flex_col().gap(gpui::px(gap.max(0.0)));
    for (file, status) in attachments {
        let card = attachment_card(AttachmentCardProps {
            glyph: glyph(&file),
            file,
            status,
            on_remove: on_remove.clone(),
            on_retry: on_retry.clone(),
            on_cancel: on_cancel.clone(),
            on_open: on_open.clone(),
            remove_icon: remove_icon(),
            retry_icon: retry_icon.as_ref().map(|icon| icon()),
            cancel_icon: cancel_icon.as_ref().map(|icon| icon()),
            styles: styles(),
        });
        list = list.child(card);
    }
    list.into_any_element()
}

/// Props for [`attachment_dropzone`].
pub struct AttachmentDropzoneProps {
    pub children: Vec<AnyElement>,
    pub style: Css,
    /// Receives only platform-provided external paths. The component performs
    /// no filesystem reads and does not upload anything.
    pub on_external_paths: Option<ExternalPathsHandler>,
}

/// Render a drop target surface. File picking remains a host responsibility;
/// native/WASM path data is forwarded unchanged to the host callback.
pub fn attachment_dropzone(props: AttachmentDropzoneProps) -> AnyElement {
    let AttachmentDropzoneProps {
        children,
        style,
        on_external_paths,
    } = props;
    let mut dropzone = style.apply(gpui::div().children(children));
    if let Some(on_external_paths) = on_external_paths {
        dropzone = dropzone.on_drop(move |paths: &ExternalPaths, _window, cx| {
            on_external_paths(paths.clone(), cx);
        });
    }
    dropzone.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_sizes_use_compact_units() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(2048), "2.0 KB");
        assert_eq!(human_size(1024 * 1024 * 3 / 2), "1.5 MB");
    }

    #[test]
    fn gigabytes_are_capped_at_the_largest_unit() {
        assert_eq!(human_size(1024_u64.pow(4)), "1024.0 GB");
    }

    #[test]
    fn legacy_progress_maps_to_uploading_and_none_to_complete() {
        assert_eq!(
            AttachmentStatus::from_legacy_progress(Some(0.25)),
            AttachmentStatus::Uploading { progress: 0.25 }
        );
        assert_eq!(
            AttachmentStatus::from_legacy_progress(Some(4.0)),
            AttachmentStatus::Uploading { progress: 1.0 }
        );
        assert_eq!(
            AttachmentStatus::from_legacy_progress(None),
            AttachmentStatus::Complete
        );
    }

    #[test]
    fn retry_and_cancel_follow_upload_state() {
        let error = AttachmentStatus::Error {
            message: "failed".into(),
        };
        assert!(error.can_retry());
        assert!(!error.can_cancel());
        let uploading = AttachmentStatus::Uploading { progress: 0.2 };
        assert!(!uploading.can_retry());
        assert!(uploading.can_cancel());
        assert!(!AttachmentStatus::Complete.can_cancel());
    }
}
