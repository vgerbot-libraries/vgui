//! Structural content for empty states, page headers and statistic values.
//!
//! Text and action containers own element hierarchy only. All typography,
//! colors, spacing and layout values arrive through style slots.

use gpui::{AnyElement, IntoElement, ParentElement, Styled};
use vgui::{for_each, Css};

fn empty_css() -> Css {
    Css::new(|_| {})
}

/// Style slots for [`empty_state`].
pub struct EmptyStateStyles {
    pub root: Css,
    pub title: Css,
    pub description: Css,
}

impl Default for EmptyStateStyles {
    fn default() -> Self {
        Self {
            root: empty_css(),
            title: empty_css(),
            description: empty_css(),
        }
    }
}

/// Props for [`empty_state`].
pub struct EmptyStateProps {
    pub title: String,
    pub description: String,
    pub styles: EmptyStateStyles,
}

/// Render an empty-state title and description.
pub fn empty_state(props: EmptyStateProps) -> AnyElement {
    let EmptyStateProps {
        title,
        description,
        styles,
    } = props;
    let title = styles.title.apply(gpui::div().child(title));
    let description = styles.description.apply(gpui::div().child(description));
    styles
        .root
        .apply(gpui::div().child(title).child(description))
        .into_any_element()
}

/// Props for a composable empty-state region.
pub struct EmptyPartProps {
    pub style: Css,
    pub children: Vec<AnyElement>,
}

/// Render a styled flex-column empty-state part.
pub fn empty_part(props: EmptyPartProps) -> AnyElement {
    props
        .style
        .apply(gpui::div().flex().flex_col().children(props.children))
        .into_any_element()
}

/// Style slots for [`page_header`].
pub struct PageHeaderStyles {
    pub root: Css,
    pub text: Css,
    pub title: Css,
    pub description: Css,
    pub actions: Css,
}

impl Default for PageHeaderStyles {
    fn default() -> Self {
        Self {
            root: empty_css(),
            text: empty_css(),
            title: empty_css(),
            description: empty_css(),
            actions: empty_css(),
        }
    }
}

/// Props for [`page_header`].
pub struct PageHeaderProps {
    pub title: String,
    pub description: String,
    pub children: Vec<AnyElement>,
    pub styles: PageHeaderStyles,
}

/// Render a page-heading text column and its action region.
pub fn page_header(props: PageHeaderProps) -> AnyElement {
    let PageHeaderProps {
        title,
        description,
        children,
        styles,
    } = props;

    let title = styles.title.apply(gpui::div().child(title));
    let description = styles.description.apply(gpui::div().child(description));
    let text = styles
        .text
        .apply(gpui::div().child(title).child(description));
    let actions = styles
        .actions
        .apply(gpui::div().child(for_each(children, |child, _| child)));

    styles
        .root
        .apply(gpui::div().child(text).child(actions))
        .into_any_element()
}

/// Props for [`stat_value`].
pub struct StatValueProps {
    pub value: String,
    pub style: Css,
}

/// Render the prominent value in a statistic summary.
pub fn stat_value(props: StatValueProps) -> AnyElement {
    props
        .style
        .apply(gpui::div().child(props.value))
        .into_any_element()
}
