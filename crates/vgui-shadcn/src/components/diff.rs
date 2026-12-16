//! Source-diff and merge-conflict review.
//!
//! A dependency-free line diff built on the classic LCS dynamic program:
//! [`diff_lines`] returns aligned [`DiffLine`]s tagged equal / inserted /
//! deleted with their original line numbers. [`parse_conflicts`] extracts
//! `<<<<<<<` / `=======` / `>>>>>>>` regions. Both feed the viewers:
//! [`diff_viewer`] (unified) and [`DiffEditor`] (a stateful unified/split
//! toggle).

use gpui::{
    div, px, AnyElement, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
};
use vgui::{__var_color, next_auto_id};

pub use vgui_base::components::diff::{
    diff_lines, parse_conflicts, Conflict, DiffKind, DiffLine, DiffMode,
};

trait DiffLinePresentation {
    fn gutter(&self) -> String;
    fn marker(&self) -> &'static str;
}

impl DiffLinePresentation for DiffLine {
    fn gutter(&self) -> String {
        let old = self.old_no.map(|n| n.to_string()).unwrap_or_default();
        let new = self.new_no.map(|n| n.to_string()).unwrap_or_default();
        format!("{old:>4} {new:<4}")
    }

    fn marker(&self) -> &'static str {
        match self.kind {
            DiffKind::Equal => "  ",
            DiffKind::Insert => "+ ",
            DiffKind::Delete => "- ",
        }
    }
}

fn line_bg(kind: DiffKind) -> gpui::Hsla {
    match kind {
        // Very light red / green tints.
        DiffKind::Delete => gpui::hsla(0.0, 0.7, 0.92, 1.0),
        DiffKind::Insert => gpui::hsla(0.33, 0.5, 0.92, 1.0),
        DiffKind::Equal => gpui::hsla(0., 0., 1., 0.0),
    }
}

fn line_accent(kind: DiffKind) -> gpui::Hsla {
    match kind {
        DiffKind::Delete => gpui::hsla(0.0, 0.65, 0.45, 1.0),
        DiffKind::Insert => gpui::hsla(0.33, 0.5, 0.35, 1.0),
        DiffKind::Equal => __var_color("--muted-foreground", Some(gpui::hsla(0., 0., 0.4, 1.))),
    }
}

fn render_row(line: &DiffLine, split: bool) -> AnyElement {
    let fg = __var_color("--foreground", Some(gpui::hsla(0., 0., 0.1, 1.)));
    let bg = line_bg(line.kind);

    let mut row = div()
        .flex()
        .flex_row()
        .w_full()
        .text_size(px(12.5))
        .font_family("monospace")
        .bg(bg);

    if split {
        // Two columns: old on the left, new on the right.
        let (old_text, old_bg) = match line.kind {
            DiffKind::Insert => (String::new(), gpui::hsla(0., 0., 1., 0.)),
            _ => (line.text.clone(), bg),
        };
        let (new_text, new_bg) = match line.kind {
            DiffKind::Delete => (String::new(), gpui::hsla(0., 0., 1., 0.)),
            _ => (line.text.clone(), bg),
        };
        let gutter = line.gutter();
        row = row
            .child(
                div()
                    .w(px(84.))
                    .flex_shrink_0()
                    .text_color(line_accent(line.kind))
                    .child(gutter),
            )
            .child(
                div()
                    .flex_1()
                    .bg(old_bg)
                    .px_2()
                    .text_color(fg)
                    .child(old_text),
            )
            .child(
                div()
                    .flex_1()
                    .bg(new_bg)
                    .px_2()
                    .text_color(fg)
                    .child(new_text),
            );
    } else {
        row = row
            .child(
                div()
                    .w(px(84.))
                    .flex_shrink_0()
                    .px_1()
                    .text_color(line_accent(line.kind))
                    .child(line.gutter()),
            )
            .child(
                div()
                    .w(px(16.))
                    .flex_shrink_0()
                    .text_color(line_accent(line.kind))
                    .font_weight(FontWeight::BOLD)
                    .child(line.marker()),
            )
            .child(div().flex_1().text_color(fg).child(line.text.clone()));
    }
    row.into_any_element()
}

/// Render a unified diff between two texts.
pub fn diff_viewer(old: &str, new: &str) -> AnyElement {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let rows = diff_lines(&old_lines, &new_lines);

    let border = __var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.)));
    let mut body = div().flex().flex_col().w_full();
    for row in &rows {
        body = body.child(render_row(row, false));
    }
    div()
        .w_full()
        .border_1()
        .border_color(border)
        .rounded(px(vgui::__var_number("--radius", Some(6.))))
        .child(body)
        .into_any_element()
}

/// Stateful diff widget with a clickable unified/split mode toggle.
pub struct DiffEditor;

impl DiffEditor {
    /// Render the diff. Clicking the header toggles unified vs split layout.
    pub fn render(old: String, new: String) -> (AnyElement, vgui::ReadSignal<bool>) {
        let mode = DiffMode::new();
        let is_split = mode.is_split();

        let old_lines: Vec<&str> = old.lines().collect();
        let new_lines: Vec<&str> = new.lines().collect();
        let rows = diff_lines(&old_lines, &new_lines);

        let border = __var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.)));
        let header_bg = __var_color("--muted", Some(gpui::hsla(0., 0., 0.95, 1.)));
        let fg = __var_color("--foreground", Some(gpui::hsla(0., 0., 0.1, 1.)));

        let toggle_mode = mode.clone();
        let toggle = div()
            .id(("diff-mode", next_auto_id()))
            .w(px(96.))
            .px_2()
            .h(px(24.))
            .flex()
            .items_center()
            .text_size(px(12.))
            .text_color(fg)
            .border_1()
            .border_color(border)
            .rounded(px(4.))
            .on_click(move |_ev, _w: &mut gpui::Window, cx: &mut gpui::App| {
                toggle_mode.toggle(cx);
            })
            .child(if is_split { "Split: on" } else { "Unified" });

        let mut body = div().flex().flex_col().w_full();
        for row in &rows {
            body = body.child(render_row(row, is_split));
        }

        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .h(px(30.))
            .px_2()
            .gap_2()
            .bg(header_bg)
            .border_b_1()
            .border_color(border)
            .child(div().flex_1().child("Diff"))
            .child(toggle);
        let el = div()
            .w_full()
            .flex()
            .flex_col()
            .border_1()
            .border_color(border)
            .rounded(px(vgui::__var_number("--radius", Some(6.))))
            .child(header)
            .child(body)
            .into_any_element();
        (el, mode.read_signal())
    }
}

/// Render the merge-conflict regions in `text`: each `<<<<<<< … >>>>>>>`
/// block shows the two sides side by side. An empty column means no conflicts.
pub fn conflict_viewer(text: &str) -> AnyElement {
    let conflicts = parse_conflicts(text);
    let border = __var_color("--border", Some(gpui::hsla(0., 0., 0.85, 1.)));
    let fg = __var_color("--foreground", Some(gpui::hsla(0., 0., 0.1, 1.)));
    let red = gpui::hsla(0.0, 0.65, 0.45, 1.0);
    let green = gpui::hsla(0.33, 0.5, 0.35, 1.0);

    let mut col = div().flex().flex_col().w_full().gap_2();
    for conflict in &conflicts {
        let mut ours = div()
            .flex_1()
            .border_1()
            .border_color(border)
            .text_size(px(12.5))
            .font_family("monospace")
            .text_color(fg);
        for line in &conflict.ours {
            ours = ours.child(
                div()
                    .bg(line_bg(DiffKind::Delete))
                    .text_color(red)
                    .child(line.clone()),
            );
        }
        let mut theirs = div()
            .flex_1()
            .border_1()
            .border_color(border)
            .text_size(px(12.5))
            .font_family("monospace")
            .text_color(fg);
        for line in &conflict.theirs {
            theirs = theirs.child(
                div()
                    .bg(line_bg(DiffKind::Insert))
                    .text_color(green)
                    .child(line.clone()),
            );
        }
        let block = div()
            .flex()
            .flex_row()
            .w_full()
            .gap_2()
            .child(ours)
            .child(theirs);
        col = col.child(block);
    }
    col.into_any_element()
}
