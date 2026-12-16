//! Diff alignment, conflict parsing and unified/split interaction state.
//!
//! The line diff uses a classic LCS dynamic program. Rendering, gutters,
//! markers and colors remain in the style layer.

use gpui::App;
use vgui::{create_signal, ReadSignal, WriteSignal};

/// How one aligned line changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    /// Present unchanged in both sides (carries both line numbers).
    Equal,
    /// Present only on the new side.
    Insert,
    /// Present only on the old side.
    Delete,
}

/// One aligned row of a diff.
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

/// Compute an LCS-based line diff between `old` and `new`.
pub fn diff_lines(old: &[&str], new: &[&str]) -> Vec<DiffLine> {
    let n = old.len();
    let m = new.len();

    // LCS length table: lcs[i][j] = LCS of old[i..] and new[j..].
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if old[i] == new[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }

    // Walk the table to emit an aligned edit script, preferring matches.
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    let (mut old_no, mut new_no) = (1usize, 1usize);
    while i < n && j < m {
        if old[i] == new[j] {
            out.push(DiffLine {
                kind: DiffKind::Equal,
                old_no: Some(old_no),
                new_no: Some(new_no),
                text: old[i].to_string(),
            });
            i += 1;
            j += 1;
            old_no += 1;
            new_no += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            // Delete old[i]: taking the old row yields at least as much LCS.
            out.push(DiffLine {
                kind: DiffKind::Delete,
                old_no: Some(old_no),
                new_no: None,
                text: old[i].to_string(),
            });
            i += 1;
            old_no += 1;
        } else {
            out.push(DiffLine {
                kind: DiffKind::Insert,
                old_no: None,
                new_no: Some(new_no),
                text: new[j].to_string(),
            });
            j += 1;
            new_no += 1;
        }
    }
    while i < n {
        out.push(DiffLine {
            kind: DiffKind::Delete,
            old_no: Some(old_no),
            new_no: None,
            text: old[i].to_string(),
        });
        i += 1;
        old_no += 1;
    }
    while j < m {
        out.push(DiffLine {
            kind: DiffKind::Insert,
            old_no: None,
            new_no: Some(new_no),
            text: new[j].to_string(),
        });
        j += 1;
        new_no += 1;
    }
    out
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
    ///
    /// As with other vgui signals, this must be created in a reactive render
    /// scope when the returned signal drives a view.
    pub fn new() -> Self {
        let (split, set_split) = create_signal(false);
        Self { split, set_split }
    }

    /// Whether split layout is currently selected.
    pub fn is_split(&self) -> bool {
        self.split.get()
    }

    /// Read-only signal suitable for exposing to consumers.
    pub fn read_signal(&self) -> ReadSignal<bool> {
        self.split.clone()
    }

    /// Switch between unified and split layout.
    pub fn toggle(&self, cx: &mut App) {
        self.set_split.set(cx, !self.split.get());
    }
}

impl Default for DiffMode {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_insertion_and_deletion() {
        let d = diff_lines(&["a", "b", "c"], &["a", "c"]);
        let kinds: Vec<_> = d.iter().map(|l| l.kind).collect();
        assert_eq!(
            kinds,
            vec![DiffKind::Equal, DiffKind::Delete, DiffKind::Equal]
        );
        let deleted = &d[1];
        assert_eq!(deleted.text, "b");
        assert_eq!(deleted.old_no, Some(2));
        assert_eq!(deleted.new_no, None);
    }

    #[test]
    fn tracks_both_line_numbers() {
        let d = diff_lines(&["x"], &["x", "y"]);
        assert_eq!(d[0].old_no, Some(1));
        assert_eq!(d[0].new_no, Some(1));
        assert_eq!(d[1].kind, DiffKind::Insert);
        assert_eq!(d[1].new_no, Some(2));
    }

    #[test]
    fn replacement_is_delete_then_insert() {
        let d = diff_lines(&["one"], &["two"]);
        assert_eq!(d[0].kind, DiffKind::Delete);
        assert_eq!(d[1].kind, DiffKind::Insert);
    }

    #[test]
    fn lcs_prefers_longest_common_subsequence() {
        // Moving one line should align the common tail rather than show it
        // as churn: "b" stays equal.
        let d = diff_lines(&["a", "b"], &["b", "c"]);
        let equal: Vec<&str> = d
            .iter()
            .filter(|l| l.kind == DiffKind::Equal)
            .map(|l| l.text.as_str())
            .collect();
        assert_eq!(equal, vec!["b"]);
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
