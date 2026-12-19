use super::*;

fn paragraph(block: &Block) -> &[Span] {
    match block {
        Block::Paragraph(spans) => spans,
        other => panic!("expected paragraph, got {other:?}"),
    }
}

fn list(block: &Block) -> (bool, u64, &[ListItem]) {
    match block {
        Block::List {
            ordered,
            start,
            items,
        } => (*ordered, *start, items),
        other => panic!("expected list, got {other:?}"),
    }
}

#[test]
fn headings_include_setext_and_source_ranges() {
    let src = "Title\n=====\n\n## 見出し 🦀";
    let md = Markdown::parse(src);
    assert_eq!(md.blocks().len(), 2);
    assert!(matches!(&md.blocks()[0], Block::Heading(1, _)));
    assert!(matches!(&md.blocks()[1], Block::Heading(2, _)));
    assert_eq!(md.source_ranges().len(), 2);
    assert_eq!(md.block_source(src, 0), Some("Title\n=====\n"));
    let range = md.source_ranges()[1].clone();
    assert!(src.is_char_boundary(range.start));
    assert!(src.is_char_boundary(range.end));
    assert!(md.block_source(src, 1).unwrap().contains("見出し"));
}

#[test]
fn nested_lists_keep_start_and_blocks() {
    let md = Markdown::parse("3. three\n   - child\n   - second\n4. four");
    let (ordered, start, items) = list(&md.blocks()[0]);
    assert!(ordered);
    assert_eq!(start, 3);
    assert_eq!(items.len(), 2);
    let nested = items[0]
        .blocks
        .iter()
        .find(|block| matches!(block, Block::List { .. }))
        .expect("nested list");
    let (ordered, start, children) = list(nested);
    assert!(!ordered);
    assert_eq!(start, 1);
    assert_eq!(children.len(), 2);
}

#[test]
fn tasks_code_quotes_and_breaks() {
    let md = Markdown::parse("> quoted\n>\n> - [x] done\n> - [ ] todo\n\n```rust extra\nfn main() {}\n```\n\none  \ntwo\\\nthree");
    let Block::Quote(quote) = &md.blocks()[0] else {
        panic!("expected quote");
    };
    let list = quote
        .iter()
        .find_map(|block| match block {
            Block::List { items, .. } => Some(items),
            _ => None,
        })
        .unwrap();
    assert_eq!(list[0].task, Some(true));
    assert_eq!(list[1].task, Some(false));
    let Block::CodeBlock { code, language, .. } = &md.blocks()[1] else {
        panic!("code");
    };
    assert_eq!(code, "fn main() {}\n");
    assert_eq!(language.as_deref(), Some("rust"));
    let spans = paragraph(&md.blocks()[2]);
    assert!(spans.iter().any(|s| *s == Span::LineBreak));
}

#[test]
fn tables_have_alignment_and_rows() {
    let md = Markdown::parse("| A | B | C |\n|:--|:-:|--:|\n| 1 | **2** | 3 |");
    let Block::Table {
        alignments,
        header,
        rows,
    } = &md.blocks()[0]
    else {
        panic!("table");
    };
    assert_eq!(
        alignments,
        &[
            TableAlignment::Left,
            TableAlignment::Center,
            TableAlignment::Right
        ]
    );
    assert_eq!(header.cells[0].spans, vec![Span::Text("A".into())]);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].cells[1]
        .spans
        .contains(&Span::Bold(vec![Span::Text("2".into())])));
}

#[test]
fn references_autolinks_strike_and_footnotes() {
    let src = "[ref][id] <https://example.com/a> ~~gone~~ note[^n]\n\n[id]: https://example.com \"title\"\n[^n]: footnote body";
    let md = Markdown::parse(src);
    let spans = paragraph(&md.blocks()[0]);
    let link = spans
        .iter()
        .find_map(|span| match span {
            Span::Link { url, .. } => Some(url),
            _ => None,
        })
        .expect("reference link");
    assert_eq!(link, "https://example.com");
    assert!(spans
        .iter()
        .any(|span| matches!(span, Span::Strikethrough(_))));
    assert!(spans.contains(&Span::Footnote(1)));
    assert!(md.blocks().iter().any(|block| matches!(
        block,
        Block::FootnoteDefinition { number: 1, label, .. } if label == "n"
    )));
}

#[test]
fn unicode_source_offsets_are_bytes() {
    let src = "🦀 crème **日**";
    let md = Markdown::parse(src);
    let range = md.source_ranges()[0].clone();
    assert_eq!(range, 0..src.len());
    assert_eq!(md.source_len(), src.len());
    assert!(src.get(range).is_some());
}

#[test]
fn unsafe_urls_are_inert_but_visible() {
    for url in [
        "javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:msgbox(1)",
        "java&#x0A;script:alert(1)",
    ] {
        assert!(!safe_url(url), "{url}");
        let md = Markdown::parse(&format!("[label]({url})"));
        let spans = paragraph(&md.blocks()[0]);
        let Some(Span::Link {
            active,
            url: parsed,
            ..
        }) = spans.iter().find(|span| matches!(span, Span::Link { .. }))
        else {
            panic!("link");
        };
        assert!(!active);
        assert!(!parsed.is_empty());
    }
    assert!(safe_url("https://example.com"));
    assert!(safe_url("mailto:user@example.com"));
    assert!(safe_url("/relative/path"));
    assert!(!safe_image_url("data:image/png;base64,AAAA"));
}

#[test]
fn html_whitelist_drops_active_content_and_attributes() {
    let md = Markdown::html(
        r#"<p onclick="alert(1)" style="background:url(x)">Hello <strong>world</strong></p>
           <script>alert('script')</script>
           <iframe src="https://example.com"></iframe>
           <form action="/x"><button>Send</button></form>
           <a href="javascript:alert(1)" srcset="x">bad</a>
           <img src="data:text/html,x" onerror="alert(1)" alt="safe alt">
           <unknown>kept text</unknown>"#,
    );
    let text = md
        .blocks()
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(spans) => Some(plain_text(spans)),
            Block::Image { alt, .. } => Some(alt.clone()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("Hello"));
    assert!(text.contains("world"));
    assert!(text.contains("kept text"));
    assert!(text.contains("safe alt"));
    assert!(!text.contains("alert"));
    assert!(!text.contains("Send"));
    assert!(!text.contains("javascript"));
    assert!(!format!("{md:?}").contains("onclick"));
    assert!(!format!("{md:?}").contains("srcset"));
    assert!(!format!("{md:?}").contains("style"));
}

#[test]
fn malformed_html_does_not_panic_and_keeps_safe_text() {
    let md = Markdown::parse("<p><b>broken <i>formatting</b> here</p><script>bad");
    assert!(!md.is_empty());
    assert!(!format!("{:?}", md.blocks()).contains("bad"));
}

#[test]
fn empty_and_image_only_documents() {
    assert!(Markdown::parse("").is_empty());
    let md = Markdown::parse("![alt text](https://example.com/a.png)");
    assert!(md.blocks()[0]
        .paragraph_spans()
        .iter()
        .any(|span| matches!(span, Span::Image { alt, .. } if alt == "alt text")));
}

impl Block {
    fn paragraph_spans(&self) -> &[Span] {
        match self {
            Block::Paragraph(spans) => spans,
            other => panic!("expected paragraph, got {other:?}"),
        }
    }
}
