//! Settings / preferences panels.
//!
//! Rows have stable ids. Each row is rendered in its own child reactive scope,
//! so inserting, removing or filtering other rows cannot reuse a text input
//! entity belonging to a different setting.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::prelude::*;
use vgui::{click, input_cb, Store};
use vgui_base::components::setting::{
    SettingPanelActions, SettingSection, SettingsChangeHandler, SettingsController,
};

fn stable_id(value: &str) -> usize {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish() as usize
}

pub use vgui_base::components::setting::{
    SettingDefault, SettingPanel, SettingPanelParts, SettingRow, Settings,
};

/// Render a settings panel, returning the element and backing store.
pub fn settings_panel(panel: SettingPanel) -> (gpui::AnyElement, Store<Settings>) {
    let parts = panel.into_parts();
    let controller = SettingsController::new(parts.initial.clone());
    let element = render_panel(parts, &controller);
    (element, controller.store())
}

/// Render a panel using a caller-owned controller.
pub fn settings_panel_with_controller(
    panel: SettingPanel,
    controller: SettingsController,
) -> gpui::AnyElement {
    render_panel(panel.into_parts(), &controller)
}

fn render_panel(parts: SettingPanelParts, controller: &SettingsController) -> gpui::AnyElement {
    let SettingPanelParts {
        title,
        sections,
        initial,
        searchable,
        actions,
        on_change,
    } = parts;
    controller.set_on_change(on_change);
    let snapshot = controller.snapshot();
    let (query, set_query) = create_signal(String::new());
    let query_text = query.get();

    let mut body = gpui::div().flex().flex_col();
    if searchable {
        body = body.child(
            vgui::view! {
                <div style={css! { padding: 10px 12px; border-bottom-width: 1px; border-style: solid; border-color: var(--border); }}>
                    <input
                        value={query_text.clone()}
                        placeholder="Search settings"
                        style={css! {
                            height: 30px; width: 100%; padding-left: 8px; padding-right: 8px;
                            border-width: 1px; border-style: solid; border-color: var(--input);
                            border-radius: var(--radius); background: var(--background);
                            color: var(--foreground);
                        }}
                        on:input={input_cb(move |value, cx| set_query.set(cx, value.to_string()))}
                    />
                </div>
            }
            .into_any_element(),
        );
    }

    for section in sections {
        if !section.matches(&query_text) {
            continue;
        }
        let section_matches_all = query_text.trim().is_empty()
            || section
                .title
                .as_deref()
                .is_some_and(|title| title.to_lowercase().contains(&query_text.to_lowercase()));
        let mut visible_rows = Vec::new();
        for row in section.rows {
            if section_matches_all || row_matches(&row, &query_text) {
                visible_rows.push(row);
            }
        }
        if visible_rows.is_empty() {
            continue;
        }

        if section.title.is_some() || section.description.is_some() {
            body = body.child(render_section_header(
                section.title.clone(),
                section.description.clone(),
            ));
        }
        for row in visible_rows {
            let key = format!("setting-row:{}", row.id());
            vgui::enter_child_scope(&key);
            let row_element = render_row(row, controller, &snapshot);
            vgui::exit_child_scope();
            body = body.child(row_element);
        }
    }

    if actions.on_save.is_some() || actions.on_reset.is_some() {
        body = body.child(render_actions(actions, initial, controller));
    }

    let header = css! {
        padding: 10px 12px; border-bottom-width: 1px;
        border-style: solid; border-color: var(--border);
        color: var(--foreground); font-size: 14px; font-weight: 600;
    }
    .apply(gpui::div())
    .child(title);

    css! {
        display: flex; flex-direction: column;
        border-width: 1px; border-style: solid; border-color: var(--border);
        border-radius: var(--radius); background: var(--card);
        min-width: 300px;
    }
    .apply(gpui::div())
    .child(header)
    .child(body)
    .into_any_element()
}

fn row_matches(row: &SettingRow, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    let contains = |text: &str| text.to_lowercase().contains(&query);
    contains(row.id())
        || contains(row.label())
        || row.description_text().is_some_and(contains)
        || match row {
            SettingRow::Choice { options, .. } | SettingRow::Select { options, .. } => {
                options.iter().any(|option| contains(option))
            }
            _ => false,
        }
}

fn render_section_header(title: Option<String>, description: Option<String>) -> gpui::AnyElement {
    let mut column = gpui::div()
        .flex()
        .flex_col()
        .gap(gpui::px(2.))
        .p(gpui::px(12.))
        .pb(gpui::px(6.));
    if let Some(title) = title {
        column = column.child(
            vgui::view! {
                <div style={css! { color: var(--foreground); font-size: 13px; font-weight: 600; }}>
                    {title}
                </div>
            }
            .into_any_element(),
        );
    }
    if let Some(description) = description {
        column = column.child(
            vgui::view! {
                <div style={css! { color: var(--muted-foreground); font-size: 12px; }}>
                    {description}
                </div>
            }
            .into_any_element(),
        );
    }
    column.into_any_element()
}

fn render_actions(
    actions: SettingPanelActions,
    initial: Settings,
    controller: &SettingsController,
) -> gpui::AnyElement {
    let reset_values = actions.reset_values.unwrap_or(initial);
    let mut row = gpui::div()
        .flex()
        .flex_row()
        .justify_end()
        .gap(gpui::px(8.))
        .p(gpui::px(12.));
    let button_style = css! {
        height: 30px; padding-left: 12px; padding-right: 12px;
        border-radius: var(--radius); font-size: 12px; cursor: pointer;
    };
    if let Some(on_reset) = actions.on_reset {
        let reset_controller = controller.clone();
        let values = reset_values.clone();
        let style = button_style.clone();
        row = row.child(
            vgui::view! {
                <button
                    style={style}
                    on:click={click(move |cx| {
                        reset_controller.reset(values.clone(), cx);
                        on_reset(&reset_controller.snapshot_with(cx), cx);
                    })}
                >{"Reset"}</button>
            }
            .into_any_element(),
        );
    }
    if let Some(on_save) = actions.on_save {
        let controller = controller.clone();
        row = row.child(
            vgui::view! {
                <button
                    style={button_style}
                    on:click={click(move |cx| {
                        on_save(&controller.snapshot_with(cx), cx);
                    })}
                >{"Save"}</button>
            }
            .into_any_element(),
        );
    }
    row.into_any_element()
}

fn row_shell(
    label: String,
    description: Option<String>,
    control: gpui::AnyElement,
    column: bool,
) -> gpui::AnyElement {
    let label_el = vgui::view! {
        <div style={css! { color: var(--foreground); font-size: 13px; }}>{label}</div>
    }
    .into_any_element();
    let mut text_col = gpui::div()
        .flex()
        .flex_col()
        .gap(gpui::px(2.))
        .child(label_el);
    if let Some(description) = description {
        text_col = text_col.child(
            vgui::view! {
                <div style={css! { color: var(--muted-foreground); font-size: 12px; }}>
                    {description}
                </div>
            }
            .into_any_element(),
        );
    }
    let base = css! {
        display: flex; gap: 12px; padding: 10px 12px;
        border-bottom-width: 1px; border-style: solid; border-color: var(--border);
    }
    .apply(gpui::div());
    if column {
        base.flex_col().child(text_col).child(control)
    } else {
        base.flex_row()
            .items_center()
            .child(text_col.flex_1())
            .child(control)
    }
    .into_any_element()
}

fn render_row(
    row: SettingRow,
    controller: &SettingsController,
    snapshot: &Settings,
) -> gpui::AnyElement {
    match row {
        SettingRow::Toggle {
            id,
            label,
            description,
            default,
            disabled,
        } => {
            let on = snapshot.toggle_or(&id, default);
            let controller = controller.clone();
            let toggle_id = id.clone();
            let pill_style = if on {
                css! {
                    width: 34px; height: 20px; border-width: 0px; border-radius: 999px;
                    background: var(--primary); display: flex; flex-direction: row;
                    align-items: center; padding-left: 2px; padding-right: 2px;
                    justify-content: flex-end; flex-shrink: 0;
                }
            } else {
                css! {
                    width: 34px; height: 20px; border-width: 0px; border-radius: 999px;
                    background: var(--input); display: flex; flex-direction: row;
                    align-items: center; padding-left: 2px; padding-right: 2px;
                    justify-content: flex-start; flex-shrink: 0;
                }
            };
            let knob = css! {
                width: 16px; height: 16px; border-radius: 999px; background: #ffffff;
            }
            .apply(gpui::div());
            let mut pill = pill_style.apply(
                gpui::div()
                    .id(("setting-toggle", stable_id(&id)))
                    .role(gpui::accesskit::Role::Switch)
                    .aria_toggled(gpui::accesskit::Toggled::from(on))
                    .aria_label(label.clone())
                    .tab_index(if disabled { -1 } else { 0 })
                    .child(knob),
            );
            if !disabled {
                let click_controller = controller.clone();
                let click_id = toggle_id.clone();
                pill = pill
                    .cursor_pointer()
                    .on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                        click_controller.flip_toggle(&click_id, cx);
                    })
                    .on_key_down(move |event: &KeyDownEvent, _window, cx| {
                        if event.keystroke.key == " "
                            || event.keystroke.key == "space"
                            || event.keystroke.key == "enter"
                        {
                            cx.stop_propagation();
                            controller.flip_toggle(&toggle_id, cx);
                        }
                    });
            }
            row_shell(label, description, pill.into_any_element(), false)
        }
        SettingRow::Choice {
            id,
            label,
            description,
            options,
            default,
            disabled,
        } => {
            let current = snapshot.choice_or(&id, default);
            let mut options_row = gpui::div().flex().flex_row().gap(gpui::px(6.)).flex_wrap();
            for (i, opt) in options.iter().enumerate() {
                let controller = controller.clone();
                let choice_id = id.clone();
                let selected = i == current;
                let btn_style = if selected {
                    css! {
                        height: 26px; padding-left: 10px; padding-right: 10px;
                        border-width: 1px; border-style: solid; border-color: var(--primary);
                        border-radius: var(--radius); font-size: 12px;
                        background: var(--primary); color: var(--primary-foreground);
                        cursor: pointer;
                    }
                } else {
                    css! {
                        height: 26px; padding-left: 10px; padding-right: 10px;
                        border-width: 1px; border-style: solid; border-color: var(--border);
                        border-radius: var(--radius); font-size: 12px;
                        background: var(--background); color: var(--foreground);
                        cursor: pointer;
                    }
                };
                let mut button = btn_style.apply(
                    gpui::div()
                        .id(("setting-choice", vgui::next_auto_id()))
                        .role(gpui::accesskit::Role::RadioButton)
                        .aria_selected(selected)
                        .aria_label(opt.clone())
                        .tab_index(if disabled { -1 } else { 0 }),
                );
                if !disabled {
                    button = button.on_click(move |_: &ClickEvent, _w, cx: &mut App| {
                        controller.set_choice(&choice_id, i, cx);
                    });
                }
                options_row = options_row.child(button.child(opt.clone()));
            }
            row_shell(label, description, options_row.into_any_element(), true)
        }
        SettingRow::Text {
            id,
            label,
            description,
            default,
            placeholder,
            disabled,
        } => {
            let value = snapshot.string_or(&id, &default).to_string();
            let controller = controller.clone();
            let input_id = id.clone();
            let input = vgui::view! {
                <input
                    id={input_id}
                    value={value}
                    placeholder={placeholder.unwrap_or_default()}
                    disabled={disabled}
                    style={css! {
                        height: 30px; min-width: 180px; padding-left: 8px; padding-right: 8px;
                        border-width: 1px; border-style: solid; border-color: var(--input);
                        border-radius: var(--radius); background: var(--background);
                        color: var(--foreground);
                    }}
                    on:input={input_cb(move |value, cx| {
                        controller.set_string(&id, value, cx);
                    })}
                />
            }
            .into_any_element();
            row_shell(label, description, input, false)
        }
        SettingRow::Number {
            id,
            label,
            description,
            default,
            min,
            max,
            step,
            disabled,
        } => {
            let value = snapshot.number_or(&id, default);
            let controller = controller.clone();
            let number_id = id.clone();
            let input = vgui::view! {
                <input
                    id={number_id}
                    type="number"
                    value={value.to_string()}
                    min={min.unwrap_or(0.0)}
                    max={max.unwrap_or(f64::MAX)}
                    step={step}
                    disabled={disabled}
                    style={css! {
                        height: 30px; width: 120px; padding-left: 8px; padding-right: 8px;
                        border-width: 1px; border-style: solid; border-color: var(--input);
                        border-radius: var(--radius); background: var(--background);
                        color: var(--foreground);
                    }}
                    on:input={input_cb(move |raw, cx| {
                        if let Ok(value) = raw.trim().parse::<f64>() {
                            if value.is_finite()
                                && min.map_or(true, |min| value >= min)
                                && max.map_or(true, |max| value <= max)
                            {
                                controller.set_number(&id, value, cx);
                            }
                        }
                    })}
                />
            }
            .into_any_element();
            row_shell(label, description, input, false)
        }
        SettingRow::Select {
            id,
            label,
            description,
            options,
            default,
            disabled,
        } => {
            let current = snapshot.choice_or(&id, default);
            let values: Vec<(String, String)> = options
                .iter()
                .enumerate()
                .map(|(index, option)| (index.to_string(), option.clone()))
                .collect();
            let selected = current.to_string();
            let controller = controller.clone();
            let select = vgui::view! {
                <select
                    options={values}
                    value={selected}
                    disabled={disabled}
                    on:change={move |value: &str, cx: &mut App| {
                        if let Ok(index) = value.parse::<usize>() {
                            controller.set_choice(&id, index, cx);
                        }
                    }}
                />
            }
            .into_any_element();
            row_shell(label, description, select, false)
        }
        SettingRow::Custom {
            id,
            label,
            description,
            disabled: _,
            render,
        } => {
            let control = render(&id, controller, snapshot);
            row_shell(label, description, control, true)
        }
    }
}
