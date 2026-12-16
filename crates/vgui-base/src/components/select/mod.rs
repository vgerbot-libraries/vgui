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

use gpui::{
    px, AnyElement, App, Bounds, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement, Point, Role, SharedString, StatefulInteractiveElement, Styled,
    Window,
};
use vgui::{
    create_signal, floating, input_cb, next_auto_id, show, use_scroll_handle, NodeRef,
    ScrollStrategy, TextInputProps, TextKind,
};

use state::{effective_item, filtered_rows, first_item, Interaction};
use types::VisibleRow;
pub use types::{
    ChangeHandler, DismissHandler, EmptyRenderer, HeaderStyle, IndicatorRenderer, ItemStyle,
    Matcher, RowRenderer, SelectGroup, SelectItem, SelectItems, SelectProps, SelectStyles,
};

/// Render a controlled, headless single select.
pub fn select<V>(props: SelectProps<V>) -> AnyElement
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

    let search = vgui::text_input(TextInputProps {
        kind: TextKind::Search,
        multiline: false,
        value: query.get(),
        placeholder: Some(search_placeholder),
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
        trigger_ref: trigger_ref.clone(),
        popup_ref: popup_ref.clone(),
        search: search.clone(),
        scroll: scroll.clone(),
    };

    let selected = value.as_ref().and_then(|value| items.position(value));
    let selected_item = selected.and_then(|index| items.get(index));
    let display = selected_item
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
        });
    let show_clear = clearable && selected_item.is_some();

    let title = gpui::div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .truncate()
        .child(display);
    let title = if selected_item.is_none() || disabled {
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
        .aria_value(display_for_a11y(
            selected_item,
            title_prefix.as_deref(),
            &placeholder,
        ))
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
    let current = effective_item(&items, &rows, cursor.get().as_ref(), value.as_ref());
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

    let list = if rows.is_empty() {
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
        let committed = value.clone();
        let header_style = header_style.clone();
        let item_style = item_style.clone();
        let indicator = indicator.clone();
        gpui::uniform_list(list_id, rows.len(), move |range, _window, _cx| {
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
                            let selected = committed.as_ref() == Some(&item.value);
                            let highlighted = current == Some(index);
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
        .into_any_element()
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
