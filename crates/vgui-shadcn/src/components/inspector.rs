//! Runtime UI / component inspector.
//!
//! [`Inspector`] renders a live tree of [`InspectNode`]s (component name, kind
//! badge, optional state value) with collapsible branches and a live filter
//! box. Expand/collapse and filtering are reactive.

use vgui::prelude::*;
use vgui::{click, create_store, for_each, input_cb};
use vgui_base::components::inspector::{flatten_visible, InspectorRow, InspectorState};

pub use vgui_base::components::inspector::{InspectNode, Inspector, InspectorParts};

/// Render the interactive inspector panel.
pub fn inspector(inspector: Inspector) -> gpui::AnyElement {
    let parts = inspector.into_parts();
    let title = parts.title;
    let roots = parts.roots;
    let (state, set_state) = create_store(InspectorState::with_roots(roots.len()));

    let snap = state.get();
    let filter = snap.filter().to_string();
    let rows: Vec<gpui::AnyElement> = flatten_visible(&roots, &snap)
        .into_iter()
        .map(|row| render_row(row, &set_state))
        .collect();

    let list_set = set_state.clone();
    vgui::view! {
        <div style={vgui::css!{
            display: flex; flex-direction: column;
            border-width: 1px; border-style: solid; border-color: var(--border);
            border-radius: var(--radius); background: var(--card);
            min-width: 280px; font-size: 12px;
        }}>
            <div style={vgui::css!{
                padding: 8px 10px; border-bottom-width: 1px; border-style: solid;
                border-color: var(--border); color: var(--foreground); font-weight: 600;
            }}>{title}</div>
            <input
                value={filter.clone()}
                placeholder={"Filter nodes"}
                style={vgui::css!{
                    height: 28px; margin: 8px; padding-left: 8px; padding-right: 8px;
                    border-width: 1px; border-style: solid; border-color: var(--border);
                    border-radius: var(--radius); background: var(--background);
                    color: var(--foreground);
                }}
                on:input={input_cb(move |raw, cx| {
                    list_set.update(cx, |state| state.set_filter(raw));
                })}
            />
            <div style={vgui::css!{ display: flex; flex-direction: column; padding-bottom: 6px; }}>
                {for_each(rows.into_iter().enumerate(), move |(i, el), _key| {
                    let _ = i;
                    el
                })}
            </div>
        </div>
    }
    .into_any_element()
}

fn render_row(
    row: InspectorRow<'_>,
    set_state: &vgui::SetStore<InspectorState>,
) -> gpui::AnyElement {
    let InspectorRow {
        node,
        path,
        depth,
        expanded,
        has_children,
    } = row;
    let indent = depth * 12;
    let chevron = if has_children {
        if expanded {
            "▾".to_string()
        } else {
            "▸".to_string()
        }
    } else {
        " ".to_string()
    };

    let toggle_set = set_state.clone();
    let toggle_path = path;
    let label = node.name.clone();
    let kind = node.kind.clone();
    let state_text = node.state.clone();

    let spacer = gpui::div()
        .w(gpui::px(indent as f32))
        .h(gpui::px(1.))
        .into_any_element();
    vgui::view! {
        <div style={vgui::css!{
            display: flex; flex-direction: row; align-items: center; gap: 6px;
            padding-top: 3px; padding-bottom: 3px; padding-right: 10px;
            color: var(--foreground);
        }}>
            {spacer}
            <span style={vgui::css!{
                display: flex; flex-direction: row; width: 14px;
                color: var(--muted-foreground); cursor: pointer;
            }}
                on:click={click(move |cx| {
                    let path = toggle_path.clone();
                    toggle_set.update(cx, |state| state.toggle(&path));
                })}
            >{chevron}</span>
            <span style={vgui::css!{ color: var(--foreground); }}>{label}</span>
            <span style={vgui::css!{
                padding-left: 5px; padding-right: 5px; border-radius: 999px;
                background: var(--muted); color: var(--muted-foreground); font-size: 10px;
            }}>{kind}</span>
            {if let Some(st) = state_text {
                vgui::view!{ <span style={vgui::css!{ color: var(--muted-foreground); }}>{st}</span> }
            } else {
                vgui::view!{ <span></span> }
            }}
        </div>
    }
    .into_any_element()
}
