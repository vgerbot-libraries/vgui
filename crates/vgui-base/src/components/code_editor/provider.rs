use std::ops::Range;
use std::rc::Rc;

use gpui::Task;

use super::TextBuffer;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditorPosition {
    pub line: u32,
    /// UTF-16 code units, matching LSP.
    pub character: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditorRange {
    pub start: EditorPosition,
    pub end: EditorPosition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoverInfo {
    pub range: Option<Range<usize>>,
    pub markdown: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEdit {
    pub range: Range<usize>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeAction {
    pub title: String,
    pub edits: Vec<TextEdit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionLocation {
    pub path: Option<String>,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlayHint {
    pub position: usize,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticToken {
    pub range: Range<usize>,
    pub token_type: String,
    pub modifiers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DocumentColor {
    pub range: Range<usize>,
    pub rgba: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Information,
    Hint,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub range: Range<usize>,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    pub label: String,
    pub detail: Option<String>,
    pub insert_text: String,
    pub replace_range: Option<Range<usize>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoldRange {
    pub start_line: usize,
    pub end_line: usize,
}

pub trait HoverProvider: 'static {
    fn hover(&self, buffer: TextBuffer, offset: usize) -> Task<Option<HoverInfo>>;
}

pub trait CodeActionProvider: 'static {
    fn actions(&self, buffer: TextBuffer, range: Range<usize>) -> Task<Vec<CodeAction>>;
}

pub trait DefinitionProvider: 'static {
    fn definitions(&self, buffer: TextBuffer, offset: usize) -> Task<Vec<DefinitionLocation>>;
}

pub trait InlayHintProvider: 'static {
    fn inlay_hints(&self, buffer: TextBuffer, visible: Range<usize>) -> Task<Vec<InlayHint>>;
}

pub trait SemanticTokenProvider: 'static {
    fn tokens(&self, buffer: TextBuffer, range: Range<usize>) -> Task<Vec<SemanticToken>>;
}

pub trait DocumentColorProvider: 'static {
    fn colors(&self, buffer: TextBuffer, range: Range<usize>) -> Task<Vec<DocumentColor>>;
}

pub trait CompletionProvider: 'static {
    fn complete(&self, buffer: TextBuffer, offset: usize) -> Task<Vec<Completion>>;
}

pub trait DiagnosticProvider: 'static {
    fn diagnostics(&self, buffer: TextBuffer) -> Task<Vec<Diagnostic>>;
}

pub trait FoldingRangeProvider: 'static {
    fn folding_ranges(&self, buffer: TextBuffer) -> Task<Vec<FoldRange>>;
}

pub trait DocumentFormattingProvider: 'static {
    fn format(&self, buffer: TextBuffer) -> Task<Vec<TextEdit>>;
}

pub(crate) type HoverProviderSlot = Rc<dyn HoverProvider>;
pub(crate) type CodeActionProviderSlot = Rc<dyn CodeActionProvider>;
pub(crate) type DefinitionProviderSlot = Rc<dyn DefinitionProvider>;
pub(crate) type InlayHintProviderSlot = Rc<dyn InlayHintProvider>;
pub(crate) type SemanticTokenProviderSlot = Rc<dyn SemanticTokenProvider>;
pub(crate) type DocumentColorProviderSlot = Rc<dyn DocumentColorProvider>;
pub(crate) type CompletionProviderSlot = Rc<dyn CompletionProvider>;
pub(crate) type DiagnosticProviderSlot = Rc<dyn DiagnosticProvider>;
pub(crate) type FoldingRangeProviderSlot = Rc<dyn FoldingRangeProvider>;
pub(crate) type FormattingProviderSlot = Rc<dyn DocumentFormattingProvider>;
