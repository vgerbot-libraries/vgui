//! Selectable Markdown/HTML text state.
//!
//! Leaf blocks are flattened for measured-list rendering. Display-text byte
//! boundaries map back to the original UTF-8 source where the parser retains a
//! source range.

use std::ops::Range;

use gpui::{px, App, AppContext, ClipboardItem, Context, Entity, ListAlignment, ListState};

use super::markdown::{plain_text, Block, Markdown, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TextViewFormat {
    #[default]
    Markdown,
    Html,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TextViewBlockKind {
    Paragraph,
    Heading(u8),
    Code { language: Option<String> },
    TableRow,
    Divider,
    Footnote { number: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextViewBlock {
    pub kind: TextViewBlockKind,
    pub spans: Vec<Span>,
    pub text: String,
    /// Global byte offset in [`TextDocument::text`].
    pub start: usize,
    pub end: usize,
    pub quote_depth: usize,
    /// Nesting depth and optional first-line marker for a list item.
    pub list_depth: Option<usize>,
    pub ordinal: Option<u64>,
    pub task: Option<bool>,
    source_map: Vec<usize>,
    source_range: Range<usize>,
}

impl TextViewBlock {
    pub fn source_range(&self, range: Range<usize>) -> Option<Range<usize>> {
        let start = floor_boundary(&self.text, range.start.min(self.text.len()));
        let end = floor_boundary(&self.text, range.end.min(self.text.len()));
        let start = *self.source_map.get(start)?;
        let end = *self.source_map.get(end)?;
        (start <= end).then_some(start..end)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextSelection {
    /// Fixed selection origin in global UTF-8 bytes.
    pub anchor: usize,
    /// Moving selection end in global UTF-8 bytes.
    pub head: usize,
}

impl TextSelection {
    pub fn ordered(self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn is_empty(self) -> bool {
        self.anchor == self.head
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextDocument {
    source: String,
    format: TextViewFormat,
    markdown: Markdown,
    blocks: Vec<TextViewBlock>,
    text: String,
}

impl TextDocument {
    pub fn new(source: impl Into<String>, format: TextViewFormat) -> Self {
        let source = source.into();
        let markdown = match format {
            TextViewFormat::Markdown => Markdown::parse(&source),
            TextViewFormat::Html => Markdown::html(&source),
        };
        let mut blocks = Vec::new();
        for (index, block) in markdown.blocks().iter().enumerate() {
            let range = markdown.source_ranges().get(index).cloned().unwrap_or(0..0);
            flatten(block, range, &source, 0, 0, None, &mut blocks);
        }
        let mut text = String::new();
        let mut start = 0;
        for block in &mut blocks {
            block.start = start;
            block.end = start + block.text.len();
            text.push_str(&block.text);
            text.push('\n');
            start = block.end + 1;
        }
        Self {
            source,
            format,
            markdown,
            blocks,
            text,
        }
    }

    pub fn markdown(source: impl Into<String>) -> Self {
        Self::new(source, TextViewFormat::Markdown)
    }

    pub fn html(source: impl Into<String>) -> Self {
        Self::new(source, TextViewFormat::Html)
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn format(&self) -> TextViewFormat {
        self.format
    }

    pub fn parsed(&self) -> &Markdown {
        &self.markdown
    }

    pub fn blocks(&self) -> &[TextViewBlock] {
        &self.blocks
    }

    /// All block texts joined by newlines, with a trailing newline.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn clamp_offset(&self, offset: usize) -> usize {
        floor_boundary(&self.text, offset.min(self.text.len()))
    }

    pub fn clamp_selection(&self, mut selection: TextSelection) -> TextSelection {
        selection.anchor = self.clamp_offset(selection.anchor);
        selection.head = self.clamp_offset(selection.head);
        selection
    }

    pub fn selected_text(&self, selection: TextSelection) -> Option<String> {
        let range = selection.ordered();
        if range.is_empty() {
            return None;
        }
        self.text.get(range).map(str::to_string)
    }

    /// Source span from the first selected byte through the selection end.
    pub fn selected_source_range(&self, selection: TextSelection) -> Option<Range<usize>> {
        let range = selection.ordered();
        if range.is_empty() {
            return None;
        }
        let start = self.source_at(range.start)?;
        let end = self.source_at(range.end).or_else(|| {
            self.blocks
                .last()
                .and_then(|block| block.source_map.last().copied())
        })?;
        (start <= end).then_some(start..end)
    }

    fn source_at(&self, global: usize) -> Option<usize> {
        for block in &self.blocks {
            if global >= block.start && global <= block.end {
                let local = global.saturating_sub(block.start).min(block.text.len());
                return block
                    .source_map
                    .get(floor_boundary(&block.text, local))
                    .copied();
            }
        }
        None
    }

    /// Intersection with a block as a local UTF-8 byte range.
    pub fn block_selection(&self, index: usize, selection: TextSelection) -> Option<Range<usize>> {
        let block = self.blocks.get(index)?;
        let selected = selection.ordered();
        let start = selected.start.max(block.start).min(block.end);
        let end = selected.end.max(block.start).min(block.end);
        (start < end).then_some(start - block.start..end - block.start)
    }

    pub fn block_at(&self, global: usize) -> Option<(usize, usize)> {
        self.blocks.iter().enumerate().find_map(|(index, block)| {
            (global >= block.start && global <= block.end).then_some((index, global - block.start))
        })
    }

    pub fn global_offset(&self, block: usize, local: usize) -> usize {
        let Some(block) = self.blocks.get(block) else {
            return self.text.len();
        };
        block.start + floor_boundary(&block.text, local.min(block.text.len()))
    }
}

/// GPUI entity owning the current document and selection.
pub struct TextViewState {
    document: TextDocument,
    selection: Option<TextSelection>,
    dragging: bool,
    list: ListState,
}

impl TextViewState {
    pub fn new(source: impl Into<String>, format: TextViewFormat) -> Self {
        let document = TextDocument::new(source, format);
        let list = ListState::new(document.blocks.len(), ListAlignment::Top, px(24.));
        Self {
            document,
            selection: None,
            dragging: false,
            list,
        }
    }

    pub fn markdown(source: impl Into<String>) -> Self {
        Self::new(source, TextViewFormat::Markdown)
    }

    pub fn html(source: impl Into<String>) -> Self {
        Self::new(source, TextViewFormat::Html)
    }

    pub fn entity(source: impl Into<String>, format: TextViewFormat, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self::new(source, format))
    }

    pub fn document(&self) -> &TextDocument {
        &self.document
    }

    pub fn list_state(&self) -> &ListState {
        &self.list
    }

    pub fn selection(&self) -> Option<TextSelection> {
        self.selection
    }

    pub fn set_source(&mut self, source: impl Into<String>, cx: &mut Context<Self>) {
        self.replace_source(source);
        cx.notify();
    }

    pub fn append(&mut self, source: &str, cx: &mut Context<Self>) {
        self.append_source(source);
        cx.notify();
    }

    fn replace_source(&mut self, source: impl Into<String>) {
        self.document = TextDocument::new(source, self.document.format);
        self.selection = self
            .selection
            .map(|selection| self.document.clamp_selection(selection));
        self.list = ListState::new(self.document.blocks.len(), ListAlignment::Top, px(24.));
    }

    fn append_source(&mut self, source: &str) {
        let old_count = self.document.blocks.len();
        let old_blocks = self.document.blocks.clone();
        let mut next = self.document.source.clone();
        next.push_str(source);
        self.document = TextDocument::new(next, self.document.format);
        self.selection = self
            .selection
            .map(|selection| self.document.clamp_selection(selection));
        let common = old_blocks
            .iter()
            .zip(&self.document.blocks)
            .take_while(|(old, new)| old.text == new.text && old.spans == new.spans)
            .count();
        if common == old_count && self.document.blocks.len() >= old_count {
            let added = self.document.blocks.len() - old_count;
            if added > 0 {
                self.list.splice(old_count..old_count, added);
            }
            if old_count > 0 {
                self.list
                    .remeasure_items(old_count.saturating_sub(1)..old_count);
            }
        } else {
            self.list = ListState::new(self.document.blocks.len(), ListAlignment::Top, px(24.));
        }
    }

    pub fn begin_selection(&mut self, block: usize, local_offset: usize, cx: &mut Context<Self>) {
        let offset = self.document.global_offset(block, local_offset);
        self.selection = Some(TextSelection {
            anchor: offset,
            head: offset,
        });
        self.dragging = true;
        cx.notify();
    }

    pub fn extend_selection(&mut self, block: usize, local_offset: usize, cx: &mut Context<Self>) {
        if !self.dragging {
            return;
        }
        let head = self.document.global_offset(block, local_offset);
        if let Some(selection) = self.selection.as_mut() {
            if selection.head != head {
                selection.head = head;
                cx.notify();
            }
        }
    }

    pub fn end_selection(&mut self) {
        self.dragging = false;
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.selection = Some(TextSelection {
            anchor: 0,
            head: self.document.text.len(),
        });
        cx.notify();
    }

    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.selection = None;
        self.dragging = false;
        cx.notify();
    }

    pub fn selected_text(&self) -> Option<String> {
        self.selection
            .and_then(|selection| self.document.selected_text(selection))
    }

    pub fn selected_source_range(&self) -> Option<Range<usize>> {
        self.selection
            .and_then(|selection| self.document.selected_source_range(selection))
    }

    pub fn copy_selection(&self, cx: &mut App) -> bool {
        let Some(text) = self.selected_text() else {
            return false;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }
}

fn floor_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

#[allow(clippy::too_many_arguments)]
fn flatten(
    block: &Block,
    source_range: Range<usize>,
    source: &str,
    list_depth: usize,
    quote_depth: usize,
    marker: Option<Marker>,
    output: &mut Vec<TextViewBlock>,
) {
    match block {
        Block::Paragraph(spans) => push(
            spans,
            TextViewBlockKind::Paragraph,
            source_range,
            source,
            list_depth,
            quote_depth,
            marker,
            output,
        ),
        Block::Heading(level, spans) => push(
            spans,
            TextViewBlockKind::Heading(*level),
            source_range,
            source,
            list_depth,
            quote_depth,
            marker,
            output,
        ),
        Block::CodeBlock { code, language, .. } => push(
            &[Span::Code(code.clone())],
            TextViewBlockKind::Code {
                language: language.clone(),
            },
            source_range,
            source,
            list_depth,
            quote_depth,
            marker,
            output,
        ),
        Block::Quote(children) => {
            for child in children {
                flatten(
                    child,
                    source_range.clone(),
                    source,
                    list_depth,
                    quote_depth + 1,
                    marker,
                    output,
                );
            }
        }
        Block::List {
            ordered,
            start,
            items,
        } => {
            let depth = list_depth + 1;
            for (index, item) in items.iter().enumerate() {
                let ordinal = ordered.then_some(start.saturating_add(index as u64));
                for (child_index, child) in item.blocks.iter().enumerate() {
                    let child_marker = (child_index == 0).then_some(Marker {
                        ordinal,
                        task: item.task,
                    });
                    flatten(
                        child,
                        source_range.clone(),
                        source,
                        depth,
                        quote_depth,
                        child_marker,
                        output,
                    );
                }
            }
        }
        Block::Table { header, rows, .. } => {
            for row in std::iter::once(header).chain(rows) {
                let mut spans = Vec::new();
                for (index, cell) in row.cells.iter().enumerate() {
                    if index > 0 {
                        spans.push(Span::Text("\t".into()));
                    }
                    spans.extend(cell.spans.iter().cloned());
                }
                push(
                    &spans,
                    TextViewBlockKind::TableRow,
                    source_range.clone(),
                    source,
                    list_depth,
                    quote_depth,
                    marker,
                    output,
                );
            }
        }
        Block::FootnoteDefinition { number, blocks, .. } => {
            for child in blocks {
                flatten(
                    child,
                    source_range.clone(),
                    source,
                    list_depth,
                    quote_depth,
                    marker,
                    output,
                );
                if let Some(last) = output.last_mut() {
                    last.kind = TextViewBlockKind::Footnote { number: *number };
                }
            }
        }
        Block::Divider => push(
            &[Span::Text("—".into())],
            TextViewBlockKind::Divider,
            source_range.clone(),
            source,
            list_depth,
            quote_depth,
            marker,
            output,
        ),
        Block::Image { alt, .. } => push(
            &[Span::Image {
                alt: alt.clone(),
                url: String::new(),
                title: None,
                active: false,
            }],
            TextViewBlockKind::Paragraph,
            source_range,
            source,
            list_depth,
            quote_depth,
            marker,
            output,
        ),
    }
}

#[derive(Clone, Copy)]
struct Marker {
    ordinal: Option<u64>,
    task: Option<bool>,
}

#[allow(clippy::too_many_arguments)]
fn push(
    spans: &[Span],
    kind: TextViewBlockKind,
    source_range: Range<usize>,
    source: &str,
    list_depth: usize,
    quote_depth: usize,
    marker: Option<Marker>,
    output: &mut Vec<TextViewBlock>,
) {
    let text = plain_text(spans);
    if text.is_empty() {
        return;
    }
    let source_map = map_source(&text, source, source_range.clone());
    output.push(TextViewBlock {
        kind,
        spans: spans.to_vec(),
        text,
        start: 0,
        end: 0,
        quote_depth,
        list_depth: (list_depth > 0).then_some(list_depth),
        ordinal: marker.and_then(|marker| marker.ordinal),
        task: marker.and_then(|marker| marker.task),
        source_map,
        source_range,
    });
}

fn map_source(text: &str, source: &str, range: Range<usize>) -> Vec<usize> {
    let mut map = vec![range.start; text.len() + 1];
    if range.start == range.end
        || range.end > source.len()
        || !source.is_char_boundary(range.start)
        || !source.is_char_boundary(range.end)
        || source.get(range.clone()).is_none()
    {
        return map;
    }
    let mut source_cursor = range.start;
    let mut output_cursor = 0;
    for ch in text.chars() {
        let needle = ch.to_string();
        let source_start = source[source_cursor..range.end]
            .find(&needle)
            .map(|index| source_cursor + index)
            .unwrap_or(source_cursor);
        for byte in 0..ch.len_utf8() {
            map[output_cursor + byte] = source_start;
        }
        output_cursor += ch.len_utf8();
        source_cursor = (source_start + ch.len_utf8()).min(range.end);
        map[output_cursor] = source_cursor;
    }
    map
}

#[cfg(test)]
mod tests;
