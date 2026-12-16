//! Settings / preferences panels.
//!
//! A [`SettingPanel`] is a titled, bordered stack of [`SettingRow`]s. Rows
//! carry a label, optional description, and a control (switch or choose-one
//! buttons). Values are read/written through a reactive
//! [`Store<Settings>`](vgui::Store), so toggling a control updates the shared
//! settings object and every other reader.

use gpui::{
    App, ClickEvent, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, Window,
};
use vgui::{create_store, Store};

pub use vgui_base::components::setting::{SettingPanel, SettingPanelParts, SettingRow, Settings};

/// Render the settings panel, returning the element and the backing reactive
/// store so callers can read current preferences on save.
pub fn settings_panel(panel: SettingPanel) -> (gpui::AnyElement, Store<Settings>) {
    let parts = panel.into_parts();
    let title = parts.title;
    let rows = parts.rows;
    let initial = parts.initial;
    let (store, set_store): (Store<Settings>, vgui::SetStore<Settings>) = create_store(initial);
    let snapshot = store.get();

    let rendered: Vec<gpui::AnyElement> = rows
        .into_iter()
        .map(|row| render_row(row, &set_store, &snapshot))
        .collect();

    let mut body = vgui::css! { display: flex; flex-direction: column; }.apply(gpui::div());
    for row_el in rendered {
        body = body.child(row_el);
    }

    let header = vgui::css! {
        padding: 10px 12px; border-bottom-width: 1px;
        border-style: solid; border-color: var(--border);
        color: var(--foreground); font-size: 14px; font-weight: 600;
    }
    .apply(gpui::div())
    .child(title);

    let element = vgui::css! {
        display: flex; flex-direction: column;
        border-width: 1px; border-style: solid; border-color: var(--border);
        border-radius: var(--radius); background: var(--card);
        min-width: 300px;
    }
    .apply(gpui::div())
    .child(header)
    .child(body)
    .into_any_element();

    (element, store)
}

fn render_row(
    row: SettingRow,
    set_store: &vgui::SetStore<Settings>,
    snapshot: &Settings,
) -> gpui::AnyElement {
    match row {
        SettingRow::Toggle {
            id,
            label,
            description,
            default,
        } => {
            let on = snapshot.toggle_or(&id, default);
            let write_store = set_store.clone();
            let pill_style = if on {
                vgui::css! {
                    width: 34px; height: 20px; border-width: 0px; border-radius: 999px;
                    background: var(--primary); display: flex; flex-direction: row;
                    align-items: center; padding-left: 2px; padding-right: 2px;
                    justify-content: flex-end; flex-shrink: 0;
                }
            } else {
                vgui::css! {
                    width: 34px; height: 20px; border-width: 0px; border-radius: 999px;
                    background: var(--input); display: flex; flex-direction: row;
                    align-items: center; padding-left: 2px; padding-right: 2px;
                    justify-content: flex-start; flex-shrink: 0;
                }
            };
            let knob = vgui::css! {
                width: 16px; height: 16px; border-radius: 999px; background: #ffffff;
            }
            .apply(gpui::div());
            let pill = pill_style
                .apply(
                    gpui::div()
                        .id(("setting-toggle", vgui::next_auto_id()))
                        .w(gpui::px(34.))
                        .h(gpui::px(20.))
                        .cursor_pointer()
                        .on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                            write_store.update(cx, |settings| {
                                settings.flip_toggle(&id);
                            });
                        }),
                )
                .child(knob)
                .into_any_element();
            let label_el = vgui::css! {
                color: var(--foreground); font-size: 13px;
            }
            .apply(gpui::div())
            .child(label);
            let mut text_col = vgui::css! {
                display: flex; flex-direction: column; gap: 2px;
            }
            .apply(gpui::div())
            .child(label_el);
            if let Some(d) = description {
                let d_el = vgui::css! {
                    color: var(--muted-foreground); font-size: 12px;
                }
                .apply(gpui::div())
                .child(d);
                text_col = text_col.child(d_el);
            }
            vgui::css! {
                display: flex; flex-direction: row; align-items: center;
                gap: 12px; padding: 10px 12px;
                border-bottom-width: 1px; border-style: solid; border-color: var(--border);
            }
            .apply(gpui::div())
            .child(text_col.flex_1())
            .child(pill)
            .into_any_element()
        }
        SettingRow::Choice {
            id,
            label,
            options,
            default,
        } => {
            let current = snapshot.choice_or(&id, default);
            let buttons: Vec<gpui::AnyElement> = options
                .iter()
                .enumerate()
                .map(|(i, opt)| {
                    let write_store = set_store.clone();
                    let choice_id = id.clone();
                    let selected = i == current;
                    let btn_style = if selected {
                        vgui::css! {
                            height: 26px; padding-left: 10px; padding-right: 10px;
                            border-width: 1px; border-style: solid; border-color: var(--primary);
                            border-radius: var(--radius); font-size: 12px;
                            background: var(--primary); color: var(--primary-foreground);
                        }
                    } else {
                        vgui::css! {
                            height: 26px; padding-left: 10px; padding-right: 10px;
                            border-width: 1px; border-style: solid; border-color: var(--border);
                            border-radius: var(--radius); font-size: 12px;
                            background: var(--background); color: var(--foreground);
                        }
                    };
                    btn_style
                        .apply(
                            gpui::div()
                                .id(("setting-choice", vgui::next_auto_id()))
                                .cursor_pointer()
                                .on_click(move |_: &gpui::ClickEvent, _w, cx: &mut gpui::App| {
                                    write_store.update(cx, |s| s.set_choice(&choice_id, i));
                                }),
                        )
                        .child(opt.clone())
                        .into_any_element()
                })
                .collect();
            let mut options_row =
                vgui::css! { display: flex; flex-direction: row; gap: 6px; flex-wrap: wrap; }
                    .apply(gpui::div());
            for b in buttons {
                options_row = options_row.child(b);
            }
            let label_el = vgui::css! { color: var(--foreground); font-size: 13px; }
                .apply(gpui::div())
                .child(label);
            vgui::css! {
                display: flex; flex-direction: column; gap: 6px; padding: 10px 12px;
            }
            .apply(gpui::div())
            .child(label_el)
            .child(options_row)
            .into_any_element()
        }
    }
}
