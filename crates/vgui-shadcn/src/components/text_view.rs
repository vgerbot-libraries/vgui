//! Selectable Markdown/HTML text rendering.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    div, list, px, App, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    Render, StatefulInteractiveElement, Styled, StyledText, TextLayout, Window,
};

pub use vgui_base::components::text_view::{
    TextDocument, TextSelection, TextViewBlock, TextViewBlockKind, TextViewFormat, TextViewState,
};

use super::markdown::{foreground, highlight_for, inline_text};

/// Create a persistent text entity for use with [`text_view`].
pub fn text_view_state(
    source: impl Into<String>,
    format: TextViewFormat,
    cx: &mut App,
) -> Entity<TextViewState> {
    TextViewState::entity(source, format, cx)
}

/// Render a selectable text view. The entity must be retained by the caller;
/// `TextView::new` observes it and redraws after selection/append changes.
pub fn text_view(state: &Entity<TextViewState>) -> TextView {
    TextView::new(state.clone())
}

pub struct TextView {
    state: Entity<TextViewState>,
    focus: Option<FocusHandle>,
    observing: bool,
    layouts: Rc<RefCell<Vec<Option<TextLayout>>>>,
}

impl TextView {
    pub fn new(state: Entity<TextViewState>) -> Self {
        Self {
            state,
            focus: None,
            observing: false,
            layouts: Rc::new(RefCell::new(Vec::new())),
        }
    }
}

impl Focusable for TextView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone().expect("text view has been rendered")
    }
}

impl Render for TextView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.focus.get_or_insert_with(|| cx.focus_handle()).clone();
        if !self.observing {
            cx.observe(&self.state, |_, _, cx| cx.notify()).detach();
            self.observing = true;
        }
        let state = self.state.read(cx);
        let document = state.document();
        let list_state = state.list_state().clone();
        let selection = state.selection();
        let state_entity = self.state.clone();
        let layouts = self.layouts.clone();
        let count = document.blocks().len();
        if layouts.borrow().len() != count {
            layouts.borrow_mut().resize(count, None);
        }

        let mut root = div()
            .id(("vgui-text-view", self.state.entity_id()))
            .track_focus(&focus)
            .focusable()
            .text_color(foreground())
            .w_full()
            .h_full()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                let modifiers = &event.keystroke.modifiers;
                if modifiers.platform || modifiers.control {
                    match event.keystroke.key.as_str() {
                        "a" => this.state.update(cx, |state, cx| state.select_all(cx)),
                        "c" => {
                            this.state.update(cx, |state, cx| {
                                state.copy_selection(cx);
                            });
                        }
                        _ => {}
                    }
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" {
                    this.state.update(cx, |state, cx| state.clear_selection(cx));
                    cx.stop_propagation();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _event: &MouseUpEvent, _window, cx| {
                    this.state.update(cx, |state, _| state.end_selection());
                }),
            );

        let viewport = list(list_state, move |index, _window, _cx| {
            let state = state_entity.clone();
            let layouts = layouts.clone();
            let document = state.read(_cx).document().clone();
            let block = &document.blocks()[index];
            let local_selection =
                selection.and_then(|selection| document.block_selection(index, selection));
            let (text, runs) = inline_text(&block.spans);
            let mut highlights = runs
                .iter()
                .map(|run| {
                    (
                        run.range.clone(),
                        highlight_for(&run.style).highlight(gpui::HighlightStyle {
                            color: Some(foreground()),
                            ..Default::default()
                        }),
                    )
                })
                .collect::<Vec<_>>();
            if let Some(range) = local_selection {
                let boundaries = selection_boundaries(&text, range);
                for range in boundaries {
                    highlights.push((
                        range,
                        gpui::HighlightStyle {
                            background_color: Some(gpui::hsla(0.6, 0.65, 0.72, 0.42)),
                            ..Default::default()
                        },
                    ));
                }
                highlights.sort_by_key(|(range, _)| range.start);
                highlights = merge_highlights(highlights);
            }
            let styled = StyledText::new(text.clone()).with_highlights(highlights);
            layouts.borrow_mut()[index] = Some(styled.layout().clone());
            let layout = styled.layout().clone();
            let marker = marker_text(block);
            let content = div()
                .flex()
                .flex_row()
                .gap_2()
                .pl(px(
                    block.quote_depth as f32 * 12.0 + block.list_depth.unwrap_or(0) as f32 * 16.0
                ))
                .py_1()
                .child(
                    div()
                        .w(if marker.is_empty() { px(0.) } else { px(28.) })
                        .text_color(gpui::hsla(0., 0., 0.45, 1.))
                        .child(marker),
                )
                .child(styled);
            let mouse_state = state.clone();
            let mouse_layout = layout.clone();
            content
                .on_mouse_down(
                    MouseButton::Left,
                    move |event: &MouseDownEvent, _window, cx| {
                        let local = index_for(&mouse_layout, event.position);
                        mouse_state.update(cx, |state, cx| {
                            state.begin_selection(index, local, cx);
                        });
                        cx.stop_propagation();
                    },
                )
                .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
                    if !event
                        .pressed_button
                        .is_some_and(|button| button == MouseButton::Left)
                    {
                        return;
                    }
                    let local = index_for(&layout, event.position);
                    state.update(cx, |state, cx| state.extend_selection(index, local, cx));
                    cx.stop_propagation();
                })
                .into_any_element()
        })
        .w_full()
        .h_full();
        root = root.child(viewport);
        root
    }
}

fn marker_text(block: &TextViewBlock) -> String {
    if block.list_depth.is_none() {
        return String::new();
    }
    if let Some(checked) = block.task {
        return if checked { "☑".into() } else { "☐".into() };
    }
    block
        .ordinal
        .map(|ordinal| format!("{ordinal}."))
        .unwrap_or_else(|| "•".into())
}

fn index_for(layout: &TextLayout, position: gpui::Point<Pixels>) -> usize {
    layout
        .index_for_position(position)
        .unwrap_or_else(|index| index)
}

fn selection_boundaries(
    text: &str,
    selected: std::ops::Range<usize>,
) -> Vec<std::ops::Range<usize>> {
    if selected.is_empty() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut start = selected.start;
    let mut line_start = start;
    for (offset, ch) in text.char_indices() {
        if ch == '\n' && offset >= selected.start && offset <= selected.end {
            ranges.push(line_start.min(offset)..offset);
            line_start = offset + 1;
            start = line_start;
        }
    }
    let end = selected.end.min(text.len());
    if start < end || ranges.is_empty() {
        ranges.push(start..end);
    }
    ranges
}

fn merge_highlights(
    highlights: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)>,
) -> Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> {
    // Selection backgrounds are emitted after text styles. GPUI requires
    // sorted, non-overlapping ranges, so split at every boundary and choose
    // the selection style where present.
    let mut boundaries = vec![0usize];
    for (range, _) in &highlights {
        boundaries.push(range.start);
        boundaries.push(range.end);
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    let text_len = highlights
        .iter()
        .map(|(range, _)| range.end)
        .max()
        .unwrap_or(0);
    if !boundaries.contains(&text_len) {
        boundaries.push(text_len);
        boundaries.sort_unstable();
    }
    let mut output = Vec::new();
    for pair in boundaries.windows(2) {
        let range = pair[0]..pair[1];
        if range.is_empty() {
            continue;
        }
        let mut style = gpui::HighlightStyle::default();
        for (highlight_range, highlight) in &highlights {
            if highlight_range.start <= range.start && range.end <= highlight_range.end {
                style = style.highlight(highlight.clone());
            }
        }
        output.push((range, style));
    }
    output
}
