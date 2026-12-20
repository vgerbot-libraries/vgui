//! Toast presentation and managed notifications.

use std::rc::Rc;

use gpui::IntoElement;
use vgui::prelude::*;
use vgui_base::components::toast::{
    managed_toast_viewport, toast_viewport as base_toast_viewport, DismissToast, ToastEntry,
    ToastItem, ToastManager,
};
use vgui_base::state_style::chain;

pub use vgui_base::components::toast::{
    ToastAction, ToastLiveRegion, ToastOptions, ToastPosition, ToastTone,
};

/// Called with the id of a dismissed notification.
pub type NotificationDismissHandler = Box<dyn Fn(u64, &mut gpui::App) + 'static>;

/// Visual severity of a [`Toast`].
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ToastVariant {
    #[default]
    Default,
    Success,
    Info,
    Warning,
    Destructive,
}

impl From<ToastVariant> for ToastTone {
    fn from(variant: ToastVariant) -> Self {
        match variant {
            ToastVariant::Default => Self::Default,
            ToastVariant::Success => Self::Success,
            ToastVariant::Info => Self::Info,
            ToastVariant::Warning => Self::Warning,
            ToastVariant::Destructive => Self::Error,
        }
    }
}

/// One transient notification for the controlled [`toast_viewport`].
#[derive(Clone)]
pub struct Toast {
    pub id: u64,
    pub title: String,
    pub description: Option<String>,
    pub variant: ToastVariant,
}

impl Toast {
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            description: None,
            variant: ToastVariant::Default,
        }
    }

    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn destructive(mut self) -> Self {
        self.variant = ToastVariant::Destructive;
        self
    }

    pub fn variant(mut self, variant: ToastVariant) -> Self {
        self.variant = variant;
        self
    }
}

fn toast_card_style(tone: ToastTone) -> vgui::Css {
    let border = match tone {
        ToastTone::Error => css! { border-color: var(--destructive); },
        ToastTone::Success => css! { border-color: var(--primary); },
        ToastTone::Warning => css! { border-color: var(--ring); },
        _ => css! { border-color: var(--border); },
    };
    chain([
        css! {
            display: flex;
            flex-direction: column;
            gap: 6px;
            padding: 12px;
            border-width: 1px;
            border-style: solid;
            border-radius: var(--radius);
            background: var(--popover);
            color: var(--popover-foreground);
            box-shadow: 0 8px 24px rgba(0, 0, 0, 0.16);
            width: 320px;
        },
        border,
    ])
}

fn toast_styles() -> vgui_base::components::toast::ToastStyles {
    vgui_base::components::toast::ToastStyles {
        viewport: css! {
            display: flex;
            flex-direction: column;
            gap: 8px;
            width: 320px;
        },
        card: Rc::new(toast_card_style),
        header: Rc::new(|| {
            css! {
                display: flex;
                flex-direction: row;
                justify-content: space-between;
                align-items: center;
                gap: 8px;
            }
        }),
        title: Rc::new(|tone| {
            let color = if tone == ToastTone::Error {
                css! { color: var(--destructive); }
            } else {
                css! { color: var(--popover-foreground); }
            };
            chain([css! { font-size: 14px; font-weight: 600; }, color])
        }),
        close: Rc::new(|| {
            css! {
                border-width: 0px;
                cursor: pointer;
                padding: 0px;
                line-height: 1;
                color: var(--muted-foreground);
            }
        }),
        description: Rc::new(|| {
            css! {
                font-size: 13px;
                color: var(--muted-foreground);
            }
        }),
        action: Rc::new(|| {
            css! {
                border-width: 0px;
                color: var(--primary);
                cursor: pointer;
                font-size: 12px;
                font-weight: 600;
                padding: 0px;
            }
        }),
        close_icon: Rc::new(|| crate::icons::X.into_any_element()),
    }
}

/// Portal-layer viewport for host-controlled toasts (top-right stack).
#[vgui_component]
pub fn toast_viewport(
    toasts: Vec<Toast>,
    on_dismiss: NotificationDismissHandler,
) -> impl gpui::IntoElement {
    base_toast_viewport(vgui_base::components::toast::ToastViewportProps {
        toasts: toasts
            .into_iter()
            .map(|toast| ToastEntry {
                id: toast.id,
                title: toast.title,
                description: toast.description,
                destructive: toast.variant == ToastVariant::Destructive,
            })
            .collect(),
        on_dismiss: Rc::new(on_dismiss),
        styles: toast_styles(),
    })
}

/// Props for [`toast_stack`].
pub struct ToastStackProps {
    pub toasts: Vec<ToastItem>,
    pub on_dismiss: DismissToast,
}

/// Render managed or custom toast items with actions and positions.
pub fn toast_stack(props: ToastStackProps) -> gpui::AnyElement {
    managed_toast_viewport(vgui_base::components::toast::ManagedToastViewportProps {
        toasts: props.toasts,
        on_dismiss: props.on_dismiss,
        styles: toast_styles(),
        region: ToastLiveRegion::default(),
    })
}

/// Shadcn-styled manager wrapper. Construct inside a render scope and call
/// this function each frame; timers are owned by the manager.
pub fn managed_toast_viewport_styled(manager: &ToastManager) -> gpui::AnyElement {
    manager.viewport(toast_styles())
}

/// Create a managed toast item with presentation defaults.
pub fn toast_item(id: u64, title: impl Into<String>) -> ToastItem {
    ToastItem::new(id, title)
}
