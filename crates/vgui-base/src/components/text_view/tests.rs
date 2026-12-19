use super::*;

#[test]
fn selects_ello_inside_first_paragraph() {
    let document = TextDocument::markdown("Hello world");
    let block = &document.blocks()[0];
    let hello = block.text.find("ello").unwrap();
    let selection = TextSelection {
        anchor: document.global_offset(0, hello),
        head: document.global_offset(0, hello + 4),
    };
    assert_eq!(document.selected_text(selection).as_deref(), Some("ello"));
    let source = document.selected_source_range(selection).unwrap();
    assert_eq!(&document.source()[source], "ello");
}

#[test]
fn selection_across_paragraphs_uses_newline_and_source_span() {
    let document = TextDocument::markdown("first\n\nsecond");
    assert_eq!(document.blocks().len(), 2);
    let start = document.global_offset(0, 2);
    let end = document.global_offset(1, 4);
    let selection = TextSelection {
        anchor: start,
        head: end,
    };
    assert_eq!(
        document.selected_text(selection).as_deref(),
        Some("rst\nseco")
    );
    let source = document.selected_source_range(selection).unwrap();
    assert_eq!(&document.source()[source], "rst\n\nseco");
    assert_eq!(
        document.block_selection(1, selection),
        Some(0..4),
        "cross-block selection intersects the second block"
    );
}

#[test]
fn unicode_selection_never_splits_utf8() {
    let document = TextDocument::markdown("🦀 emoji");
    let start = document.global_offset(0, 0);
    let end = document.global_offset(0, 4);
    assert_eq!(
        document
            .selected_text(TextSelection {
                anchor: start,
                head: end
            })
            .as_deref(),
        Some("🦀")
    );
    let source = document
        .selected_source_range(TextSelection {
            anchor: start,
            head: end,
        })
        .unwrap();
    assert_eq!(&document.source()[source], "🦀");
}

#[test]
fn append_reparses_complete_source_and_clamps_selection() {
    let mut state = TextViewState::markdown("First");
    state.selection = Some(TextSelection {
        anchor: 0,
        head: 999,
    });
    state.append_source("\n\nSecond **bold**");
    assert_eq!(state.document.blocks().len(), 2);
    assert!(state.document.blocks()[1]
        .spans
        .iter()
        .any(|span| matches!(span, Span::Bold(_))));
    let selection = state.selection().unwrap();
    assert_eq!(selection.head, state.document.text.len());
    assert!(state
        .document
        .selected_text(selection)
        .unwrap()
        .contains("Second"));
}

#[test]
fn select_all_covers_unmaterialized_blocks() {
    let document = TextDocument::markdown(
        &(0..1000)
            .map(|index| format!("paragraph {index}"))
            .collect::<Vec<_>>()
            .join("\n\n"),
    );
    assert_eq!(document.blocks().len(), 1000);
    let selection = TextSelection {
        anchor: 0,
        head: document.text.len(),
    };
    let selected = document.selected_text(selection).unwrap();
    assert!(selected.starts_with("paragraph 0"));
    assert!(selected.ends_with("paragraph 999\n"));
}

#[test]
fn html_uses_safe_text_and_format() {
    let document = TextDocument::html("<p>Hello <strong>world</strong></p><script>bad</script>");
    assert_eq!(document.format(), TextViewFormat::Html);
    assert!(document.text().contains("Hello world"));
    assert!(!document.text().contains("bad"));
}
