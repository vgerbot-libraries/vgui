//! Shadcn styles for guided-flow steps.

use std::rc::Rc;

use gpui::{px, AnyElement, IntoElement};
use vgui::prelude::*;
use vgui_base::components::steps::{
    steps as base_steps, StepItem, StepStatus, StepsProps, StepsStyles,
};

pub use vgui_base::components::steps::{can_select_step, StepperState, StepsOrientation};

fn indicator(index: usize, item: &StepItem, current: bool) -> AnyElement {
    let complete = item.status == StepStatus::Complete;
    let error = item.status == StepStatus::Error;
    let content = if complete {
        crate::components::icon::icon("check")
            .size_px(14.)
            .into_any_element()
    } else if error {
        gpui::div().child("!").into_any_element()
    } else {
        gpui::div()
            .child((index + 1).to_string())
            .into_any_element()
    };
    let _ = current;
    content
}

pub fn steps_styles() -> StepsStyles {
    StepsStyles {
        root: css! {
            display: flex;
            width: 100%;
            color: var(--foreground);
            font-size: 14px;
        },
        list: css! {
            display: flex;
            gap: 8px;
            width: 100%;
        },
        step: css! {
            display: flex;
            flex-direction: row;
            align-items: flex-start;
            gap: 8px;
            padding: 6px;
            border-radius: var(--radius);
            cursor: pointer;
        },
        active_step: css! {
            background: var(--accent);
            color: var(--accent-foreground);
        },
        complete_step: css! {
            color: var(--foreground);
        },
        error_step: css! {
            color: var(--destructive);
        },
        disabled_step: css! {
            color: var(--muted-foreground);
            cursor: not-allowed;
            opacity: 0.55;
        },
        indicator: css! {
            display: flex;
            align-items: center;
            justify-content: center;
            flex-shrink: 0;
            width: 24px;
            height: 24px;
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: 9999px;
            font-size: 12px;
        },
        title: css! {
            font-weight: 500;
            line-height: 20px;
        },
        description: css! {
            margin-top: 2px;
            color: var(--muted-foreground);
            font-size: 12px;
            line-height: 16px;
        },
        connector: css! {
            flex: 1;
            min-width: 16px;
            height: 1px;
            margin-top: 18px;
            background: var(--border);
        },
    }
}

/// Render controlled guided-flow steps with shadcn styling.
pub fn steps(
    items: Vec<StepItem>,
    state: StepperState,
    on_select: Option<Rc<dyn Fn(usize, &mut gpui::App)>>,
) -> AnyElement {
    base_steps(StepsProps {
        items,
        state,
        styles: steps_styles(),
        indicator: Rc::new(indicator),
        on_select,
    })
}

/// Vertical shorthand.
pub fn vertical_steps(
    items: Vec<StepItem>,
    current: usize,
    on_select: Option<Rc<dyn Fn(usize, &mut gpui::App)>>,
) -> AnyElement {
    steps(
        items,
        StepperState::new(current).orientation(StepsOrientation::Vertical),
        on_select,
    )
}

/// Fixed-size connector helper retained for callers composing custom layouts.
pub fn step_connector() -> AnyElement {
    gpui::div().w(px(16.)).h(px(1.)).into_any_element()
}
