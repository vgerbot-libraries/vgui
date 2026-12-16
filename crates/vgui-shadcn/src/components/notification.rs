use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::toast::{
    toast_viewport as base_toast_viewport, ToastEntry, ToastStyles, ToastViewportProps,
};
use vgui_base::state_style::chain;

/// Visual severity of a [`Toast`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastVariant {
    Default,
    Destructive,
}

/// One transient notification. The owning view keeps the live list (typically
/// in a signal) and removes an entry in `on_dismiss` when its close button is
/// clicked.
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
}

fn toast_card_style(variant: ToastVariant) -> vgui::Css {
    if variant == ToastVariant::Destructive {
        css! {
            background: var(--card);
            color: var(--destructive);
            border-width: 1px;
            border-style: solid;
            border-color: var(--destructive);
            border-radius: var(--radius);
            padding: 12px;
            display: flex;
            flex-direction: column;
            gap: 6px;
            min-width: 0px;
        }
    } else {
        css! {
            background: var(--popover);
            color: var(--popover-foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
            padding: 12px;
            display: flex;
            flex-direction: column;
            gap: 6px;
            min-width: 0px;
        }
    }
}

/// Portal-layer viewport that renders the active toasts above the rest of the
/// UI (top-end stack). Mount once near the app root; drive `toasts` reactively
/// and remove a toast in `on_dismiss`.
#[vgui_component]
pub fn toast_viewport(
    toasts: Vec<Toast>,
    on_dismiss: Box<dyn Fn(u64, &mut gpui::App) + 'static>,
) -> impl gpui::IntoElement {
    base_toast_viewport(ToastViewportProps {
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
        styles: ToastStyles {
            viewport: css! {
                position: absolute;
                top: 16px;
                right: 16px;
                display: flex;
                flex-direction: column;
                gap: 8px;
                width: 320px;
            },
            card: Rc::new(|destructive| {
                toast_card_style(if destructive {
                    ToastVariant::Destructive
                } else {
                    ToastVariant::Default
                })
            }),
            header: Rc::new(|| {
                css! {
                    display: flex;
                    flex-direction: row;
                    justify-content: space-between;
                    align-items: center;
                    gap: 8px;
                }
            }),
            title: Rc::new(|destructive| {
                let color = if destructive {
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
            close_icon: Rc::new(|| crate::icons::X.into_any_element()),
        },
    })
}
