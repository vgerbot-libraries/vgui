//! Semantic term/detail lists.

use std::rc::Rc;

use gpui::{
    accesskit::Role, AnyElement, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement,
};
use vgui::{next_auto_id, Css};

/// One `(term, detail)` row in a description list.
pub type DescriptionItem = (String, AnyElement);

/// Factory for the style of one repeated description-list part.
pub type DescriptionPartCss = Rc<dyn Fn() -> Css>;

/// Visual slots for a description list and its repeated rows.
pub struct DescriptionListStyles {
    pub container: Css,
    pub title: Css,
    pub row: DescriptionPartCss,
    pub term: DescriptionPartCss,
    pub detail: DescriptionPartCss,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for DescriptionListStyles {
    fn default() -> Self {
        Self {
            container: empty_css(),
            title: empty_css(),
            row: Rc::new(empty_css),
            term: Rc::new(empty_css),
            detail: Rc::new(empty_css),
        }
    }
}

/// Props for [`description_list`].
pub struct DescriptionListProps {
    pub title: Option<String>,
    pub items: Vec<DescriptionItem>,
    pub styles: DescriptionListStyles,
}

/// Render a title and term/detail rows with description-list semantics.
pub fn description_list(props: DescriptionListProps) -> AnyElement {
    let DescriptionListProps {
        title,
        items,
        styles,
    } = props;
    let DescriptionListStyles {
        container,
        title: title_style,
        row,
        term,
        detail: detail_style,
    } = styles;

    let title = if let Some(title) = title {
        title_style.apply(gpui::div().child(title))
    } else {
        gpui::div()
    };

    let rows = vgui::for_each(items, move |(term_text, detail_element), _| {
        let term_el = term().apply(
            gpui::div()
                .id(("description-term", next_auto_id()))
                .role(Role::Term)
                .child(term_text),
        );
        let detail_el = detail_style().apply(
            gpui::div()
                .id(("description-detail", next_auto_id()))
                .role(Role::Definition)
                .child(detail_element),
        );
        row().apply(gpui::div().child(term_el).child(detail_el))
    });

    container
        .apply(
            gpui::div()
                .id(("description-list", next_auto_id()))
                .role(Role::DescriptionList)
                .child(title)
                .child(rows),
        )
        .into_any_element()
}
