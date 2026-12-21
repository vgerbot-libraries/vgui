//! Dependency-free lexical tokenization for lightweight code views.
//!
//! The lexer classifies source into keywords, strings, comments, numbers,
//! function calls and types for a few common languages. It is a single-pass
//! highlighter, not a parser or semantic analyzer. Block comments carry
//! across lines through [`Highlighter`].

use std::ops::Range;

mod buffer;
mod provider;
mod selection;
mod state;

pub use buffer::{BufferPosition, TextBuffer};
pub use provider::*;
pub use selection::{find_matches, SearchOptions, Selection};
pub use state::{
    editor_entity, CodeActionState, CompletionState, DefinitionOpenHandler, EditorChangeHandler,
    EditorSnapshot, EditorState, HoverState, SearchFocus, SearchState,
};

/// Languages the lexer has keyword/comment rules for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    /// `//` and `/* */` comments, Rust keyword set.
    Rust,
    /// `//` and `/* */` comments, JS/TS keyword set.
    JavaScript,
    /// `#` comments, Python keyword set.
    Python,
}

impl Language {
    fn line_comment(self) -> &'static str {
        match self {
            Language::Python => "#",
            _ => "//",
        }
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Language::Rust => &[
                "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
                "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match",
                "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct",
                "super", "trait", "true", "type", "unsafe", "use", "where", "while",
            ],
            Language::JavaScript => &[
                "async",
                "await",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "debugger",
                "default",
                "delete",
                "do",
                "else",
                "export",
                "extends",
                "false",
                "finally",
                "for",
                "from",
                "function",
                "if",
                "import",
                "in",
                "instanceof",
                "let",
                "new",
                "null",
                "of",
                "return",
                "static",
                "super",
                "switch",
                "this",
                "throw",
                "true",
                "try",
                "typeof",
                "undefined",
                "var",
                "void",
                "while",
                "yield",
            ],
            Language::Python => &[
                "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
                "continue", "def", "del", "elif", "else", "except", "finally", "for", "from",
                "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass",
                "raise", "return", "try", "while", "with", "yield",
            ],
        }
    }
}

/// Syntactic class of a token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// Language keyword / reserved word.
    Keyword,
    /// String or character literal.
    String,
    /// Line or block comment.
    Comment,
    /// Numeric literal.
    Number,
    /// Identifier immediately followed by `(`.
    Function,
    /// Capitalised identifier (type / constructor).
    Type,
}

/// One lexed token with its byte range inside a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// Byte range within the line.
    pub range: Range<usize>,
    /// Syntactic class.
    pub kind: TokenKind,
}

/// Stateful lexer. Block comments (`/* */`, for non-Python languages) span
/// lines, so one highlighter is fed successive lines.
pub struct Highlighter {
    lang: Language,
    in_block_comment: bool,
}

impl Highlighter {
    /// Create a highlighter for `lang`.
    pub fn new(lang: Language) -> Self {
        Self {
            lang,
            in_block_comment: false,
        }
    }

    /// Whether the lexer is currently inside an unterminated block comment.
    pub fn in_block_comment(&self) -> bool {
        self.in_block_comment
    }

    /// Tokenize one line. Byte ranges are relative to this line only.
    pub fn tokenize_line(&mut self, line: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let bytes = line.as_bytes();
        let mut i = 0;

        // Continuation of a block comment from a previous line.
        if self.in_block_comment {
            if let Some(rel) = line.find("*/") {
                let end = rel + 2;
                tokens.push(Token {
                    range: 0..end,
                    kind: TokenKind::Comment,
                });
                self.in_block_comment = false;
                i = end;
            } else {
                tokens.push(Token {
                    range: 0..line.len(),
                    kind: TokenKind::Comment,
                });
                return tokens;
            }
        }

        let lc = self.lang.line_comment();
        let block = !matches!(self.lang, Language::Python);

        while i < bytes.len() {
            let b = bytes[i];

            if b.is_ascii_whitespace() {
                i += 1;
                continue;
            }

            // Line comment: rest of the line.
            if line[i..].starts_with(lc) {
                tokens.push(Token {
                    range: i..line.len(),
                    kind: TokenKind::Comment,
                });
                break;
            }

            // Block comment start.
            if block && line[i..].starts_with("/*") {
                let after = i + 2;
                if let Some(rel) = line[after..].find("*/") {
                    tokens.push(Token {
                        range: i..after + rel + 2,
                        kind: TokenKind::Comment,
                    });
                    i = after + rel + 2;
                } else {
                    tokens.push(Token {
                        range: i..line.len(),
                        kind: TokenKind::Comment,
                    });
                    self.in_block_comment = true;
                    break;
                }
                continue;
            }

            // String literal: " ' or ` (backtick not used by Python).
            if b == b'"' || b == b'\'' || (b == b'`' && !matches!(self.lang, Language::Python)) {
                let quote = b;
                let start = i;
                i += 1;
                let mut closed = false;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == quote {
                        i += 1;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                tokens.push(Token {
                    range: start..if closed { i } else { line.len() },
                    kind: TokenKind::String,
                });
                if !closed {
                    break;
                }
                continue;
            }

            // Numeric literal (incl. 0x hex and simple floats).
            if b.is_ascii_digit() {
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
                {
                    i += 1;
                }
                tokens.push(Token {
                    range: start..i,
                    kind: TokenKind::Number,
                });
                continue;
            }

            // Identifier.
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];
                let kind = if self.lang.keywords().contains(&word) {
                    TokenKind::Keyword
                } else if word.chars().next().is_some_and(|c| c.is_uppercase()) {
                    TokenKind::Type
                } else {
                    // Function if the next non-space token is '(' (or '!('
                    // for a Rust macro invocation such as `println!`).
                    let mut j = i;
                    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    let is_call = bytes.get(j) == Some(&b'(')
                        || (bytes.get(j) == Some(&b'!') && bytes.get(j + 1) == Some(&b'('));
                    if is_call {
                        TokenKind::Function
                    } else {
                        continue;
                    }
                };
                tokens.push(Token {
                    range: start..i,
                    kind,
                });
                continue;
            }

            // Punctuation / operator: unhighlighted.
            i += 1;
        }

        tokens
    }
}

/// Tokenize a full (possibly multi-line) source string. Returns one token
/// vector per input line, suitable for feeding a renderer.
pub fn tokenize(source: &str, lang: Language) -> Vec<Vec<Token>> {
    let mut hl = Highlighter::new(lang);
    source.lines().map(|line| hl.tokenize_line(line)).collect()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod editor_state_tests {
    use super::*;
    use gpui::{AppContext, Entity, TestAppContext};

    fn state(cx: &mut TestAppContext) -> Entity<EditorState> {
        cx.new(|cx| EditorState::new(cx).with_text("one two\nthree\n"))
    }

    #[test]
    fn search_replace_is_one_transaction_and_undo_restores_selection() {
        let mut app = TestAppContext::single();
        let entity = state(&mut app);
        app.update(|cx| {
            entity.update(cx, |state, cx| {
                state.set_query("o", cx);
                state.search.replacement = "0".into();
                state.replace_all(cx);
                assert_eq!(state.text(), "0ne tw0\nthree\n");
                state.undo(cx);
                assert_eq!(state.text(), "one two\nthree\n");
                state.redo(cx);
                assert_eq!(state.text(), "0ne tw0\nthree\n");
            });
        });
    }

    #[test]
    fn multicursor_edits_apply_descending_and_group_undo() {
        let mut app = TestAppContext::single();
        let entity = state(&mut app);
        app.update(|cx| {
            entity.update(cx, |state, cx| {
                state.selections = vec![Selection::caret(0), Selection::caret(4)];
                state.insert("X", cx);
                assert_eq!(state.text(), "Xone Xtwo\nthree\n");
                state.undo(cx);
                assert_eq!(state.text(), "one two\nthree\n");
            });
        });
    }

    #[test]
    fn fold_mapping_skips_collapsed_body() {
        let mut app = TestAppContext::single();
        let entity = app.new(|cx| EditorState::new(cx).with_text("fn a() {\n    x();\n}\n"));
        app.update(|cx| {
            entity.update(cx, |state, cx| {
                state.toggle_fold(0, cx);
                assert_eq!(state.visible_line_indices(), vec![0, 2, 3]);
                state.toggle_fold(0, cx);
                assert_eq!(state.visible_line_indices(), vec![0, 1, 2, 3]);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_rust_line() {
        let src = "let x = 42; // hi";
        let toks = Highlighter::new(Language::Rust).tokenize_line(src);
        assert!(toks
            .iter()
            .any(|t| t.kind == TokenKind::Keyword && &src[t.range.clone()] == "let"));
        assert!(toks
            .iter()
            .any(|t| t.kind == TokenKind::Number && &src[t.range.clone()] == "42"));
        assert!(toks
            .iter()
            .any(|t| t.kind == TokenKind::Comment && &src[t.range.clone()] == "// hi"));
    }

    #[test]
    fn lexes_string_and_function() {
        let src = "println!(\"hi\")";
        let toks = Highlighter::new(Language::Rust).tokenize_line(src);
        assert!(toks
            .iter()
            .any(|t| t.kind == TokenKind::String && &src[t.range.clone()] == "\"hi\""));
        assert!(toks
            .iter()
            .any(|t| t.kind == TokenKind::Function && &src[t.range.clone()] == "println"));
    }

    #[test]
    fn block_comment_spans_lines() {
        let mut hl = Highlighter::new(Language::Rust);
        let first = hl.tokenize_line("let a = 1; /* start");
        assert!(first.iter().any(|t| t.kind == TokenKind::Comment));
        assert!(hl.in_block_comment());
        let mid = hl.tokenize_line("still comment");
        assert!(mid.iter().all(|t| t.kind == TokenKind::Comment));
        let last = hl.tokenize_line("end */ let b = 2;");
        assert!(!hl.in_block_comment());
        assert!(last.iter().any(|t| t.kind == TokenKind::Keyword));
    }

    #[test]
    fn python_uses_hash_comments() {
        let src = "x = 1  # note";
        let toks = Highlighter::new(Language::Python).tokenize_line(src);
        assert!(toks
            .iter()
            .any(|t| t.kind == TokenKind::Comment && &src[t.range.clone()] == "# note"));
        // `//` is not a Python comment.
        let no_comment = Highlighter::new(Language::Python).tokenize_line("a // b");
        assert!(!no_comment.iter().any(|t| t.kind == TokenKind::Comment));
    }

    #[test]
    fn uppercase_identifier_is_a_type() {
        let src = "let s = String::new();";
        let toks = Highlighter::new(Language::Rust).tokenize_line(src);
        assert!(toks
            .iter()
            .any(|t| t.kind == TokenKind::Type && &src[t.range.clone()] == "String"));
    }

    #[test]
    fn tokenize_produces_one_vec_per_line() {
        let lines = tokenize("fn a() {}\nfn b() {}", Language::Rust);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].iter().any(|t| t.kind == TokenKind::Keyword));
        assert!(lines[1].iter().any(|t| t.kind == TokenKind::Function));
    }
}
