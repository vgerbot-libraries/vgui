//! Headless pagination: page-window calculation, navigation structure and
//! guarded previous/next reporting.
//!
//! Page numbers, ellipses and arrow controls carry no presentation of their
//! own. Colors, borders, sizes and hover treatments arrive through the props.

use std::rc::Rc;

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled,
};
use vgui::{click, next_auto_id, Css};

/// A page-window entry: `(label, target page)`. A `None` target is a
/// non-interactive ellipsis.
pub type PageEntry = (String, Option<usize>);

/// Reports a requested target page.
pub type PageChangeHandler = Box<dyn Fn(usize, &mut App) + 'static>;

/// Creates a presentation layer for a repeated pagination part.
pub type StyleFactory = Rc<dyn Fn() -> Css>;

/// Produces a page-button style for `active`.
pub type PageStyle = Rc<dyn Fn(bool) -> Css>;

/// Produces an arrow hover style for an arrow at its boundary.
pub type ArrowHoverStyle = Rc<dyn Fn(bool) -> Css>;

/// Build the collapsed page window.
pub fn page_window(page: usize, page_count: usize) -> Vec<PageEntry> {
    if page_count <= 7 {
        return (1..=page_count).map(|p| (p.to_string(), Some(p))).collect();
    }
    let mut entries = vec![("1".to_string(), Some(1usize))];
    let start = page.saturating_sub(1).max(2);
    let end = (page + 1).min(page_count - 1);
    if start > 2 {
        entries.push(("…".to_string(), None));
    }
    for p in start..=end {
        entries.push((p.to_string(), Some(p)));
    }
    if end < page_count - 1 {
        entries.push(("…".to_string(), None));
    }
    entries.push((page_count.to_string(), Some(page_count)));
    entries
}

/// Props for the headless [`pagination`].
pub struct PaginationProps {
    pub page: usize,
    pub page_count: usize,
    pub on_change: PageChangeHandler,
    pub previous_icon: AnyElement,
    pub next_icon: AnyElement,
    pub nav: Css,
    pub pages: Css,
    pub page_button: PageStyle,
    pub ellipsis: StyleFactory,
    pub arrow: StyleFactory,
    pub arrow_hover: ArrowHoverStyle,
}

/// Render pagination navigation.
///
/// Values below one are normalized to one. Previous and next report a target
/// only when movement in that direction is possible; numbered buttons always
/// report their target, including the active page.
pub fn pagination(props: PaginationProps) -> AnyElement {
    let PaginationProps {
        page,
        page_count,
        on_change,
        previous_icon,
        next_icon,
        nav,
        pages,
        page_button: page_style,
        ellipsis,
        arrow,
        arrow_hover,
    } = props;
    let current_page = page.max(1);
    let page_count = page_count.max(1);
    let entries = page_window(current_page, page_count);
    let on_change = Rc::new(on_change);
    let at_start = current_page <= 1;
    let at_end = current_page >= page_count;

    let mut page_entries = gpui::div().flex().flex_row().items_center();
    page_entries = pages.apply(page_entries);

    for (label, target) in entries {
        let entry = if let Some(target) = target {
            let active = target == current_page;
            let on_change = on_change.clone();
            let mut button = gpui::div()
                .id(("base-pagination-page", next_auto_id()))
                .role(Role::Button)
                .tab_index(0)
                .child(label);
            button = page_style(active).apply(button);
            button = button.on_click(click(move |cx| on_change(target, cx)));
            button.into_any_element()
        } else {
            ellipsis()
                .apply(gpui::div().child(label))
                .into_any_element()
        };
        page_entries = page_entries.child(entry);
    }

    let mut previous = gpui::div()
        .id(("base-pagination-previous", next_auto_id()))
        .role(Role::Button)
        .tab_index(0)
        .child(previous_icon);
    previous = arrow().apply(previous);
    let previous_hover = arrow_hover(at_start);
    previous = previous.hover(move |style| previous_hover.refine(style));
    previous = previous.on_click(click({
        let on_change = on_change.clone();
        move |cx| {
            if !at_start {
                on_change(current_page - 1, cx);
            }
        }
    }));

    let mut next = gpui::div()
        .id(("base-pagination-next", next_auto_id()))
        .role(Role::Button)
        .tab_index(0)
        .child(next_icon);
    next = arrow().apply(next);
    let next_hover = arrow_hover(at_end);
    next = next.hover(move |style| next_hover.refine(style));
    next = next.on_click(click(move |cx| {
        if !at_end {
            on_change(current_page + 1, cx);
        }
    }));

    let mut navigation = gpui::div()
        .id(("base-pagination-nav", next_auto_id()))
        .role(Role::Navigation)
        .child(previous)
        .child(page_entries)
        .child(next);
    navigation = nav.apply(navigation);
    navigation.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::page_window;

    fn targets(page: usize, count: usize) -> Vec<Option<usize>> {
        page_window(page, count)
            .into_iter()
            .map(|(_, t)| t)
            .collect()
    }

    #[test]
    fn small_counts_show_every_page_without_ellipsis() {
        assert_eq!(
            targets(1, 5),
            vec![Some(1), Some(2), Some(3), Some(4), Some(5)]
        );
        assert_eq!(targets(3, 7).iter().filter(|t| t.is_none()).count(), 0);
    }

    #[test]
    fn middle_page_collapses_both_sides() {
        // Page 5 of 20 -> 1 … 4 5 6 … 20
        assert_eq!(
            targets(5, 20),
            vec![Some(1), None, Some(4), Some(5), Some(6), None, Some(20)]
        );
    }

    #[test]
    fn first_page_has_no_leading_ellipsis() {
        assert_eq!(targets(1, 20), vec![Some(1), Some(2), None, Some(20)]);
    }

    #[test]
    fn last_page_has_no_trailing_ellipsis() {
        assert_eq!(targets(20, 20), vec![Some(1), None, Some(19), Some(20)]);
    }
}
