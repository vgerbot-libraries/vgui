use std::ops::Range;

use ropey::Rope;

/// A UTF-8 byte position in the text. Ropey stores char indices; conversions
/// happen only at this boundary and at the LSP UTF-16 boundary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct BufferPosition {
    pub line: usize,
    pub byte: usize,
}

/// Text buffer with stable Unicode-safe editing and UTF-8 public offsets.
#[derive(Clone, Debug, Default)]
pub struct TextBuffer {
    rope: Rope,
}

impl TextBuffer {
    /// Build a buffer from UTF-8 text.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
        }
    }

    /// Return the complete buffer as UTF-8 text.
    #[allow(clippy::inherent_to_string)]
    pub fn to_string(&self) -> String {
        self.rope.to_string()
    }

    pub fn len_bytes(&self) -> usize {
        self.rope.len_bytes()
    }

    /// Number of logical lines. A trailing newline starts one final empty line.
    pub fn line_count(&self) -> usize {
        self.rope.len_lines().max(1)
    }

    /// UTF-8 byte range of a logical line, excluding its line ending.
    pub fn line_range(&self, line: usize) -> Range<usize> {
        let line = line.min(self.line_count().saturating_sub(1));
        let start = self.rope.line_to_byte(line);
        let raw_end = self
            .rope
            .line_to_byte((line + 1).min(self.rope.len_lines()));
        let mut end = raw_end.min(self.len_bytes());
        while end > start {
            let previous = self.rope.byte_to_char(end);
            if previous == 0 {
                break;
            }
            let ch = self.rope.char(previous - 1);
            if ch == '\n' || ch == '\r' {
                end -= ch.len_utf8();
            } else {
                break;
            }
        }
        start..end
    }

    /// Include the line ending, useful for whole-line deletion.
    pub fn full_line_range(&self, line: usize) -> Range<usize> {
        let line = line.min(self.line_count().saturating_sub(1));
        let start = self.rope.line_to_byte(line);
        let end = self
            .rope
            .line_to_byte((line + 1).min(self.rope.len_lines()));
        start..end
    }

    pub fn slice(&self, range: Range<usize>) -> String {
        let start = self.rope.byte_to_char(range.start.min(self.len_bytes()));
        let end = self.rope.byte_to_char(range.end.min(self.len_bytes()));
        self.rope.slice(start..end).to_string()
    }

    pub fn replace(&mut self, range: Range<usize>, text: &str) {
        let start = self.rope.byte_to_char(range.start.min(self.len_bytes()));
        let end = self.rope.byte_to_char(range.end.min(self.len_bytes()));
        self.rope.remove(start..end);
        self.rope.insert(start, text);
    }

    pub fn insert(&mut self, byte: usize, text: &str) {
        self.replace(byte..byte, text);
    }

    pub fn position_at(&self, byte: usize) -> BufferPosition {
        let byte = byte.min(self.len_bytes());
        let char_index = self.rope.byte_to_char(byte);
        let line = self.rope.char_to_line(char_index);
        let line_start = self.rope.line_to_byte(line);
        BufferPosition {
            line,
            byte: byte - line_start,
        }
    }

    pub fn byte_at(&self, position: BufferPosition) -> usize {
        let line = position.line.min(self.line_count().saturating_sub(1));
        let range = self.line_range(line);
        (range.start + position.byte).min(range.end)
    }

    /// Convert a UTF-16 character position (as used by LSP) to a UTF-8 offset.
    pub fn byte_for_lsp(&self, position: super::EditorPosition) -> usize {
        let range = self.line_range(position.line as usize);
        let line = self.slice(range.clone());
        let mut units = 0u32;
        let mut byte = range.start;
        for (index, ch) in line.char_indices() {
            if units >= position.character {
                break;
            }
            units += ch.len_utf16() as u32;
            byte = range.start + index + ch.len_utf8();
        }
        byte.min(range.end)
    }

    /// Convert a UTF-8 offset to an LSP UTF-16 character position.
    pub fn lsp_position(&self, byte: usize) -> super::EditorPosition {
        let byte = byte.min(self.len_bytes());
        let position = self.position_at(byte);
        let range = self.line_range(position.line);
        let prefix = self.slice(range.start..byte.min(range.end));
        super::EditorPosition {
            line: position.line as u32,
            character: prefix.encode_utf16().count() as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_offsets_and_trailing_empty_line() {
        let mut buffer = TextBuffer::from_str("é🦀\nabc\n");
        assert_eq!(buffer.len_bytes(), 11);
        assert_eq!(buffer.line_count(), 3);
        assert_eq!(buffer.line_range(0), 0..6);
        assert_eq!(buffer.line_range(1), 7..10);
        assert_eq!(buffer.line_range(2), 11..11);
        assert_eq!(buffer.position_at(2), BufferPosition { line: 0, byte: 2 });
        assert_eq!(buffer.byte_at(BufferPosition { line: 1, byte: 1 }), 8);
        assert_eq!(buffer.slice(2..6), "🦀");
        buffer.replace(2..6, " ok");
        assert_eq!(buffer.to_string(), "é ok\nabc\n");
    }

    #[test]
    fn lsp_positions_use_utf16_characters() {
        let buffer = TextBuffer::from_str("a🦀b");
        let position = buffer.lsp_position(5);
        assert_eq!(position.character, 3);
        assert_eq!(buffer.byte_for_lsp(position), 5);
        assert_eq!(
            buffer.byte_for_lsp(super::super::EditorPosition {
                line: 0,
                character: 2
            }),
            5
        );
    }
}
