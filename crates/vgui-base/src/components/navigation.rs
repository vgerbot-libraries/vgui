//! Structural tabs, collapsible regions, and sidebar navigation.

use gpui::{
    div, AnyElement, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled,
};
use vgui::{click, next_auto_id, show, Css};

use super::button::ButtonClickHandler;

/// Props for a tab column.
pub struct TabsProps {
    pub children: Vec<AnyElement>,
    pub style: Css,
}

/// Render the tab column.
pub fn tabs(props: TabsProps) -> AnyElement {
    props
        .style
        .apply(gpui::div().flex().flex_col().children(props.children))
        .into_any_element()
}

/// Props for a tab list.
pub struct TabsListProps {
    pub children: Vec<AnyElement>,
    pub style: Css,
}

/// Render a tab list row with horizontal tab-list semantics.
pub fn tabs_list(props: TabsListProps) -> AnyElement {
    props
        .style
        .apply(
            div()
                .id(("vgui-base-tab-list", next_auto_id()))
                .role(Role::TabList)
                .aria_orientation(gpui::accesskit::Orientation::Horizontal)
                .flex()
                .flex_row()
                .children(props.children),
        )
        .into_any_element()
}

/// Props for one controlled tab trigger.
pub struct TabsTriggerProps {
    pub active: bool,
    pub active_style: Css,
    pub inactive_style: Css,
    pub on_click: Option<ButtonClickHandler>,
    pub children: Vec<AnyElement>,
}

/// Render a controlled tab trigger with selection semantics and activation.
pub fn tabs_trigger(props: TabsTriggerProps) -> AnyElement {
    selection_button(
        Role::Tab,
        props.active,
        props.active_style,
        props.inactive_style,
        None,
        props.on_click,
        props.children,
    )
}

/// Props for a collapsible container.
pub struct CollapsibleProps {
    /// When false, the root children are omitted and the region is collapsed.
    pub open: bool,
    pub children: Vec<AnyElement>,
    pub style: Css,
}

pub fn collapsible(props: CollapsibleProps) -> AnyElement {
    let CollapsibleProps {
        open,
        children,
        style,
    } = props;
    let mut root = style.apply(
        div()
            .id(("vgui-base-collapsible", next_auto_id()))
            .role(Role::Details)
            .aria_expanded(open)
            .flex()
            .flex_col(),
    );
    if open {
        root = root.children(children);
    }
    root.into_any_element()
}

/// Props for collapsible content.
pub struct CollapsibleContentProps {
    pub open: bool,
    pub children: Vec<AnyElement>,
    pub style: Css,
}

/// Render content only while `open`.
pub fn collapsible_content(props: CollapsibleContentProps) -> AnyElement {
    let CollapsibleContentProps {
        open,
        children,
        style,
    } = props;
    show(
        open,
        style.apply(gpui::div().flex().flex_col().children(children)),
        gpui::Empty,
    )
    .into_any_element()
}

/// Props for a sidebar surface.
pub struct SidebarProps {
    pub children: Vec<AnyElement>,
    pub style: Css,
}

/// Render a navigation landmark.
pub fn sidebar(props: SidebarProps) -> AnyElement {
    props
        .style
        .apply(
            div()
                .id(("vgui-base-sidebar", next_auto_id()))
                .role(Role::Navigation)
                .flex()
                .flex_col()
                .children(props.children),
        )
        .into_any_element()
}

/// Props for a sidebar navigation button.
pub struct SidebarItemProps {
    pub label: String,
    pub icon: String,
    pub active: bool,
    pub active_style: Css,
    pub inactive_style: Css,
    pub hover_style: Css,
    pub inner_style: Css,
    pub on_click: Option<ButtonClickHandler>,
}

/// Render a sidebar navigation item with its icon, label and selection state.
pub fn sidebar_item(props: SidebarItemProps) -> AnyElement {
    let inner = props.inner_style.apply(
        div()
            .flex()
            .flex_row()
            .items_center()
            .child(props.icon)
            .child(props.label),
    );
    selection_button(
        Role::Button,
        props.active,
        props.active_style,
        props.inactive_style,
        Some(props.hover_style),
        props.on_click,
        vec![inner.into_any_element()],
    )
}

fn selection_button(
    role: Role,
    selected: bool,
    selected_style: Css,
    unselected_style: Css,
    hover_style: Option<Css>,
    on_click: Option<ButtonClickHandler>,
    children: Vec<AnyElement>,
) -> AnyElement {
    let mut element = div()
        .id(("vgui-base-selection-button", next_auto_id()))
        .role(role)
        .tab_index(0)
        .aria_selected(selected)
        .children(children);
    element = if selected {
        selected_style.apply(element)
    } else {
        unselected_style.apply(element)
    };
    if let Some(hover_style) = hover_style {
        element = element.hover(move |style| hover_style.refine(style));
    }
    if let Some(on_click) = on_click {
        element = element.on_click(click(move |cx| on_click(cx)));
    }
    element.into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{ClickEvent, MouseButton};

    use super::*;
    use crate::test_support::run_headless;

    fn empty_css() -> Css {
        Css::new(|_| {})
    }

    #[test]
    fn closed_collapsible_omits_children_until_opened() {
        let open = Rc::new(Cell::new(false));
        let clicked = Rc::new(Cell::new(0));
        let render_open = open.clone();
        let render_clicked = clicked.clone();
        run_headless(
            move || {
                let clicked = render_clicked.clone();
                let probe = div()
                    .id(("collapsible-probe", 0u64))
                    .w(gpui::px(120.))
                    .h(gpui::px(30.))
                    .on_click(move |_: &ClickEvent, _, _| clicked.set(clicked.get() + 1))
                    .into_any_element();
                collapsible(CollapsibleProps {
                    open: render_open.get(),
                    children: vec![probe],
                    style: empty_css(),
                })
            },
            |win| {
                win.draw();
                win.click(10., 10.);
                assert_eq!(clicked.get(), 0);

                open.set(true);
                win.draw();
                win.mouse_down_button(10., 10., MouseButton::Left, 1);
                win.mouse_up_button(10., 10., MouseButton::Left, 1);
                assert_eq!(clicked.get(), 1);
            },
        );
    }
}
