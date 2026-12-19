//! Headless single select with filtered search, keyboard navigation and a
//! virtualized option list.
//!
//! Rendering is split from behavior: [`SelectProps`] carries data and
//! callbacks, while [`SelectStyles`] carries every visual value. This module
//! keeps only structural layout (flex/truncation), popup positioning, ids,
//! roles/aria and event wiring.

mod state;
mod types;

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    px, AnyElement, App, Bounds, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement, Point, Role, SharedString, StatefulInteractiveElement, Styled,
    Window,
};
use vgui::{
    create_signal, floating, input_cb, next_auto_id, show, use_scroll_handle, NodeRef,
    ScrollStrategy, TextInputProps, TextKind,
};

use state::{
    assert_unique_values, filtered_rows, first_item, title_for_value, Interaction, QueryScheduler,
};
use types::VisibleRow;
pub use types::{
    ChangeHandler, ChipRenderer, DismissHandler, EmptyRenderer, HeaderStyle, IndicatorRenderer,
    ItemStyle, Matcher, MultiChangeHandler, MultiSelectProps, MultiSelectStyles,
    QueryChangeHandler, RetryHandler, RowRenderer, SelectGroup, SelectItem, SelectItems,
    SelectLoadState, SelectProps, SelectStyles,
};

struct MultiView<V> {
    value: Vec<V>,
    selected_items: Vec<SelectItem<V>>,
    max_selected: Option<usize>,
    load_state: SelectLoadState,
    on_retry: Option<RetryHandler>,
    render_chip: Option<ChipRenderer<V>>,
    chips: vgui::Css,
    chip: vgui::Css,
    chip_label: vgui::Css,
    chip_remove: vgui::Css,
    status: vgui::Css,
    error: vgui::Css,
    retry: vgui::Css,
    unavailable: vgui::Css,
    remove_icon: Option<Rc<dyn Fn() -> AnyElement>>,
}

/// Render a controlled, headless single select.
pub fn select<V>(props: SelectProps<V>) -> AnyElement
where
    V: Clone + PartialEq + 'static,
{
    render_select(props, None)
}

/// Render a controlled, headless multi-select.
pub fn multi_select<V>(props: MultiSelectProps<V>) -> AnyElement
where
    V: Clone + PartialEq + 'static,
{
    let MultiSelectProps {
        items,
        value,
        on_change,
        selected_items,
        max_selected,
        load_state,
        on_query_change,
        query_debounce,
        on_retry,
        on_dismiss,
        id,
        searchable,
        search_placeholder,
        placeholder,
        accessibility_label,
        menu_width,
        menu_max_h,
        fallback_menu_width,
        popup_offset,
        search_row_height,
        clearable,
        disabled,
        matcher,
        render_item,
        render_chip,
        empty,
        styles,
    } = props;
    assert_unique_values(&items);
    let styles = styles;
    let multi = MultiView {
        value: value.clone(),
        selected_items,
        max_selected,
        load_state,
        on_retry,
        render_chip,
        chips: styles.chips,
        chip: styles.chip,
        chip_label: styles.chip_label,
        chip_remove: styles.chip_remove,
        status: styles.status,
        error: styles.error,
        retry: styles.retry,
        unavailable: styles.unavailable,
        remove_icon: styles.remove_icon,
    };
    let props = SelectProps {
        items,
        value: None,
        on_change: Rc::new(|_: Option<V>, _: &mut App| {}),
        on_dismiss,
        id,
        searchable,
        search_placeholder,
        placeholder,
        accessibility_label,
        menu_width,
        menu_max_h,
        fallback_menu_width,
        popup_offset,
        search_row_height,
        title_prefix: None,
        clearable,
        disabled,
        matcher,
        render_item,
        empty,
        styles: styles.select,
    };
    render_select(
        props,
        Some((multi, on_change, on_query_change, query_debounce)),
    )
}

fn render_select<V>(
    props: SelectProps<V>,
    multi: Option<(
        MultiView<V>,
        MultiChangeHandler<V>,
        Option<QueryChangeHandler>,
        Duration,
    )>,
) -> AnyElement
where
    V: Clone + PartialEq + 'static,
{
    let SelectProps {
        items,
        value,
        on_change,
        on_dismiss,
        id,
        searchable,
        search_placeholder,
        placeholder,
        accessibility_label,
        menu_width,
        menu_max_h,
        fallback_menu_width,
        popup_offset,
        search_row_height,
        title_prefix,
        clearable,
        disabled,
        matcher,
        render_item,
        empty,
        styles,
    } = props;
    let query_scheduler = QueryScheduler::entity();
    let (multi, on_multi_change, on_query_change, query_debounce) = match multi {
        Some((view, change, query, delay)) => (Some(view), Some(change), query, delay),
        None => (None, None, None, Duration::from_millis(200)),
    };
    let multi_value = multi
        .as_ref()
        .map(|view| view.value.clone())
        .unwrap_or_default();
    let multi_active = on_multi_change.is_some();
    let SelectStyles {
        trigger: trigger_styles,
        title: title_style,
        title_muted: title_muted_style,
        menu: menu_style,
        search_box: search_box_style,
        search_input: search_input_style,
        header: header_style,
        item: item_style,
        empty: empty_style,
        clear: clear_style,
        search_icon,
        chevron,
        clear_icon,
        indicator,
    } = styles;

    let items = Rc::new(items);
    let (open, set_open) = create_signal(false);
    let (query, set_query) = create_signal(String::new());
    let (cursor, set_cursor) = create_signal::<Option<V>>(None);
    let trigger_ref = NodeRef::new();
    let popup_ref = NodeRef::new();
    let scroll = use_scroll_handle();
    let root_id = id.unwrap_or_else(|| ("base-select", next_auto_id()).into());
    let list_id = ("base-select-list", next_auto_id());

    let on_query_change_for_input = on_query_change.clone();
    let query_scheduler_for_input = query_scheduler.clone();
    let query_debounce_for_input = query_debounce;
    let search = vgui::text_input(TextInputProps {
        kind: TextKind::Search,
        multiline: false,
        value: query.get(),
        placeholder: Some(search_placeholder),
        aria: Default::default(),
        role: None,
        disabled: false,
        readonly: false,
        min: None,
        max: None,
        step: None,
        on_input: Some(input_cb({
            let items = items.clone();
            let matcher = matcher.clone();
            let set_query = set_query.clone();
            let set_cursor = set_cursor.clone();
            let scroll = scroll.clone();
            move |raw, cx| {
                set_query.set(cx, raw.to_string());
                if let Some(on_query_change) = on_query_change_for_input.as_ref() {
                    query_scheduler_for_input.update(cx, |scheduler, _| {
                        scheduler.schedule(
                            raw.to_string(),
                            query_debounce_for_input,
                            on_query_change.clone(),
                        );
                    });
                }
                let rows = filtered_rows(&items, raw, matcher.as_ref());
                let first = first_item(&rows);
                if let Some(index) = first {
                    if let Some(item) = items.get(index) {
                        set_cursor.set(cx, Some(item.value.clone()));
                    }
                } else {
                    set_cursor.set(cx, None);
                }
                if first.is_some() {
                    scroll.scroll_to_item(0, ScrollStrategy::Top);
                }
            }
        })),
        on_change: None,
        style: Some(search_input_style),
        class: None,
        id: None,
        tabindex: None,
        required: false,
        pattern: None,
        minlength: None,
        maxlength: None,
        list: None,
        rows: None,
    });

    let interaction = Interaction {
        items: items.clone(),
        committed: value.clone(),
        disabled,
        searchable,
        matcher: matcher.clone(),
        open: open.clone(),
        set_open: set_open.clone(),
        query: query.clone(),
        set_query: set_query.clone(),
        cursor: cursor.clone(),
        set_cursor: set_cursor.clone(),
        on_change,
        on_dismiss,
        on_query_change: on_query_change.clone(),
        query_scheduler: Some(query_scheduler.clone()),
        multi_value: multi_value.clone(),
        on_multi_change: on_multi_change.clone(),
        max_selected: multi.as_ref().and_then(|view| view.max_selected),
        trigger_ref: trigger_ref.clone(),
        popup_ref: popup_ref.clone(),
        search: search.clone(),
        scroll: scroll.clone(),
    };

    let selected = value.as_ref().and_then(|value| items.position(value));
    let selected_item = selected.and_then(|index| items.get(index));
    let multi_selected_titles = multi.as_ref().map(|view| {
        view.value
            .iter()
            .map(|value| {
                let item = title_for_value(value, &items, &view.selected_items);
                let title = item
                    .map(|item| item.title.clone())
                    .unwrap_or_else(|| "Selected".to_string());
                let content =
                    item.and_then(|item| view.render_chip.as_ref().map(|renderer| renderer(item)));
                (value.clone(), title, content)
            })
            .collect::<Vec<_>>()
    });
    let multi_has_value = !multi_value.is_empty();
    let multi_aria_value = multi_selected_titles.as_ref().map(|items| {
        items
            .iter()
            .map(|(_, title, _)| title.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    });
    let display = if let Some(view) = multi.as_ref() {
        if multi_value.is_empty() {
            gpui::div()
                .child(placeholder.to_string())
                .into_any_element()
        } else {
            let mut chips = gpui::div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_1();
            for (value, label, custom_content) in multi_selected_titles.unwrap_or_default() {
                let content = custom_content.unwrap_or_else(|| {
                    view.chip_label
                        .clone()
                        .apply(gpui::div().child(label.clone()))
                        .into_any_element()
                });
                let remove = gpui::div()
                    .id(("base-select-chip-remove", next_auto_id()))
                    .role(Role::Button)
                    .focusable()
                    .aria_label(format!("Remove {label}"))
                    .on_mouse_down(MouseButton::Left, {
                        let on_change = on_multi_change.clone().expect("multi mode");
                        let current = multi_value.clone();
                        let value = value.clone();
                        move |_: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                            let next = current
                                .iter()
                                .filter(|candidate| *candidate != &value)
                                .cloned()
                                .collect();
                            on_change(next, cx);
                            cx.stop_propagation();
                        }
                    })
                    .on_key_down({
                        let on_change = on_multi_change.clone().expect("multi mode");
                        let current = multi_value.clone();
                        let value = value.clone();
                        move |event: &KeyDownEvent, _window: &mut Window, cx: &mut App| {
                            if !matches!(
                                event.keystroke.key.as_str(),
                                "enter" | " " | "backspace" | "delete"
                            ) {
                                return;
                            }
                            let next = current
                                .iter()
                                .filter(|candidate| *candidate != &value)
                                .cloned()
                                .collect();
                            on_change(next, cx);
                            cx.stop_propagation();
                        }
                    })
                    .child(
                        view.remove_icon
                            .as_ref()
                            .map(|icon| icon())
                            .unwrap_or_else(|| gpui::div().child("×").into_any_element()),
                    );
                let remove = view.chip_remove.clone().apply(remove);
                let chip = gpui::div()
                    .id(("base-select-chip", next_auto_id()))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(content);
                let chip = if disabled { chip } else { chip.child(remove) };
                chips = chips.child(view.chip.clone().apply(chip));
            }
            view.chips.clone().apply(chips).into_any_element()
        }
    } else {
        selected_item
            .and_then(|item| item.display_title.as_ref().map(|renderer| renderer()))
            .unwrap_or_else(|| {
                gpui::div()
                    .child(
                        selected_item
                            .map(|item| {
                                title_prefix
                                    .as_ref()
                                    .map(|prefix| format!("{prefix}{}", item.title))
                                    .unwrap_or_else(|| item.title.clone())
                            })
                            .unwrap_or_else(|| placeholder.to_string()),
                    )
                    .into_any_element()
            })
    };
    let show_clear = clearable
        && if multi_active {
            multi_has_value
        } else {
            selected_item.is_some()
        };

    let title = gpui::div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .child(display);
    let title = if disabled || (!multi_active && selected_item.is_none()) {
        title_muted_style.apply(title)
    } else {
        title_style.apply(title)
    };

    let mut trigger = gpui::div()
        .id(root_id)
        .relative()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .role(Role::ComboBox)
        .aria_expanded(open.get())
        .aria_label(
            accessibility_label
                .clone()
                .unwrap_or_else(|| placeholder.to_string().into()),
        )
        .aria_value(SharedString::from(if multi_active {
            multi_aria_value
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| placeholder.to_string())
        } else {
            display_for_a11y(selected_item, title_prefix.as_deref(), &placeholder).to_string()
        }))
        .on_mouse_down(MouseButton::Left, {
            let interaction = interaction.clone();
            move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                interaction.toggle(window, cx);
                cx.stop_propagation();
            }
        })
        .on_key_down({
            let interaction = interaction.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if interaction.open.get() || interaction.disabled {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "enter" | "space" | " " | "down" | "up" => {
                        interaction.open(window, cx);
                        cx.stop_propagation();
                    }
                    "backspace" | "delete"
                        if interaction.on_multi_change.is_some()
                            && event.keystroke.modifiers == gpui::Modifiers::default() =>
                    {
                        if let Some(on_change) = &interaction.on_multi_change {
                            if !interaction.multi_value.is_empty() {
                                let next = interaction.multi_value
                                    [..interaction.multi_value.len() - 1]
                                    .to_vec();
                                on_change(next, cx);
                                cx.stop_propagation();
                            }
                        }
                    }
                    _ => {}
                }
            }
        })
        .child(title);

    if vgui::__bind_ref(&trigger_ref) {
        trigger = trigger
            .track_focus(&trigger_ref.focus_handle())
            .track_scroll(&trigger_ref.scroll_handle())
            .focusable();
    }
    if disabled {
        trigger = trigger.tab_stop(false);
    }
    trigger = trigger_styles
        .resolve_for(open.get(), disabled)
        .apply(trigger);

    if show_clear {
        let clear = gpui::div()
            .id(("base-select-clear", next_auto_id()))
            .on_mouse_down(MouseButton::Left, {
                let interaction = interaction.clone();
                move |_: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                    interaction.clear(cx);
                    cx.stop_propagation();
                }
            })
            .child(clear_icon.unwrap_or_else(|| gpui::div().into_any_element()));
        trigger = trigger.child(clear_style.apply(clear));
    } else {
        trigger = trigger.child(chevron.unwrap_or_else(|| gpui::div().into_any_element()));
    }

    let is_open = open.get() && !disabled;
    let query_text = query.get();
    let rows = filtered_rows(
        &items,
        if searchable { &query_text } else { "" },
        matcher.as_ref(),
    );
    let current = interaction.current_item(&rows);
    interaction.scroll_to(&rows, current);

    let bounds = if trigger_ref.is_bound() {
        trigger_ref.bounds()
    } else {
        Bounds::default()
    };
    let popup_width = menu_width.unwrap_or_else(|| {
        if bounds.size.width > px(0.) {
            bounds.size.width
        } else {
            fallback_menu_width
        }
    });
    let popup_position = Point::new(
        bounds.origin.x,
        bounds.origin.y + bounds.size.height + popup_offset,
    );

    let search_box = gpui::div()
        .relative()
        .w_full()
        .children(search_icon)
        .child(search.clone());
    let search_box = search_box_style.apply(search_box);

    let load_state = multi
        .as_ref()
        .map(|view| view.load_state.clone())
        .unwrap_or(SelectLoadState::Ready);
    let status_row = if multi.is_some() && load_state != SelectLoadState::Ready {
        let mut status = gpui::div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2();
        status = match &load_state {
            SelectLoadState::Loading => status.child("Loading…"),
            SelectLoadState::Error(message) => {
                let error_style = multi.as_ref().expect("multi").error.clone();
                status.child(error_style.apply(gpui::div().child(message.clone())))
            }
            SelectLoadState::Ready => status,
        };
        if let (SelectLoadState::Error(_), Some(on_retry)) = (
            &load_state,
            multi.as_ref().and_then(|view| view.on_retry.clone()),
        ) {
            let retry = gpui::div()
                .id(("base-select-retry", next_auto_id()))
                .role(Role::Button)
                .aria_label("Retry loading options")
                .on_mouse_down(
                    MouseButton::Left,
                    move |_: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                        on_retry(cx);
                        cx.stop_propagation();
                    },
                )
                .child("Retry");
            let retry = multi.as_ref().expect("multi").retry.clone().apply(retry);
            status = status.child(retry);
        }
        let status = multi.as_ref().expect("multi").status.clone().apply(status);
        Some(status.into_any_element())
    } else {
        None
    };

    let list = if rows.is_empty() && status_row.is_none() {
        let content = empty.map(|renderer| renderer()).unwrap_or_else(|| {
            empty_style
                .apply(gpui::div().child("No options found"))
                .into_any_element()
        });
        gpui::div().w_full().child(content).into_any_element()
    } else {
        let list_rows = rows.clone();
        let list_items = items.clone();
        let list_interaction = interaction.clone();
        let renderer = render_item.clone();
        let header_style = header_style.clone();
        let item_style = item_style.clone();
        let indicator = indicator.clone();
        let unavailable_style = multi.as_ref().map(|view| view.unavailable.clone());
        let list = gpui::uniform_list(list_id, rows.len(), move |range, _window, _cx| {
            range
                .filter_map(|row_index| {
                    let row = list_rows.get(row_index)?.clone();
                    match row {
                        VisibleRow::Header(title) => Some(
                            header_style()
                                .apply(
                                    gpui::div()
                                        .id(("base-select-header", row_index as u64))
                                        .w_full()
                                        .child(title),
                                )
                                .into_any_element(),
                        ),
                        VisibleRow::Item(index) => {
                            let item = list_items.get(index)?;
                            let selected = list_interaction.is_selected(&item.value);
                            let highlighted = current == Some(index);
                            let unavailable = list_interaction.max_selected.is_some_and(|max| {
                                !selected && list_interaction.multi_value.len() >= max
                            });
                            let content = renderer
                                .as_ref()
                                .map(|renderer| renderer(item, selected, highlighted))
                                .unwrap_or_else(|| {
                                    gpui::div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .truncate()
                                        .child(item.title.clone())
                                        .into_any_element()
                                });
                            let element = gpui::div()
                                .id(("base-select-option", row_index as u64))
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .role(Role::ListBoxOption)
                                .aria_selected(selected)
                                .on_hover({
                                    let interaction = list_interaction.clone();
                                    let value = item.value.clone();
                                    move |hovered: &bool, _window: &mut Window, cx: &mut App| {
                                        if *hovered {
                                            interaction.set_cursor.set(cx, Some(value.clone()));
                                        }
                                    }
                                })
                                .on_mouse_down(MouseButton::Left, {
                                    let interaction = list_interaction.clone();
                                    move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                                        interaction.confirm(index, window, cx);
                                        cx.stop_propagation();
                                    }
                                })
                                .child(content)
                                .child(indicator(selected));
                            let element = item_style(item, selected, highlighted).apply(element);
                            let element = if unavailable {
                                unavailable_style
                                    .as_ref()
                                    .expect("unavailable style")
                                    .clone()
                                    .apply(element)
                            } else {
                                element
                            };
                            Some(element.into_any_element())
                        }
                    }
                })
                .collect()
        })
        .track_scroll(&scroll)
        .w_full()
        .max_h(menu_max_h)
        .with_sizing_behavior(gpui::ListSizingBehavior::Infer)
        .into_any_element();
        if let Some(status) = status_row {
            gpui::div()
                .w_full()
                .flex()
                .flex_col()
                .child(list)
                .child(status)
                .into_any_element()
        } else {
            list
        }
    };

    let mut popup = gpui::div()
        .id(("base-select-popup", next_auto_id()))
        .w(popup_width)
        .max_h(if searchable {
            menu_max_h + search_row_height
        } else {
            menu_max_h
        })
        .overflow_hidden()
        .flex()
        .flex_col()
        .occlude()
        .role(Role::ListBox)
        .on_key_down({
            let interaction = interaction.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                match event.keystroke.key.as_str() {
                    "down" => interaction.move_cursor(true, cx),
                    "up" => interaction.move_cursor(false, cx),
                    "enter" => interaction.confirm_cursor(window, cx),
                    "escape" => interaction.cancel(window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }
        })
        .on_mouse_down_out({
            let interaction = interaction.clone();
            move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                if interaction.trigger_ref.is_bound()
                    && interaction.trigger_ref.bounds().contains(&event.position)
                {
                    return;
                }
                interaction.cancel(window, cx);
                cx.stop_propagation();
            }
        });
    if vgui::__bind_ref(&popup_ref) {
        popup = popup.track_focus(&popup_ref.focus_handle()).focusable();
    }
    popup = menu_style.apply(popup);
    if searchable {
        popup = popup.child(search_box);
    }
    popup = popup.child(list);

    gpui::div()
        .relative()
        .w_full()
        .child(trigger)
        .child(show(is_open, floating(popup_position, popup), gpui::Empty))
        .into_any_element()
}

fn display_for_a11y<V>(
    selected: Option<&SelectItem<V>>,
    prefix: Option<&str>,
    placeholder: &SharedString,
) -> SharedString {
    selected
        .map(|item| {
            prefix
                .map(|prefix| format!("{prefix}{}", item.title))
                .unwrap_or_else(|| item.title.clone())
        })
        .unwrap_or_else(|| placeholder.to_string())
        .into()
}
