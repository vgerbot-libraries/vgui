//! Dependency-free Markdown parsing.
//!
//! A small CommonMark subset is parsed to [`Block`]s and [`Span`]s. Rendering
//! belongs to the style layer.
//!
//! Supported syntax:
//! - headings `#`..`######`
//! - paragraphs and hard line breaks inside a paragraph
//! - fenced code blocks ```` ``` ````
//! - bullet (`-`/`*`/`+`) and numbered (`1.`) lists
//! - blockquote `>`
//! - thematic break `---`
//! - inline `**bold**`, `*italic*`/`_italic_`, `` `code` ``, `[link](url)`

/// Inline content.
#[derive(Clone, Debug, PartialEq)]
pub enum Span {
    /// Plain text.
    Text(String),
    /// `**bold**`
    Bold(Vec<Span>),
    /// `*italic*`
    Italic(Vec<Span>),
    /// `` `code` ``
    Code(String),
    /// `[label](url)`
    Link { label: String, url: String },
}

/// Block-level content.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// `#`..`######` heading (level 1..=6).
    Heading(u8, Vec<Span>),
    /// A paragraph of inline spans.
    Paragraph(Vec<Span>),
    /// A fenced code block (raw, unhighlighted source).
    CodeBlock(String),
    /// `>` quoted blocks.
    Quote(Vec<Block>),
    /// `ordered` and a list of item bodies (each a list of spans).
    List {
        ordered: bool,
        items: Vec<Vec<Span>>,
    },
    /// A `---` horizontal rule.
    Divider,
}

/// Parsed Markdown document.
#[derive(Clone, Debug, PartialEq)]
pub struct Markdown {
    blocks: Vec<Block>,
}

impl Markdown {
    /// Parse a Markdown source string.
    pub fn parse(src: &str) -> Self {
        Self {
            blocks: parse_blocks(&split_lines(src)),
        }
    }

    /// The parsed block tree.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Number of top-level blocks.
    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    /// Whether the document has no blocks.
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }
}

fn split_lines(src: &str) -> Vec<&str> {
    src.lines().collect()
}

fn parse_blocks(lines: &[&str]) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();

        // Fenced code block: consume until the closing fence.
        if let Some(lang_rest) = fence(trimmed) {
            let _ = lang_rest;
            let mut code = String::new();
            i += 1;
            while i < lines.len() && fence(lines[i].trim_start()).is_none() {
                if !code.is_empty() {
                    code.push('\n');
                }
                code.push_str(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1; // closing fence
            }
            blocks.push(Block::CodeBlock(code));
            continue;
        }

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            blocks.push(Block::Divider);
            i += 1;
            continue;
        }

        if let Some(level) = heading_level(trimmed) {
            let text = trimmed[level as usize + 1..].trim();
            blocks.push(Block::Heading(level, parse_inline(text)));
            i += 1;
            continue;
        }

        // Blockquote: gather consecutive `>` lines, then recursively parse.
        if trimmed.starts_with('>') {
            let mut quoted: Vec<&str> = Vec::new();
            while i < lines.len() && lines[i].trim_start().starts_with('>') {
                let rest = lines[i].trim_start().trim_start_matches('>');
                let rest = rest.strip_prefix(' ').unwrap_or(rest);
                quoted.push(rest);
                i += 1;
            }
            blocks.push(Block::Quote(parse_blocks(&quoted)));
            continue;
        }

        if list_marker(trimmed).is_some() {
            let ordered = matches!(list_marker(trimmed), Some((_, true)));
            let mut items = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim_start();
                match list_marker(t) {
                    Some((content, ord)) if ord == ordered => {
                        items.push(parse_inline(content.trim()));
                        i += 1;
                    }
                    _ => break,
                }
            }
            blocks.push(Block::List { ordered, items });
            continue;
        }

        // Paragraph: consume consecutive non-empty, non-special lines.
        let start = i;
        while i < lines.len() {
            let t = lines[i].trim_start();
            if t.is_empty()
                || heading_level(t).is_some()
                || fence(t).is_some()
                || t.starts_with('>')
                || list_marker(t).is_some()
                || t == "---"
            {
                break;
            }
            i += 1;
        }
        let joined = lines[start..i].join(" ");
        blocks.push(Block::Paragraph(parse_inline(&joined)));
    }
    blocks
}

/// Returns Some(rest_after_fence) for a ``` / ~~~ fence line.
fn fence(line: &str) -> Option<&str> {
    let rest = line
        .strip_prefix("```")
        .or_else(|| line.strip_prefix("~~~"))?;
    Some(rest.trim())
}

/// Heading level 1..=6 for a `#`-prefixed line, requiring a trailing space/eol.
fn heading_level(line: &str) -> Option<u8> {
    let hashes = line.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
        Some(hashes as u8)
    } else {
        None
    }
}

/// Returns Some((content_after_marker, ordered)) for a list-item line.
fn list_marker(line: &str) -> Option<(&str, bool)> {
    if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return Some((rest, false));
    }
    if let Some(rest) = line.strip_prefix("+ ") {
        return Some((rest, false));
    }
    // "1. " style: digits followed by ". "
    let digits = line.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 && line.as_bytes().get(digits) == Some(&b'.') {
        if let Some(rest) = line[digits + 1..].strip_prefix(' ') {
            return Some((rest, true));
        }
    }
    None
}

// ── Inline parsing ─────────────────────────────────────────────────────────

fn parse_inline(src: &str) -> Vec<Span> {
    let bytes = src.as_bytes();
    let mut spans = Vec::new();
    let mut text = String::new();
    let mut i = 0;

    let flush = |text: &mut String, spans: &mut Vec<Span>| {
        if !text.is_empty() {
            spans.push(Span::Text(std::mem::take(text)));
        }
    };

    while i < bytes.len() {
        let c = bytes[i] as char;

        // `code`
        if c == '`' {
            if let Some(end) = src[i + 1..].find('`') {
                flush(&mut text, &mut spans);
                spans.push(Span::Code(src[i + 1..i + 1 + end].to_string()));
                i += 2 + end;
                continue;
            }
        }

        // [label](url)
        if c == '[' {
            if let Some(close) = src[i + 1..].find(']') {
                let after = i + 1 + close + 1;
                if src.as_bytes().get(after) == Some(&b'(') {
                    if let Some(pclose) = src[after + 1..].find(')') {
                        flush(&mut text, &mut spans);
                        spans.push(Span::Link {
                            label: src[i + 1..i + 1 + close].to_string(),
                            url: src[after + 1..after + 1 + pclose].to_string(),
                        });
                        i = after + 1 + pclose + 1;
                        continue;
                    }
                }
            }
        }

        // **bold**
        if c == '*' && bytes.get(i + 1) == Some(&b'*') {
            if let Some(end) = src[i + 2..].find("**") {
                flush(&mut text, &mut spans);
                spans.push(Span::Bold(parse_inline(&src[i + 2..i + 2 + end])));
                i += 4 + end;
                continue;
            }
        }

        // *italic* or _italic_ (single delimiter, not part of **)
        if c == '*' || c == '_' {
            if let Some(end) = src[i + 1..].find(c) {
                flush(&mut text, &mut spans);
                spans.push(Span::Italic(parse_inline(&src[i + 1..i + 1 + end])));
                i += 2 + end;
                continue;
            }
        }

        text.push(c);
        i += 1;
    }
    flush(&mut text, &mut spans);
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_heading_and_paragraph() {
        let md = Markdown::parse("# Title\n\nHello **world**");
        assert_eq!(md.blocks().len(), 2);
        assert_eq!(
            md.blocks()[0],
            Block::Heading(1, vec![Span::Text("Title".into())])
        );
        match &md.blocks()[1] {
            Block::Paragraph(spans) => {
                assert!(spans.contains(&Span::Bold(vec![Span::Text("world".into())])))
            }
            other => panic!("expected paragraph, got {other:?}"),
        }
    }

    #[test]
    fn parses_lists_and_code() {
        let md = Markdown::parse("- a\n- b\n\n```\nlet x = 1;\n```\n1. first\n2. second");
        assert!(matches!(md.blocks()[0], Block::List { ordered: false, .. }));
        assert_eq!(md.blocks()[1], Block::CodeBlock("let x = 1;".into()));
        match &md.blocks()[2] {
            Block::List { ordered, items } => {
                assert!(ordered);
                assert_eq!(items.len(), 2);
            }
            other => panic!("expected ordered list, got {other:?}"),
        }
    }

    #[test]
    fn parses_inline_variants() {
        assert_eq!(
            parse_inline("a *b* c"),
            vec![
                Span::Text("a ".into()),
                Span::Italic(vec![Span::Text("b".into())]),
                Span::Text(" c".into()),
            ]
        );
        assert_eq!(
            parse_inline("`x` and [l](u)"),
            vec![
                Span::Code("x".into()),
                Span::Text(" and ".into()),
                Span::Link {
                    label: "l".into(),
                    url: "u".into()
                },
            ]
        );
    }

    #[test]
    fn parses_quote_and_divider() {
        let md = Markdown::parse("> quoted\n\n---\n");
        assert!(matches!(md.blocks()[0], Block::Quote(_)));
        assert_eq!(md.blocks()[1], Block::Divider);
    }
}
