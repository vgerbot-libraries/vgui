//! Controlled toast viewport behavior: portal layering and dismissal routing.

use std::rc::Rc;

use gpui::{AnyElement, App, IntoElement, ParentElement};
use vgui::{portal, Css};

use super::button::{button, ButtonProps, ButtonStyles};

/// One toast row supplied to the headless viewport.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastEntry {
    pub id: u64,
    pub title: String,
    pub description: Option<String>,
    pub destructive: bool,
}

/// Dismiss callback receiving the toast id.
pub type DismissToast = Rc<dyn Fn(u64, &mut App)>;
/// Stateless style factory used for each toast row.
pub type ToastCss = Rc<dyn Fn() -> Css>;
/// Severity-dependent style factory.
pub type ToastVariantCss = Rc<dyn Fn(bool) -> Css>;

fn empty_css() -> Css {
    Css::new(|_| {})
}

/// Visual slots for the viewport and each toast row.
pub struct ToastStyles {
    /// Outer portal container (positioning, stacking, width).
    pub viewport: Css,
    /// Card surface for `destructive`.
    pub card: ToastVariantCss,
    /// Header row containing title and close button.
    pub header: ToastCss,
    /// Title content for `destructive`.
    pub title: ToastVariantCss,
    /// Close button.
    pub close: ToastCss,
    /// Optional description text.
    pub description: ToastCss,
    /// Close icon content, called once per toast.
    pub close_icon: Rc<dyn Fn() -> AnyElement>,
}

impl Default for ToastStyles {
    fn default() -> Self {
        Self {
            viewport: empty_css(),
            card: Rc::new(|_| empty_css()),
            header: Rc::new(empty_css),
            title: Rc::new(|_| empty_css()),
            close: Rc::new(empty_css),
            description: Rc::new(empty_css),
            close_icon: Rc::new(|| gpui::Empty.into_any_element()),
        }
    }
}

/// Props for [`toast_viewport`].
pub struct ToastViewportProps {
    pub toasts: Vec<ToastEntry>,
    pub on_dismiss: DismissToast,
    pub styles: ToastStyles,
}

/// Render the active toasts in a deferred portal layer.
pub fn toast_viewport(props: ToastViewportProps) -> AnyElement {
    let ToastViewportProps {
        toasts,
        on_dismiss,
        styles,
    } = props;
    let ToastStyles {
        viewport,
        card,
        header,
        title,
        close,
        description,
        close_icon,
    } = styles;

    let mut stack = gpui::div();
    for toast in toasts {
        let on_dismiss = on_dismiss.clone();
        let id = toast.id;

        let title_element = title(toast.destructive).apply(gpui::div().child(toast.title));
        let dismiss = button(ButtonProps {
            disabled: false,
            accessibility_label: None,
            selected: false,
            styles: ButtonStyles {
                base: close(),
                ..ButtonStyles::default()
            },
            on_click: Some(Box::new(move |cx| on_dismiss(id, cx))),
            children: vec![close_icon()],
        });
        let header_element = header().apply(gpui::div().child(title_element).child(dismiss));

        let mut card_element = gpui::div().child(header_element);
        if let Some(text) = toast.description {
            card_element = card_element.child(description().apply(gpui::div().child(text)));
        }
        stack = stack.child(card(toast.destructive).apply(card_element));
    }

    portal(viewport.apply(stack), 200)
}
