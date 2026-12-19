//! Lexical and editable source-code views.
//!
//! The read-only [`code_editor`] entry renders highlighted source without
//! creating editor state. [`editable_code_editor`] / [`code_editor_entity`]
//! expose the rope-backed [`EditorState`], local provider SPI, search/replace,
//! multiple carets and IME input. The lexer is intentionally single-pass;
//! semantic tokens supplied by a provider override its colors.

use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    canvas, div, hsla, px, AnyElement, App, AppContext, Context, ElementInputHandler, Entity,
    Focusable, FontStyle, HighlightStyle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, Render, StatefulInteractiveElement, Styled,
    StyledText, UnderlineStyle, Window,
};
use vgui::__var_color;
pub use vgui_base::components::code_editor::{
    editor_entity, find_matches, tokenize, BufferPosition, CodeAction, CodeActionProvider,
    CodeActionState, Completion, CompletionProvider, CompletionState, DefinitionLocation,
    DefinitionProvider, Diagnostic, DiagnosticProvider, DiagnosticSeverity, DocumentColor,
    DocumentColorProvider, DocumentFormattingProvider, EditorPosition, EditorRange, EditorSnapshot,
    EditorState, FoldRange, FoldingRangeProvider, HoverInfo, HoverProvider, HoverState, InlayHint,
    InlayHintProvider, Language, SearchFocus, SearchOptions, SearchState, Selection, SemanticToken,
    SemanticTokenProvider, TextBuffer, TextEdit, Token, TokenKind,
};

fn highlight(kind: TokenKind) -> HighlightStyle {
    let color = match kind {
        TokenKind::Keyword => hsla(0.73, 0.55, 0.62, 1.0),
        TokenKind::String => hsla(0.36, 0.5, 0.38, 1.0),
        TokenKind::Comment => hsla(0.0, 0.0, 0.5, 1.0),
        TokenKind::Number => hsla(0.07, 0.7, 0.5, 1.0),
        TokenKind::Function => hsla(0.58, 0.65, 0.45, 1.0),
        TokenKind::Type => hsla(0.5, 0.5, 0.42, 1.0),
    };
    HighlightStyle {
        color: Some(color),
        font_style: if kind == TokenKind::Comment {
            Some(FontStyle::Italic)
        } else {
            None
        },
        ..Default::default()
    }
}

fn text_style(window: &Window) -> gpui::TextStyle {
    let mut style = window.text_style();
    style.font_family = "monospace".into();
    style.font_size = px(13.).into();
    style.color = __var_color("--foreground", Some(hsla(0., 0., 0.12, 1.)));
    style
}

fn colors() -> EditorColors {
    EditorColors {
        border: __var_color("--border", Some(hsla(0., 0., 0.85, 1.))),
        bg: __var_color("--muted", Some(hsla(0., 0., 0.97, 1.))),
        fg: __var_color("--foreground", Some(hsla(0., 0., 0.12, 1.))),
        gutter: __var_color("--muted-foreground", Some(hsla(0., 0., 0.5, 1.))),
        accent: __var_color("--primary", Some(hsla(0.62, 0.7, 0.5, 1.))),
    }
}

struct EditorColors {
    border: gpui::Hsla,
    bg: gpui::Hsla,
    fg: gpui::Hsla,
    gutter: gpui::Hsla,
    accent: gpui::Hsla,
}

/// Render source as a read-only, highlighted code view.
pub fn code_editor(source: impl Into<String>, lang: Language) -> AnyElement {
    let source = source.into();
    let per_line = tokenize(&source, lang);
    let colors = colors();
    let style = gpui::TextStyle {
        color: colors.fg,
        font_family: "monospace".into(),
        font_size: px(13.).into(),
        ..Default::default()
    };

    let mut body = div().flex().flex_col().w_full().py_2().bg(colors.bg);
    for (idx, (line, tokens)) in source.lines().zip(per_line.iter()).enumerate() {
        let highlights = tokens
            .iter()
            .map(|token| (token.range.clone(), highlight(token.kind)))
            .collect::<Vec<_>>();
        let rendered = if line.is_empty() {
            StyledText::new(" ").with_default_highlights(&style, None)
        } else {
            StyledText::new(line.to_string()).with_default_highlights(&style, highlights)
        };
        let row = div()
            .flex()
            .flex_row()
            .w_full()
            .child(
                div()
                    .w(px(48.))
                    .flex_shrink_0()
                    .font_family("monospace")
                    .text_size(px(13.))
                    .text_color(colors.gutter)
                    .child(format!("{}", idx + 1)),
            )
            .child(div().flex_1().child(rendered));
        body = body.child(row);
    }

    div()
        .w_full()
        .border_1()
        .border_color(colors.border)
        .rounded(px(vgui::__var_number("--radius", Some(6.))))
        .child(body)
        .into_any_element()
}

/// Presentation and behavior options for an editable code editor.
pub struct EditorProps {
    pub state: Entity<EditorState>,
    pub language: Language,
    pub readonly: bool,
    pub disabled: bool,
    pub height: f32,
    pub line_height: f32,
    pub font_size: f32,
    pub show_line_numbers: bool,
    pub show_fold_controls: bool,
    pub on_change: Option<Rc<dyn Fn(&str, &mut App)>>,
    pub on_open_definition: Option<Rc<dyn Fn(&DefinitionLocation, &mut App)>>,
}

impl EditorProps {
    pub fn new(state: Entity<EditorState>) -> Self {
        Self {
            state,
            language: Language::Rust,
            readonly: false,
            disabled: false,
            height: 360.,
            line_height: 20.,
            font_size: 13.,
            show_line_numbers: true,
            show_fold_controls: true,
            on_change: None,
            on_open_definition: None,
        }
    }

    pub fn language(mut self, language: Language) -> Self {
        self.language = language;
        self
    }
    pub fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(40.);
        self
    }
    pub fn on_change(mut self, callback: impl Fn(&str, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(callback));
        self
    }
    pub fn on_open_definition(
        mut self,
        callback: impl Fn(&DefinitionLocation, &mut App) + 'static,
    ) -> Self {
        self.on_open_definition = Some(Rc::new(callback));
        self
    }
}

/// Retrieve the persistent editor entity for this render slot.
pub fn code_editor_entity(source: impl Into<String>, language: Language) -> Entity<EditorState> {
    let source = source.into();
    editor_entity(move |cx| {
        EditorState::new(cx)
            .with_text(source)
            .with_language(language)
    })
}

/// Render an editable editor with explicit props.
pub fn editable_code_editor(props: EditorProps) -> AnyElement {
    let state = props.state.clone();
    vgui::__with_root_cx(|cx| {
        state.update(cx, |editor, cx| {
            editor.set_language(props.language);
            editor.set_readonly(props.readonly);
            editor.set_disabled(props.disabled);
            if let Some(callback) = props.on_change {
                editor.on_change(move |text, cx| callback(text, cx));
            }
            if let Some(callback) = props.on_open_definition {
                editor.on_open_definition(move |location, cx| callback(location, cx));
            }
            editor.ensure_provider_requests(cx);
        })
    });
    let surface = vgui::__with_root_cx(|cx| {
        cx.new(|_| EditorSurface {
            state,
            height: props.height,
            line_height: props.line_height,
            font_size: props.font_size,
            show_line_numbers: props.show_line_numbers,
            show_fold_controls: props.show_fold_controls,
        })
    });
    gpui::div()
        .id(("editable-code-editor", surface.entity_id()))
        .child(surface)
        .into_any_element()
}

/// Convenience entry preserving the old simple read-only signature while
/// creating editable state for the advanced entry.
pub fn code_editor_with_state(source: impl Into<String>, language: Language) -> AnyElement {
    let state = code_editor_entity(source, language);
    editable_code_editor(EditorProps::new(state).language(language))
}

struct EditorSurface {
    state: Entity<EditorState>,
    height: f32,
    line_height: f32,
    font_size: f32,
    show_line_numbers: bool,
    show_fold_controls: bool,
}

impl Render for EditorSurface {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        state.update(cx, |state, _| state.clamp_selections());
        let snapshot = state.read(cx);
        snapshot.rendered_lines.set(0);
        let colors = colors();
        let text_style = gpui::TextStyle {
            color: colors.fg,
            font_family: "monospace".into(),
            font_size: px(self.font_size).into(),
            ..text_style(window)
        };
        let visible_lines = snapshot.visible_line_indices();
        let tokens = tokenize(&snapshot.text(), snapshot.language);
        let buffer = snapshot.buffer.clone();
        let folded = snapshot.folded.clone();
        let fold_ends: BTreeMap<usize, usize> = snapshot
            .folding_ranges()
            .into_iter()
            .map(|range| (range.start_line, range.end_line))
            .collect();
        let search_matches = snapshot.search.matches.clone();
        let current_match = snapshot
            .search
            .current
            .and_then(|i| search_matches.get(i).cloned());
        let diagnostics = snapshot.diagnostics.clone();
        let semantic = snapshot.semantic_tokens.clone();
        let hints = snapshot.inlay_hints.clone();
        let colors_for_document = snapshot.colors.clone();
        let selections = snapshot.selections.clone();
        let marked = snapshot.marked.clone();
        let primary = snapshot.primary();
        let focus = snapshot.focus_handle.clone();
        let scroll = snapshot.scroll_handle.clone();
        let line_height = self.line_height;
        let gutter_width = if self.show_line_numbers { 52. } else { 12. };
        let show_folds = self.show_fold_controls;
        let show_line_numbers = self.show_line_numbers;
        let entity = state.clone();
        let fold_state = state.clone();
        let click_lines_source = visible_lines.clone();
        let rendered_lines = snapshot.rendered_lines.clone();
        let paint_diagnostics = diagnostics.clone();

        let mut list = gpui::uniform_list(
            ("editor-lines", state.entity_id()),
            visible_lines.len(),
            move |range, _window, _cx| {
                range
                    .filter_map(|visible_index| {
                        rendered_lines.set(rendered_lines.get() + 1);
                        let line = *visible_lines.get(visible_index)?;
                        let line_range = buffer.line_range(line);
                        let text = buffer.slice(line_range.clone());
                        let display_text = if text.is_empty() {
                            " ".to_string()
                        } else {
                            text.clone()
                        };
                        let mut highlights = Vec::new();

                        for token in tokens.get(line).into_iter().flatten() {
                            let token_range = line_range.start + token.range.start
                                ..line_range.start + token.range.end;
                            if ranges_overlap(&token_range, &line_range) {
                                highlights.push((
                                    token_range.start - line_range.start
                                        ..token_range.end - line_range.start,
                                    highlight(token.kind),
                                ));
                            }
                        }
                        for token in &semantic {
                            if ranges_overlap(&token.range, &line_range) {
                                let start =
                                    token.range.start.max(line_range.start) - line_range.start;
                                let end = token.range.end.min(line_range.end) - line_range.start;
                                if start < end {
                                    highlights.push((
                                        start..end,
                                        HighlightStyle {
                                            color: Some(semantic_color(&token.token_type)),
                                            ..Default::default()
                                        },
                                    ));
                                }
                            }
                        }
                        for diagnostic in &paint_diagnostics {
                            if ranges_overlap(&diagnostic.range, &line_range) {
                                let start =
                                    diagnostic.range.start.max(line_range.start) - line_range.start;
                                let end =
                                    diagnostic.range.end.min(line_range.end) - line_range.start;
                                if start < end {
                                    highlights.push((
                                        start..end,
                                        HighlightStyle {
                                            underline: Some(UnderlineStyle {
                                                thickness: px(1.),
                                                color: Some(diagnostic_color(diagnostic.severity)),
                                                wavy: true,
                                            }),
                                            ..Default::default()
                                        },
                                    ));
                                }
                            }
                        }
                        for matched in &search_matches {
                            if ranges_overlap(matched, &line_range) {
                                let start = matched.start.max(line_range.start) - line_range.start;
                                let end = matched.end.min(line_range.end) - line_range.start;
                                if start < end {
                                    highlights.push((
                                        start..end,
                                        HighlightStyle {
                                            background_color: Some(hsla(0.13, 0.9, 0.7, 0.45)),
                                            ..Default::default()
                                        },
                                    ));
                                }
                            }
                        }
                        if let Some(current) = &current_match {
                            if ranges_overlap(current, &line_range) {
                                let start = current.start.max(line_range.start) - line_range.start;
                                let end = current.end.min(line_range.end) - line_range.start;
                                if start < end {
                                    highlights.push((
                                        start..end,
                                        HighlightStyle {
                                            background_color: Some(hsla(0.08, 0.9, 0.55, 0.65)),
                                            ..Default::default()
                                        },
                                    ));
                                }
                            }
                        }
                        for selection in &selections {
                            let selected = selection.range();
                            if ranges_overlap(&selected, &line_range) {
                                let start = selected.start.max(line_range.start) - line_range.start;
                                let end = selected.end.min(line_range.end) - line_range.start;
                                if start < end {
                                    highlights.push((
                                        start..end,
                                        HighlightStyle {
                                            background_color: Some(hsla(0.6, 0.8, 0.6, 0.35)),
                                            ..Default::default()
                                        },
                                    ));
                                }
                            }
                        }
                        if let Some(marked) = &marked {
                            if ranges_overlap(marked, &line_range) {
                                let start = marked.start.max(line_range.start) - line_range.start;
                                let end = marked.end.min(line_range.end) - line_range.start;
                                if start < end {
                                    highlights.push((
                                        start..end,
                                        HighlightStyle {
                                            underline: Some(UnderlineStyle {
                                                thickness: px(1.),
                                                color: Some(colors.fg),
                                                wavy: false,
                                            }),
                                            ..Default::default()
                                        },
                                    ));
                                }
                            }
                        }

                        let inlay = hints
                            .iter()
                            .filter(|hint| line_range.contains(&hint.position))
                            .map(|hint| {
                                div()
                                    .pl_1()
                                    .pr_1()
                                    .text_size(px(11.))
                                    .text_color(colors.gutter)
                                    .child(hint.label.clone())
                            })
                            .collect::<Vec<_>>();
                        let color_swatches = colors_for_document
                            .iter()
                            .filter(|color| ranges_overlap(&color.range, &line_range))
                            .map(|color| {
                                let [r, g, b, a] = color.rgba;
                                div().w(px(10.)).h(px(10.)).rounded(px(2.)).bg(gpui::rgba(
                                    ((r.clamp(0., 1.) * 255.) as u32) << 24
                                        | ((g.clamp(0., 1.) * 255.) as u32) << 16
                                        | ((b.clamp(0., 1.) * 255.) as u32) << 8
                                        | (a.clamp(0., 1.) * 255.) as u32,
                                ))
                            })
                            .collect::<Vec<_>>();

                        let gutter = if show_line_numbers {
                            let fold = fold_ends.get(&line).is_some();
                            let folded = folded.contains(&line);
                            Some(
                                div()
                                    .w(px(44.))
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_row()
                                    .justify_end()
                                    .gap_1()
                                    .text_color(colors.gutter)
                                    .child(format!("{}", line + 1))
                                    .when(show_folds && fold, |row| {
                                        row.child(
                                            div()
                                                .id((
                                                    "fold",
                                                    (fold_state.entity_id().as_u64() as usize)
                                                        ^ line,
                                                ))
                                                .child(if folded { "▶" } else { "▼" })
                                                .on_mouse_down(MouseButton::Left, {
                                                    let state = fold_state.clone();
                                                    move |_, _, cx| {
                                                        state.update(cx, |state, cx| {
                                                            state.toggle_fold(line, cx)
                                                        });
                                                    }
                                                }),
                                        )
                                    }),
                            )
                        } else {
                            None
                        };

                        let row = div()
                            .h(px(line_height))
                            .flex()
                            .flex_row()
                            .items_center()
                            .w_full()
                            .when(
                                primary.head >= line_range.start && primary.head <= line_range.end,
                                |row| row.bg(hsla(0.6, 0.2, 0.9, 0.08)),
                            )
                            .children(gutter)
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .whitespace_nowrap()
                                    .child(
                                        StyledText::new(display_text.clone())
                                            .with_default_highlights(
                                                &text_style,
                                                vgui::normalize_highlights(
                                                    highlights,
                                                    display_text.len(),
                                                ),
                                            ),
                                    )
                                    .children(inlay)
                                    .children(color_swatches),
                            );
                        Some(row.into_any_element())
                    })
                    .collect()
            },
        )
        .track_scroll(&scroll)
        .w_full()
        .h(px(self.height - 56.))
        .flex_1();

        let click_lines = click_lines_source
            .iter()
            .map(|line| {
                let range = snapshot.buffer.line_range(*line);
                (range.clone(), snapshot.buffer.slice(range))
            })
            .collect::<Vec<_>>();
        let state_for_keys = state.clone();
        let state_for_mouse = state.clone();
        let entity_for_input = entity.clone();
        let focus_for_input = focus.clone();
        let line_height_px = px(line_height);
        let char_width = self.font_size * 0.6;
        let gutter_width = if self.show_line_numbers { 52. } else { 12. };
        let mut root = div()
            .id(("editor-root", state.entity_id()))
            .track_focus(&focus)
            .focusable()
            .relative()
            .w_full()
            .h(px(self.height))
            .bg(colors.bg)
            .border_1()
            .border_color(colors.border)
            .rounded(px(6.))
            .overflow_hidden()
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                handle_key(&state_for_keys, event, window, cx);
            })
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, _window, cx| {
                    let visible_index = ((event.position.y - px(1.)) / line_height_px)
                        .floor()
                        .max(0.) as usize;
                    let Some((range, text)) = click_lines.get(visible_index) else {
                        return;
                    };
                    let column = ((f32::from(event.position.x) - gutter_width) / char_width).max(0.)
                        as usize;
                    let offset = text
                        .char_indices()
                        .nth(column)
                        .map(|(index, _)| range.start + index)
                        .unwrap_or(range.end);
                    if event.modifiers.control || event.modifiers.platform {
                        state_for_mouse.update(cx, |state, cx| {
                            state.move_cursor(offset, event.modifiers.shift);
                            state.request_definitions(cx);
                        });
                    } else if event.modifiers.alt {
                        state_for_mouse.update(cx, |state, _| state.add_caret(offset));
                    } else {
                        state_for_mouse.update(cx, |state, cx| {
                            state.move_cursor(offset, event.modifiers.shift);
                            cx.notify();
                        });
                    }
                },
            );

        if snapshot.search.open {
            root = root.child(search_panel(
                &state,
                &snapshot.search,
                snapshot.search_focus,
                &colors,
            ));
        }
        root = root.child(list);
        if snapshot.completion.open && !snapshot.completion.items.is_empty() {
            root = root.child(completion_panel(&state, &colors));
        }
        if snapshot.actions.open && !snapshot.actions.actions.is_empty() {
            root = root.child(actions_panel(&state, &colors));
        }
        if let Some(hover) = &snapshot.hover.info {
            root = root.child(
                div()
                    .absolute()
                    .top(px(30.))
                    .left(px(gutter_width))
                    .max_w(px(460.))
                    .p_2()
                    .bg(gpui::white())
                    .border_1()
                    .border_color(colors.border)
                    .rounded(px(4.))
                    .text_size(px(12.))
                    .child(hover.markdown.clone()),
            );
        }
        if let Some(message) = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.range.contains(&primary.head))
        {
            root = root.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .px_2()
                    .py_1()
                    .text_size(px(11.))
                    .text_color(diagnostic_color(message.severity))
                    .child(message.message.clone()),
            );
        }

        root.child(canvas(
            move |_bounds, _window, _cx| {},
            move |bounds, _state, window, cx| {
                if focus_for_input.is_focused(window) {
                    window.handle_input(
                        &focus_for_input,
                        ElementInputHandler::new(bounds, entity_for_input.clone()),
                        cx,
                    );
                }
            },
        ))
    }
}

fn ranges_overlap(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

fn semantic_color(token_type: &str) -> gpui::Hsla {
    match token_type {
        "function" | "method" => hsla(0.58, 0.65, 0.45, 1.),
        "type" | "class" | "struct" | "enum" => hsla(0.5, 0.55, 0.4, 1.),
        "variable" | "parameter" => hsla(0.62, 0.35, 0.35, 1.),
        "keyword" => hsla(0.73, 0.55, 0.62, 1.),
        "string" => hsla(0.36, 0.5, 0.38, 1.),
        "comment" => hsla(0., 0., 0.5, 1.),
        _ => hsla(0.55, 0.4, 0.45, 1.),
    }
}

fn diagnostic_color(severity: DiagnosticSeverity) -> gpui::Hsla {
    match severity {
        DiagnosticSeverity::Error => hsla(0., 0.8, 0.5, 1.),
        DiagnosticSeverity::Warning => hsla(0.1, 0.8, 0.5, 1.),
        DiagnosticSeverity::Information => hsla(0.58, 0.7, 0.5, 1.),
        DiagnosticSeverity::Hint => hsla(0.35, 0.4, 0.5, 1.),
    }
}

fn search_panel(
    state: &Entity<EditorState>,
    search: &SearchState,
    search_focus: SearchFocus,
    colors: &EditorColors,
) -> AnyElement {
    let query = search.query.clone();
    let replacement = search.replacement.clone();
    let replace_open = search.replace_open;
    let count = search.matches.len();
    let current = search.current.map(|i| i + 1).unwrap_or(0);
    let field = |value: String, focus: SearchFocus, placeholder: &'static str| {
        let state = state.clone();
        div()
            .id(("search-field", focus as usize))
            .min_w(px(150.))
            .px_2()
            .py_1()
            .bg(gpui::white())
            .border_1()
            .border_color(colors.border)
            .rounded(px(3.))
            .child(if value.is_empty() {
                placeholder.to_string()
            } else {
                value
            })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                state.update(cx, |state, cx| state.set_search_focus(focus, cx));
            })
    };
    let button = |label: &'static str, action: Box<dyn Fn(&mut App)>| {
        div()
            .id(label)
            .px_2()
            .py_1()
            .cursor_pointer()
            .child(label)
            .on_mouse_down(MouseButton::Left, move |_, _, cx| action(cx))
    };

    let mut panel = div()
        .absolute()
        .top(px(4.))
        .right(px(8.))
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .bg(colors.bg)
        .border_1()
        .border_color(colors.border)
        .rounded(px(4.))
        .text_size(px(12.))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_1()
                .items_center()
                .child(field(query, SearchFocus::Query, "Find"))
                .child(format!("{current}/{count}"))
                .child(button("Aa", {
                    let state = state.clone();
                    Box::new(move |cx| {
                        state.update(cx, |state, cx| state.toggle_search_case(cx));
                    })
                }))
                .child(button("W", {
                    let state = state.clone();
                    Box::new(move |cx| {
                        state.update(cx, |state, cx| state.toggle_search_word(cx));
                    })
                }))
                .child(button("↑", {
                    let state = state.clone();
                    Box::new(move |cx| state.update(cx, |state, cx| state.find_next(true, cx)))
                }))
                .child(button("↓", {
                    let state = state.clone();
                    Box::new(move |cx| state.update(cx, |state, cx| state.find_next(false, cx)))
                }))
                .child(button("×", {
                    let state = state.clone();
                    Box::new(move |cx| {
                        state.update(cx, |state, cx| state.close_search(cx));
                    })
                })),
        );
    if replace_open {
        panel = panel.child(
            div()
                .flex()
                .flex_row()
                .gap_1()
                .child(field(replacement, SearchFocus::Replacement, "Replace"))
                .child(button("Replace", {
                    let state = state.clone();
                    Box::new(move |cx| state.update(cx, |state, cx| state.replace_current(cx)))
                }))
                .child(button("All", {
                    let state = state.clone();
                    Box::new(move |cx| state.update(cx, |state, cx| state.replace_all(cx)))
                })),
        );
    }
    panel.into_any_element()
}

fn completion_panel(state: &Entity<EditorState>, colors: &EditorColors) -> AnyElement {
    let items =
        vgui::__with_root_cx(|cx| state.read_with(cx, |state, _| state.completion.items.clone()));
    let mut panel = div()
        .absolute()
        .top(px(48.))
        .left(px(56.))
        .min_w(px(220.))
        .max_h(px(180.))
        .bg(gpui::white())
        .border_1()
        .border_color(colors.border)
        .rounded(px(4.));
    for (index, item) in items.into_iter().take(12).enumerate() {
        let state = state.clone();
        panel = panel.child(
            div()
                .id(("completion", index))
                .px_2()
                .py_1()
                .flex()
                .flex_col()
                .child(item.label.clone())
                .when_some(item.detail, |row, detail| {
                    row.text_size(px(10.))
                        .text_color(colors.gutter)
                        .child(detail)
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    state.update(cx, |state, cx| state.apply_completion(index, cx));
                }),
        );
    }
    panel.into_any_element()
}

fn actions_panel(state: &Entity<EditorState>, colors: &EditorColors) -> AnyElement {
    let actions =
        vgui::__with_root_cx(|cx| state.read_with(cx, |state, _| state.actions.actions.clone()));
    let mut panel = div()
        .absolute()
        .top(px(48.))
        .left(px(56.))
        .min_w(px(220.))
        .bg(gpui::white())
        .border_1()
        .border_color(colors.border)
        .rounded(px(4.));
    for (index, action) in actions.into_iter().enumerate() {
        let state = state.clone();
        panel = panel.child(
            div()
                .id(("code-action", index))
                .px_2()
                .py_1()
                .child(action.title)
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    state.update(cx, |state, cx| state.apply_code_action(index, cx));
                }),
        );
    }
    panel.into_any_element()
}

fn handle_key(
    state: &Entity<EditorState>,
    event: &KeyDownEvent,
    _window: &mut Window,
    cx: &mut App,
) {
    let key = event.keystroke.key.as_str();
    let mods = &event.keystroke.modifiers;
    let command = mods.control || mods.platform;
    state.update(cx, |state, cx| {
        if state.search_focus != SearchFocus::Editor {
            match key {
                "escape" => state.close_transient_ui(),
                "backspace" => state.search_backspace(cx),
                "enter" if state.search_focus == SearchFocus::Query => {
                    state.find_next(mods.shift, cx)
                }
                "tab" => {
                    state.search_focus = if state.search_focus == SearchFocus::Query {
                        SearchFocus::Replacement
                    } else {
                        SearchFocus::Editor
                    };
                    cx.notify();
                }
                _ if event.keystroke.key_char.is_some() && !command => {
                    if let Some(text) = &event.keystroke.key_char {
                        state.edit_search_field(text, cx);
                    }
                }
                _ => {}
            }
            return;
        }

        if command && key == "z" {
            if mods.shift {
                state.redo(cx);
            } else {
                state.undo(cx);
            }
        } else if command && key == "y" {
            state.redo(cx);
        } else if command && key == "a" {
            state.select_all();
            cx.notify();
        } else if command && key == "f" {
            state.search.open = true;
            state.search_focus = SearchFocus::Query;
            cx.notify();
        } else if command && key == "h" {
            state.search.open = true;
            state.search.replace_open = true;
            state.search_focus = SearchFocus::Replacement;
            cx.notify();
        } else if key == "f3" {
            state.find_next(mods.shift, cx);
        } else if key == "escape" {
            state.close_transient_ui();
            cx.notify();
        } else if command && key == " " {
            state.request_completion(cx);
        } else if command && key == "." {
            state.request_code_actions(cx);
        } else if key == "f12" {
            state.request_definitions(cx);
        } else if mods.alt && (key == "up" || key == "down") {
            state.duplicate_caret_vertical(key == "down");
            cx.notify();
        } else if state.completion.open {
            match key {
                "down" | "up" => {
                    let len = state.completion.items.len();
                    if len > 0 {
                        let delta = if key == "down" { 1 } else { len - 1 };
                        state.completion.selected = (state.completion.selected + delta) % len;
                        cx.notify();
                    }
                }
                "enter" | "tab" => state.apply_completion(state.completion.selected, cx),
                _ => {}
            }
        } else if state.actions.open && key == "enter" {
            state.apply_code_action(state.actions.selected, cx);
        } else {
            match key {
                "backspace" => state.delete_direction(false, command, cx),
                "delete" => state.delete_direction(true, command, cx),
                "left" | "right" => {
                    state.history_group_open = false;
                    let heads: Vec<usize> = state
                        .selections
                        .iter()
                        .map(|selection| match (key, command) {
                            ("left", true) => state.previous_word(selection.head),
                            ("right", true) => state.next_word(selection.head),
                            ("left", false) => state.previous_char(selection.head),
                            _ => state.next_char(selection.head),
                        })
                        .collect();
                    for (selection, head) in state.selections.iter_mut().zip(heads) {
                        selection.head = head;
                        if !mods.shift {
                            selection.anchor = selection.head;
                        }
                    }
                    cx.notify();
                }
                "up" | "down" if mods.alt => {}
                "up" | "down" => state.move_vertical(key == "down", mods.shift),
                "home" | "end" => state.move_to_line_edge(key == "end", command, mods.shift),
                "enter" => {
                    let indent = state.indentation(state.primary().head);
                    state.replace_selections(&format!("\n{indent}"), false, cx);
                }
                "tab" => {
                    if !state.readonly {
                        if !mods.shift {
                            state.replace_selections("    ", false, cx);
                        }
                    }
                }
                "space" if !command => state.insert(" ", cx),
                _ => {
                    // Printable input arrives through `EntityInputHandler`
                    // (`replace_text_in_range`); handling `key_char` here would
                    // insert every character twice.
                }
            }
        }
    });
}
