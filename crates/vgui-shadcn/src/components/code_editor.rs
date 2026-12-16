//! Lightweight code editor view with lexical syntax highlighting.
//!
//! A small dependency-free lexer ([`tokenize`]) classifies source into
//! keywords, strings, comments, numbers, function calls and types for a few
//! common languages, and [`code_editor`] renders every line through gpui's
//! [`StyledText`] highlight runs (with per-token color and italic comments).
//! Block comments carry across lines.
//!
//! Scope: this is a single-pass lexical highlighter for display, not a
//! parser or semantic analyzer — it deliberately makes no claim of semantic
//! or language-server-level analysis.

use gpui::{
    div, hsla, px, AnyElement, FontStyle, HighlightStyle, IntoElement, ParentElement, Styled,
    StyledText,
};
use vgui::__var_color;

pub use vgui_base::components::code_editor::{tokenize, Highlighter, Language, Token, TokenKind};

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

/// Render source as a read-only, highlighted code view.
pub fn code_editor(source: impl Into<String>, lang: Language) -> AnyElement {
    let source = source.into();
    let per_line = tokenize(&source, lang);

    let border = __var_color("--border", Some(hsla(0., 0., 0.85, 1.)));
    let bg = __var_color("--muted", Some(hsla(0., 0., 0.97, 1.)));
    let fg = __var_color("--foreground", Some(hsla(0., 0., 0.12, 1.)));
    let gutter = __var_color("--muted-foreground", Some(hsla(0., 0., 0.5, 1.)));

    let text_style = gpui::TextStyle {
        color: fg,
        font_family: "monospace".into(),
        font_size: px(13.).into(),
        ..Default::default()
    };

    let mut body = div().flex().flex_col().w_full().py_2().bg(bg);

    for (idx, (line, tokens)) in source.lines().zip(per_line.iter()).enumerate() {
        let highlights = tokens
            .iter()
            .map(|t| (t.range.clone(), highlight(t.kind)))
            .collect::<Vec<_>>();

        let rendered = if line.is_empty() {
            StyledText::new(" ").with_default_highlights(&text_style, None)
        } else {
            StyledText::new(line.to_string()).with_default_highlights(&text_style, highlights)
        };

        let row = div()
            .flex()
            .flex_row()
            .w_full()
            .child(
                div()
                    .w(px(40.))
                    .flex_shrink_0()
                    .font_family("monospace")
                    .text_size(px(13.))
                    .text_color(gutter)
                    .child(format!("{}", idx + 1)),
            )
            .child(div().flex_1().child(rendered));
        body = body.child(row);
    }

    div()
        .w_full()
        .border_1()
        .border_color(border)
        .rounded(px(vgui::__var_number("--radius", Some(6.))))
        .child(body)
        .into_any_element()
}
