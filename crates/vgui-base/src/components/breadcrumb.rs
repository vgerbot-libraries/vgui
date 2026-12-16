//! Headless breadcrumb navigation.
//!
//! The last item is the current page, earlier items with callbacks are links,
//! and earlier items without callbacks are inert text. Separators and all
//! visual styling are supplied by the style layer.

use std::rc::Rc;

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled,
};
use vgui::{click, next_auto_id, Css};

/// Activates an earlier breadcrumb item.
pub type BreadcrumbClickHandler = Box<dyn Fn(&mut App) + 'static>;

/// One breadcrumb entry: `(label, optional click callback)`.
pub type BreadcrumbItem = (String, Option<BreadcrumbClickHandler>);

/// Creates a separator between entries.
pub type SeparatorRenderer = Rc<dyn Fn() -> AnyElement>;

/// Creates a presentation layer for a repeated breadcrumb part.
pub type StyleFactory = Rc<dyn Fn() -> Css>;

/// Props for the headless [`breadcrumb`].
pub struct BreadcrumbProps {
    pub items: Vec<BreadcrumbItem>,
    pub separator: SeparatorRenderer,
    pub nav: Css,
    pub list: Css,
    pub entry: StyleFactory,
    pub current: StyleFactory,
    pub link: StyleFactory,
    pub link_hover: StyleFactory,
}

/// Render breadcrumb navigation and its current/link/inert item states.
pub fn breadcrumb(props: BreadcrumbProps) -> AnyElement {
    let BreadcrumbProps {
        items,
        separator,
        nav,
        list,
        entry,
        current,
        link,
        link_hover,
    } = props;

    let last = items.len().saturating_sub(1);
    let mut entries = gpui::div().flex().flex_row().flex_wrap().items_center();
    entries = list.apply(entries);

    for (i, (label, on_click)) in items.into_iter().enumerate() {
        let is_current = i == last;
        let leading = if i > 0 {
            separator()
        } else {
            gpui::div().into_any_element()
        };

        let content = if is_current {
            current().apply(gpui::div().child(label)).into_any_element()
        } else if let Some(on_click) = on_click {
            let mut button = gpui::div()
                .id(("base-breadcrumb-link", next_auto_id()))
                .role(Role::Button)
                .tab_index(0)
                .child(label);
            button = link().apply(button);
            let hover = link_hover();
            button = button.hover(move |style| hover.refine(style));
            button = button.on_click(click(move |cx| on_click(cx)));
            button.into_any_element()
        } else {
            gpui::div().child(label).into_any_element()
        };

        let entry_element = entry()
            .apply(gpui::div().child(leading).child(content))
            .into_any_element();
        entries = entries.child(entry_element);
    }

    let mut navigation = gpui::div()
        .id(("base-breadcrumb-nav", next_auto_id()))
        .role(Role::Navigation)
        .child(entries);
    navigation = nav.apply(navigation);
    navigation.into_any_element()
}
