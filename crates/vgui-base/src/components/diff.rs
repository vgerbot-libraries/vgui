//! Line-oriented diffs, review state and merge-conflict parsing.
//!
//! [`diff_rows`] produces aligned source cells with one-based line numbers and
//! UTF-8 byte ranges for inline emphasis. [`DiffState`] owns a windowed GPUI
//! list, so large files only materialize the rows near the viewport.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    px, App, Context, FocusHandle, Focusable, InteractiveElement, ListAlignment, ListState, Pixels,
    Render, Window,
};
use similar::{ChangeTag, TextDiff};
use vgui::{create_signal, ReadSignal, WriteSignal};

use super::code_editor::{tokenize, Language, Token};

/// Which source version a diff position belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiffSide {
    /// The original / left side.
    Old,
    /// The modified / right side.
    New,
}

impl DiffSide {
    pub fn other(self) -> Self {
        match self {
            Self::Old => Self::New,
            Self::New => Self::Old,
        }
    }
}

/// How one aligned line changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    /// Present unchanged in both sides (carries both line numbers).
    Equal,
    /// Present only on the new side.
    Insert,
    /// Present only on the old side.
    Delete,
    /// An aligned deletion/insertion pair. The individual cells retain their
    /// own [`DiffKind::Delete`] / [`DiffKind::Insert`] kinds.
    Replace,
}

/// One source line or an intentionally blank split cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffCell {
    /// Source side of this cell. Blank filler cells use `None`.
    pub side: Option<DiffSide>,
    /// Change kind for this cell.
    pub kind: DiffKind,
    /// One-based source line number, or `None` for a blank filler.
    pub line_no: Option<usize>,
    /// Line content without its line ending.
    pub text: String,
    /// Changed character ranges in `text`, as UTF-8 byte offsets.
    pub inline: Vec<Range<usize>>,
    /// Whether this source line lacked a trailing newline.
    pub missing_newline: bool,
}

impl DiffCell {
    fn blank(side: DiffSide) -> Self {
        Self {
            side: Some(side),
            kind: DiffKind::Equal,
            line_no: None,
            text: String::new(),
            inline: Vec::new(),
            missing_newline: false,
        }
    }

    fn source(side: DiffSide, kind: DiffKind, line_no: usize, text: &str) -> Self {
        Self {
            side: Some(side),
            kind,
            line_no: Some(line_no),
            text: text.to_owned(),
            inline: Vec::new(),
            missing_newline: false,
        }
    }

    pub fn is_blank(&self) -> bool {
        self.line_no.is_none()
    }
}

/// One visual diff row. In unified mode [`Self::unified`] selects the source
/// cell to display; split mode displays [`Self::old`] and [`Self::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffRow {
    /// Stable visual row index in the complete, unfolded model.
    pub index: usize,
    /// Row kind. Replace groups contain paired old/new cells.
    pub kind: DiffKind,
    /// Old-side cell, including a blank filler when necessary.
    pub old: DiffCell,
    /// New-side cell, including a blank filler when necessary.
    pub new: DiffCell,
    /// Zero-based index of the change hunk containing this row, if changed.
    pub hunk: Option<usize>,
}

impl DiffRow {
    /// The cell shown by a unified renderer. Deletions take precedence in a
    /// replace row; subsequent inserted rows carry their own new cell.
    pub fn unified(&self) -> &DiffCell {
        if self.old.line_no.is_some() && self.kind != DiffKind::Insert {
            &self.old
        } else {
            &self.new
        }
    }

    pub fn position(&self, side: DiffSide) -> Option<DiffLinePosition> {
        let cell = self.cell(side);
        cell.line_no.map(|line| DiffLinePosition::new(side, line))
    }

    pub fn cell(&self, side: DiffSide) -> &DiffCell {
        match side {
            DiffSide::Old => &self.old,
            DiffSide::New => &self.new,
        }
    }
}

/// A one-based source line position.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DiffLinePosition {
    pub side: DiffSide,
    pub line: usize,
}

impl DiffLinePosition {
    pub fn new(side: DiffSide, line: usize) -> Self {
        Self {
            side,
            line: line.max(1),
        }
    }
}

/// An inclusive range of source lines on one side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLineRange {
    pub side: DiffSide,
    pub start: usize,
    pub end: usize,
}

impl DiffLineRange {
    pub fn new(side: DiffSide, start: usize, end: usize) -> Self {
        Self {
            side,
            start: start.max(1),
            end: end.max(start.max(1)),
        }
    }

    pub fn contains(&self, position: &DiffLinePosition) -> bool {
        position.side == self.side && (self.start..=self.end).contains(&position.line)
    }
}

/// An application-provided background for source lines.
#[derive(Clone, Debug, PartialEq)]
pub struct DiffDecoration {
    pub range: DiffLineRange,
    pub background: Option<gpui::Hsla>,
}

impl DiffDecoration {
    pub fn new(range: DiffLineRange) -> Self {
        Self {
            range,
            background: None,
        }
    }

    pub fn with_background(mut self, background: gpui::Hsla) -> Self {
        self.background = Some(background);
        self
    }

    pub fn contains(&self, position: &DiffLinePosition) -> bool {
        self.range.contains(position)
    }
}

/// A highlighted UTF-8 byte span within one source line.
#[derive(Clone, Debug, PartialEq)]
pub struct DiffSpanHighlight {
    pub position: DiffLinePosition,
    pub span: Range<usize>,
    pub background: Option<gpui::Hsla>,
    pub foreground: Option<gpui::Hsla>,
    pub underlined: bool,
}

impl DiffSpanHighlight {
    pub fn new(position: DiffLinePosition, span: Range<usize>) -> Self {
        Self {
            position,
            span,
            background: None,
            foreground: None,
            underlined: false,
        }
    }

    pub fn with_background(mut self, background: gpui::Hsla) -> Self {
        self.background = Some(background);
        self
    }

    pub fn with_foreground(mut self, foreground: gpui::Hsla) -> Self {
        self.foreground = Some(foreground);
        self
    }

    pub fn with_underline(mut self) -> Self {
        self.underlined = true;
        self
    }
}

/// A marker in a source line's gutter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffGutterMarker {
    pub position: DiffLinePosition,
    pub label: String,
}

impl DiffGutterMarker {
    pub fn new(position: DiffLinePosition, label: impl Into<String>) -> Self {
        Self {
            position,
            label: label.into(),
        }
    }
}

/// An annotation displayed immediately below its target source line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffAnnotation {
    pub position: DiffLinePosition,
    pub text: String,
}

impl DiffAnnotation {
    pub fn new(position: DiffLinePosition, text: impl Into<String>) -> Self {
        Self {
            position,
            text: text.into(),
        }
    }
}

/// Controls how much unchanged context remains visible around changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffContext {
    /// Show every unchanged line.
    All,
    /// Show at most this many unchanged lines adjacent to each change.
    Lines(usize),
}

impl Default for DiffContext {
    fn default() -> Self {
        Self::Lines(3)
    }
}

/// Unified or split presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLayout {
    Unified,
    Split,
}

/// Callback used when a source line is activated.
pub type DiffLineClickHandler = Rc<dyn Fn(DiffLinePosition, &mut App)>;
/// Callback used to request an annotation for a source line.
pub type DiffAnnotationHandler = Rc<dyn Fn(DiffLinePosition, &mut App)>;

/// Compute aligned rows from already-split lines.
///
/// The input slices contain no line endings. Empty slices represent an empty
/// document; a final empty slice is *not* synthesized for a trailing newline.
pub fn diff_rows(old: &[&str], new: &[&str]) -> Vec<DiffRow> {
    let diff = TextDiff::from_slices(old, new);
    let mut rows = Vec::new();
    let mut old_line = 1usize;
    let mut new_line = 1usize;
    let mut hunk = 0usize;

    for op in diff.ops() {
        let tag = match op {
            similar::DiffOp::Equal { .. } => DiffKind::Equal,
            similar::DiffOp::Delete { .. } => DiffKind::Delete,
            similar::DiffOp::Insert { .. } => DiffKind::Insert,
            similar::DiffOp::Replace { .. } => DiffKind::Replace,
        };
        let current_hunk = (tag != DiffKind::Equal).then_some(hunk);
        if tag != DiffKind::Equal {
            hunk += 1;
        }

        let inline: HashMap<(DiffSide, usize), Vec<Range<usize>>> = if tag == DiffKind::Replace {
            diff.iter_inline_changes(op)
                .filter_map(|change| {
                    let side = match change.tag() {
                        ChangeTag::Delete => DiffSide::Old,
                        ChangeTag::Insert => DiffSide::New,
                        ChangeTag::Equal => return None,
                    };
                    let index = match side {
                        DiffSide::Old => change.old_index()?,
                        DiffSide::New => change.new_index()?,
                    };
                    let mut ranges = Vec::new();
                    let mut offset = 0usize;
                    for (emphasized, value) in change.iter_strings_lossy() {
                        let len = value.len();
                        if emphasized && len > 0 {
                            ranges.push(offset..offset + len);
                        }
                        offset += len;
                    }
                    Some(((side, index), ranges))
                })
                .collect()
        } else {
            HashMap::new()
        };

        match *op {
            similar::DiffOp::Equal { len, .. } => {
                for _ in 0..len {
                    let text = old[old_line - 1];
                    rows.push(DiffRow {
                        index: rows.len(),
                        kind: DiffKind::Equal,
                        old: DiffCell::source(DiffSide::Old, DiffKind::Equal, old_line, text),
                        new: DiffCell::source(
                            DiffSide::New,
                            DiffKind::Equal,
                            new_line,
                            new[new_line - 1],
                        ),
                        hunk: None,
                    });
                    old_line += 1;
                    new_line += 1;
                }
            }
            similar::DiffOp::Delete { old_len, .. } => {
                for _ in 0..old_len {
                    let text = old[old_line - 1];
                    let mut old_cell =
                        DiffCell::source(DiffSide::Old, DiffKind::Delete, old_line, text);
                    old_cell.inline = inline
                        .get(&(DiffSide::Old, old_line - 1))
                        .cloned()
                        .unwrap_or_default();
                    rows.push(DiffRow {
                        index: rows.len(),
                        kind: DiffKind::Delete,
                        old: old_cell,
                        new: DiffCell::blank(DiffSide::New),
                        hunk: current_hunk,
                    });
                    old_line += 1;
                }
            }
            similar::DiffOp::Insert { new_len, .. } => {
                for _ in 0..new_len {
                    let text = new[new_line - 1];
                    let mut new_cell =
                        DiffCell::source(DiffSide::New, DiffKind::Insert, new_line, text);
                    new_cell.inline = inline
                        .get(&(DiffSide::New, new_line - 1))
                        .cloned()
                        .unwrap_or_default();
                    rows.push(DiffRow {
                        index: rows.len(),
                        kind: DiffKind::Insert,
                        old: DiffCell::blank(DiffSide::Old),
                        new: new_cell,
                        hunk: current_hunk,
                    });
                    new_line += 1;
                }
            }
            similar::DiffOp::Replace {
                old_len, new_len, ..
            } => {
                let pair_count = old_len.max(new_len);
                for pair in 0..pair_count {
                    let old_cell = if pair < old_len {
                        let text = old[old_line - 1];
                        let mut cell =
                            DiffCell::source(DiffSide::Old, DiffKind::Delete, old_line, text);
                        cell.inline = inline
                            .get(&(DiffSide::Old, old_line - 1))
                            .cloned()
                            .unwrap_or_default();
                        old_line += 1;
                        cell
                    } else {
                        DiffCell::blank(DiffSide::Old)
                    };
                    let new_cell = if pair < new_len {
                        let text = new[new_line - 1];
                        let mut cell =
                            DiffCell::source(DiffSide::New, DiffKind::Insert, new_line, text);
                        cell.inline = inline
                            .get(&(DiffSide::New, new_line - 1))
                            .cloned()
                            .unwrap_or_default();
                        new_line += 1;
                        cell
                    } else {
                        DiffCell::blank(DiffSide::New)
                    };
                    rows.push(DiffRow {
                        index: rows.len(),
                        kind: DiffKind::Replace,
                        old: old_cell,
                        new: new_cell,
                        hunk: current_hunk,
                    });
                }
            }
        }
    }

    rows
}

/// Split source into display lines and report whether it ends in a newline.
///
/// `""` has zero lines. `"a\n"` has one line, not a synthetic empty second
/// line; `"a\n\n"` has two lines, the second being empty. `\r\n` endings are
/// accepted and the trailing `\r` is removed.
pub fn split_source(source: &str) -> (Vec<&str>, bool) {
    if source.is_empty() {
        return (Vec::new(), false);
    }
    let missing_newline = !source.ends_with('\n');
    let mut lines: Vec<&str> = source.split('\n').collect();
    if source.ends_with('\n') {
        lines.pop();
    }
    for line in &mut lines {
        if let Some(stripped) = line.strip_suffix('\r') {
            *line = stripped;
        }
    }
    (lines, missing_newline)
}

fn source_rows(old: &str, new: &str) -> Vec<DiffRow> {
    let (old_lines, old_missing) = split_source(old);
    let (new_lines, new_missing) = split_source(new);
    let mut rows = diff_rows(&old_lines, &new_lines);
    for row in &mut rows {
        if row.old.line_no == Some(old_lines.len()) {
            row.old.missing_newline = old_missing;
        }
        if row.new.line_no == Some(new_lines.len()) {
            row.new.missing_newline = new_missing;
        }
    }
    rows.retain(|row| {
        row.kind != DiffKind::Equal
            || row.old.missing_newline == row.new.missing_newline
            || row.old.text != row.new.text
    });
    rows
}

/// Compute the legacy aligned line representation.
///
/// Replace groups are returned as deletion rows followed by insertion rows.
/// Unchanged lines occur exactly once and retain both line numbers.
pub fn diff_lines(old: &[&str], new: &[&str]) -> Vec<DiffLine> {
    diff_rows(old, new)
        .into_iter()
        .flat_map(|row| {
            let mut result = Vec::with_capacity(2);
            if row.kind == DiffKind::Equal {
                result.push(DiffLine {
                    kind: DiffKind::Equal,
                    old_no: row.old.line_no,
                    new_no: row.new.line_no,
                    text: row.old.text,
                });
                return result;
            }
            if row.old.line_no.is_some() && row.kind != DiffKind::Insert {
                result.push(DiffLine {
                    kind: DiffKind::Delete,
                    old_no: row.old.line_no,
                    new_no: None,
                    text: row.old.text,
                });
            }
            if row.new.line_no.is_some() && row.kind != DiffKind::Delete {
                result.push(DiffLine {
                    kind: DiffKind::Insert,
                    old_no: None,
                    new_no: row.new.line_no,
                    text: row.new.text,
                });
            }
            result
        })
        .collect()
}

/// One aligned row of a diff in the legacy API.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    /// Change kind.
    pub kind: DiffKind,
    /// 1-based line number on the old side, if present there.
    pub old_no: Option<usize>,
    /// 1-based line number on the new side, if present there.
    pub new_no: Option<usize>,
    /// The line text (without its trailing newline).
    pub text: String,
}

/// One side of a merge conflict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// Rows between `<<<<<<<` and `=======` ("ours" / current branch).
    pub ours: Vec<String>,
    /// Rows between `=======` and `>>>>>>>` ("theirs" / incoming branch).
    pub theirs: Vec<String>,
    /// 0-based line index of the opening `<<<<<<<`.
    pub start_line: usize,
}

/// Parse every Git-style conflict region in `text`.
///
/// Recognises `<<<<<<< label`, a single `=======` divider and `>>>>>>> label`.
/// Unterminated regions are ignored (treated as ordinary text).
pub fn parse_conflicts(text: &str) -> Vec<Conflict> {
    let lines: Vec<&str> = text.lines().collect();
    let mut conflicts = Vec::new();
    let mut k = 0;
    while k < lines.len() {
        if lines[k].starts_with("<<<<<<<") {
            let start = k;
            let mut ours = Vec::new();
            let mut p = k + 1;
            while p < lines.len() && !lines[p].starts_with("=======") {
                ours.push(lines[p].to_string());
                p += 1;
            }
            if p >= lines.len() {
                break;
            }
            let mut theirs = Vec::new();
            let mut q = p + 1;
            while q < lines.len() && !lines[q].starts_with(">>>>>>>") {
                theirs.push(lines[q].to_string());
                q += 1;
            }
            if q < lines.len() {
                conflicts.push(Conflict {
                    ours,
                    theirs,
                    start_line: start,
                });
                k = q + 1;
                continue;
            }
        }
        k += 1;
    }
    conflicts
}

/// Owns the unified/split preference for a stateful diff viewer.
#[derive(Clone)]
pub struct DiffMode {
    split: ReadSignal<bool>,
    set_split: WriteSignal<bool>,
}

impl DiffMode {
    /// Create a mode initially showing the unified layout.
    pub fn new() -> Self {
        let (split, set_split) = create_signal(false);
        Self { split, set_split }
    }

    pub fn is_split(&self) -> bool {
        self.split.get()
    }

    pub fn read_signal(&self) -> ReadSignal<bool> {
        self.split.clone()
    }

    pub fn set_split(&self, split: bool, cx: &mut App) {
        if self.is_split() != split {
            self.set_split.set(cx, split);
        }
    }

    pub fn toggle(&self, cx: &mut App) {
        let split = !self.is_split();
        self.set_split(split, cx);
    }
}

impl Default for DiffMode {
    fn default() -> Self {
        Self::new()
    }
}

/// A visible list item: source row, folded-context marker or annotation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffViewItem {
    /// One aligned source row (both sides in split layout, unchanged or one-sided in unified).
    Row(usize),
    /// One side of a replacement in unified layout.
    Line {
        row: usize,
        side: DiffSide,
    },
    Fold {
        /// First complete source row hidden by this fold.
        start: usize,
        /// Number of hidden source rows.
        len: usize,
    },
    Annotation(DiffLinePosition),
}

/// Persistent review state for one old/new source pair.
pub struct DiffState {
    old: String,
    new: String,
    rows: Vec<DiffRow>,
    items: Rc<Vec<DiffViewItem>>,
    list: ListState,
    layout: DiffLayout,
    context: DiffContext,
    folded: BTreeSet<usize>,
    expanded_folds: BTreeSet<usize>,
    language: Option<Language>,
    old_tokens: Vec<Vec<Token>>,
    new_tokens: Vec<Vec<Token>>,
    rendered_rows: Cell<usize>,
    split_ratio: f32,
    decorations: Vec<DiffDecoration>,
    highlights: Vec<DiffSpanHighlight>,
    markers: Vec<DiffGutterMarker>,
    annotations: Vec<DiffAnnotation>,
    on_line_click: Option<DiffLineClickHandler>,
    on_add_annotation: Option<DiffAnnotationHandler>,
    focus: FocusHandle,
    row_height: Pixels,
    overdraw: Pixels,
}

impl DiffState {
    /// Create a state for `old` and `new`. Must be retained as a GPUI entity.
    pub fn new(old: impl Into<String>, new: impl Into<String>, cx: &mut Context<Self>) -> Self {
        let old = old.into();
        let new = new.into();
        let rows = source_rows(&old, &new);
        let context = DiffContext::default();
        let mut state = Self {
            old,
            new,
            rows,
            items: Rc::new(Vec::new()),
            list: ListState::new(0, ListAlignment::Top, px(96.)),
            layout: DiffLayout::Unified,
            context,
            folded: BTreeSet::new(),
            expanded_folds: BTreeSet::new(),
            language: None,
            old_tokens: Vec::new(),
            new_tokens: Vec::new(),
            rendered_rows: Cell::new(0),
            split_ratio: 0.5,
            decorations: Vec::new(),
            highlights: Vec::new(),
            markers: Vec::new(),
            annotations: Vec::new(),
            on_line_click: None,
            on_add_annotation: None,
            focus: cx.focus_handle(),
            row_height: px(24.),
            overdraw: px(96.),
        };
        state.rebuild_items(false);
        state
    }

    pub fn old(&self) -> &str {
        &self.old
    }

    pub fn new_source(&self) -> &str {
        &self.new
    }

    pub fn rows(&self) -> &[DiffRow] {
        &self.rows
    }

    /// Replace both source documents and rebuild aligned rows.
    pub fn set_source(
        &mut self,
        old: impl Into<String>,
        new: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        let old = old.into();
        let new = new.into();
        if self.old == old && self.new == new {
            return;
        }
        self.old = old;
        self.new = new;
        self.rows = source_rows(&self.old, &self.new);
        self.folded.clear();
        self.expanded_folds.clear();
        self.rebuild_items(true);
        self.retokenize();
        cx.notify();
    }

    pub fn language(&self) -> Option<Language> {
        self.language
    }

    /// Enable lexical highlighting. Tokens are cached per source line and
    /// reused by the rows materialized in the viewport.
    pub fn set_language(&mut self, language: Option<Language>, cx: &mut Context<Self>) {
        if self.language == language {
            return;
        }
        self.language = language;
        self.retokenize();
        self.list.remeasure();
        cx.notify();
    }

    pub fn syntax_tokens(&self, position: &DiffLinePosition) -> &[Token] {
        let Some(line) = position.line.checked_sub(1) else {
            return &[];
        };
        let tokens = match position.side {
            DiffSide::Old => &self.old_tokens,
            DiffSide::New => &self.new_tokens,
        };
        tokens.get(line).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Number of source-row elements materialized since the last take.
    pub fn take_rendered_rows(&self) -> usize {
        self.rendered_rows.replace(0)
    }

    pub fn note_rendered_row(&self) {
        self.rendered_rows.set(self.rendered_rows.get() + 1);
    }

    fn retokenize(&mut self) {
        if let Some(language) = self.language {
            self.old_tokens = tokenize(&self.old, language);
            self.new_tokens = tokenize(&self.new, language);
        } else {
            self.old_tokens.clear();
            self.new_tokens.clear();
        }
    }

    pub fn view_items(&self) -> &[DiffViewItem] {
        &self.items
    }

    pub fn shared_view_items(&self) -> Rc<Vec<DiffViewItem>> {
        self.items.clone()
    }

    pub fn list(&self) -> &ListState {
        &self.list
    }

    pub fn layout(&self) -> DiffLayout {
        self.layout
    }
    pub fn split_ratio(&self) -> f32 {
        self.split_ratio
    }

    pub fn set_split_ratio(&mut self, ratio: f32, cx: &mut Context<Self>) {
        let ratio = ratio.clamp(0.2, 0.8);
        if self.split_ratio != ratio {
            self.split_ratio = ratio;
            cx.notify();
        }
    }

    pub fn context(&self) -> DiffContext {
        self.context
    }

    pub fn annotations(&self) -> &[DiffAnnotation] {
        &self.annotations
    }

    pub fn decorations(&self) -> &[DiffDecoration] {
        &self.decorations
    }

    pub fn highlights(&self) -> &[DiffSpanHighlight] {
        &self.highlights
    }

    pub fn markers(&self) -> &[DiffGutterMarker] {
        &self.markers
    }

    pub fn set_layout(&mut self, layout: DiffLayout, cx: &mut Context<Self>) {
        if self.layout != layout {
            self.layout = layout;
            self.rebuild_items(true);
            cx.notify();
        }
    }

    pub fn toggle_layout(&mut self, cx: &mut Context<Self>) {
        let next = match self.layout {
            DiffLayout::Unified => DiffLayout::Split,
            DiffLayout::Split => DiffLayout::Unified,
        };
        self.set_layout(next, cx);
    }

    pub fn set_context(&mut self, context: DiffContext, cx: &mut Context<Self>) {
        if self.context != context {
            self.context = context;
            self.folded.clear();
            self.rebuild_items(true);
            cx.notify();
        }
    }

    pub fn set_row_height(&mut self, height: Pixels, cx: &mut Context<Self>) {
        let height = height.max(px(12.));
        if self.row_height != height {
            self.row_height = height;
            self.list
                .reset_with_uniform_height(self.items.len(), height);
            cx.notify();
        }
    }

    pub fn set_decorations(
        &mut self,
        decorations: impl IntoIterator<Item = DiffDecoration>,
        cx: &mut Context<Self>,
    ) {
        self.decorations = decorations.into_iter().collect();
        cx.notify();
    }

    pub fn set_highlights(
        &mut self,
        highlights: impl IntoIterator<Item = DiffSpanHighlight>,
        cx: &mut Context<Self>,
    ) {
        self.highlights = highlights.into_iter().collect();
        cx.notify();
    }

    pub fn set_gutter_markers(
        &mut self,
        markers: impl IntoIterator<Item = DiffGutterMarker>,
        cx: &mut Context<Self>,
    ) {
        self.markers = markers.into_iter().collect();
        cx.notify();
    }

    pub fn set_annotations(
        &mut self,
        annotations: impl IntoIterator<Item = DiffAnnotation>,
        cx: &mut Context<Self>,
    ) {
        self.annotations = annotations.into_iter().collect();
        self.rebuild_items(true);
        cx.notify();
    }

    pub fn add_annotation(&mut self, annotation: DiffAnnotation, cx: &mut Context<Self>) {
        if let Some(existing) = self
            .annotations
            .iter_mut()
            .find(|candidate| candidate.position == annotation.position)
        {
            existing.text = annotation.text;
        } else {
            self.annotations.push(annotation);
        }
        self.rebuild_items(true);
        cx.notify();
    }

    pub fn on_line_click(&mut self, handler: impl Fn(DiffLinePosition, &mut App) + 'static) {
        self.on_line_click = Some(Rc::new(handler));
    }

    pub fn on_add_annotation(&mut self, handler: impl Fn(DiffLinePosition, &mut App) + 'static) {
        self.on_add_annotation = Some(Rc::new(handler));
    }

    pub fn click_line(&self, position: DiffLinePosition, cx: &mut App) {
        if let Some(handler) = &self.on_line_click {
            handler(position, cx);
        }
    }

    pub fn request_annotation(&self, position: DiffLinePosition, cx: &mut App) {
        if let Some(handler) = &self.on_add_annotation {
            handler(position, cx);
        }
    }

    pub fn toggle_fold(&mut self, start: usize, cx: &mut Context<Self>) {
        match self.context {
            DiffContext::All => {
                if !self.folded.remove(&start) {
                    self.folded.insert(start);
                }
            }
            DiffContext::Lines(_) => {
                if !self.expanded_folds.remove(&start) {
                    self.expanded_folds.insert(start);
                }
            }
        }
        self.rebuild_items(true);
        cx.notify();
    }

    pub fn expand_all(&mut self, cx: &mut Context<Self>) {
        if !self.folded.is_empty()
            || !self.expanded_folds.is_empty()
            || matches!(self.context, DiffContext::Lines(_))
        {
            self.folded.clear();
            self.expanded_folds.clear();
            self.context = DiffContext::All;
            self.rebuild_items(true);
            cx.notify();
        }
    }

    pub fn scroll_to_row(&self, row: usize) {
        if let Some(item) = self
            .items
            .iter()
            .position(|item| matches!(item, DiffViewItem::Row(index) if *index == row))
        {
            self.list.scroll_to_reveal_item(item);
        }
    }

    pub fn row_at(&self, index: usize) -> Option<&DiffRow> {
        self.rows.get(index)
    }

    pub fn decorations_for(&self, position: &DiffLinePosition) -> Vec<&DiffDecoration> {
        self.decorations
            .iter()
            .filter(|decoration| decoration.contains(position))
            .collect()
    }

    pub fn highlights_for(&self, position: &DiffLinePosition) -> Vec<&DiffSpanHighlight> {
        self.highlights
            .iter()
            .filter(|highlight| highlight.position == *position)
            .collect()
    }

    pub fn markers_for(&self, position: &DiffLinePosition) -> Vec<&DiffGutterMarker> {
        self.markers
            .iter()
            .filter(|marker| marker.position == *position)
            .collect()
    }

    pub fn annotations_for(&self, position: &DiffLinePosition) -> Vec<&DiffAnnotation> {
        self.annotations
            .iter()
            .filter(|annotation| annotation.position == *position)
            .collect()
    }

    fn rebuild_items(&mut self, preserve_scroll: bool) {
        let visible = visible_rows(&self.rows, self.context);
        let mut items = Vec::new();
        let mut index = 0usize;
        while index < self.rows.len() {
            if !visible.contains(&index) {
                let start = index;
                while index < self.rows.len() && !visible.contains(&index) {
                    index += 1;
                }
                let hidden = match self.context {
                    DiffContext::All => self.folded.contains(&start),
                    DiffContext::Lines(_) => !self.expanded_folds.contains(&start),
                };
                if hidden {
                    items.push(DiffViewItem::Fold {
                        start,
                        len: index - start,
                    });
                    continue;
                }
                if matches!(self.context, DiffContext::Lines(_))
                    && self.expanded_folds.contains(&start)
                {
                    for row_index in start..index {
                        self.push_row_items(&mut items, row_index);
                        self.push_annotation_items(&mut items, row_index);
                    }
                    continue;
                }
            }
            self.push_row_items(&mut items, index);
            self.push_annotation_items(&mut items, index);
            index += 1;
        }
        let count = items.len();
        self.items = Rc::new(items);
        if preserve_scroll {
            self.list.reset_with_uniform_height(count, self.row_height);
        } else {
            self.list = ListState::new(count, ListAlignment::Top, self.overdraw)
                .with_uniform_item_height(self.row_height);
        }
    }
    fn push_row_items(&self, items: &mut Vec<DiffViewItem>, row_index: usize) {
        let row = &self.rows[row_index];
        if self.layout == DiffLayout::Unified && row.kind == DiffKind::Replace {
            for side in [DiffSide::Old, DiffSide::New] {
                if row.cell(side).line_no.is_some() {
                    items.push(DiffViewItem::Line {
                        row: row_index,
                        side,
                    });
                }
            }
        } else {
            items.push(DiffViewItem::Row(row_index));
        }
    }

    fn push_annotation_items(&self, items: &mut Vec<DiffViewItem>, row_index: usize) {
        let row = &self.rows[row_index];
        for side in [DiffSide::Old, DiffSide::New] {
            let Some(line) = row.cell(side).line_no else {
                continue;
            };
            let position = DiffLinePosition::new(side, line);
            if !self.annotations_for(&position).is_empty() {
                items.push(DiffViewItem::Annotation(position));
            }
        }
    }
}

impl Focusable for DiffState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for DiffState {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl gpui::IntoElement {
        gpui::div().track_focus(&self.focus)
    }
}

/// Indices of unchanged rows retained around change hunks.
pub fn visible_rows(rows: &[DiffRow], context: DiffContext) -> BTreeSet<usize> {
    let changed: BTreeSet<usize> = rows
        .iter()
        .filter(|row| row.kind != DiffKind::Equal)
        .map(|row| row.index)
        .collect();
    let mut visible = changed.clone();
    let radius = match context {
        DiffContext::All => return (0..rows.len()).collect(),
        DiffContext::Lines(lines) => lines,
    };
    for index in changed {
        let start = index.saturating_sub(radius);
        let end = (index + radius + 1).min(rows.len());
        visible.extend(start..end);
    }
    visible
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(rows: &[DiffRow]) -> Vec<DiffKind> {
        rows.iter().map(|row| row.kind).collect()
    }

    #[test]
    fn insertion_and_deletion_keep_original_numbers() {
        let rows = diff_rows(&["a", "b", "c"], &["a", "c"]);
        assert_eq!(
            kinds(&rows),
            vec![DiffKind::Equal, DiffKind::Delete, DiffKind::Equal]
        );
        assert_eq!(rows[1].old.line_no, Some(2));
        assert_eq!(rows[1].new.line_no, None);
        assert_eq!(rows[1].new.text, "");
        assert_eq!(rows[2].old.line_no, Some(3));
        assert_eq!(rows[2].new.line_no, Some(2));
    }

    #[test]
    fn split_replace_pairs_and_blanks_without_duplicating_equal_lines() {
        let rows = diff_rows(&["one", "old", "tail"], &["one", "new", "tail"]);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].old.line_no, Some(1));
        assert_eq!(rows[0].new.line_no, Some(1));
        assert_eq!(rows[1].kind, DiffKind::Replace);
        assert_eq!(rows[1].old.text, "old");
        assert_eq!(rows[1].new.text, "new");
        assert_eq!(rows[2].old.line_no, Some(3));
        assert_eq!(rows[2].new.line_no, Some(3));

        let uneven = diff_rows(&["a", "b"], &["x", "b", "c"]);
        let replace: Vec<_> = uneven
            .iter()
            .filter(|row| row.kind == DiffKind::Replace)
            .collect();
        assert_eq!(replace.len(), 1);
        assert_eq!(replace[0].old.line_no, Some(1));
        assert_eq!(replace[0].new.line_no, Some(1));
        let inserted: Vec<_> = uneven
            .iter()
            .filter(|row| row.kind == DiffKind::Insert)
            .collect();
        assert_eq!(inserted.len(), 1);
        assert_eq!(inserted[0].old.line_no, None);
        assert_eq!(inserted[0].new.line_no, Some(3));
    }

    #[test]
    fn unicode_inline_ranges_are_utf8_byte_offsets() {
        let rows = diff_rows(&["let 变量 = 1;"], &["let 变量 = 2;"]);
        let old = rows
            .iter()
            .flat_map(|row| row.old.inline.iter())
            .next()
            .expect("old inline range");
        let new = rows
            .iter()
            .flat_map(|row| row.new.inline.iter())
            .next()
            .expect("new inline range");
        assert_eq!(&rows[0].old.text[old.clone()], "1");
        assert_eq!(&rows[0].new.text[new.clone()], "2");

        let emoji = diff_rows(&["😀abc"], &["😀abd"]);
        for row in &emoji {
            for range in row.old.inline.iter().chain(row.new.inline.iter()) {
                let text = if row.old.inline.contains(range) {
                    &row.old.text
                } else {
                    &row.new.text
                };
                assert!(text.is_char_boundary(range.start));
                assert!(text.is_char_boundary(range.end));
                assert!(!text[range.clone()].is_empty());
            }
        }
    }

    #[test]
    fn empty_and_trailing_newline_documents_have_stable_numbers() {
        assert_eq!(split_source(""), (Vec::new(), false));
        assert_eq!(split_source("a\n"), (vec!["a"], false));
        assert_eq!(split_source("a"), (vec!["a"], true));
        assert_eq!(split_source("a\n\n"), (vec!["a", ""], false));
        assert_eq!(split_source("\n"), (vec![""], false));

        let empty_to_line = source_rows("", "one\n");
        assert_eq!(empty_to_line.len(), 1);
        assert_eq!(empty_to_line[0].old.line_no, None);
        assert_eq!(empty_to_line[0].new.line_no, Some(1));
        assert!(!empty_to_line[0].new.missing_newline);

        let line_to_empty = source_rows("one", "");
        assert_eq!(line_to_empty.len(), 1);
        assert_eq!(line_to_empty[0].old.line_no, Some(1));
        assert!(line_to_empty[0].old.missing_newline);
        assert_eq!(line_to_empty[0].new.line_no, None);

        let trailing_added = source_rows("a", "a\n");
        assert!(trailing_added.is_empty());
    }

    #[test]
    fn legacy_diff_lines_keeps_replace_delete_then_insert() {
        let lines = diff_lines(&["one"], &["two"]);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].kind, DiffKind::Delete);
        assert_eq!(lines[0].old_no, Some(1));
        assert_eq!(lines[0].new_no, None);
        assert_eq!(lines[1].kind, DiffKind::Insert);
        assert_eq!(lines[1].old_no, None);
        assert_eq!(lines[1].new_no, Some(1));

        let equal = diff_lines(&["same"], &["same"]);
        assert_eq!(equal.len(), 1);
        assert_eq!(equal[0].kind, DiffKind::Equal);
        assert_eq!(equal[0].old_no, Some(1));
        assert_eq!(equal[0].new_no, Some(1));
    }

    #[test]
    fn decorations_and_spans_stay_on_their_side() {
        let rows = diff_rows(&["old"], &["new"]);
        let old_pos = rows[0].position(DiffSide::Old).unwrap();
        let new_pos = rows[0].position(DiffSide::New).unwrap();
        let decoration = DiffDecoration::new(DiffLineRange::new(DiffSide::Old, 1, 1));
        assert!(decoration.contains(&old_pos));
        assert!(!decoration.contains(&new_pos));
        let highlight = DiffSpanHighlight::new(new_pos.clone(), 0..1);
        assert_eq!(highlight.position.side, DiffSide::New);
    }

    #[test]
    fn context_folding_hides_only_distant_equal_rows() {
        let old: Vec<String> = (0..20).map(|i| format!("line{i}")).collect();
        let new = old
            .iter()
            .enumerate()
            .map(|(i, line)| {
                if i == 10 {
                    "changed".into()
                } else {
                    line.clone()
                }
            })
            .collect::<Vec<_>>();
        let old_refs: Vec<&str> = old.iter().map(String::as_str).collect();
        let new_refs: Vec<&str> = new.iter().map(String::as_str).collect();
        let rows = diff_rows(&old_refs, &new_refs);
        let visible = visible_rows(&rows, DiffContext::Lines(1));
        assert!(visible.contains(&9));
        assert!(visible.contains(&10));
        assert!(visible.contains(&11));
        assert!(!visible.contains(&0));
        assert!(!visible.contains(&19));
    }

    #[test]
    fn parses_conflict_region() {
        let text = "keep\n<<<<<<< HEAD\nours line\n=======\ntheirs line\n>>>>>>> branch\nafter";
        let cs = parse_conflicts(text);
        assert_eq!(cs.len(), 1);
        assert_eq!(cs[0].ours, vec!["ours line".to_string()]);
        assert_eq!(cs[0].theirs, vec!["theirs line".to_string()]);
        assert_eq!(cs[0].start_line, 1);
    }

    #[test]
    fn parses_multiple_conflicts() {
        let text = "<<<<<<<\na\n=======\nb\n>>>>>>>\nmid\n<<<<<<<\nc\n=======\nd\n>>>>>>>";
        assert_eq!(parse_conflicts(text).len(), 2);
    }

    #[test]
    fn unterminated_conflict_is_ignored() {
        let text = "<<<<<<<\na\n=======\nb\n";
        assert!(parse_conflicts(text).is_empty());
    }
}
