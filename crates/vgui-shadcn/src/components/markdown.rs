//! CommonMark/GFM rendering with conservative HTML and safe link activation.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    div, img, px, AnyElement, App, FontWeight, HighlightStyle, InteractiveElement, IntoElement,
    MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage,
    StyledText,
};
use vgui::__var_color;

use vgui_base::components::markdown::Markdown as ParsedMarkdown;
pub use vgui_base::components::markdown::{
    Block, ListItem, SourceRange, Span, TableAlignment, TableCell, TableRow,
};

pub type LinkActivateHandler = Rc<dyn Fn(&str, &mut App)>;
pub type TaskToggleHandler = Rc<dyn Fn(Vec<usize>, bool, &mut App)>;

/// Optional application callbacks. No navigation or mutation occurs when the
/// corresponding callback is absent.
#[derive(Clone, Default)]
pub struct MarkdownHandlers {
    pub on_link_activate: Option<LinkActivateHandler>,
    /// Path of item indices from the outer list to the toggled item.
    pub on_task_toggle: Option<TaskToggleHandler>,
}

/// Parsed Markdown document with shadcn's gpui renderer.
#[derive(Clone, Debug, PartialEq)]
pub struct Markdown {
    parsed: ParsedMarkdown,
    handlers: MarkdownHandlers,
}

impl Markdown {
    pub fn parse(src: &str) -> Self {
        Self {
            parsed: ParsedMarkdown::parse(src),
            handlers: MarkdownHandlers::default(),
        }
    }

    pub fn html(src: &str) -> Self {
        Self {
            parsed: ParsedMarkdown::html(src),
            handlers: MarkdownHandlers::default(),
        }
    }

    pub fn blocks(&self) -> &[Block] {
        self.parsed.blocks()
    }

    pub fn source_ranges(&self) -> &[SourceRange] {
        self.parsed.source_ranges()
    }

    pub fn len(&self) -> usize {
        self.parsed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parsed.is_empty()
    }

    pub fn on_link_activate(mut self, handler: impl Fn(&str, &mut App) + 'static) -> Self {
        self.handlers.on_link_activate = Some(Rc::new(handler));
        self
    }

    pub fn on_task_toggle(
        mut self,
        handler: impl Fn(Vec<usize>, bool, &mut App) + 'static,
    ) -> Self {
        self.handlers.on_task_toggle = Some(Rc::new(handler));
        self
    }

    pub fn handlers(mut self, handlers: MarkdownHandlers) -> Self {
        self.handlers = handlers;
        self
    }

    pub fn render(&self) -> AnyElement {
        render_blocks(self.blocks(), 0, &[], &self.handlers)
    }
}

impl std::fmt::Debug for MarkdownHandlers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MarkdownHandlers")
            .field("on_link_activate", &self.on_link_activate.is_some())
            .field("on_task_toggle", &self.on_task_toggle.is_some())
            .finish()
    }
}

impl PartialEq for MarkdownHandlers {
    fn eq(&self, other: &Self) -> bool {
        self.on_link_activate.is_some() == other.on_link_activate.is_some()
            && self.on_task_toggle.is_some() == other.on_task_toggle.is_some()
    }
}

/// Parse and render Markdown in one call.
pub fn markdown(src: impl Into<String>) -> AnyElement {
    Markdown::parse(&src.into()).render()
}

/// Parse and render Markdown with application callbacks.
pub fn markdown_with_handlers(src: impl Into<String>, handlers: MarkdownHandlers) -> AnyElement {
    Markdown::parse(&src.into()).handlers(handlers).render()
}

pub(super) fn foreground() -> gpui::Hsla {
    __var_color("--foreground", Some(gpui::hsla(0., 0., 0.1, 1.)))
}

fn muted() -> gpui::Hsla {
    __var_color("--muted-foreground", Some(gpui::hsla(0., 0., 0.4, 1.)))
}

fn border() -> gpui::Hsla {
    __var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.)))
}

fn primary() -> gpui::Hsla {
    __var_color("--primary", Some(gpui::hsla(0.6, 0.6, 0.45, 1.)))
}

fn code_background() -> gpui::Hsla {
    __var_color("--muted", Some(gpui::hsla(0., 0., 0.95, 1.)))
}

fn render_blocks(
    blocks: &[Block],
    depth: usize,
    path: &[usize],
    handlers: &MarkdownHandlers,
) -> AnyElement {
    let mut column = div().flex().flex_col().gap_1();
    if depth == 0 {
        column = column.w_full();
    }
    for (index, block) in blocks.iter().enumerate() {
        let mut block_path = path.to_vec();
        block_path.push(index);
        column = column.child(render_block(block, depth, &block_path, handlers));
    }
    column.into_any_element()
}

fn render_block(
    block: &Block,
    depth: usize,
    path: &[usize],
    handlers: &MarkdownHandlers,
) -> AnyElement {
    match block {
        Block::Heading(level, spans) => {
            let size = match level {
                1 => px(26.),
                2 => px(22.),
                3 => px(19.),
                4 => px(17.),
                _ => px(15.),
            };
            div()
                .text_size(size)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(foreground())
                .mt_1()
                .child(render_text(spans, TextStyle::Heading, handlers))
                .into_any_element()
        }
        Block::Paragraph(spans) => div()
            .text_size(px(14.))
            .text_color(foreground())
            .child(render_text(spans, TextStyle::Body, handlers))
            .into_any_element(),
        Block::CodeBlock { code, language, .. } => {
            let mut container = div()
                .id(("markdown-code", path_id(path)))
                .w_full()
                .bg(code_background())
                .border_1()
                .border_color(border())
                .rounded(px(vgui::__var_number("--radius", Some(6.))))
                .px_3()
                .py_2()
                .text_size(px(13.))
                .text_color(foreground())
                .font_family("monospace")
                .overflow_x_scroll();
            if let Some(language) = language.as_ref().filter(|language| !language.is_empty()) {
                container = container.child(
                    div()
                        .text_size(px(11.))
                        .text_color(muted())
                        .mb_1()
                        .child(language.clone()),
                );
            }
            container.child(code.clone()).into_any_element()
        }
        Block::Quote(children) => div()
            .border_l_2()
            .border_color(border())
            .pl_3()
            .text_color(muted())
            .child(render_blocks(children, depth + 1, path, handlers))
            .into_any_element(),
        Block::List {
            ordered,
            start,
            items,
        } => render_list(*ordered, *start, items, path, handlers),
        Block::Table {
            alignments,
            header,
            rows,
        } => {
            let mut table = div().flex().flex_col().min_w_full();
            table = table.child(render_table_row(header, alignments, true, handlers));
            for row in rows {
                table = table.child(render_table_row(row, alignments, false, handlers));
            }
            div()
                .id(("markdown-table", path_id(path)))
                .w_full()
                .overflow_x_scroll()
                .border_1()
                .border_color(border())
                .rounded(px(6.))
                .child(table)
                .into_any_element()
        }
        Block::FootnoteDefinition { number, blocks, .. } => div()
            .flex()
            .flex_row()
            .gap_2()
            .text_size(px(12.))
            .text_color(muted())
            .mt_2()
            .child(div().child(format!("[{number}]")))
            .child(render_blocks(blocks, depth + 1, path, handlers))
            .into_any_element(),
        Block::Divider => div()
            .w_full()
            .h(px(1.))
            .bg(border())
            .my_1()
            .into_any_element(),
        Block::Image {
            alt, url, title, ..
        } => render_image(alt, url, title.as_deref()),
    }
}

fn render_list(
    ordered: bool,
    start: u64,
    items: &[ListItem],
    path: &[usize],
    handlers: &MarkdownHandlers,
) -> AnyElement {
    let mut list = div().flex().flex_col().gap_1().pl_1();
    for (index, item) in items.iter().enumerate() {
        let mut item_path = path.to_vec();
        item_path.push(index);
        let ordinal = if ordered {
            format!("{}. ", start.saturating_add(index as u64))
        } else {
            "• ".to_string()
        };
        let marker = if let Some(checked) = item.task {
            let handler = handlers.on_task_toggle.clone();
            let task_path = item_path.clone();
            let checkbox = div()
                .text_size(px(14.))
                .text_color(if checked { primary() } else { muted() })
                .child(if checked { "☑ " } else { "☐ " });
            if let Some(handler) = handler {
                checkbox
                    .id(("markdown-task", path_id(&item_path)))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| handler(task_path[index..].to_vec(), !checked, cx))
                    .into_any_element()
            } else {
                checkbox.into_any_element()
            }
        } else {
            div().text_color(muted()).child(ordinal).into_any_element()
        };
        let mut body = div().flex().flex_col().gap_1().flex_1();
        for (block_index, block) in item.blocks.iter().enumerate() {
            let mut block_path = item_path.clone();
            block_path.push(block_index);
            body = body.child(render_block(block, 0, &block_path, handlers));
        }
        list = list.child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_1()
                .child(marker)
                .child(body),
        );
    }
    list.into_any_element()
}

fn path_id(path: &[usize]) -> usize {
    path.iter().fold(0usize, |hash, index| {
        hash.wrapping_mul(31).wrapping_add(*index + 1)
    })
}

fn render_table_row(
    row: &TableRow,
    alignments: &[TableAlignment],
    header: bool,
    handlers: &MarkdownHandlers,
) -> AnyElement {
    let mut rendered = div().flex().flex_row().w_full();
    for (index, cell) in row.cells.iter().enumerate() {
        let alignment = alignments.get(index).copied().unwrap_or_default();
        let mut container = div()
            .flex_1()
            .min_w(px(72.))
            .px_3()
            .py_2()
            .text_size(px(13.))
            .text_color(foreground());
        container = match alignment {
            TableAlignment::Center => container.text_center(),
            TableAlignment::Right => container.text_right(),
            _ => container.text_left(),
        };
        if header {
            container = container
                .font_weight(FontWeight::SEMIBOLD)
                .bg(code_background());
        }
        rendered =
            rendered.child(container.child(render_text(&cell.spans, TextStyle::Body, handlers)));
    }
    rendered
        .border_b_1()
        .border_color(border())
        .into_any_element()
}

fn render_image(alt: &str, url: &str, title: Option<&str>) -> AnyElement {
    let fallback_text = match (alt.is_empty(), title) {
        (true, Some(title)) => format!("{title} (image unavailable)"),
        (true, None) => "Image unavailable".to_string(),
        (false, Some(title)) if title != alt => format!("{alt}: {title} (image unavailable)"),
        (false, _) => format!("{alt} (image unavailable)"),
    };
    let fallback_alt = SharedString::from(fallback_text);
    img(url.to_string())
        .max_w_full()
        .h(px(180.))
        .with_fallback(move || {
            div()
                .text_color(muted())
                .child(fallback_alt.clone())
                .into_any_element()
        })
        .into_any_element()
}

#[derive(Clone, Copy)]
pub(super) enum TextStyle {
    Body,
    Heading,
}

#[derive(Clone, Default)]
pub(super) struct InlineStyle {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) strike: bool,
    pub(super) code: bool,
    pub(super) link: Option<(String, bool)>,
    pub(super) footnote: bool,
}

#[derive(Clone)]
pub(super) struct InlineRun {
    pub(super) range: Range<usize>,
    pub(super) style: InlineStyle,
}

pub(super) fn inline_text(spans: &[Span]) -> (String, Vec<InlineRun>) {
    fn visit(spans: &[Span], style: &InlineStyle, text: &mut String, runs: &mut Vec<InlineRun>) {
        let mut append =
            |value: &str, style: &InlineStyle, text: &mut String, runs: &mut Vec<InlineRun>| {
                let start = text.len();
                text.push_str(value);
                if start < text.len() {
                    runs.push(InlineRun {
                        range: start..text.len(),
                        style: style.clone(),
                    });
                }
            };
        for span in spans {
            match span {
                Span::Text(value) => append(value, style, text, runs),
                Span::LineBreak => append("\n", style, text, runs),
                Span::Bold(children) => {
                    let mut next = style.clone();
                    next.bold = true;
                    visit(children, &next, text, runs);
                }
                Span::Italic(children) => {
                    let mut next = style.clone();
                    next.italic = true;
                    visit(children, &next, text, runs);
                }
                Span::Strikethrough(children) => {
                    let mut next = style.clone();
                    next.strike = true;
                    visit(children, &next, text, runs);
                }
                Span::Code(code) => {
                    let mut next = style.clone();
                    next.code = true;
                    append(code, &next, text, runs);
                }
                Span::Link {
                    label, url, active, ..
                } => {
                    let mut next = style.clone();
                    next.link = Some((url.clone(), *active));
                    visit(label, &next, text, runs);
                }
                Span::Image { alt, .. } => append(alt, style, text, runs),
                Span::Footnote(number) => {
                    let mut next = style.clone();
                    next.footnote = true;
                    append(&format!("[{number}]"), &next, text, runs);
                }
            }
        }
    }
    let mut text = String::new();
    let mut runs = Vec::new();
    visit(spans, &InlineStyle::default(), &mut text, &mut runs);
    (text, runs)
}

pub(super) fn highlight_for(style: &InlineStyle) -> HighlightStyle {
    let mut highlight = HighlightStyle::default();
    if style.bold {
        highlight.font_weight = Some(FontWeight::BOLD);
    }
    if style.italic {
        highlight.font_style = Some(gpui::FontStyle::Italic);
    }
    if style.strike {
        highlight.strikethrough = Some(Default::default());
    }
    if style.code {
        highlight.background_color = Some(code_background());
    }
    if style.footnote {
        highlight.color = Some(primary());
        highlight.font_weight = Some(FontWeight::SEMIBOLD);
    }
    if let Some((_, active)) = &style.link {
        highlight.color = Some(if *active { primary() } else { muted() });
        highlight.underline = Some(Default::default());
    }
    highlight
}

fn render_text(spans: &[Span], style: TextStyle, handlers: &MarkdownHandlers) -> AnyElement {
    let (text, runs) = inline_text(spans);
    if text.is_empty() {
        return div().into_any_element();
    }
    let base = match style {
        TextStyle::Heading => HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            color: Some(foreground()),
            ..Default::default()
        },
        TextStyle::Body => HighlightStyle {
            color: Some(foreground()),
            ..Default::default()
        },
    };
    let highlights = runs
        .iter()
        .map(|run| {
            (
                run.range.clone(),
                base.clone().highlight(highlight_for(&run.style)),
            )
        })
        .collect::<Vec<_>>();
    let styled = StyledText::new(text).with_highlights(highlights);
    if handlers.on_link_activate.is_none()
        || !runs
            .iter()
            .any(|run| run.style.link.as_ref().is_some_and(|(_, active)| *active))
    {
        return styled.into_any_element();
    }
    let handler = handlers.on_link_activate.clone().expect("checked");
    let layout = styled.layout().clone();
    div()
        .cursor_pointer()
        .child(styled)
        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            let Ok(index) = layout.index_for_position(event.position) else {
                return;
            };
            let url = runs.iter().find_map(|run| {
                if run.range.start <= index && index <= run.range.end {
                    run.style
                        .link
                        .as_ref()
                        .filter(|(_, active)| *active)
                        .map(|(url, _)| url.clone())
                } else {
                    None
                }
            });
            if let Some(url) = url {
                handler(&url, cx);
            }
        })
        .into_any_element()
}
