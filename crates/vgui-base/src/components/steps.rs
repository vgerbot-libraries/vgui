//! Guided-flow steps (not the numeric stepper).

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::{next_auto_id, Css};

/// Visual and accessibility state of one step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepStatus {
    #[default]
    Pending,
    Active,
    Complete,
    Error,
    Disabled,
}

impl StepStatus {
    pub fn is_disabled(self) -> bool {
        self == Self::Disabled
    }
}

/// One step in a guided flow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepItem {
    pub title: String,
    pub description: Option<String>,
    pub status: StepStatus,
}

impl StepItem {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: None,
            status: StepStatus::Pending,
        }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn status(mut self, status: StepStatus) -> Self {
        self.status = status;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        if disabled {
            self.status = StepStatus::Disabled;
        }
        self
    }
}

/// Step arrangement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepsOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Controlled step state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepperState {
    pub current: Option<usize>,
    pub orientation: StepsOrientation,
    pub selectable: bool,
}

impl Default for StepperState {
    fn default() -> Self {
        Self {
            current: Some(0),
            orientation: StepsOrientation::Horizontal,
            selectable: true,
        }
    }
}

impl StepperState {
    pub fn new(current: usize) -> Self {
        Self {
            current: Some(current),
            ..Self::default()
        }
    }
    pub fn orientation(mut self, orientation: StepsOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }
}

/// Presentation slots for [`steps`].
#[derive(Clone)]
pub struct StepsStyles {
    pub root: Css,
    pub list: Css,
    pub step: Css,
    pub active_step: Css,
    pub complete_step: Css,
    pub error_step: Css,
    pub disabled_step: Css,
    pub indicator: Css,
    pub title: Css,
    pub description: Css,
    pub connector: Css,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for StepsStyles {
    fn default() -> Self {
        Self {
            root: empty_css(),
            list: empty_css(),
            step: empty_css(),
            active_step: empty_css(),
            complete_step: empty_css(),
            error_step: empty_css(),
            disabled_step: empty_css(),
            indicator: empty_css(),
            title: empty_css(),
            description: empty_css(),
            connector: empty_css(),
        }
    }
}

/// Renders the indicator for a step.
pub type StepIndicatorRenderer = std::rc::Rc<dyn Fn(usize, &StepItem, bool) -> AnyElement>;

/// Props for [`steps`].
pub struct StepsProps {
    pub items: Vec<StepItem>,
    pub state: StepperState,
    pub styles: StepsStyles,
    pub indicator: StepIndicatorRenderer,
    pub on_select: Option<std::rc::Rc<dyn Fn(usize, &mut App)>>,
}

fn default_indicator(index: usize, item: &StepItem, current: bool) -> AnyElement {
    let _ = (item, current);
    gpui::div()
        .child((index + 1).to_string())
        .into_any_element()
}

/// Select an enabled step, returning false when the transition is not allowed.
pub fn can_select_step(items: &[StepItem], state: &StepperState, index: usize) -> bool {
    state.selectable
        && items
            .get(index)
            .is_some_and(|item| !item.status.is_disabled())
}

/// Render a controlled horizontal or vertical step list.
pub fn steps(props: StepsProps) -> AnyElement {
    let StepsProps {
        items,
        state,
        styles,
        indicator,
        on_select,
    } = props;
    let horizontal = state.orientation == StepsOrientation::Horizontal;
    let mut list = gpui::div().flex();
    list = if horizontal {
        list.flex_row().items_start()
    } else {
        list.flex_col()
    };
    list = styles.list.apply(list);

    for (index, item) in items.iter().enumerate() {
        let current = state.current == Some(index) || item.status == StepStatus::Active;
        let disabled = item.status.is_disabled();
        let selectable = can_select_step(&items, &state, index) && on_select.is_some();
        let mut step = gpui::div()
            .id(("vgui-step", next_auto_id()))
            .role(Role::Button)
            .aria_label(item.title.clone())
            .aria_selected(current);
        if selectable {
            step = step.tab_index(0);
        } else {
            step = step.tab_stop(false);
        }
        let _ = disabled;
        step = styles.step.clone().apply(step);
        if current {
            step = styles.active_step.clone().apply(step);
        }
        match item.status {
            StepStatus::Complete => step = styles.complete_step.clone().apply(step),
            StepStatus::Error => step = styles.error_step.clone().apply(step),
            StepStatus::Disabled => step = styles.disabled_step.clone().apply(step),
            StepStatus::Pending | StepStatus::Active => {}
        }

        let mut body = gpui::div().flex().flex_row().items_center().gap_2();
        body = body.child(
            styles
                .indicator
                .clone()
                .apply(gpui::div().child(indicator(index, item, current))),
        );
        let mut text = gpui::div().flex().flex_col();
        text = text.child(
            styles
                .title
                .clone()
                .apply(gpui::div().child(item.title.clone())),
        );
        if let Some(description) = &item.description {
            text = text.child(
                styles
                    .description
                    .clone()
                    .apply(gpui::div().child(description.clone())),
            );
        }
        step = step.child(body.child(text));

        if let Some(on_select) = &on_select {
            if selectable {
                let select = on_select.clone();
                let items_for_key = items.clone();
                let state_for_key = state.clone();
                let select_click = select.clone();
                step = step.on_click(move |_, _, cx| {
                    select_click(index, cx);
                });
                step = step.on_key_down(move |event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space" | " ")
                        && can_select_step(&items_for_key, &state_for_key, index)
                    {
                        select(index, cx);
                        cx.stop_propagation();
                    }
                });
            }
        }

        list = list.child(step);
        if index + 1 < items.len() {
            let connector = styles.connector.clone().apply(gpui::div());
            list = list.child(connector);
        }
    }

    styles.root.apply(list).into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn selection_respects_disabled_and_non_selectable_state() {
        let items = vec![
            StepItem::new("One"),
            StepItem::new("Two").status(StepStatus::Disabled),
        ];
        let state = StepperState::default();
        assert!(can_select_step(&items, &state, 0));
        assert!(!can_select_step(&items, &state, 1));
        assert!(!can_select_step(&items, &state, 9));
        let readonly = state.selectable(false);
        assert!(!can_select_step(&items, &readonly, 0));
    }
}
