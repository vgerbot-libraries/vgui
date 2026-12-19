//! Composable conversation markers, separators, and loading rows.

use gpui::{
    div, px, AnyElement, ElementId, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled,
};

/// Visual treatment of a marker row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkerVariant {
    /// No divider.
    #[default]
    Plain,
    /// Horizontal lines around the content.
    Separator,
    /// A bottom rule below the content.
    Border,
}

/// Loading presentation used by a marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkerLoadingStyle {
    /// Add a spinner before the content unless an icon is present.
    #[default]
    Spinner,
    /// Apply a shimmer treatment to the content slot.
    Shimmer,
}

/// Horizontal alignment of marker content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkerAlignment {
    /// Leading edge.
    #[default]
    Start,
    /// Centered between separator lines.
    Center,
    /// Trailing edge.
    End,
}

/// Headless style slots for a marker.
#[derive(Clone)]
pub struct MarkerStyles {
    pub row: vgui::Css,
    pub icon: vgui::Css,
    pub content: vgui::Css,
    pub separator: vgui::Css,
    pub border: vgui::Css,
}

impl Default for MarkerStyles {
    fn default() -> Self {
        Self {
            row: vgui::Css::new(|_| {}),
            icon: vgui::Css::new(|_| {}),
            content: vgui::Css::new(|_| {}),
            separator: vgui::Css::new(|_| {}),
            border: vgui::Css::new(|_| {}),
        }
    }
}

/// A configured marker icon slot.
#[derive(gpui::IntoElement)]
pub struct MarkerIcon {
    content: Option<AnyElement>,
    style: vgui::Css,
}

impl MarkerIcon {
    pub fn new() -> Self {
        Self {
            content: None,
            style: vgui::Css::new(|_| {}),
        }
    }

    pub fn style(mut self, style: vgui::Css) -> Self {
        self.style = style;
        self
    }
}

impl Default for MarkerIcon {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for MarkerIcon {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content = Some(div().children(elements).into_any_element());
    }
}

impl gpui::RenderOnce for MarkerIcon {
    fn render(self, _window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        self.style.apply(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .children(self.content),
        )
    }
}

/// A configured marker content slot.
#[derive(gpui::IntoElement)]
pub struct MarkerContent {
    children: Vec<AnyElement>,
    style: vgui::Css,
}

impl MarkerContent {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            style: vgui::Css::new(|_| {}),
        }
    }

    pub fn style(mut self, style: vgui::Css) -> Self {
        self.style = style;
        self
    }
}

impl Default for MarkerContent {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for MarkerContent {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl gpui::RenderOnce for MarkerContent {
    fn render(self, _window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        self.style.apply(div().min_w_0().children(self.children))
    }
}

/// Composable marker row.
#[derive(gpui::IntoElement)]
pub struct Marker {
    id: Option<ElementId>,
    variant: MarkerVariant,
    alignment: Option<MarkerAlignment>,
    loading: bool,
    loading_style: MarkerLoadingStyle,
    role: Option<Role>,
    accessibility_label: Option<SharedString>,
    icon: Option<MarkerIcon>,
    content: Option<MarkerContent>,
    trailing: Vec<AnyElement>,
    styles: MarkerStyles,
    loading_icon: Option<AnyElement>,
    loading_content: Option<AnyElement>,
}

impl Marker {
    /// Create a plain marker.
    pub fn new() -> Self {
        Self {
            id: None,
            variant: MarkerVariant::Plain,
            alignment: None,
            loading: false,
            loading_style: MarkerLoadingStyle::default(),
            role: None,
            accessibility_label: None,
            icon: None,
            content: None,
            trailing: Vec::new(),
            styles: MarkerStyles::default(),
            loading_icon: None,
            loading_content: None,
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn variant(mut self, variant: MarkerVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn alignment(mut self, alignment: MarkerAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn loading_style(mut self, style: MarkerLoadingStyle) -> Self {
        self.loading_style = style;
        self
    }

    /// Set the icon slot.
    pub fn icon(mut self, icon: MarkerIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Set the content slot.
    pub fn content(mut self, content: MarkerContent) -> Self {
        self.content = Some(content);
        self
    }

    /// Replace styles, normally supplied by the shadcn layer.
    pub fn styles(mut self, styles: MarkerStyles) -> Self {
        self.styles = styles;
        self
    }

    /// Supply the style-layer spinner used for loading markers.
    pub fn loading_icon(mut self, icon: impl IntoElement) -> Self {
        self.loading_icon = Some(icon.into_any_element());
        self
    }

    /// Supply the style-layer shimmer surface for loading content.
    pub fn loading_content(mut self, content: impl IntoElement) -> Self {
        self.loading_content = Some(content.into_any_element());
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
        self.trailing.extend(elements);
    }
}

impl gpui::RenderOnce for Marker {
    fn render(self, _window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        let alignment = self.alignment.unwrap_or(match self.variant {
            MarkerVariant::Separator => MarkerAlignment::Center,
            MarkerVariant::Plain | MarkerVariant::Border => MarkerAlignment::Start,
        });

        let mut row = div()
            .w_full()
            .min_h(px(20.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0));
        row = match alignment {
            MarkerAlignment::Start => row.justify_start(),
            MarkerAlignment::Center => row.justify_center(),
            MarkerAlignment::End => row.justify_end(),
        };
        if self.variant == MarkerVariant::Border {
            row = row.border_b_1();
            row = self.styles.border.clone().apply(row);
        }

        let leading_line = self.variant == MarkerVariant::Separator
            && matches!(alignment, MarkerAlignment::Center | MarkerAlignment::End);
        let trailing_line = self.variant == MarkerVariant::Separator
            && matches!(alignment, MarkerAlignment::Center | MarkerAlignment::Start);

        if leading_line {
            row = row.child(separator_line(&self.styles));
        }

        if let Some(icon) = self.icon {
            row = row.child(icon.style(self.styles.icon.clone()));
        } else if self.loading && self.loading_style == MarkerLoadingStyle::Spinner {
            if let Some(spinner) = self.loading_icon {
                row = row.child(
                    self.styles
                        .icon
                        .clone()
                        .apply(div().flex_none().child(spinner)),
                );
            }
        }

        if let Some(content) = self.content {
            if self.loading
                && self.loading_style == MarkerLoadingStyle::Shimmer
                && self.loading_content.is_some()
            {
                row = row.child(
                    self.styles.content.clone().apply(
                        div().child(
                            self.loading_content
                                .unwrap_or_else(|| div().into_any_element()),
                        ),
                    ),
                );
            } else {
                row = row.child(content.style(self.styles.content.clone()));
            }
        }
        row = row.children(self.trailing);

        if trailing_line {
            row = row.child(separator_line(&self.styles));
        }

        if let Some(id) = self.id {
            let mut row = self.styles.row.clone().apply(row).id(id);
            if let Some(role) = self.role {
                row = row.role(role);
            }
            if let Some(label) = self.accessibility_label {
                row = row.aria_label(label);
            }
            row.into_any_element()
        } else {
            self.styles.row.apply(row).into_any_element()
        }
    }
}

fn separator_line(styles: &MarkerStyles) -> gpui::Div {
    styles.separator.clone().apply(
        div()
            .flex_1()
            .min_w_0()
            .h(px(1.0))
            .bg(gpui::hsla(0.0, 0.0, 0.8, 1.0)),
    )
}

/// Render a marker with explicit props.
pub fn marker(props: Marker) -> AnyElement {
    props.into_any_element()
}

/// Icon slot with an explicit style.
pub fn marker_icon(content: impl IntoElement, style: vgui::Css) -> MarkerIcon {
    let mut icon = MarkerIcon::new().style(style);
    icon = icon.child(content);
    icon
}

/// Content slot with an explicit style.
pub fn marker_content(content: impl IntoElement, style: vgui::Css) -> MarkerContent {
    let mut slot = MarkerContent::new().style(style);
    slot = slot.child(content);
    slot
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separator_defaults_to_center_but_explicit_alignment_wins() {
        let marker = Marker::new().variant(MarkerVariant::Separator);
        assert_eq!(marker.alignment, None);
        let resolved = marker.alignment.unwrap_or(MarkerAlignment::Center);
        assert_eq!(resolved, MarkerAlignment::Center);
        let marker = marker.alignment(MarkerAlignment::End);
        assert_eq!(marker.alignment, Some(MarkerAlignment::End));
    }
}
