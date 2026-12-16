//! Headless static surfaces and text containers.
//!
//! These primitives own element structure, children and semantic roles only.
//! Every color, typography, spacing, radius and size is supplied through the
//! style layer's [`vgui::Css`] slots.

use gpui::{
    accesskit::{Orientation, Role},
    AnyElement, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    StyledImage,
};
use vgui::{next_auto_id, Css};

/// Props for a badge surface.
pub struct BadgeProps {
    pub style: Css,
    pub children: Vec<AnyElement>,
}

/// Render badge content without presentation defaults.
pub fn badge(props: BadgeProps) -> AnyElement {
    let BadgeProps { style, children } = props;
    style
        .apply(gpui::div().child(vgui::for_each(children, |child, _| child)))
        .into_any_element()
}

/// Props for a card surface.
pub struct CardProps {
    pub style: Css,
    pub children: Vec<AnyElement>,
}

/// Render a card container without presentation defaults.
pub fn card(props: CardProps) -> AnyElement {
    let CardProps { style, children } = props;
    style
        .apply(gpui::div().child(vgui::for_each(children, |child, _| child)))
        .into_any_element()
}

/// Props for a card header with a title and description.
pub struct CardHeaderProps {
    pub style: Css,
    pub title_style: Css,
    pub description_style: Css,
    pub title: String,
    pub description: String,
}

/// Render the card header's title/description structure.
pub fn card_header(props: CardHeaderProps) -> AnyElement {
    let CardHeaderProps {
        style,
        title_style,
        description_style,
        title,
        description,
    } = props;

    let title = title_style.apply(gpui::div().child(title));
    let description = description_style.apply(gpui::div().child(description));
    style
        .apply(gpui::div().child(title).child(description))
        .into_any_element()
}

/// Props for an alert surface.
pub struct AlertProps {
    pub style: Css,
    pub children: Vec<AnyElement>,
}

/// Render an alert with the alert accessibility role.
pub fn alert(props: AlertProps) -> AnyElement {
    let AlertProps { style, children } = props;
    style
        .apply(
            gpui::div()
                .id(("vgui-base-alert", next_auto_id()))
                .role(Role::Alert)
                .child(vgui::for_each(children, |child, _| child)),
        )
        .into_any_element()
}

/// Props for alert title and description text containers.
pub struct AlertTextProps {
    pub style: Css,
    pub children: Vec<AnyElement>,
}

/// Render an alert title.
pub fn alert_title(props: AlertTextProps) -> AnyElement {
    alert_text(props)
}

/// Render an alert description.
pub fn alert_description(props: AlertTextProps) -> AnyElement {
    alert_text(props)
}

fn alert_text(props: AlertTextProps) -> AnyElement {
    let AlertTextProps { style, children } = props;
    style
        .apply(gpui::div().child(vgui::for_each(children, |child, _| child)))
        .into_any_element()
}

/// Props for an avatar.
pub struct AvatarProps {
    pub style: Css,
    pub image_style: Css,
    pub image_src: Option<String>,
    pub initials: String,
}

/// Render an image avatar, falling back to initials after an image error.
pub fn avatar(props: AvatarProps) -> AnyElement {
    let AvatarProps {
        style,
        image_style,
        image_src,
        initials,
    } = props;
    let (failed_src, set_failed_src) = vgui::create_signal::<Option<String>>(None);
    let show_image = image_src
        .as_ref()
        .is_some_and(|src| failed_src.get().as_ref() != Some(src));
    let content = if show_image {
        let src = image_src.expect("show_image implies a source");
        let error_src = src.clone();
        let on_error = move |cx: &mut gpui::App| {
            set_failed_src.set(cx, Some(error_src.clone()));
        };
        image_style
            .apply(
                vgui::__img_with_events(src.clone(), |_| {}, on_error)
                    .object_fit(gpui::ObjectFit::Cover),
            )
            .into_any_element()
    } else {
        gpui::div().child(initials).into_any_element()
    };
    style.apply(gpui::div().child(content)).into_any_element()
}

/// Props for a keyboard key surface.
pub struct KbdProps {
    pub style: Css,
    pub children: Vec<AnyElement>,
}

/// Render keyboard key content with the keyboard accessibility role.
pub fn kbd(props: KbdProps) -> AnyElement {
    let KbdProps { style, children } = props;
    style
        .apply(
            gpui::div()
                .id(("vgui-base-kbd", next_auto_id()))
                .role(Role::Keyboard)
                .child(vgui::for_each(children, |child, _| child)),
        )
        .into_any_element()
}

/// Props for a skeleton placeholder.
pub struct SkeletonProps {
    pub style: Css,
}

/// Render a skeleton placeholder surface.
pub fn skeleton(props: SkeletonProps) -> AnyElement {
    props.style.apply(gpui::div()).into_any_element()
}

/// Props for a separator.
pub struct SeparatorProps {
    pub vertical: bool,
    pub vertical_style: Css,
    pub horizontal_style: Css,
}

/// Render a separator with orientation semantics and orientation-specific
/// style slots.
pub fn separator(props: SeparatorProps) -> AnyElement {
    let SeparatorProps {
        vertical,
        vertical_style,
        horizontal_style,
    } = props;
    let style = if vertical {
        vertical_style
    } else {
        horizontal_style
    };
    let orientation = if vertical {
        Orientation::Vertical
    } else {
        Orientation::Horizontal
    };

    style
        .apply(
            gpui::div()
                .id(("vgui-base-separator", next_auto_id()))
                .role(Role::Splitter)
                .aria_orientation(orientation),
        )
        .into_any_element()
}
