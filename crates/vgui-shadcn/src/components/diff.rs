//! Source-diff and merge-conflict review.
//!
//! [`diff_rows`] aligns old/new lines with `similar`. [`diff_viewer_state`]
//! renders a retained [`DiffState`] through GPUI's virtualized list, including
//! context folding, inline emphasis, syntax runs, annotations, decorations,
//! gutter markers and line callbacks.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    div, list, px, AnyElement, App, AppContext, Context, Entity, Focusable, FontWeight,
    HighlightStyle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseUpEvent,
    ParentElement, Render, StatefulInteractiveElement, Styled, StyledText, UnderlineStyle, Window,
};
use vgui::{__var_color, next_auto_id};

pub use vgui_base::components::code_editor::{Language, TokenKind};
pub use vgui_base::components::diff::{
    diff_lines, diff_rows, parse_conflicts, split_source, DiffAnnotation, DiffCell, DiffContext,
    DiffDecoration, DiffGutterMarker, DiffKind, DiffLayout, DiffLine, DiffLinePosition,
    DiffLineRange, DiffMode, DiffRow, DiffSide, DiffSpanHighlight, DiffState, DiffViewItem,
};

fn line_bg(kind: DiffKind) -> gpui::Hsla {
    match kind {
        DiffKind::Delete => gpui::hsla(0.0, 0.7, 0.94, 1.0),
        DiffKind::Insert => gpui::hsla(0.33, 0.5, 0.93, 1.0),
        DiffKind::Replace => gpui::hsla(0.08, 0.65, 0.94, 1.0),
        DiffKind::Equal => gpui::hsla(0., 0., 1., 0.0),
    }
}

fn line_accent(kind: DiffKind) -> gpui::Hsla {
    match kind {
        DiffKind::Delete => gpui::hsla(0.0, 0.65, 0.45, 1.0),
        DiffKind::Insert => gpui::hsla(0.33, 0.5, 0.35, 1.0),
        DiffKind::Replace => gpui::hsla(0.08, 0.65, 0.42, 1.0),
        DiffKind::Equal => __var_color("--muted-foreground", Some(gpui::hsla(0., 0., 0.4, 1.))),
    }
}

fn syntax_color(kind: TokenKind) -> gpui::Hsla {
    match kind {
        TokenKind::Keyword => gpui::hsla(0.73, 0.55, 0.62, 1.0),
        TokenKind::String => gpui::hsla(0.36, 0.5, 0.38, 1.0),
        TokenKind::Comment => gpui::hsla(0.0, 0.0, 0.5, 1.0),
        TokenKind::Number => gpui::hsla(0.07, 0.7, 0.5, 1.0),
        TokenKind::Function => gpui::hsla(0.58, 0.65, 0.45, 1.0),
        TokenKind::Type => gpui::hsla(0.5, 0.5, 0.42, 1.0),
    }
}

fn cell_highlights(
    state: &DiffState,
    position: &DiffLinePosition,
    cell: &DiffCell,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let text = &cell.text;
    let kind = cell.kind;
    let mut highlights = Vec::new();
    for token in state.syntax_tokens(position) {
        if token.range.end <= text.len() {
            highlights.push((
                token.range.clone(),
                HighlightStyle {
                    color: Some(syntax_color(token.kind)),
                    font_style: (token.kind == TokenKind::Comment)
                        .then_some(gpui::FontStyle::Italic),
                    ..Default::default()
                },
            ));
        }
    }
    let emphasis = match kind {
        DiffKind::Delete => gpui::hsla(0.0, 0.75, 0.80, 1.0),
        DiffKind::Insert => gpui::hsla(0.33, 0.6, 0.78, 1.0),
        _ => gpui::hsla(0.58, 0.6, 0.82, 1.0),
    };
    for range in &cell.inline {
        highlights.push((
            range.clone(),
            HighlightStyle {
                background_color: Some(emphasis),
                font_weight: Some(FontWeight::SEMIBOLD),
                ..Default::default()
            },
        ));
    }
    for highlight in state.highlights_for(position) {
        if highlight.span.end <= text.len() {
            highlights.push((
                highlight.span.clone(),
                HighlightStyle {
                    background_color: highlight.background,
                    color: highlight.foreground,
                    underline: highlight.underlined.then(|| UnderlineStyle {
                        thickness: px(1.),
                        color: highlight.foreground,
                        wavy: false,
                    }),
                    ..Default::default()
                },
            ));
        }
    }
    highlights.sort_by_key(|(range, _)| (range.start, range.end));
    let mut merged: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    for (range, style) in highlights {
        if range.is_empty() {
            continue;
        }
        if let Some((previous, previous_style)) = merged.last_mut() {
            if previous.end == range.start && *previous_style == style {
                previous.end = range.end;
                continue;
            }
            if previous.start <= range.start && previous.end >= range.end {
                continue;
            }
        }
        merged.push((range, style));
    }
    merged
}

fn line_number(cell: &DiffCell) -> String {
    cell.line_no
        .map(|number| number.to_string())
        .unwrap_or_default()
}

fn newline_marker(cell: &DiffCell) -> &'static str {
    if cell.missing_newline && cell.line_no.is_some() {
        " ⏎"
    } else {
        ""
    }
}

struct CellConfig {
    side: DiffSide,
    unified: bool,
}

fn render_cell(
    entity: &Entity<DiffState>,
    state: &DiffState,
    row: &DiffRow,
    cell: &DiffCell,
    config: CellConfig,
) -> AnyElement {
    let fg = __var_color("--foreground", Some(gpui::hsla(0., 0., 0.1, 1.)));
    let muted = __var_color("--muted-foreground", Some(gpui::hsla(0., 0., 0.48, 1.)));
    let position = cell
        .line_no
        .map(|line| DiffLinePosition::new(config.side, line));
    let background = position
        .as_ref()
        .and_then(|position| {
            state
                .decorations_for(position)
                .last()
                .and_then(|d| d.background)
        })
        .unwrap_or_else(|| {
            if cell.is_blank() {
                gpui::hsla(0., 0., 0.97, 0.55)
            } else {
                line_bg(cell.kind)
            }
        });
    let marker = position
        .as_ref()
        .map(|position| state.markers_for(position))
        .unwrap_or_default();
    let annotation_count = position
        .as_ref()
        .map(|position| state.annotations_for(position).len())
        .unwrap_or(0);
    let click_position = position.clone();
    let add_position = position.clone();
    let click_entity = entity.clone();
    let add_entity = entity.clone();

    let mut gutter = div()
        .w(px(46.))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .justify_end()
        .pr_1()
        .text_size(px(10.5))
        .text_color(if cell.is_blank() {
            muted
        } else {
            line_accent(cell.kind)
        })
        .child(line_number(cell));
    if !marker.is_empty() {
        gutter = gutter.child(div().pl_1().text_size(px(9.)).child(
            if marker.iter().any(|m| !m.label.is_empty()) {
                marker
                    .iter()
                    .map(|m| m.label.as_str())
                    .collect::<Vec<_>>()
                    .join("")
            } else {
                "●".to_string()
            },
        ));
    } else if annotation_count > 0 {
        gutter = gutter.child(div().pl_1().text_size(px(9.)).child("◆"));
    }

    let sign = match cell.kind {
        DiffKind::Insert => "+",
        DiffKind::Delete => "-",
        _ => " ",
    };
    let text = if cell.text.is_empty() {
        " ".to_string()
    } else {
        format!("{}{}", cell.text, newline_marker(cell))
    };
    let text_style = gpui::TextStyle {
        color: fg,
        font_family: "monospace".into(),
        font_size: px(12.).into(),
        ..Default::default()
    };
    let highlights = position
        .as_ref()
        .map(|position| cell_highlights(state, position, cell))
        .unwrap_or_default();
    let code = StyledText::new(text).with_default_highlights(&text_style, highlights);

    let mut content = div()
        .min_w_0()
        .flex_1()
        .flex_row()
        .items_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .child(
            div()
                .w(px(16.))
                .flex_shrink_0()
                .text_color(line_accent(cell.kind))
                .font_weight(FontWeight::BOLD)
                .child(if cell.is_blank() { " " } else { sign }),
        )
        .child(div().min_w_0().child(code));

    if let Some(position) = add_position {
        content = content.on_mouse_down(MouseButton::Right, move |_event, _window, cx| {
            add_entity.update(cx, |state, cx| {
                state.request_annotation(position.clone(), cx)
            });
        });
    }

    let line_key = position
        .as_ref()
        .map(|position| position.line as usize)
        .unwrap_or(0);
    let lane_id = (entity.entity_id().as_u64() as usize)
        .wrapping_mul(31)
        .wrapping_add(line_key << 2)
        .wrapping_add(config.side as usize);
    let mut lane = div()
        .id(("diff-lane", lane_id))
        .min_w_0()
        .h(px(24.))
        .flex_row()
        .items_center()
        .bg(background);
    if config.unified {
        lane = lane.child(gutter).child(content);
    } else {
        lane = lane
            .flex_1()
            .flex_basis(px(0.))
            .border_r_1()
            .border_color(__var_color("--border", Some(gpui::hsla(0., 0., 0.88, 1.))))
            .child(gutter)
            .child(content);
    }
    if let Some(position) = click_position {
        lane = lane.cursor_pointer().on_mouse_up(
            MouseButton::Left,
            move |event: &MouseUpEvent, _window, cx| {
                if event.modifiers.alt {
                    click_entity.update(cx, |state, cx| {
                        state.request_annotation(position.clone(), cx)
                    });
                } else {
                    click_entity.update(cx, |state, cx| state.click_line(position.clone(), cx));
                }
            },
        );
    }
    lane.into_any_element()
}

fn render_annotation(state: &DiffState, position: &DiffLinePosition) -> AnyElement {
    let bg = __var_color("--muted", Some(gpui::hsla(0., 0., 0.96, 1.)));
    let fg = __var_color("--muted-foreground", Some(gpui::hsla(0., 0., 0.35, 1.)));
    let text = state
        .annotations_for(position)
        .into_iter()
        .map(|annotation| annotation.text.clone())
        .collect::<Vec<_>>()
        .join("\n");
    div()
        .h(px(24.))
        .w_full()
        .px_3()
        .flex()
        .items_center()
        .bg(bg)
        .text_size(px(11.))
        .text_color(fg)
        .child(format!("↳ {text}"))
        .into_any_element()
}

fn render_fold(entity: &Entity<DiffState>, start: usize, len: usize) -> AnyElement {
    let entity = entity.clone();
    let border = __var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.)));
    div()
        .id(("diff-fold", next_auto_id()))
        .h(px(24.))
        .w_full()
        .px_3()
        .flex()
        .items_center()
        .bg(__var_color("--muted", Some(gpui::hsla(0., 0., 0.97, 1.))))
        .text_size(px(11.))
        .text_color(__var_color(
            "--muted-foreground",
            Some(gpui::hsla(0., 0., 0.42, 1.)),
        ))
        .border_y_1()
        .border_color(border)
        .cursor_pointer()
        .on_click(move |_event, _window, cx| {
            entity.update(cx, |state, cx| state.toggle_fold(start, cx));
        })
        .child(format!("⋯ {len} unchanged lines · click to expand"))
        .into_any_element()
}

/// Props for [`diff_viewer_state`].
#[derive(Clone)]
pub struct DiffViewerProps {
    pub state: Entity<DiffState>,
    pub height: f32,
    pub show_header: bool,
    pub language: Option<Language>,
}

impl DiffViewerProps {
    pub fn new(state: Entity<DiffState>) -> Self {
        Self {
            state,
            height: 420.,
            show_header: true,
            language: None,
        }
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(48.);
        self
    }

    pub fn show_header(mut self, show: bool) -> Self {
        self.show_header = show;
        self
    }

    pub fn language(mut self, language: Language) -> Self {
        self.language = Some(language);
        self
    }
}

struct DiffSurface {
    entity: Entity<DiffState>,
    height: f32,
    show_header: bool,
    subscription: Option<gpui::Subscription>,
}

impl Render for DiffSurface {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = self.entity.clone();
        if self.subscription.is_none() {
            self.subscription = Some(cx.observe(&entity, |_this, _entity, cx| cx.notify()));
        }
        let snapshot = entity.read(cx);
        let layout = snapshot.layout();
        let split_ratio = snapshot.split_ratio();
        let items = snapshot.shared_view_items();
        let list_state = snapshot.list().clone();
        let focus = snapshot.focus_handle(cx);
        let border = __var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.)));
        let header_bg = __var_color("--muted", Some(gpui::hsla(0., 0., 0.95, 1.)));
        let fg = __var_color("--foreground", Some(gpui::hsla(0., 0., 0.1, 1.)));

        let render_entity = entity.clone();

        let body = list(list_state, move |index, _window, cx| {
            let Some(item) = items.get(index).cloned() else {
                return div().into_any_element();
            };
            let state = render_entity.read(cx);
            match item {
                DiffViewItem::Row(row_index) => {
                    state.note_rendered_row();
                    let Some(row) = state.row_at(row_index).cloned() else {
                        return div().h(px(24.)).into_any_element();
                    };
                    let old = render_cell(
                        &render_entity,
                        state,
                        &row,
                        &row.old,
                        CellConfig {
                            side: DiffSide::Old,
                            unified: layout == DiffLayout::Unified,
                        },
                    );
                    let new = render_cell(
                        &render_entity,
                        state,
                        &row,
                        &row.new,
                        CellConfig {
                            side: DiffSide::New,
                            unified: layout == DiffLayout::Unified,
                        },
                    );
                    let row_element = if layout == DiffLayout::Split {
                        let old = div().flex_grow(split_ratio).child(old);
                        let new = div().flex_grow(1. - split_ratio).child(new);
                        div()
                            .w_full()
                            .h(px(24.))
                            .flex_row()
                            .child(old)
                            .child(new)
                            .into_any_element()
                    } else if row.kind == DiffKind::Insert {
                        new
                    } else {
                        old
                    };
                    row_element
                }
                DiffViewItem::Line {
                    row: row_index,
                    side,
                } => {
                    state.note_rendered_row();
                    let Some(row) = state.row_at(row_index).cloned() else {
                        return div().h(px(24.)).into_any_element();
                    };
                    let cell = row.cell(side);
                    let line_element = render_cell(
                        &render_entity,
                        state,
                        &row,
                        cell,
                        CellConfig {
                            side,
                            unified: true,
                        },
                    );
                    line_element
                }
                DiffViewItem::Fold { start, len } => render_fold(&render_entity, start, len),
                DiffViewItem::Annotation(position) => render_annotation(state, &position),
            }
        })
        .w_full()
        .h(px(
            (self.height - if self.show_header { 34. } else { 2. }).max(24.)
        ))
        .with_sizing_behavior(gpui::ListSizingBehavior::Infer);
        let toggle_entity = entity.clone();
        let expand_entity = entity.clone();
        let mut root = div()
            .id(("diff-viewer", entity.entity_id()))
            .w_full()
            .flex()
            .flex_col()
            .border_1()
            .border_color(border)
            .rounded(px(vgui::__var_number("--radius", Some(6.))))
            .overflow_hidden()
            .track_focus(&focus)
            .on_key_down(move |event: &KeyDownEvent, _window, cx| {
                if event.keystroke.key == "enter" {
                    toggle_entity.update(cx, |state, cx| state.toggle_layout(cx));
                } else if event.keystroke.key == "e" && event.keystroke.modifiers.platform {
                    expand_entity.update(cx, |state, cx| state.expand_all(cx));
                }
            });

        if self.show_header {
            let header_entity = entity.clone();
            let expand = entity.clone();
            let is_split = layout == DiffLayout::Split;
            root = root.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .w_full()
                    .h(px(34.))
                    .px_2()
                    .gap_2()
                    .bg(header_bg)
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(fg)
                            .child("Diff"),
                    )
                    .child(
                        div()
                            .id(("diff-expand", entity.entity_id()))
                            .px_2()
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .text_size(px(11.))
                            .text_color(fg)
                            .border_1()
                            .border_color(border)
                            .rounded(px(4.))
                            .cursor_pointer()
                            .on_click(move |_event, _window, cx| {
                                expand.update(cx, |state, cx| state.expand_all(cx));
                            })
                            .child("Expand all"),
                    )
                    .child(
                        div()
                            .id(("diff-layout", entity.entity_id()))
                            .w(px(96.))
                            .px_2()
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .text_size(px(12.))
                            .text_color(fg)
                            .border_1()
                            .border_color(border)
                            .rounded(px(4.))
                            .cursor_pointer()
                            .on_mouse_up(MouseButton::Left, move |_event, _window, cx| {
                                header_entity.update(cx, |state, cx| state.toggle_layout(cx));
                            })
                            .child(if is_split { "Split: on" } else { "Unified" }),
                    ),
            );
        }

        root.child(body).into_any_element()
    }
}

/// Render a retained diff state with the default height and header.
pub fn diff_viewer_state(state: Entity<DiffState>) -> AnyElement {
    diff_viewer_props(DiffViewerProps::new(state))
}

/// Render a retained diff state with explicit presentation options.
pub fn diff_viewer_props(props: DiffViewerProps) -> AnyElement {
    if let Some(language) = props.language {
        vgui::__with_root_cx(|cx| {
            props.state.update(cx, |state, cx| {
                state.set_language(Some(language), cx);
            });
        });
    }
    let surface = vgui::__with_root_cx(|cx| {
        cx.new(|_| DiffSurface {
            entity: props.state,
            height: props.height,
            show_header: props.show_header,
            subscription: None,
        })
    });
    surface.into_any_element()
}

fn transient_state(old: String, new: String) -> Entity<DiffState> {
    vgui::__get_or_create_view(move |cx| cx.new(|cx| DiffState::new(old, new, cx)))
}

/// Render a unified diff between two texts using a retained virtual list.
pub fn diff_viewer(old: &str, new: &str) -> AnyElement {
    let state = transient_state(old.to_owned(), new.to_owned());
    vgui::__with_root_cx(|cx| {
        state.update(cx, |state, cx| {
            state.set_source(old, new, cx);
            state.set_layout(DiffLayout::Unified, cx);
        });
    });
    diff_viewer_props(DiffViewerProps::new(state).show_header(false))
}

/// Stateful diff widget with a clickable unified/split mode toggle.
pub struct DiffEditor;

impl DiffEditor {
    /// Render the diff. Clicking the header toggles unified vs split layout.
    pub fn render(old: String, new: String) -> (AnyElement, vgui::ReadSignal<bool>) {
        let state = transient_state(old.clone(), new.clone());
        vgui::__with_root_cx(|cx| {
            state.update(cx, |state, cx| {
                state.set_source(old, new, cx);
            });
        });
        let mode = DiffMode::new();
        let sync_mode = mode.clone();
        vgui::__with_root_cx(|cx| {
            cx.observe(&state, move |_, state, cx| {
                let split = state.read(cx).layout() == DiffLayout::Split;
                sync_mode.set_split(split, cx);
            })
            .detach();
        });
        let element = diff_viewer_props(DiffViewerProps::new(state).height(260.));
        (element, mode.read_signal())
    }
}

/// Render merge-conflict regions side by side.
pub fn conflict_viewer(text: &str) -> AnyElement {
    let conflicts = vgui_base::components::diff::parse_conflicts(text);
    let border = __var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.)));
    let fg = __var_color("--foreground", Some(gpui::hsla(0., 0., 0.1, 1.)));
    let red = gpui::hsla(0.0, 0.65, 0.45, 1.0);
    let green = gpui::hsla(0.33, 0.5, 0.35, 1.0);

    let mut col = div().flex().flex_col().w_full().gap_2();
    for conflict in &conflicts {
        let mut ours = div()
            .flex_1()
            .border_1()
            .border_color(border)
            .text_size(px(12.5))
            .font_family("monospace")
            .text_color(fg);
        for line in &conflict.ours {
            ours = ours.child(
                div()
                    .bg(line_bg(DiffKind::Delete))
                    .text_color(red)
                    .child(line.clone()),
            );
        }
        let mut theirs = div()
            .flex_1()
            .border_1()
            .border_color(border)
            .text_size(px(12.5))
            .font_family("monospace")
            .text_color(fg);
        for line in &conflict.theirs {
            theirs = theirs.child(
                div()
                    .bg(line_bg(DiffKind::Insert))
                    .text_color(green)
                    .child(line.clone()),
            );
        }
        col = col.child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .gap_2()
                .child(ours)
                .child(theirs),
        );
    }
    col.into_any_element()
}
