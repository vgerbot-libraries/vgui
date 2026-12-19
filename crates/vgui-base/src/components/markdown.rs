//! CommonMark/GFM parsing and conservative HTML conversion.
//!
//! The renderer lives in the style crate. This module owns the inspectable
//! block tree, URL policy and top-level UTF-8 source ranges.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use html5ever::tendril::TendrilSink;
use html5ever::{parse_document, Attribute};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use pulldown_cmark::{Alignment, CowStr, Event, Options, Parser, Tag, TagEnd};

/// A UTF-8 byte range in the original source.
pub type SourceRange = Range<usize>;

/// Inline content.
#[derive(Clone, Debug, PartialEq)]
pub enum Span {
    Text(String),
    LineBreak,
    Bold(Vec<Span>),
    Italic(Vec<Span>),
    Strikethrough(Vec<Span>),
    Code(String),
    Link {
        label: Vec<Span>,
        url: String,
        title: Option<String>,
        /// Whether activation callbacks may open this URL. Dangerous URLs are
        /// shown as inert text instead of being removed.
        active: bool,
    },
    Image {
        alt: String,
        url: String,
        title: Option<String>,
        active: bool,
    },
    Footnote(u32),
}

impl Span {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }
}

/// One item in a list.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ListItem {
    pub blocks: Vec<Block>,
    /// `Some(checked)` for a task-list item.
    pub task: Option<bool>,
}

impl ListItem {
    pub fn spans(spans: Vec<Span>) -> Self {
        Self {
            blocks: vec![Block::Paragraph(spans)],
            task: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct TableCell {
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct TableRow {
    pub cells: Vec<TableCell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TableAlignment {
    #[default]
    None,
    Left,
    Center,
    Right,
}

/// Block-level content.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Span>),
    Paragraph(Vec<Span>),
    CodeBlock {
        code: String,
        language: Option<String>,
        source: Option<SourceRange>,
    },
    Quote(Vec<Block>),
    List {
        ordered: bool,
        /// First ordinal for an ordered list; normally 1 for bullets.
        start: u64,
        items: Vec<ListItem>,
    },
    Table {
        alignments: Vec<TableAlignment>,
        header: TableRow,
        rows: Vec<TableRow>,
    },
    FootnoteDefinition {
        number: u32,
        label: String,
        blocks: Vec<Block>,
    },
    Divider,
    Image {
        alt: String,
        url: String,
        title: Option<String>,
        active: bool,
    },
}

impl Block {
    pub fn code_text(&self) -> Option<&str> {
        match self {
            Self::CodeBlock { code, .. } => Some(code),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceBlock {
    pub range: SourceRange,
}

/// Parsed Markdown document.
#[derive(Clone, Debug, PartialEq)]
pub struct Markdown {
    blocks: Vec<Block>,
    source_ranges: Vec<SourceRange>,
    source_len: usize,
}

impl Markdown {
    /// Parse CommonMark with GFM tables, tasks, strikethrough and footnotes,
    /// plus sanitized HTML.
    pub fn parse(src: &str) -> Self {
        let options = Options::ENABLE_TABLES
            | Options::ENABLE_FOOTNOTES
            | Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_TASKLISTS;
        let mut broken_links = |_| None;
        let parser = Parser::new_with_broken_link_callback(src, options, Some(&mut broken_links));
        let mut builder = Builder::new();
        for (event, range) in parser.into_offset_iter() {
            builder.event(event, range);
        }
        builder.finish(src.len())
    }

    /// Parse a complete HTML document or fragment with the same whitelist.
    pub fn html(src: &str) -> Self {
        let dom = parse_document(RcDom::default(), Default::default()).one(src);
        let content = html_children(&dom.document);
        let mut blocks = content.blocks;
        if !content.spans.is_empty() {
            blocks.insert(0, Block::Paragraph(content.spans));
        }
        Markdown {
            source_ranges: vec![0..0; blocks.len()],
            source_len: src.len(),
            blocks,
        }
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Source ranges for ordinary top-level blocks followed by appended
    /// footnote definitions. HTML decoded by the standalone parser uses 0..0.
    pub fn source_ranges(&self) -> &[SourceRange] {
        &self.source_ranges
    }

    pub fn source_len(&self) -> usize {
        self.source_len
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn block_source<'a>(&self, src: &'a str, index: usize) -> Option<&'a str> {
        self.source_ranges
            .get(index)
            .and_then(|range| src.get(range.clone()))
    }
}

#[derive(Default)]
struct Frame {
    kind: FrameKind,
    blocks: Vec<Block>,
    spans: Vec<Span>,
    items: Vec<ListItem>,
    language: Option<String>,
    url: String,
    title: Option<String>,
    ordered: bool,
    start: u64,
    task: Option<bool>,
    alignments: Vec<TableAlignment>,
    header: TableRow,
    rows: Vec<TableRow>,
    row: TableRow,
    label: String,
    html: String,
    range: SourceRange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum FrameKind {
    #[default]
    Document,
    Paragraph,
    Heading(u8),
    Emphasis,
    Strong,
    Strike,
    Link,
    Image,
    Quote,
    List,
    Item,
    Code,
    Html,
    Footnote,
    Table,
    TableHead,
    TableRow,
    TableCell,
}

struct Builder {
    stack: Vec<Frame>,
    footnotes: BTreeMap<String, Vec<Block>>,
    footnote_numbers: HashMap<String, u32>,
    references: Vec<String>,
    next_footnote: u32,
    ranges: Vec<SourceRange>,
}

impl Builder {
    fn new() -> Self {
        Self {
            stack: vec![Frame::default()],
            footnotes: BTreeMap::new(),
            footnote_numbers: HashMap::new(),
            references: Vec::new(),
            next_footnote: 1,
            ranges: Vec::new(),
        }
    }

    fn event(&mut self, event: Event<'_>, range: SourceRange) {
        match event {
            Event::Start(tag) => self.start(tag, range),
            Event::End(tag) => self.end(tag, range),
            Event::Text(text) => self.text(text.into_string()),
            Event::Code(code) => self.inline(Span::Code(code.into_string())),
            Event::SoftBreak => self.text("\n".into()),
            Event::HardBreak => self.inline(Span::LineBreak),
            Event::Rule => self.block(Block::Divider, range),
            Event::TaskListMarker(checked) => {
                if let Some(item) = self.find_mut(FrameKind::Item) {
                    item.task = Some(checked);
                }
            }
            Event::Html(html) => {
                if let Some(frame) = self.find_mut(FrameKind::Html) {
                    frame.html.push_str(&html);
                } else {
                    self.html_block(&html, range);
                }
            }
            Event::InlineHtml(html) => self.inline_html(&html),
            Event::FootnoteReference(label) => {
                let label = label.into_string();
                let number = match self.footnote_numbers.get(&label) {
                    Some(number) => *number,
                    None => {
                        let number = self.next_footnote;
                        self.next_footnote += 1;
                        self.footnote_numbers.insert(label.clone(), number);
                        self.references.push(label);
                        number
                    }
                };
                self.inline(Span::Footnote(number));
            }
            Event::InlineMath(math) | Event::DisplayMath(math) => self.text(math.into_string()),
        }
    }

    fn find_mut(&mut self, kind: FrameKind) -> Option<&mut Frame> {
        self.stack.iter_mut().rev().find(|f| f.kind == kind)
    }

    fn start(&mut self, tag: Tag<'_>, range: SourceRange) {
        let simple = match tag {
            Tag::Paragraph => FrameKind::Paragraph,
            Tag::Heading { level, .. } => FrameKind::Heading(level as u8),
            Tag::BlockQuote(_) => FrameKind::Quote,
            Tag::Emphasis => FrameKind::Emphasis,
            Tag::Strong => FrameKind::Strong,
            Tag::Strikethrough => FrameKind::Strike,
            Tag::HtmlBlock => FrameKind::Html,
            Tag::CodeBlock(kind) => {
                let language = match kind {
                    pulldown_cmark::CodeBlockKind::Fenced(info) => info
                        .into_string()
                        .split_whitespace()
                        .next()
                        .map(str::to_string)
                        .filter(|s| !s.is_empty()),
                    pulldown_cmark::CodeBlockKind::Indented => None,
                };
                self.stack.push(Frame {
                    kind: FrameKind::Code,
                    language,
                    range,
                    ..Frame::default()
                });
                return;
            }
            Tag::List(start) => {
                self.stack.push(Frame {
                    kind: FrameKind::List,
                    ordered: start.is_some(),
                    start: start.unwrap_or(1),
                    range,
                    ..Frame::default()
                });
                return;
            }
            Tag::Item => {
                self.stack.push(Frame {
                    kind: FrameKind::Item,
                    range,
                    ..Frame::default()
                });
                return;
            }
            Tag::FootnoteDefinition(label) => {
                self.stack.push(Frame {
                    kind: FrameKind::Footnote,
                    label: label.into_string(),
                    range,
                    ..Frame::default()
                });
                return;
            }
            Tag::Table(alignments) => {
                self.stack.push(Frame {
                    kind: FrameKind::Table,
                    alignments: alignments.into_iter().map(alignment).collect(),
                    range,
                    ..Frame::default()
                });
                return;
            }
            Tag::TableHead => FrameKind::TableHead,
            Tag::TableRow => FrameKind::TableRow,
            Tag::TableCell => FrameKind::TableCell,
            Tag::Link {
                dest_url, title, ..
            } => {
                self.stack.push(Frame {
                    kind: FrameKind::Link,
                    url: dest_url.into_string(),
                    title: optional(title),
                    ..Frame::default()
                });
                return;
            }
            Tag::Image {
                dest_url, title, ..
            } => {
                self.stack.push(Frame {
                    kind: FrameKind::Image,
                    url: dest_url.into_string(),
                    title: optional(title),
                    ..Frame::default()
                });
                return;
            }
            _ => return,
        };
        self.stack.push(Frame {
            kind: simple,
            range,
            ..Frame::default()
        });
    }

    fn end(&mut self, end: TagEnd, range: SourceRange) {
        let kind = match end {
            TagEnd::Paragraph => FrameKind::Paragraph,
            TagEnd::Heading(level) => FrameKind::Heading(level as u8),
            TagEnd::BlockQuote(_) => FrameKind::Quote,
            TagEnd::Emphasis => FrameKind::Emphasis,
            TagEnd::Strong => FrameKind::Strong,
            TagEnd::Strikethrough => FrameKind::Strike,
            TagEnd::HtmlBlock => FrameKind::Html,
            TagEnd::CodeBlock => FrameKind::Code,
            TagEnd::List(_) => FrameKind::List,
            TagEnd::Item => FrameKind::Item,
            TagEnd::FootnoteDefinition => FrameKind::Footnote,
            TagEnd::Table => FrameKind::Table,
            TagEnd::TableHead => FrameKind::TableHead,
            TagEnd::TableRow => FrameKind::TableRow,
            TagEnd::TableCell => FrameKind::TableCell,
            TagEnd::Link => FrameKind::Link,
            TagEnd::Image => FrameKind::Image,
            _ => return,
        };
        if self.stack.last().map(|f| f.kind) != Some(kind) {
            return;
        }
        let frame = self.stack.pop().expect("checked frame");
        let range = if frame.range.start == 0 && frame.range.end == 0 {
            range
        } else {
            frame.range
        };
        match kind {
            FrameKind::Paragraph => {
                let mut spans = frame.spans;
                trim_spans(&mut spans);
                if !spans.is_empty() {
                    self.block(Block::Paragraph(spans), range);
                }
            }
            FrameKind::Heading(level) => {
                let mut spans = frame.spans;
                trim_spans(&mut spans);
                self.block(Block::Heading(level, spans), range);
            }
            FrameKind::Emphasis => self.inline(Span::Italic(frame.spans)),
            FrameKind::Strong => self.inline(Span::Bold(frame.spans)),
            FrameKind::Strike => self.inline(Span::Strikethrough(frame.spans)),
            FrameKind::Link => {
                let active = safe_url(&frame.url);
                self.inline(Span::Link {
                    label: frame.spans,
                    url: frame.url,
                    title: frame.title,
                    active,
                });
            }
            FrameKind::Image => {
                let alt = plain_text(&frame.spans);
                let active = safe_image_url(&frame.url);
                self.inline(Span::Image {
                    alt,
                    url: frame.url,
                    title: frame.title,
                    active,
                });
            }
            FrameKind::Code => self.block(
                Block::CodeBlock {
                    code: plain_text(&frame.spans),
                    language: frame.language,
                    source: Some(range.clone()),
                },
                range,
            ),
            FrameKind::Quote => self.block(Block::Quote(frame.blocks), range),
            FrameKind::Item => {
                let item = ListItem {
                    blocks: frame.blocks,
                    task: frame.task,
                };
                if let Some(list) = self.stack.last_mut() {
                    if list.kind == FrameKind::List {
                        list.items.push(item);
                    }
                }
            }
            FrameKind::List => self.block(
                Block::List {
                    ordered: frame.ordered,
                    start: frame.start,
                    items: frame.items,
                },
                range,
            ),
            FrameKind::Footnote => {
                self.footnotes.insert(frame.label, frame.blocks);
            }
            FrameKind::Table => self.block(
                Block::Table {
                    alignments: frame.alignments,
                    header: frame.header,
                    rows: frame.rows,
                },
                range,
            ),
            FrameKind::TableHead => {
                if let Some(table) = self.stack.last_mut() {
                    table.header = frame.row;
                }
            }
            FrameKind::TableRow => {
                if let Some(parent) = self.stack.last_mut() {
                    match parent.kind {
                        FrameKind::TableHead => parent.row = frame.row,
                        FrameKind::Table => parent.rows.push(frame.row),
                        _ => {}
                    }
                }
            }
            FrameKind::TableCell => {
                if let Some(parent) = self.stack.last_mut() {
                    match parent.kind {
                        FrameKind::TableRow => {
                            parent.row.cells.push(TableCell { spans: frame.spans })
                        }
                        FrameKind::TableHead => {
                            parent.row.cells.push(TableCell { spans: frame.spans })
                        }
                        _ => {}
                    }
                }
            }
            FrameKind::Html => {
                let parsed = Markdown::html(&frame.html);
                for block in parsed.blocks {
                    self.block(block, range.clone());
                }
            }
            FrameKind::Document => {}
        }
    }

    fn text(&mut self, text: String) {
        if !text.is_empty() {
            self.inline(Span::Text(text));
        }
    }

    fn inline(&mut self, span: Span) {
        const INLINE: &[FrameKind] = &[
            FrameKind::Paragraph,
            FrameKind::Heading(1),
            FrameKind::Heading(2),
            FrameKind::Heading(3),
            FrameKind::Heading(4),
            FrameKind::Heading(5),
            FrameKind::Heading(6),
            FrameKind::Emphasis,
            FrameKind::Strong,
            FrameKind::Strike,
            FrameKind::Link,
            FrameKind::Image,
            FrameKind::TableCell,
            FrameKind::Code,
        ];
        if let Some(frame) = self
            .stack
            .iter_mut()
            .rev()
            .find(|f| INLINE.contains(&f.kind) || matches!(f.kind, FrameKind::Heading(_)))
        {
            frame.spans.push(span);
        }
    }

    fn block(&mut self, block: Block, range: SourceRange) {
        if self.stack.iter().any(|f| f.kind == FrameKind::TableCell) {
            return;
        }
        if let Some(parent) = self.stack.iter_mut().rev().find(|f| {
            matches!(
                f.kind,
                FrameKind::Document | FrameKind::Quote | FrameKind::Item | FrameKind::Footnote
            )
        }) {
            parent.blocks.push(block);
            if parent.kind == FrameKind::Document {
                self.ranges.push(range);
            }
        }
    }

    fn html_block(&mut self, html: &str, range: SourceRange) {
        let parsed = Markdown::html(html);
        for block in parsed.blocks {
            self.block(block, range.clone());
        }
    }

    fn inline_html(&mut self, html: &str) {
        let trimmed = html.trim();
        if trimmed.starts_with("<!--") || trimmed.starts_with("<!") {
            return;
        }
        if let Some(name) = closing_tag_name(trimmed) {
            let kind = match name.as_str() {
                "b" | "strong" => FrameKind::Strong,
                "i" | "em" => FrameKind::Emphasis,
                "s" | "del" => FrameKind::Strike,
                "a" => FrameKind::Link,
                _ => return,
            };
            if self.stack.last().map(|f| f.kind) == Some(kind) {
                let range = 0..0;
                self.end(
                    match kind {
                        FrameKind::Strong => TagEnd::Strong,
                        FrameKind::Emphasis => TagEnd::Emphasis,
                        FrameKind::Strike => TagEnd::Strikethrough,
                        FrameKind::Link => TagEnd::Link,
                        _ => unreachable!(),
                    },
                    range,
                );
            }
            return;
        }
        let Some((name, attrs)) = opening_tag(trimmed) else {
            return;
        };
        if DROP_ELEMENTS.contains(&name.as_str()) {
            return;
        }
        match name.as_str() {
            "br" | "wbr" => self.inline(Span::LineBreak),
            "img" => {
                let url = attrs.get("src").cloned().unwrap_or_default();
                self.inline(Span::Image {
                    alt: attrs.get("alt").cloned().unwrap_or_default(),
                    title: attrs.get("title").cloned(),
                    active: safe_image_url(&url),
                    url,
                });
            }
            "code" | "kbd" | "samp" => {
                // The DOM conversion handles the common <code>…</code> form;
                // an unmatched opening tag is transparent here.
            }
            "b" | "strong" => self.push_inline_html(FrameKind::Strong),
            "i" | "em" => self.push_inline_html(FrameKind::Emphasis),
            "s" | "del" => self.push_inline_html(FrameKind::Strike),
            "a" => self.stack.push(Frame {
                kind: FrameKind::Link,
                url: attrs.get("href").cloned().unwrap_or_default(),
                title: attrs.get("title").cloned(),
                ..Frame::default()
            }),
            _ => {}
        }
    }

    fn push_inline_html(&mut self, kind: FrameKind) {
        self.stack.push(Frame {
            kind,
            ..Frame::default()
        });
    }

    fn finish(mut self, source_len: usize) -> Markdown {
        let mut blocks = self.stack[0].blocks.clone();
        let mut ranges = self.ranges;
        for label in self.references {
            let Some(body) = self.footnotes.remove(&label) else {
                continue;
            };
            let number = self.footnote_numbers.get(&label).copied().unwrap_or(1);
            blocks.push(Block::FootnoteDefinition {
                number,
                label,
                blocks: body,
            });
            ranges.push(0..0);
        }
        for (label, body) in self.footnotes {
            let number = self.next_footnote;
            self.next_footnote += 1;
            blocks.push(Block::FootnoteDefinition {
                number,
                label,
                blocks: body,
            });
            ranges.push(0..0);
        }
        Markdown {
            blocks,
            source_ranges: ranges,
            source_len,
        }
    }
}

fn optional(value: CowStr<'_>) -> Option<String> {
    let value = value.into_string();
    (!value.is_empty()).then_some(value)
}

fn alignment(value: Alignment) -> TableAlignment {
    match value {
        Alignment::None => TableAlignment::None,
        Alignment::Left => TableAlignment::Left,
        Alignment::Center => TableAlignment::Center,
        Alignment::Right => TableAlignment::Right,
    }
}

fn trim_spans(spans: &mut Vec<Span>) {
    fn first_text(span: &mut Span) -> Option<&mut String> {
        match span {
            Span::Text(text) => Some(text),
            _ => None,
        }
    }
    while let Some(first) = spans.first_mut().and_then(first_text) {
        *first = first.trim_start_matches([' ', '\n', '\t']).to_string();
        if !first.is_empty() {
            break;
        }
        spans.remove(0);
    }
    while let Some(last) = spans.last_mut().and_then(first_text) {
        *last = last.trim_end_matches([' ', '\n', '\t']).to_string();
        if !last.is_empty() {
            break;
        }
        spans.pop();
    }
}

pub fn plain_text(spans: &[Span]) -> String {
    fn visit(spans: &[Span], output: &mut String) {
        for span in spans {
            match span {
                Span::Text(text) => output.push_str(text),
                Span::LineBreak => output.push('\n'),
                Span::Bold(inner) | Span::Italic(inner) | Span::Strikethrough(inner) => {
                    visit(inner, output)
                }
                Span::Code(code) => output.push_str(code),
                Span::Link { label, .. } => visit(label, output),
                Span::Image { alt, .. } => output.push_str(alt),
                Span::Footnote(number) => output.push_str(&number.to_string()),
            }
        }
    }
    let mut output = String::new();
    visit(spans, &mut output);
    output
}

/// Whether a link may be activated. Dangerous protocols are rejected after
/// control characters and whitespace are removed.
pub fn safe_url(url: &str) -> bool {
    let normalized: String = url
        .chars()
        .filter(|c| !c.is_ascii_control() && !c.is_whitespace())
        .collect();
    if normalized.is_empty() || normalized.starts_with('#') || normalized.starts_with('/') {
        return true;
    }
    let lower = normalized.to_ascii_lowercase();
    match lower.split_once(':') {
        Some((scheme, _)) => matches!(scheme, "http" | "https" | "mailto"),
        None => true,
    }
}

fn safe_image_url(url: &str) -> bool {
    let normalized: String = url
        .chars()
        .filter(|c| !c.is_ascii_control() && !c.is_whitespace())
        .collect();
    if normalized.is_empty() {
        return false;
    }
    match normalized.to_ascii_lowercase().split_once(':') {
        Some((scheme, _)) => matches!(scheme, "http" | "https"),
        None => true,
    }
}

// ── HTML ───────────────────────────────────────────────────────────────────

const DROP_ELEMENTS: &[&str] = &[
    "script", "style", "iframe", "object", "embed", "svg", "math", "form", "input", "button",
    "textarea", "select", "option", "link", "meta", "base", "template", "noscript", "applet",
    "frame", "frameset", "portal",
];

fn allowed_element(name: &str) -> bool {
    matches!(
        name,
        "a" | "abbr"
            | "b"
            | "blockquote"
            | "br"
            | "caption"
            | "code"
            | "col"
            | "colgroup"
            | "dd"
            | "del"
            | "details"
            | "div"
            | "dl"
            | "dt"
            | "em"
            | "figcaption"
            | "figure"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "hr"
            | "i"
            | "img"
            | "ins"
            | "kbd"
            | "li"
            | "mark"
            | "ol"
            | "p"
            | "pre"
            | "q"
            | "s"
            | "samp"
            | "section"
            | "small"
            | "span"
            | "strong"
            | "sub"
            | "sup"
            | "summary"
            | "table"
            | "tbody"
            | "td"
            | "th"
            | "thead"
            | "time"
            | "tr"
            | "u"
            | "ul"
            | "var"
            | "wbr"
    )
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "p" | "div"
            | "section"
            | "blockquote"
            | "pre"
            | "ul"
            | "ol"
            | "table"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "hr"
            | "details"
            | "figure"
    )
}

#[derive(Default)]
struct HtmlContent {
    spans: Vec<Span>,
    blocks: Vec<Block>,
}

fn html_children(node: &Handle) -> HtmlContent {
    let mut output = HtmlContent::default();
    for child in node.children.borrow().iter() {
        html_node(child, &mut output);
    }
    output
}

fn html_node(node: &Handle, output: &mut HtmlContent) {
    match &node.data {
        NodeData::Text { contents } => {
            let text = contents.borrow().to_string();
            if !text.is_empty() {
                output.spans.push(Span::Text(text));
            }
        }
        NodeData::Document => {
            let children = html_children(node);
            output.spans.extend(children.spans);
            output.blocks.extend(children.blocks);
        }
        NodeData::Element { name, .. } => {
            let tag = name.local.as_ref().to_ascii_lowercase();
            if DROP_ELEMENTS.contains(&tag.as_str()) {
                return;
            }
            let attrs = html_attributes(node);
            if is_block(&tag) {
                flush_html_paragraph(output);
                if let Some(block) = html_block_element(&tag, node, attrs) {
                    output.blocks.push(block);
                }
                return;
            }
            let inner = html_children(node);
            match tag.as_str() {
                "br" | "wbr" => output.spans.push(Span::LineBreak),
                "img" => {
                    let url = attrs.get("src").cloned().unwrap_or_default();
                    output.spans.push(Span::Image {
                        alt: attrs.get("alt").cloned().unwrap_or_default(),
                        title: attrs.get("title").cloned(),
                        active: safe_image_url(&url),
                        url,
                    });
                }
                "strong" | "b" => output.spans.push(Span::Bold(inner.spans)),
                "em" | "i" => output.spans.push(Span::Italic(inner.spans)),
                "s" | "del" => output.spans.push(Span::Strikethrough(inner.spans)),
                "code" | "kbd" | "samp" => output.spans.push(Span::Code(plain_text(&inner.spans))),
                "a" => {
                    let url = attrs.get("href").cloned().unwrap_or_default();
                    output.spans.push(Span::Link {
                        label: inner.spans,
                        title: attrs.get("title").cloned(),
                        active: safe_url(&url),
                        url,
                    });
                }
                _ if allowed_element(&tag) || !is_block(&tag) => output.spans.extend(inner.spans),
                _ => output.spans.extend(inner.spans),
            }
            output.blocks.extend(inner.blocks);
        }
        NodeData::Comment { .. }
        | NodeData::Doctype { .. }
        | NodeData::ProcessingInstruction { .. } => {}
    }
}

fn flush_html_paragraph(output: &mut HtmlContent) {
    let mut spans = std::mem::take(&mut output.spans);
    trim_spans(&mut spans);
    if !spans.is_empty() {
        output.blocks.push(Block::Paragraph(spans));
    }
}

fn html_block_element(tag: &str, node: &Handle, attrs: HashMap<String, String>) -> Option<Block> {
    match tag {
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let content = html_children(node);
            Some(Block::Heading(tag[1..].parse().ok()?, content.spans))
        }
        "p" | "div" | "section" | "details" | "figure" => {
            let mut content = html_children(node);
            if !content.spans.is_empty() {
                content.blocks.insert(0, Block::Paragraph(content.spans));
            }
            if content.blocks.len() == 1 {
                content.blocks.pop()
            } else {
                Some(Block::Quote(content.blocks))
            }
        }
        "blockquote" => {
            let mut content = html_children(node);
            if !content.spans.is_empty() {
                content.blocks.insert(0, Block::Paragraph(content.spans));
            }
            Some(Block::Quote(content.blocks))
        }
        "pre" => Some(Block::CodeBlock {
            code: plain_text(&html_children(node).spans),
            language: attrs.get("class").and_then(|class| {
                class
                    .split_whitespace()
                    .find_map(|c| c.strip_prefix("language-"))
                    .map(str::to_string)
            }),
            source: None,
        }),
        "hr" => Some(Block::Divider),
        "ul" | "ol" => {
            let mut items = Vec::new();
            for child in node.children.borrow().iter() {
                if is_element_named(child, "li") {
                    let mut content = html_children(child);
                    if !content.spans.is_empty() {
                        content.blocks.insert(0, Block::Paragraph(content.spans));
                    }
                    items.push(ListItem {
                        blocks: content.blocks,
                        task: None,
                    });
                }
            }
            Some(Block::List {
                ordered: tag == "ol",
                start: attrs.get("start").and_then(|s| s.parse().ok()).unwrap_or(1),
                items,
            })
        }
        "table" => Some(html_table(node)),
        _ => None,
    }
}

fn html_table(node: &Handle) -> Block {
    let mut trs = Vec::new();
    collect_elements(node, "tr", &mut trs);
    let mut alignments = Vec::new();
    let mut header = TableRow::default();
    let mut rows = Vec::new();
    for tr in trs {
        let mut row = TableRow::default();
        for cell in tr
            .children
            .borrow()
            .iter()
            .filter(|c| is_element_named(c, "td") || is_element_named(c, "th"))
        {
            let attrs = html_attributes(cell);
            let index = row.cells.len();
            if index == alignments.len() {
                alignments.push(match attrs.get("align").map(String::as_str) {
                    Some("left") => TableAlignment::Left,
                    Some("center") => TableAlignment::Center,
                    Some("right") => TableAlignment::Right,
                    _ => TableAlignment::None,
                });
            }
            row.cells.push(TableCell {
                spans: html_children(cell).spans,
            });
        }
        let is_header = tr
            .children
            .borrow()
            .iter()
            .any(|c| is_element_named(c, "th"));
        if is_header && header.cells.is_empty() {
            header = row;
        } else {
            rows.push(row);
        }
    }
    Block::Table {
        alignments,
        header,
        rows,
    }
}

fn collect_elements(node: &Handle, name: &str, output: &mut Vec<Handle>) {
    for child in node.children.borrow().iter() {
        if is_element_named(child, name) {
            output.push(child.clone());
        }
        collect_elements(child, name, output);
    }
}

fn is_element_named(node: &Handle, name: &str) -> bool {
    matches!(&node.data, NodeData::Element { name: actual, .. } if actual.local.as_ref().eq_ignore_ascii_case(name))
}

fn html_attributes(node: &Handle) -> HashMap<String, String> {
    let mut result = HashMap::new();
    if let NodeData::Element { attrs, .. } = &node.data {
        for attr in attrs.borrow().iter() {
            let name = attr.name.local.as_ref().to_ascii_lowercase();
            if name.starts_with("on") || matches!(name.as_str(), "style" | "srcset" | "formaction")
            {
                continue;
            }
            if matches!(
                name.as_str(),
                "href" | "title" | "src" | "alt" | "align" | "start" | "class"
            ) {
                result.insert(name, attr.value.to_string());
            }
        }
    }
    result
}

/// Parse a single opening tag with html5ever. This also decodes attribute
/// entities and never panics on malformed input.
fn opening_tag(html: &str) -> Option<(String, HashMap<String, String>)> {
    let lower = html.to_ascii_lowercase();
    if !lower.starts_with('<') || lower.starts_with("</") || lower.starts_with("<!") {
        return None;
    }
    let dom = parse_document(RcDom::default(), Default::default())
        .one(format!("<html><body>{html}</body></html>"));
    let body = find_element(&dom.document, "body")?;
    let element = body
        .children
        .borrow()
        .iter()
        .find(|child| matches!(&child.data, NodeData::Element { .. }))?
        .clone();
    let NodeData::Element { name, .. } = &element.data else {
        return None;
    };
    let name = name.local.as_ref().to_ascii_lowercase();
    Some((name, html_attributes(&element)))
}

fn closing_tag_name(html: &str) -> Option<String> {
    let rest = html.trim().strip_prefix("</")?;
    let end = rest.find('>')?;
    let name = rest[..end].trim().to_ascii_lowercase();
    (!name.is_empty()).then_some(name)
}

fn find_element(node: &Handle, name: &str) -> Option<Handle> {
    for child in node.children.borrow().iter() {
        if is_element_named(child, name) {
            return Some(child.clone());
        }
        if let Some(found) = find_element(child, name) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests;
