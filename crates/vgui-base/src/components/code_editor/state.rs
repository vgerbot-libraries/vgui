use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

use gpui::{App, AppContext, Context, Entity, FocusHandle, Focusable, Render, Task, Window};
use vgui::UndoHistory;

use super::{
    find_matches, CodeAction, CodeActionProvider, Completion, CompletionProvider,
    DefinitionLocation, DefinitionProvider, Diagnostic, DocumentColor, DocumentColorProvider,
    DocumentFormattingProvider, FoldRange, FoldingRangeProvider, HoverInfo, HoverProvider,
    InlayHint, InlayHintProvider, SearchOptions, Selection, SemanticToken, SemanticTokenProvider,
    TextBuffer, TextEdit,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorSnapshot {
    pub text: String,
    pub selections: Vec<Selection>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchState {
    pub open: bool,
    pub replace_open: bool,
    pub query: String,
    pub replacement: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub matches: Vec<Range<usize>>,
    pub current: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct CompletionState {
    pub items: Vec<Completion>,
    pub selected: usize,
    pub open: bool,
}

#[derive(Clone, Debug, Default)]
pub struct HoverState {
    pub info: Option<HoverInfo>,
    pub offset: usize,
}

#[derive(Clone, Debug, Default)]
pub struct CodeActionState {
    pub actions: Vec<CodeAction>,
    pub selected: usize,
    pub open: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchFocus {
    #[default]
    Editor,
    Query,
    Replacement,
}

struct Pending<T> {
    revision: u64,
    request_id: u64,
    _task: Task<()>,
    _output: std::marker::PhantomData<fn(T)>,
}

impl<T> Pending<T> {
    fn new(revision: u64, request_id: u64, task: Task<()>) -> Self {
        Self {
            revision,
            request_id,
            _task: task,
            _output: std::marker::PhantomData,
        }
    }
}

/// Persistent editor model. All offsets and edits are UTF-8 byte ranges.
pub struct EditorState {
    pub buffer: TextBuffer,
    pub selections: Vec<Selection>,
    pub history: UndoHistory<EditorSnapshot>,
    pub history_group_open: bool,
    pub marked: Option<Range<usize>>,
    pub search: SearchState,
    pub search_focus: SearchFocus,
    pub folded: BTreeSet<usize>,
    pub diagnostics: Vec<Diagnostic>,
    pub provider_folds: Vec<FoldRange>,
    pub completion: CompletionState,
    pub hover: HoverState,
    pub actions: CodeActionState,
    pub definitions: Vec<DefinitionLocation>,
    pub inlay_hints: Vec<InlayHint>,
    pub semantic_tokens: Vec<SemanticToken>,
    pub colors: Vec<DocumentColor>,
    pub revision: u64,
    providers_started: bool,
    decorations_revision: u64,
    pub request_id: u64,
    pub focus_handle: FocusHandle,
    pub scroll_handle: gpui::UniformListScrollHandle,
    pub scroll_offset: f32,
    pub readonly: bool,
    pub disabled: bool,
    pub language: super::Language,
    pub on_change: Option<Rc<dyn Fn(&str, &mut App)>>,
    pub on_open_definition: Option<Rc<dyn Fn(&DefinitionLocation, &mut App)>>,
    pub hover_provider: Option<Rc<dyn HoverProvider>>,
    pub code_action_provider: Option<Rc<dyn CodeActionProvider>>,
    pub definition_provider: Option<Rc<dyn DefinitionProvider>>,
    pub inlay_hint_provider: Option<Rc<dyn InlayHintProvider>>,
    pub semantic_token_provider: Option<Rc<dyn SemanticTokenProvider>>,
    pub document_color_provider: Option<Rc<dyn DocumentColorProvider>>,
    pub completion_provider: Option<Rc<dyn CompletionProvider>>,
    pub diagnostic_provider: Option<Rc<dyn super::DiagnosticProvider>>,
    pub folding_range_provider: Option<Rc<dyn FoldingRangeProvider>>,
    pub formatting_provider: Option<Rc<dyn DocumentFormattingProvider>>,
    pub pending_hover: Option<Pending<Option<HoverInfo>>>,
    pub pending_actions: Option<Pending<Vec<CodeAction>>>,
    pub pending_definitions: Option<Pending<Vec<DefinitionLocation>>>,
    pub pending_inlay: Option<Pending<Vec<InlayHint>>>,
    pub pending_semantic: Option<Pending<Vec<SemanticToken>>>,
    pub pending_colors: Option<Pending<Vec<DocumentColor>>>,
    pub pending_completion: Option<Pending<Vec<Completion>>>,
    pub pending_diagnostics: Option<Pending<Vec<Diagnostic>>>,
    pub pending_folding: Option<Pending<Vec<FoldRange>>>,
    pub pending_format: Option<Pending<Vec<TextEdit>>>,
    #[doc(hidden)]
    pub rendered_lines: Rc<std::cell::Cell<usize>>,
}

impl EditorState {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let buffer = TextBuffer::from_str("");
        let selections = vec![Selection::caret(0)];
        Self {
            buffer: buffer.clone(),
            selections: selections.clone(),
            history: UndoHistory::with_capacity(
                EditorSnapshot {
                    text: String::new(),
                    selections,
                },
                500,
            ),
            history_group_open: false,
            marked: None,
            search: SearchState::default(),
            search_focus: SearchFocus::Editor,
            folded: BTreeSet::new(),
            diagnostics: Vec::new(),
            provider_folds: Vec::new(),
            completion: CompletionState::default(),
            hover: HoverState::default(),
            actions: CodeActionState::default(),
            definitions: Vec::new(),
            inlay_hints: Vec::new(),
            semantic_tokens: Vec::new(),
            colors: Vec::new(),
            providers_started: false,
            decorations_revision: u64::MAX,
            revision: 0,
            request_id: 0,
            focus_handle: cx.focus_handle(),
            scroll_handle: gpui::UniformListScrollHandle::new(),
            scroll_offset: 0.0,
            readonly: false,
            disabled: false,
            language: super::Language::Rust,
            on_change: None,
            on_open_definition: None,
            hover_provider: None,
            code_action_provider: None,
            definition_provider: None,
            inlay_hint_provider: None,
            semantic_token_provider: None,
            document_color_provider: None,
            completion_provider: None,
            diagnostic_provider: None,
            folding_range_provider: None,
            formatting_provider: None,
            pending_hover: None,
            pending_actions: None,
            pending_definitions: None,
            pending_inlay: None,
            pending_semantic: None,
            pending_colors: None,
            pending_completion: None,
            pending_diagnostics: None,
            pending_folding: None,
            pending_format: None,
            rendered_lines: Rc::new(std::cell::Cell::new(0)),
        }
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.set_text_without_history(text.into());
        self
    }

    fn set_text_without_history(&mut self, text: String) {
        self.buffer = TextBuffer::from_str(&text);
        self.selections = vec![Selection::caret(self.buffer.len_bytes())];
        self.revision = self.revision.wrapping_add(1);
        self.history = UndoHistory::with_capacity(self.snapshot(), 500);
        self.history_group_open = false;
        self.marked = None;
        self.refresh_search();
    }

    pub fn text(&self) -> String {
        self.buffer.to_string()
    }

    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn selections(&self) -> &[Selection] {
        &self.selections
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        let text = text.into();
        if text == self.text() {
            return;
        }
        self.set_text_without_history(text);
        self.notify_change(cx);
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.history_group_open = false;
        if let Some(snapshot) = self.history.undo().cloned() {
            self.restore_snapshot(snapshot, cx);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.history_group_open = false;
        if let Some(snapshot) = self.history.redo().cloned() {
            self.restore_snapshot(snapshot, cx);
        }
    }

    fn restore_snapshot(&mut self, snapshot: EditorSnapshot, cx: &mut Context<Self>) {
        self.buffer = TextBuffer::from_str(&snapshot.text);
        self.selections = if snapshot.selections.is_empty() {
            vec![Selection::caret(0)]
        } else {
            snapshot.selections
        };
        self.marked = None;
        self.revision = self.revision.wrapping_add(1);
        self.refresh_search();
        self.notify_change(cx);
    }

    fn snapshot(&self) -> EditorSnapshot {
        EditorSnapshot {
            text: self.text(),
            selections: self.selections.clone(),
        }
    }

    fn commit(&mut self, before: EditorSnapshot, continuous: bool, cx: &mut Context<Self>) {
        if before.text == self.text() {
            return;
        }
        let after = self.snapshot();
        if continuous && self.history_group_open {
            self.history.amend(after);
        } else {
            self.history.push(after);
        }
        self.history_group_open = continuous;
        self.revision = self.revision.wrapping_add(1);
        self.marked = None;
        self.refresh_search();
        self.notify_change(cx);
        self.request_diagnostics(cx);
        self.request_folding(cx);
    }

    fn notify_change(&self, cx: &mut Context<Self>) {
        let text = self.text();
        if let Some(callback) = &self.on_change {
            callback(&text, &mut **cx);
        }
        cx.notify();
    }

    pub fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        self.replace_selections(text, false, cx);
    }

    pub fn replace(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        self.apply_edits(
            vec![TextEdit {
                range,
                text: text.into(),
            }],
            false,
            cx,
        );
    }

    pub fn replace_selections(&mut self, text: &str, continuous: bool, cx: &mut Context<Self>) {
        let edits = self
            .selections
            .iter()
            .map(|selection| TextEdit {
                range: selection.range(),
                text: text.into(),
            })
            .collect();
        self.apply_edits(edits, continuous, cx);
    }

    /// Apply non-overlapping edits in descending offset order. All edits form
    /// one undo transaction and selections map to the replacement ends.
    pub fn apply_edits(
        &mut self,
        mut edits: Vec<TextEdit>,
        continuous: bool,
        cx: &mut Context<Self>,
    ) {
        if self.readonly || self.disabled || edits.is_empty() {
            return;
        }
        let before = self.snapshot();
        edits.sort_by(|a, b| {
            b.range
                .start
                .cmp(&a.range.start)
                .then(b.range.end.cmp(&a.range.end))
        });
        edits.dedup_by(|a, b| a.range == b.range && a.text == b.text);
        for pair in edits.windows(2) {
            if pair[1].range.end > pair[0].range.start {
                return;
            }
        }
        let mut new_selections = Vec::with_capacity(edits.len());
        for edit in &edits {
            let start = edit.range.start.min(self.buffer.len_bytes());
            let end = edit.range.end.min(self.buffer.len_bytes()).max(start);
            self.buffer.replace(start..end, &edit.text);
            new_selections.push(Selection::caret(start + edit.text.len()));
        }
        new_selections.sort_by_key(|selection| selection.head);
        self.selections = new_selections;
        self.completion.open = false;
        self.hover.info = None;
        self.commit(before, continuous, cx);
    }

    pub fn select_all(&mut self) {
        let end = self.buffer.len_bytes();
        self.selections = vec![Selection::new(0, end)];
    }

    pub fn move_cursor(&mut self, offset: usize, extend: bool) {
        let offset = floor_boundary(&self.buffer, offset);
        for selection in &mut self.selections {
            selection.head = offset;
            if !extend {
                selection.anchor = offset;
            }
        }
        if self.selections.is_empty() {
            self.selections.push(Selection::caret(offset));
        }
        self.history_group_open = false;
    }

    pub fn add_caret(&mut self, offset: usize) {
        let offset = floor_boundary(&self.buffer, offset);
        if self
            .selections
            .iter()
            .all(|selection| selection.head != offset)
        {
            self.selections.push(Selection::caret(offset));
            self.selections.sort_by_key(|selection| selection.head);
        }
    }

    pub fn primary(&self) -> Selection {
        self.selections.last().copied().unwrap_or_default()
    }

    pub fn set_query(&mut self, query: impl Into<String>, cx: &mut Context<Self>) {
        self.search.query = query.into();
        self.search.open = true;
        self.refresh_search();
        cx.notify();
    }

    pub fn set_search_options(
        &mut self,
        case_sensitive: bool,
        whole_word: bool,
        cx: &mut Context<Self>,
    ) {
        self.search.case_sensitive = case_sensitive;
        self.search.whole_word = whole_word;
        self.refresh_search();
        cx.notify();
    }

    fn refresh_search(&mut self) {
        let options = SearchOptions {
            query: self.search.query.clone(),
            case_sensitive: self.search.case_sensitive,
            whole_word: self.search.whole_word,
        };
        self.search.matches = find_matches(&self.buffer, &options);
        if self.search.matches.is_empty() {
            self.search.current = None;
        } else if self.search.current.is_none()
            || self
                .search
                .current
                .is_some_and(|index| index >= self.search.matches.len())
        {
            self.search.current = Some(0);
        }
    }

    pub fn find_next(&mut self, previous: bool, cx: &mut Context<Self>) {
        if self.search.matches.is_empty() {
            self.refresh_search();
        }
        let len = self.search.matches.len();
        if len == 0 {
            return;
        }
        let current = self.search.current.unwrap_or(0);
        let next = if previous {
            (current + len - 1) % len
        } else {
            (current + 1) % len
        };
        self.select_match(next, cx);
    }

    fn select_match(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(range) = self.search.matches.get(index).cloned() else {
            return;
        };
        self.search.current = Some(index);
        self.selections = vec![Selection::new(range.start, range.end)];
        self.reveal_offset(range.start);
        cx.notify();
    }

    pub fn find_current(&mut self, cx: &mut Context<Self>) {
        if let Some(index) = self.search.current {
            self.select_match(index, cx);
        } else {
            self.find_next(false, cx);
        }
    }

    pub fn replace_current(&mut self, cx: &mut Context<Self>) {
        let Some(index) = self.search.current else {
            return;
        };
        let Some(range) = self.search.matches.get(index).cloned() else {
            return;
        };
        let replacement = self.search.replacement.clone();
        self.apply_edits(
            vec![TextEdit {
                range,
                text: replacement,
            }],
            true,
            cx,
        );
        self.find_next(false, cx);
    }

    pub fn replace_all(&mut self, cx: &mut Context<Self>) {
        if self.search.matches.is_empty() {
            return;
        }
        let edits = self
            .search
            .matches
            .iter()
            .cloned()
            .map(|range| TextEdit {
                range,
                text: self.search.replacement.clone(),
            })
            .collect();
        self.apply_edits(edits, true, cx);
        self.refresh_search();
        cx.notify();
    }

    pub fn set_diagnostics(&mut self, diagnostics: Vec<Diagnostic>, cx: &mut Context<Self>) {
        self.diagnostics = diagnostics;
        cx.notify();
    }

    pub fn toggle_fold(&mut self, line: usize, cx: &mut Context<Self>) {
        if !self.folded.remove(&line) {
            self.folded.insert(line);
        }
        cx.notify();
    }

    pub fn is_folded(&self, line: usize) -> bool {
        self.folded.contains(&line)
    }

    /// Number of line elements materialized since the previous measurement.
    pub fn take_rendered_lines(&self) -> usize {
        self.rendered_lines.replace(0)
    }

    pub fn visible_line_indices(&self) -> Vec<usize> {
        let mut result = Vec::new();
        let mut line = 0;
        while line < self.buffer.line_count() {
            result.push(line);
            if self.folded.contains(&line) {
                line = self.fold_end(line).unwrap_or(line) + 1;
            } else {
                line += 1;
            }
        }
        result
    }

    pub fn fold_end(&self, line: usize) -> Option<usize> {
        self.folding_ranges()
            .into_iter()
            .filter(|range| range.start_line == line)
            .map(|range| range.end_line)
            .min_by_key(|end| *end)
    }

    pub fn folding_ranges(&self) -> Vec<FoldRange> {
        let mut ranges = Vec::new();
        let mut stack: Vec<(usize, u8)> = Vec::new();
        for line in 0..self.buffer.line_count() {
            let text = self.buffer.slice(self.buffer.line_range(line));
            let indent = text
                .bytes()
                .take_while(|b| *b == b' ' || *b == b'\t')
                .count();
            let trimmed = text.trim();
            if trimmed.is_empty() {
                continue;
            }
            while stack
                .last()
                .is_some_and(|(start, level)| *level >= indent as u8 && line > *start)
            {
                let (start, _) = stack.pop().expect("stack checked");
                if line > start + 1 {
                    ranges.push(FoldRange {
                        start_line: start,
                        end_line: line - 1,
                    });
                }
            }
            if trimmed.ends_with('{') || trimmed.ends_with(':') {
                stack.push((line, indent as u8));
            }
        }
        if let Some(last) = self.buffer.line_count().checked_sub(1) {
            for (start, _) in stack {
                if last > start + 1 {
                    ranges.push(FoldRange {
                        start_line: start,
                        end_line: last,
                    });
                }
            }
        }
        ranges
    }

    pub fn set_hover_provider(&mut self, provider: Rc<dyn HoverProvider>) {
        self.hover_provider = Some(provider);
    }
    pub fn set_code_action_provider(&mut self, provider: Rc<dyn CodeActionProvider>) {
        self.code_action_provider = Some(provider);
    }
    pub fn set_definition_provider(&mut self, provider: Rc<dyn DefinitionProvider>) {
        self.definition_provider = Some(provider);
    }
    pub fn set_inlay_hint_provider(&mut self, provider: Rc<dyn InlayHintProvider>) {
        self.inlay_hint_provider = Some(provider);
    }
    pub fn set_semantic_token_provider(&mut self, provider: Rc<dyn SemanticTokenProvider>) {
        self.semantic_token_provider = Some(provider);
    }
    pub fn set_document_color_provider(&mut self, provider: Rc<dyn DocumentColorProvider>) {
        self.document_color_provider = Some(provider);
    }
    pub fn set_completion_provider(&mut self, provider: Rc<dyn CompletionProvider>) {
        self.completion_provider = Some(provider);
    }
    pub fn set_diagnostic_provider(&mut self, provider: Rc<dyn super::DiagnosticProvider>) {
        self.diagnostic_provider = Some(provider);
    }
    pub fn set_folding_range_provider(&mut self, provider: Rc<dyn FoldingRangeProvider>) {
        self.folding_range_provider = Some(provider);
    }
    pub fn set_formatting_provider(&mut self, provider: Rc<dyn DocumentFormattingProvider>) {
        self.formatting_provider = Some(provider);
    }
    pub fn on_change(&mut self, callback: impl Fn(&str, &mut App) + 'static) {
        self.on_change = Some(Rc::new(callback));
    }
    pub fn on_open_definition(
        &mut self,
        callback: impl Fn(&DefinitionLocation, &mut App) + 'static,
    ) {
        self.on_open_definition = Some(Rc::new(callback));
    }

    fn next_request(&mut self) -> (u64, u64) {
        self.request_id = self.request_id.wrapping_add(1);
        (self.revision, self.request_id)
    }

    pub fn request_completion(&mut self, cx: &mut Context<Self>) {
        let Some(provider) = self.completion_provider.clone() else {
            return;
        };
        let (revision, request_id) = self.next_request();
        let offset = self.primary().head;
        let task = provider.complete(self.buffer.clone(), offset);
        self.pending_completion = Some(Pending {
            revision,
            request_id,
            _output: std::marker::PhantomData,
            _task: cx.spawn(async move |this, cx| {
                let items = task.await;
                this.update(cx, |this, cx| {
                    if this.current_revision(revision)
                        && this
                            .pending_completion
                            .as_ref()
                            .is_some_and(|pending| pending.request_id == request_id)
                    {
                        this.completion = CompletionState {
                            items,
                            selected: 0,
                            open: true,
                        };
                        cx.notify();
                    }
                })
                .ok();
            }),
        });
    }

    fn current_revision(&self, revision: u64) -> bool {
        self.revision == revision
    }

    pub fn request_diagnostics(&mut self, cx: &mut Context<Self>) {
        let Some(provider) = self.diagnostic_provider.clone() else {
            return;
        };
        let (revision, request_id) = self.next_request();
        let task = provider.diagnostics(self.buffer.clone());
        self.pending_diagnostics = Some(Pending {
            revision,
            request_id,
            _output: std::marker::PhantomData,
            _task: cx.spawn(async move |this, cx| {
                let diagnostics = task.await;
                this.update(cx, |this, cx| {
                    if this.current_revision(revision)
                        && this
                            .pending_diagnostics
                            .as_ref()
                            .is_some_and(|pending| pending.request_id == request_id)
                    {
                        this.diagnostics = diagnostics;
                        cx.notify();
                    }
                })
                .ok();
            }),
        });
    }

    pub fn request_folding(&mut self, cx: &mut Context<Self>) {
        let Some(provider) = self.folding_range_provider.clone() else {
            return;
        };
        let (revision, request_id) = self.next_request();
        let task = provider.folding_ranges(self.buffer.clone());
        self.pending_folding = Some(Pending {
            revision,
            request_id,
            _output: std::marker::PhantomData,
            _task: cx.spawn(async move |this, cx| {
                let ranges = task.await;
                this.update(cx, |this, cx| {
                    if this.current_revision(revision)
                        && this
                            .pending_folding
                            .as_ref()
                            .is_some_and(|pending| pending.request_id == request_id)
                    {
                        this.provider_folds = ranges;
                        cx.notify();
                    }
                })
                .ok();
            }),
        });
    }

    pub fn request_hover(&mut self, offset: usize, cx: &mut Context<Self>) {
        let Some(provider) = self.hover_provider.clone() else {
            return;
        };
        let (revision, request_id) = self.next_request();
        let task = provider.hover(self.buffer.clone(), offset);
        self.pending_hover = Some(Pending {
            revision,
            request_id,
            _output: std::marker::PhantomData,
            _task: cx.spawn(async move |this, cx| {
                let info = task.await;
                this.update(cx, |this, cx| {
                    if this.current_revision(revision)
                        && this
                            .pending_hover
                            .as_ref()
                            .is_some_and(|pending| pending.request_id == request_id)
                    {
                        this.hover = HoverState { info, offset };
                        cx.notify();
                    }
                })
                .ok();
            }),
        });
    }

    pub fn request_code_actions(&mut self, cx: &mut Context<Self>) {
        let Some(provider) = self.code_action_provider.clone() else {
            return;
        };
        let range = self.primary().range();
        let (revision, request_id) = self.next_request();
        let task = provider.actions(self.buffer.clone(), range);
        self.pending_actions = Some(Pending {
            revision,
            request_id,
            _output: std::marker::PhantomData,
            _task: cx.spawn(async move |this, cx| {
                let actions = task.await;
                this.update(cx, |this, cx| {
                    if this.current_revision(revision)
                        && this
                            .pending_actions
                            .as_ref()
                            .is_some_and(|pending| pending.request_id == request_id)
                    {
                        this.actions = CodeActionState {
                            actions,
                            selected: 0,
                            open: true,
                        };
                        cx.notify();
                    }
                })
                .ok();
            }),
        });
    }

    pub fn request_definitions(&mut self, cx: &mut Context<Self>) {
        let Some(provider) = self.definition_provider.clone() else {
            return;
        };
        let offset = self.primary().head;
        let (revision, request_id) = self.next_request();
        let task = provider.definitions(self.buffer.clone(), offset);
        self.pending_definitions = Some(Pending {
            revision,
            request_id,
            _output: std::marker::PhantomData,
            _task: cx.spawn(async move |this, cx| {
                let locations = task.await;
                this.update(cx, |this, cx| {
                    if this.current_revision(revision)
                        && this
                            .pending_definitions
                            .as_ref()
                            .is_some_and(|pending| pending.request_id == request_id)
                    {
                        if let Some(first) = locations.first() {
                            if let Some(callback) = &this.on_open_definition {
                                callback(first, &mut **cx);
                            }
                        }
                        this.definitions = locations;
                        cx.notify();
                    }
                })
                .ok();
            }),
        });
    }

    pub fn request_visible_decorations(&mut self, visible: Range<usize>, cx: &mut Context<Self>) {
        if let Some(provider) = self.inlay_hint_provider.clone() {
            let (revision, request_id) = self.next_request();
            let task = provider.inlay_hints(self.buffer.clone(), visible.clone());
            self.pending_inlay = Some(Pending {
                revision,
                request_id,
                _output: std::marker::PhantomData,
                _task: cx.spawn(async move |this, cx| {
                    let hints = task.await;
                    this.update(cx, |this, cx| {
                        if this.current_revision(revision)
                            && this
                                .pending_inlay
                                .as_ref()
                                .is_some_and(|pending| pending.request_id == request_id)
                        {
                            this.inlay_hints = hints;
                            cx.notify();
                        }
                    })
                    .ok();
                }),
            });
        }
        if let Some(provider) = self.semantic_token_provider.clone() {
            let (revision, request_id) = self.next_request();
            let task = provider.tokens(self.buffer.clone(), visible.clone());
            self.pending_semantic = Some(Pending {
                revision,
                request_id,
                _output: std::marker::PhantomData,
                _task: cx.spawn(async move |this, cx| {
                    let tokens = task.await;
                    this.update(cx, |this, cx| {
                        if this.current_revision(revision)
                            && this
                                .pending_semantic
                                .as_ref()
                                .is_some_and(|pending| pending.request_id == request_id)
                        {
                            this.semantic_tokens = tokens;
                            cx.notify();
                        }
                    })
                    .ok();
                }),
            });
        }
        if let Some(provider) = self.document_color_provider.clone() {
            let (revision, request_id) = self.next_request();
            let task = provider.colors(self.buffer.clone(), visible);
            self.pending_colors = Some(Pending {
                revision,
                request_id,
                _output: std::marker::PhantomData,
                _task: cx.spawn(async move |this, cx| {
                    let colors = task.await;
                    this.update(cx, |this, cx| {
                        if this.current_revision(revision)
                            && this
                                .pending_colors
                                .as_ref()
                                .is_some_and(|pending| pending.request_id == request_id)
                        {
                            this.colors = colors;
                            cx.notify();
                        }
                    })
                    .ok();
                }),
            });
        }
    }

    pub fn format(&mut self, cx: &mut Context<Self>) {
        let Some(provider) = self.formatting_provider.clone() else {
            return;
        };
        let (revision, request_id) = self.next_request();
        let task = provider.format(self.buffer.clone());
        self.pending_format = Some(Pending {
            revision,
            request_id,
            _output: std::marker::PhantomData,
            _task: cx.spawn(async move |this, cx| {
                let edits = task.await;
                this.update(cx, |this, cx| {
                    if this.current_revision(revision)
                        && this
                            .pending_format
                            .as_ref()
                            .is_some_and(|pending| pending.request_id == request_id)
                    {
                        this.apply_edits(edits, false, cx);
                    }
                })
                .ok();
            }),
        });
    }

    pub fn apply_completion(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(completion) = self.completion.items.get(index).cloned() else {
            return;
        };
        let range = completion
            .replace_range
            .unwrap_or_else(|| self.word_range(self.primary().head));
        self.apply_edits(
            vec![TextEdit {
                range,
                text: completion.insert_text,
            }],
            false,
            cx,
        );
        self.completion.open = false;
    }

    pub fn apply_code_action(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(action) = self.actions.actions.get(index).cloned() else {
            return;
        };
        self.apply_edits(action.edits, false, cx);
        self.actions.open = false;
    }

    pub fn set_readonly(&mut self, readonly: bool) {
        self.readonly = readonly;
    }

    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    pub fn set_language(&mut self, language: super::Language) {
        self.language = language;
    }

    /// Fluent language selection for renderer construction.
    pub fn with_language(mut self, language: super::Language) -> Self {
        self.language = language;
        self
    }

    pub fn set_search_focus(&mut self, focus: SearchFocus, cx: &mut Context<Self>) {
        self.search_focus = focus;
        cx.notify();
    }

    pub fn edit_search_field(&mut self, text: &str, cx: &mut Context<Self>) {
        match self.search_focus {
            SearchFocus::Query => {
                let mut query = self.search.query.clone();
                query.push_str(text);
                self.set_query(query, cx);
            }
            SearchFocus::Replacement => {
                self.search.replacement.push_str(text);
                cx.notify();
            }
            SearchFocus::Editor => {}
        }
    }

    pub fn search_backspace(&mut self, cx: &mut Context<Self>) {
        match self.search_focus {
            SearchFocus::Query => {
                self.search.query.pop();
                let query = self.search.query.clone();
                self.set_query(query, cx);
            }
            SearchFocus::Replacement => {
                self.search.replacement.pop();
                cx.notify();
            }
            SearchFocus::Editor => {}
        }
    }

    pub fn toggle_search_case(&mut self, cx: &mut Context<Self>) {
        self.search.case_sensitive = !self.search.case_sensitive;
        self.refresh_search();
        cx.notify();
    }

    pub fn toggle_search_word(&mut self, cx: &mut Context<Self>) {
        self.search.whole_word = !self.search.whole_word;
        self.refresh_search();
        cx.notify();
    }

    pub fn close_search(&mut self, cx: &mut Context<Self>) {
        self.search.open = false;
        self.search_focus = SearchFocus::Editor;
        cx.notify();
    }

    pub fn close_transient_ui(&mut self) {
        self.completion.open = false;
        self.actions.open = false;
        self.hover.info = None;
        self.definitions.clear();
        self.search_focus = SearchFocus::Editor;
    }

    pub fn ensure_provider_requests(&mut self, cx: &mut Context<Self>) {
        if !self.providers_started {
            self.providers_started = true;
            self.request_diagnostics(cx);
            self.request_folding(cx);
        }
        if self.decorations_revision != self.revision {
            self.decorations_revision = self.revision;
            let visible = 0..self.buffer.len_bytes();
            self.request_visible_decorations(visible, cx);
        }
    }

    fn word_range(&self, offset: usize) -> Range<usize> {
        let text = self.text();
        let offset = floor_boundary(&self.buffer, offset);
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut start = offset;
        while start > 0 {
            let previous = text[..start].chars().next_back().unwrap_or(' ');
            if !is_word(previous) {
                break;
            }
            start -= previous.len_utf8();
        }
        let mut end = offset;
        while end < text.len() {
            let next = text[end..].chars().next().unwrap_or(' ');
            if !is_word(next) {
                break;
            }
            end += next.len_utf8();
        }
        start..end
    }

    pub fn reveal_offset(&mut self, offset: usize) {
        let line = self.buffer.position_at(offset).line;
        let visible = self.visible_line_indices();
        let index = visible
            .iter()
            .position(|candidate| *candidate >= line)
            .unwrap_or(visible.len().saturating_sub(1));
        self.scroll_handle
            .scroll_to_item(index, gpui::ScrollStrategy::Center);
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }
}

impl EditorState {
    pub fn utf16_offset(&self, byte: usize) -> usize {
        let position = self.buffer.lsp_position(byte);
        let line_start = self.buffer.byte_at(super::BufferPosition {
            line: position.line as usize,
            byte: 0,
        });
        let prefix = self
            .buffer
            .slice(line_start..byte.min(self.buffer.len_bytes()));
        let preceding_lines: usize = self.buffer.to_string()[..line_start].encode_utf16().count();
        preceding_lines + prefix.encode_utf16().count()
    }

    pub fn byte_from_utf16(&self, offset: usize) -> usize {
        let text = self.text();
        let mut units = 0;
        for (index, ch) in text.char_indices() {
            if units >= offset {
                return index;
            }
            units += ch.len_utf16();
        }
        text.len()
    }

    pub fn line_start(&self, offset: usize) -> usize {
        let position = self.buffer.position_at(offset);
        self.buffer.line_range(position.line).start
    }

    pub fn line_end(&self, offset: usize) -> usize {
        let position = self.buffer.position_at(offset);
        self.buffer.line_range(position.line).end
    }

    pub fn previous_char(&self, offset: usize) -> usize {
        let text = self.text();
        let offset = floor_boundary(&self.buffer, offset);
        text[..offset]
            .char_indices()
            .next_back()
            .map(|(index, _)| index)
            .unwrap_or(0)
    }

    pub fn next_char(&self, offset: usize) -> usize {
        let text = self.text();
        let offset = floor_boundary(&self.buffer, offset);
        text[offset..]
            .chars()
            .next()
            .map(|ch| offset + ch.len_utf8())
            .unwrap_or(text.len())
    }

    pub fn previous_word(&self, offset: usize) -> usize {
        let text = self.text();
        let mut start = self.previous_char(offset);
        while start > 0
            && text[..start]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace)
        {
            start = self.previous_char(start);
        }
        while start > 0 {
            let previous = text[..start].chars().next_back().unwrap_or(' ');
            if previous.is_whitespace() || !(previous.is_alphanumeric() || previous == '_') {
                break;
            }
            start = self.previous_char(start);
        }
        start
    }

    pub fn next_word(&self, offset: usize) -> usize {
        let text = self.text();
        let mut end = self.next_char(offset);
        while end < text.len()
            && text[..end]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace)
        {
            end = self.next_char(end);
        }
        while end < text.len() {
            let next = text[end..].chars().next().unwrap_or(' ');
            if next.is_whitespace() || !(next.is_alphanumeric() || next == '_') {
                break;
            }
            end = self.next_char(end);
        }
        end
    }

    pub fn adjacent_line(&self, offset: usize, down: bool) -> usize {
        let position = self.buffer.position_at(offset);
        let target_line = if down {
            position.line + 1
        } else {
            position.line.saturating_sub(1)
        };
        if target_line >= self.buffer.line_count() {
            return if down { self.buffer.len_bytes() } else { 0 };
        }
        let target = self.buffer.line_range(target_line);
        let column = position.byte;
        target.start + column.min(target.len())
    }

    pub fn indentation(&self, offset: usize) -> String {
        let start = self.line_start(offset);
        let end = self.line_end(offset);
        let line = self.buffer.slice(start..end);
        let indent: String = line
            .chars()
            .take_while(|ch| *ch == ' ' || *ch == '\t')
            .collect();
        if line.trim_end().ends_with('{') || line.trim_end().ends_with(':') {
            format!("{indent}    ")
        } else {
            indent
        }
    }

    pub fn delete_direction(&mut self, forward: bool, word: bool, cx: &mut Context<Self>) {
        let selections = self.selections.clone();
        let edits = selections
            .iter()
            .map(|selection| {
                let range = if !selection.range().is_empty() {
                    selection.range()
                } else if forward {
                    let end = if word {
                        self.next_word(selection.head)
                    } else {
                        self.next_char(selection.head)
                    };
                    selection.head..end
                } else {
                    let start = if word {
                        self.previous_word(selection.head)
                    } else {
                        self.previous_char(selection.head)
                    };
                    start..selection.head
                };
                TextEdit {
                    range,
                    text: String::new(),
                }
            })
            .collect();
        self.apply_edits(edits, true, cx);
    }

    pub fn move_vertical(&mut self, down: bool, extend: bool) {
        let selections = self.selections.clone();
        let moved = selections
            .iter()
            .map(|selection| self.adjacent_line(selection.head, down))
            .collect::<Vec<_>>();
        for (selection, head) in self.selections.iter_mut().zip(moved) {
            selection.head = head;
            if !extend {
                selection.anchor = selection.head;
            }
        }
        self.history_group_open = false;
    }

    pub fn move_to_line_edge(&mut self, end: bool, document: bool, extend: bool) {
        let selections = self.selections.clone();
        let moved = selections
            .iter()
            .map(|selection| {
                if document {
                    if end {
                        self.buffer.len_bytes()
                    } else {
                        0
                    }
                } else if end {
                    self.line_end(selection.head)
                } else {
                    self.line_start(selection.head)
                }
            })
            .collect::<Vec<_>>();
        for (selection, head) in self.selections.iter_mut().zip(moved) {
            selection.head = head;
            if !extend {
                selection.anchor = selection.head;
            }
        }
        self.history_group_open = false;
    }

    pub fn duplicate_caret_vertical(&mut self, down: bool) {
        let additions: Vec<usize> = self
            .selections
            .iter()
            .map(|selection| self.adjacent_line(selection.head, down))
            .collect();
        for offset in additions {
            self.add_caret(offset);
        }
    }

    pub fn clamp_selections(&mut self) {
        let len = self.buffer.len_bytes();
        for selection in &mut self.selections {
            selection.anchor = floor_boundary(&self.buffer, selection.anchor.min(len));
            selection.head = floor_boundary(&self.buffer, selection.head.min(len));
        }
    }
}

impl gpui::EntityInputHandler for EditorState {
    fn selected_text_range(
        &mut self,
        ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<gpui::UTF16Selection> {
        if !ignore_disabled_input && (self.disabled || self.readonly) {
            return None;
        }
        let selection = self.primary();
        let range = selection.range();
        Some(gpui::UTF16Selection {
            range: self.utf16_offset(range.start)..self.utf16_offset(range.end),
            reversed: selection.anchor > selection.head,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked
            .as_ref()
            .map(|range| self.utf16_offset(range.start)..self.utf16_offset(range.end))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.readonly || self.disabled {
            return;
        }
        if let Some(range) = range {
            let range = self.byte_from_utf16(range.start)..self.byte_from_utf16(range.end);
            let single_character = text.chars().count() == 1 && !text.contains('\n');
            self.apply_edits(
                vec![TextEdit {
                    range,
                    text: text.into(),
                }],
                single_character,
                cx,
            );
        } else {
            self.replace_selections(text, text.chars().count() == 1 && !text.contains('\n'), cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.readonly || self.disabled {
            return;
        }
        let before = self.snapshot();
        let replacement = range
            .map(|range| self.byte_from_utf16(range.start)..self.byte_from_utf16(range.end))
            .unwrap_or_else(|| self.primary().range());
        let start = replacement.start;
        self.buffer.replace(replacement, new_text);
        let end = start + new_text.len();
        self.marked = Some(start..end);
        let (anchor, head) = if let Some(selected) = new_selected_range {
            (
                start + utf16_to_byte(new_text, selected.start),
                start + utf16_to_byte(new_text, selected.end),
            )
        } else {
            (end, end)
        };
        self.selections = vec![Selection::new(anchor, head)];
        self.commit(before, false, cx);
        self.marked = Some(start..end);
    }

    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let start = self.byte_from_utf16(range_utf16.start);
        let end = self.byte_from_utf16(range_utf16.end);
        Some(self.buffer.slice(start..end))
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: gpui::Bounds<gpui::Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<gpui::Bounds<gpui::Pixels>> {
        let start = self.byte_from_utf16(range_utf16.start);
        let position = self.buffer.position_at(start);
        Some(gpui::Bounds::new(
            element_bounds.origin
                + gpui::point(
                    gpui::px(56. + position.byte as f32 * 7.8),
                    gpui::px(position.line as f32 * 20.),
                ),
            gpui::size(gpui::px(1.), gpui::px(20.)),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<gpui::Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let line = ((point.y / gpui::px(20.)).round() as usize).min(self.buffer.line_count() - 1);
        let column = ((point.x - gpui::px(56.)) / gpui::px(7.8)).max(0.) as usize;
        let range = self.buffer.line_range(line);
        let line_text = self.buffer.slice(range.clone());
        let byte = line_text
            .char_indices()
            .nth(column)
            .map(|(index, _)| range.start + index)
            .unwrap_or(range.end);
        Some(self.utf16_offset(byte))
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = self.byte_from_utf16(range_utf16.start);
        let end = self.byte_from_utf16(range_utf16.end);
        self.selections = vec![Selection::new(start, end)];
        cx.notify();
    }
}

impl Focusable for EditorState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for EditorState {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl gpui::IntoElement {
        gpui::div()
    }
}

fn utf16_to_byte(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (index, ch) in text.char_indices() {
        if units >= offset {
            return index;
        }
        units += ch.len_utf16();
    }
    text.len()
}

fn floor_boundary(buffer: &TextBuffer, offset: usize) -> usize {
    let text = buffer.to_string();
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// Create or retrieve the editor entity in the current reactive slot.
pub fn editor_entity(
    initial: impl FnOnce(&mut Context<EditorState>) -> EditorState,
) -> Entity<EditorState> {
    vgui::__get_or_create_view(|cx| cx.new(initial))
}
