//! Segmented code entry: character distribution and completion detection.

use std::rc::Rc;

use gpui::{AnyElement, App, IntoElement, ParentElement};
use vgui::{create_store, for_each, input_cb, Css};

/// Receives the assembled code whenever all cells are non-empty.
pub type OtpCompleteHandler = Rc<dyn Fn(String, &mut App)>;
/// Produces the style for one cell.
pub type OtpCellCss = Rc<dyn Fn(usize) -> Css>;

/// Visual slots for the code row and its cells.
pub struct OtpStyles {
    pub row: Css,
    pub cell: OtpCellCss,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for OtpStyles {
    fn default() -> Self {
        Self {
            row: empty_css(),
            cell: Rc::new(|_| empty_css()),
        }
    }
}

/// Props for [`otp_input`].
pub struct OtpProps {
    pub length: usize,
    pub on_complete: OtpCompleteHandler,
    pub styles: OtpStyles,
}

/// At least one cell is always present.
pub fn normalize_length(length: usize) -> usize {
    length.max(1)
}

/// Return the concatenated code when every cell is non-empty.
pub fn completed_code(cells: &[String]) -> Option<String> {
    if !cells.is_empty() && cells.iter().all(|cell| !cell.is_empty()) {
        Some(cells.concat())
    } else {
        None
    }
}

/// Apply one input event at `index`, spreading pasted text across later cells.
///
/// A single character replaces the active cell; an empty value clears it.
/// Multi-character input is distributed from `index` through the final cell.
/// Returns the completion state after the update.
pub fn apply_input(cells: &mut [String], index: usize, raw: &str) -> Option<String> {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() <= 1 {
        if let Some(slot) = cells.get_mut(index) {
            *slot = chars.last().map(|c| c.to_string()).unwrap_or_default();
        }
    } else if let Some(remaining) = cells.len().checked_sub(index) {
        for (offset, ch) in chars.iter().take(remaining).enumerate() {
            if let Some(slot) = cells.get_mut(index + offset) {
                *slot = ch.to_string();
            }
        }
    }
    completed_code(cells)
}

/// Render a segmented code field.
pub fn otp_input(props: OtpProps) -> AnyElement {
    let OtpProps {
        length,
        on_complete,
        styles,
    } = props;
    let length = normalize_length(length);
    let OtpStyles { row, cell } = styles;
    let (digits, set_digits) = create_store(vec![String::new(); length]);

    let cells = for_each(0..length, move |i: usize, _pos| {
        let set_digits = set_digits.clone();
        let digits_read = digits.clone();
        let on_complete = on_complete.clone();
        let cell = cell.clone();
        let value = digits_read.get().get(i).cloned().unwrap_or_default();
        let cell_style = cell(i);

        vgui::view! {
            <input
                type="text"
                value={value}
                style={cell_style}
                on:input={input_cb(move |raw, cx| {
                    let completed = set_digits.update(cx, |buf| apply_input(buf, i, raw));
                    if let Some(code) = completed {
                        on_complete(code, cx);
                    }
                })}
            />
        }
    });

    vgui::view! {
        <div style={row}>{cells}</div>
    }
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{apply_input, completed_code, normalize_length};

    #[test]
    fn length_is_normalized_to_one() {
        assert_eq!(normalize_length(0), 1);
        assert_eq!(normalize_length(6), 6);
    }

    #[test]
    fn single_character_edits_update_completion() {
        let mut cells = vec![String::new(); 2];
        assert_eq!(apply_input(&mut cells, 0, "1"), None);
        assert_eq!(cells, ["1", ""]);
        assert_eq!(apply_input(&mut cells, 1, "2"), Some("12".to_string()));
        assert_eq!(apply_input(&mut cells, 0, ""), None);
        assert_eq!(cells, ["", "2"]);
    }

    #[test]
    fn paste_spreads_from_the_active_cell_and_ignores_overflow() {
        let mut cells = vec![String::new(); 4];
        assert_eq!(apply_input(&mut cells, 1, "abcd"), None);
        assert_eq!(cells, ["", "a", "b", "c"]);
        assert_eq!(apply_input(&mut cells, 0, "1234"), Some("1234".to_string()));
    }

    #[test]
    fn empty_cell_list_is_not_a_completed_code() {
        assert_eq!(completed_code(&[]), None);
    }
}
