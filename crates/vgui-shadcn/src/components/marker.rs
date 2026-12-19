//! shadcn-styled conversation markers.

use gpui::{AnyElement, IntoElement, ParentElement};
use vgui::css;
use vgui_base::components::marker::{
    marker as base_marker, Marker as BaseMarker, MarkerAlignment, MarkerContent, MarkerIcon,
    MarkerLoadingStyle, MarkerStyles, MarkerVariant,
};

fn styles() -> MarkerStyles {
    MarkerStyles {
        row: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            gap: 8px;
            width: 100%;
            min-height: 20px;
            font-size: 12px;
            color: var(--muted-foreground);
        },
        icon: css! {
            display: flex;
            flex: none;
            align-items: center;
            justify-content: center;
            width: 16px;
            height: 16px;
            color: var(--muted-foreground);
        },
        content: css! {
            min-width: 0px;
        },
        separator: css! {
            flex: 1;
            min-width: 0px;
            height: 1px;
            background: var(--border);
        },
        border: css! {
            padding-bottom: 8px;
            border-bottom-width: 1px;
        },
    }
}

/// Styled marker with shadcn tokens and loading effects.
#[derive(gpui::IntoElement)]
pub struct Marker {
    inner: BaseMarker,
}

impl Marker {
    pub fn new() -> Self {
        Self {
            inner: BaseMarker::new()
                .styles(styles())
                .loading_icon(super::spinner::spinner(14.0, 1000)),
        }
    }

    pub fn variant(mut self, variant: MarkerVariant) -> Self {
        self.inner = self.inner.variant(variant);
        self
    }

    pub fn alignment(mut self, alignment: MarkerAlignment) -> Self {
        self.inner = self.inner.alignment(alignment);
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.inner = self.inner.loading(loading);
        self
    }

    pub fn loading_style(mut self, style: MarkerLoadingStyle) -> Self {
        if style == MarkerLoadingStyle::Shimmer {
            self.inner = self
                .inner
                .loading_content(super::shimmer::shimmer(120.0, 12.0, 1400));
        }
        self.inner = self.inner.loading_style(style);
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        let slot = MarkerIcon::new().style(styles().icon).child(icon);
        self.inner = self.inner.icon(slot);
        self
    }

    pub fn content(mut self, content: impl IntoElement) -> Self {
        let slot = MarkerContent::new().style(styles().content).child(content);
        self.inner = self.inner.content(slot);
        self
    }
}

impl Default for Marker {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for Marker {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.inner.extend(elements);
    }
}

impl gpui::RenderOnce for Marker {
    fn render(self, _window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        self.inner
    }
}

/// Render a styled marker.
pub fn marker(marker: Marker) -> AnyElement {
    marker.into_any_element()
}

/// A system/status marker with text.
pub fn marker_text(
    text: impl Into<gpui::SharedString>,
    variant: MarkerVariant,
    alignment: MarkerAlignment,
) -> AnyElement {
    Marker::new()
        .variant(variant)
        .alignment(alignment)
        .content(text.into())
        .into_any_element()
}

/// A loading marker with the selected effect.
pub fn marker_loading(text: impl Into<String>, style: MarkerLoadingStyle) -> AnyElement {
    Marker::new()
        .loading(true)
        .loading_style(style)
        .content(text.into())
        .into_any_element()
}

/// Styled icon slot.
pub fn marker_icon(content: impl IntoElement) -> MarkerIcon {
    MarkerIcon::new().style(styles().icon).child(content)
}

/// Styled content slot.
pub fn marker_content(content: impl IntoElement) -> MarkerContent {
    MarkerContent::new().style(styles().content).child(content)
}
