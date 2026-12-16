//! Attachment data, upload progress normalization and removal behavior.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::{next_auto_id, Css};

/// Data describing one attached file.
#[derive(Clone)]
pub struct Attachment {
    /// File name shown on the card.
    pub name: String,
    /// File size in bytes (rendered compactly).
    pub size_bytes: u64,
}

impl Attachment {
    /// Build an attachment descriptor.
    pub fn new(name: impl Into<String>, size_bytes: u64) -> Self {
        Self {
            name: name.into(),
            size_bytes,
        }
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

/// Click callback for the attachment remove control.
pub type AttachmentRemoveHandler = Rc<dyn Fn(&mut App)>;

/// Visual slots for an attachment card.
pub struct AttachmentStyles {
    pub card: Css,
    pub glyph: Css,
    pub meta: Css,
    pub name: Css,
    pub size: Css,
    pub progress_track: Css,
    pub progress_fill: Css,
    pub remove: Css,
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
            progress_track: empty_css(),
            progress_fill: empty_css(),
            remove: empty_css(),
        }
    }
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

/// Render one attachment card and forward remove-control activation.
pub fn attachment_view(props: AttachmentViewProps) -> AnyElement {
    let AttachmentViewProps {
        file,
        progress,
        on_remove,
        glyph,
        remove_icon,
        styles,
    } = props;
    let Attachment { name, size_bytes } = file;
    let AttachmentStyles {
        card: card_style,
        glyph: glyph_style,
        meta: meta_style,
        name: name_style,
        size: size_style,
        progress_track,
        progress_fill,
        remove: remove_style,
    } = styles;

    let mut card = card_style.apply(gpui::div());
    card = card.child(glyph_style.apply(gpui::div().child(glyph)));

    let mut meta = meta_style.apply(gpui::div());
    meta = meta.child(name_style.apply(gpui::div().child(name)));

    match progress {
        Some(progress) => {
            let fraction = progress.clamp(0.0, 1.0);
            let fill = progress_fill.apply(gpui::div().w(gpui::relative(fraction)));
            meta = meta.child(progress_track.apply(gpui::div().child(fill)));
        }
        None => {
            meta = meta.child(size_style.apply(gpui::div().child(human_size(size_bytes))));
        }
    }
    card = card.child(meta);

    let remove = remove_style.apply(
        gpui::div()
            .id(("attachment-remove", next_auto_id()))
            .on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| on_remove(cx)),
    );
    card.child(remove.child(remove_icon)).into_any_element()
}

/// Props for [`attachment_dropzone`].
pub struct AttachmentDropzoneProps {
    pub children: Vec<AnyElement>,
    pub style: Css,
}

/// Render a drop target surface. Drop and file-dialog behavior belong to the
/// host platform and can be attached by the caller's surrounding element.
pub fn attachment_dropzone(props: AttachmentDropzoneProps) -> AnyElement {
    props
        .style
        .apply(gpui::div().children(props.children))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::human_size;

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
}
