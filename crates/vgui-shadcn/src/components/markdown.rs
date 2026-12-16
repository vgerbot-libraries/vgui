//! Native Markdown rendering.
//!
//! A small, dependency-free CommonMark subset is parsed to [`Block`]s /
//! [`Span`]s ([`Markdown::parse`]) and rendered to gpui elements
//! ([`Markdown::render`], or the [`markdown`] convenience function).
//!
//! Supported syntax:
//! - headings `#`..`######`
//! - paragraphs and hard line breaks inside a paragraph
//! - fenced code blocks ```` ``` ````
//! - bullet (`-`/`*`/`+`) and numbered (`1.`) lists
//! - blockquote `>`
//! - thematic break `---`
//! - inline `**bold**`, `*italic*`/`_italic_`, `` `code` ``, `[link](url)`

use gpui::{div, px, AnyElement, FontWeight, IntoElement, ParentElement, Styled};
use vgui::__var_color;

pub use vgui_base::components::markdown::{Block, Span};

use vgui_base::components::markdown::Markdown as ParsedMarkdown;

/// Parsed Markdown document with shadcn's gpui renderer.
#[derive(Clone, Debug, PartialEq)]
pub struct Markdown {
    parsed: ParsedMarkdown,
}

impl Markdown {
    /// Parse a Markdown source string.
    pub fn parse(src: &str) -> Self {
        Self {
            parsed: ParsedMarkdown::parse(src),
        }
    }

    /// The parsed block tree.
    pub fn blocks(&self) -> &[Block] {
        self.parsed.blocks()
    }

    /// Number of top-level blocks.
    pub fn len(&self) -> usize {
        self.parsed.len()
    }

    /// Whether the document has no blocks.
    pub fn is_empty(&self) -> bool {
        self.parsed.is_empty()
    }

    /// Render to a gpui element.
    pub fn render(&self) -> AnyElement {
        render_blocks(self.blocks(), 0)
    }
}

/// Parse and render Markdown in one call.
pub fn markdown(src: impl Into<String>) -> AnyElement {
    Markdown::parse(&src.into()).render()
}

// ── Rendering ──────────────────────────────────────────────────────────────

fn render_blocks(blocks: &[Block], depth: usize) -> AnyElement {
    let mut col = div().flex().flex_col().gap_1();
    if depth == 0 {
        col = col.w_full();
    }
    for block in blocks {
        col = col.child(render_block(block, depth));
    }
    col.into_any_element()
}

fn render_block(block: &Block, depth: usize) -> AnyElement {
    let foreground = __var_color("--foreground", Some(gpui::hsla(0., 0., 0.1, 1.)));
    let muted = __var_color("--muted-foreground", Some(gpui::hsla(0., 0., 0.4, 1.)));
    let border = __var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.)));

    match block {
        Block::Heading(level, spans) => {
            let size = match level {
                1 => px(26.),
                2 => px(22.),
                3 => px(19.),
                4 => px(17.),
                _ => px(15.),
            };
            let mut h = div()
                .text_size(size)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(foreground)
                .mt_1();
            h = render_inline_into(h, spans, true);
            h.into_any_element()
        }
        Block::Paragraph(spans) => {
            let mut p = div()
                .flex()
                .flex_wrap()
                .text_size(px(14.))
                .text_color(foreground);
            p = render_inline_into(p, spans, false);
            p.into_any_element()
        }
        Block::CodeBlock(code) => div()
            .w_full()
            .bg(__var_color("--muted", Some(gpui::hsla(0., 0., 0.95, 1.))))
            .border_1()
            .border_color(border)
            .rounded(px(vgui::__var_number("--radius", Some(6.))))
            .px_3()
            .py_2()
            .text_size(px(13.))
            .text_color(foreground)
            .font_family("monospace")
            .child(code.clone())
            .into_any_element(),
        Block::Quote(children) => div()
            .border_l_2()
            .border_color(border)
            .pl_3()
            .text_color(muted)
            .child(render_blocks(children, depth + 1))
            .into_any_element(),
        Block::List { ordered, items } => {
            let mut list = div().flex().flex_col().gap_1().pl_1();
            for (idx, item) in items.iter().enumerate() {
                let bullet = if *ordered {
                    format!("{}. ", idx + 1)
                } else {
                    "• ".to_string()
                };
                let mut row = div()
                    .flex()
                    .flex_row()
                    .text_size(px(14.))
                    .text_color(foreground);
                row = row
                    .child(div().text_color(muted).child(bullet))
                    .child(render_spans(item, false));
                list = list.child(row);
            }
            list.into_any_element()
        }
        Block::Divider => div()
            .w_full()
            .h(px(1.))
            .bg(border)
            .my_1()
            .into_any_element(),
    }
}

fn render_inline_into<E: ParentElement + Styled>(parent: E, spans: &[Span], _strong: bool) -> E {
    let mut el = parent;
    for span in spans {
        el = el.child(render_span(span));
    }
    el
}

fn render_spans(spans: &[Span], _strong: bool) -> AnyElement {
    let mut row = div().flex().flex_row().flex_wrap().items_center();
    for span in spans {
        row = row.child(render_span(span));
    }
    row.into_any_element()
}

fn render_span(span: &Span) -> AnyElement {
    let foreground = __var_color("--foreground", Some(gpui::hsla(0., 0., 0.1, 1.)));
    let primary = __var_color("--primary", Some(gpui::hsla(0.6, 0.6, 0.45, 1.)));
    let border = __var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.)));

    match span {
        Span::Text(t) => div()
            .text_color(foreground)
            .child(t.clone())
            .into_any_element(),
        Span::Bold(inner) => div()
            .font_weight(FontWeight::BOLD)
            .text_color(foreground)
            .child(render_spans(inner, true))
            .into_any_element(),
        Span::Italic(inner) => div()
            .italic()
            .text_color(foreground)
            .child(render_spans(inner, false))
            .into_any_element(),
        Span::Code(code) => div()
            .font_family("monospace")
            .text_size(px(12.5))
            .bg(__var_color("--muted", Some(gpui::hsla(0., 0., 0.95, 1.))))
            .border_1()
            .border_color(border)
            .rounded(px(4.))
            .px_1()
            .text_color(foreground)
            .child(code.clone())
            .into_any_element(),
        Span::Link { label, url } => div()
            .text_color(primary)
            .underline()
            .child(format!("{label} <{url}>"))
            .into_any_element(),
    }
}
