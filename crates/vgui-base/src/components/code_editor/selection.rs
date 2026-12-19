use std::ops::Range;

use super::TextBuffer;

/// A caret or selected range. `anchor` is fixed by shift-selection and `head`
/// is the moving/cursor end; either may be smaller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    pub fn caret(offset: usize) -> Self {
        Self {
            anchor: offset,
            head: offset,
        }
    }

    pub fn new(anchor: usize, head: usize) -> Self {
        Self { anchor, head }
    }

    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn is_caret(&self) -> bool {
        self.anchor == self.head
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchOptions {
    pub query: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            query: String::new(),
            case_sensitive: false,
            whole_word: false,
        }
    }
}

/// Find non-overlapping literal matches. All returned offsets are UTF-8 bytes.
pub fn find_matches(buffer: &TextBuffer, options: &SearchOptions) -> Vec<Range<usize>> {
    if options.query.is_empty() {
        return Vec::new();
    }
    let text = buffer.to_string();
    let (haystack, needle) = if options.case_sensitive {
        (text.clone(), options.query.clone())
    } else {
        (text.to_lowercase(), options.query.to_lowercase())
    };
    if needle.is_empty() || needle.len() > haystack.len() {
        return Vec::new();
    }

    let mut matches = Vec::new();
    let mut search_from = 0;
    while search_from + needle.len() <= haystack.len() {
        let Some(relative) = haystack[search_from..].find(&needle) else {
            break;
        };
        let start = search_from + relative;
        let end = start + needle.len();
        let word_ok = !options.whole_word || whole_word_boundaries(&text, start, end);
        if word_ok {
            matches.push(start..end);
        }
        search_from = if end > start { end } else { start + 1 };
    }
    matches
}

fn whole_word_boundaries(text: &str, start: usize, end: usize) -> bool {
    let previous = text[..start].chars().next_back();
    let next = text[end..].chars().next();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    !previous.is_some_and(is_word) && !next.is_some_and(is_word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_search_case_and_whole_word() {
        let buffer = TextBuffer::from_str("Foo foo foobar");
        let mut options = SearchOptions {
            query: "foo".into(),
            ..Default::default()
        };
        assert_eq!(find_matches(&buffer, &options), vec![0..3, 4..7, 8..11]);
        options.case_sensitive = true;
        assert_eq!(find_matches(&buffer, &options), vec![4..7, 8..11]);
        options.whole_word = true;
        assert_eq!(find_matches(&buffer, &options), vec![4..7]);
    }

    #[test]
    fn unicode_search_uses_byte_ranges() {
        let buffer = TextBuffer::from_str("é🦀 é🦀");
        let options = SearchOptions {
            query: "🦀".into(),
            ..Default::default()
        };
        assert_eq!(find_matches(&buffer, &options), vec![2..6, 9..13]);
    }
}
