//! Headless command filtering, keyboard navigation and execution.

use std::rc::Rc;

use gpui::{
    deferred, AnyElement, App, ClickEvent, InteractiveElement, MouseButton, MouseDownEvent,
    ParentElement, StatefulInteractiveElement, Styled, Window,
};
use vgui::{create_signal, input_cb, next_auto_id, use_key_down, Css, KeyboardEvent};

/// One runnable command.
pub struct CommandItem {
    /// Display title, also the primary match text.
    pub title: String,
    /// Extra lowercase words used for matching (shortcuts, synonyms…).
    pub keywords: Vec<String>,
    /// Invoked when the command is chosen.
    pub run: Rc<dyn Fn(&mut App)>,
}

impl CommandItem {
    /// Build a command with no extra keywords.
    pub fn new(title: impl Into<String>, run: impl Fn(&mut App) + 'static) -> Self {
        Self {
            title: title.into(),
            keywords: Vec::new(),
            run: Rc::new(run),
        }
    }

    /// Append match keywords.
    pub fn keywords(mut self, words: &[&str]) -> Self {
        self.keywords = words.iter().map(|word| (*word).to_string()).collect();
        self
    }

    fn matches(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        if self.title.to_lowercase().contains(query) {
            return true;
        }
        self.keywords
            .iter()
            .any(|keyword| keyword.to_lowercase().contains(query))
    }
}

/// Filter + rank commands for a lowercased query; at most ten rows.
fn ranked(commands: &[CommandItem], query: &str) -> Vec<usize> {
    let mut matches: Vec<(usize, usize)> = commands
        .iter()
        .enumerate()
        .filter(|(_, command)| command.matches(query))
        .map(|(index, command)| {
            let title = command.title.to_lowercase();
            let score = title.find(query).unwrap_or(0) + title.len();
            (index, score)
        })
        .collect();
    matches.sort_by_key(|(_, score)| *score);
    matches.truncate(10);
    matches.into_iter().map(|(index, _)| index).collect()
}

/// Factory for the common row style.
pub type CommandRowCss = Rc<dyn Fn() -> Css>;
/// Factory for the highlighted or idle row-state style.
pub type CommandRowStateCss = Rc<dyn Fn(bool) -> Css>;

/// Presentation slots for [`command_palette`].
pub struct CommandPaletteStyles {
    pub backdrop: Css,
    pub panel: Css,
    pub search: Css,
    pub list: Css,
    pub empty: Css,
    pub row: CommandRowCss,
    pub row_state: CommandRowStateCss,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for CommandPaletteStyles {
    fn default() -> Self {
        Self {
            backdrop: empty_css(),
            panel: empty_css(),
            search: empty_css(),
            list: empty_css(),
            empty: empty_css(),
            row: Rc::new(empty_css),
            row_state: Rc::new(|_| empty_css()),
        }
    }
}

/// Props for [`command_palette`].
pub struct CommandPaletteProps {
    pub commands: Vec<CommandItem>,
    pub styles: CommandPaletteStyles,
}

/// Mount a Ctrl/Cmd+K command palette over `commands`.
pub fn command_palette(props: CommandPaletteProps) -> AnyElement {
    let CommandPaletteProps { commands, styles } = props;
    let CommandPaletteStyles {
        backdrop: backdrop_style,
        panel: panel_style,
        search: search_style,
        list: list_style,
        empty: empty_style,
        row: row_style,
        row_state,
    } = styles;

    let commands = Rc::new(commands);
    let (open, set_open) = create_signal(false);
    let (query, set_query) = create_signal(String::new());
    let (selected, set_selected) = create_signal(0usize);

    // Global hotkey (registered unconditionally): Ctrl/Cmd+K toggles, Esc closes.
    {
        let open_r = open.clone();
        let open_w = set_open.clone();
        use_key_down(
            move |event: &KeyboardEvent, _window: &mut Window, cx: &mut App| {
                let toggle =
                    (event.ctrl_key || event.meta_key) && event.key.eq_ignore_ascii_case("k");
                if toggle {
                    open_w.set(cx, !open_r.get());
                    event.stop_propagation();
                } else if event.key == "Escape" && open_r.get() {
                    open_w.set(cx, false);
                    event.stop_propagation();
                }
            },
        );
    }

    // In-palette navigation (registered unconditionally to keep hook slots
    // stable); no-ops while closed.
    {
        let is_open_r = open.clone();
        let commands = commands.clone();
        let query = query.clone();
        let selected = selected.clone();
        let set_selected = set_selected.clone();
        let set_open = set_open.clone();
        let set_query = set_query.clone();
        use_key_down(
            move |event: &KeyboardEvent, _window: &mut Window, cx: &mut App| {
                if !is_open_r.get() {
                    return;
                }
                let query = query.get().to_lowercase();
                let rows = ranked(&commands, &query);
                let count = rows.len();
                match event.key.as_str() {
                    "ArrowDown" => {
                        if count > 0 {
                            set_selected.set(cx, (selected.get() + 1) % count);
                        }
                        event.stop_propagation();
                    }
                    "ArrowUp" => {
                        if count > 0 {
                            set_selected.set(cx, (selected.get() + count - 1) % count);
                        }
                        event.stop_propagation();
                    }
                    "Enter" => {
                        if let Some(command_index) = rows.get(selected.get()) {
                            let run = commands[*command_index].run.clone();
                            run(cx);
                        }
                        set_open.set(cx, false);
                        set_query.set(cx, String::new());
                        set_selected.set(cx, 0);
                        event.stop_propagation();
                    }
                    _ => {}
                }
            },
        );
    }

    let is_open = open.get();
    let query_text = query.get().to_lowercase();
    let rows = ranked(&commands, &query_text);
    let selected_row = selected.get().min(rows.len().saturating_sub(1));

    let backdrop_dismiss = set_open.clone();
    let backdrop_query = set_query.clone();
    let backdrop_selected = set_selected.clone();
    let mut backdrop = gpui::div()
        .id(("command-backdrop", next_auto_id()))
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .flex()
        .justify_center()
        .on_mouse_down(
            MouseButton::Left,
            move |_: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                backdrop_dismiss.set(cx, false);
                backdrop_query.set(cx, String::new());
                backdrop_selected.set(cx, 0);
            },
        );
    backdrop = backdrop_style.apply(backdrop);

    let mut panel = gpui::div()
        .id(("command-panel", next_auto_id()))
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                let _ = event;
                cx.stop_propagation();
            },
        );
    panel = panel_style.apply(panel);

    let search_value = query.clone();
    let search = vgui::view! {
        <input
            type="text"
            value={search_value.get()}
            placeholder="Type a command\u{2026}"
            style={search_style}
            on:input={input_cb({
                let set_query = set_query.clone();
                let set_selected = set_selected.clone();
                move |raw, cx| {
                    set_query.set(cx, raw.to_string());
                    set_selected.set(cx, 0);
                }
            })}
        />
    };
    panel = panel.child(search);

    let mut list = gpui::div();
    list = list_style.apply(list);
    if rows.is_empty() {
        list = list.child(empty_style.apply(gpui::div().child("No matching commands")));
    } else {
        for (row, command_index) in rows.iter().enumerate() {
            let title = commands[*command_index].title.clone();
            let run = commands[*command_index].run.clone();
            let set_open = set_open.clone();
            let set_query = set_query.clone();
            let set_selected = set_selected.clone();
            let item = gpui::div()
                .id(("command-item", next_auto_id()))
                .w_full()
                .on_click(move |_: &ClickEvent, _window: &mut Window, cx: &mut App| {
                    run(cx);
                    set_open.set(cx, false);
                    set_query.set(cx, String::new());
                    set_selected.set(cx, 0);
                })
                .child(title);
            let item = row_style().apply(item);
            let item = row_state(row == selected_row).apply(item);
            list = list.child(item);
        }
    }
    panel = panel.child(list);

    // Construct the overlay on every render so the search input's reactive
    // slot count is stable; mount it only while open.
    vgui::show(is_open, deferred(backdrop.child(panel)), gpui::Empty)
}

#[cfg(test)]
mod tests {
    use super::{ranked, CommandItem};

    fn command(title: &str, keywords: &[&str]) -> CommandItem {
        CommandItem::new(title, |_| {}).keywords(keywords)
    }

    #[test]
    fn matches_titles_and_keywords_case_insensitively() {
        let commands = vec![
            command("Save file", &["disk", "write"]),
            command("Open settings", &["preferences"]),
        ];

        assert_eq!(ranked(&commands, "save"), vec![0]);
        assert_eq!(ranked(&commands, "disk"), vec![0]);
        assert_eq!(ranked(&commands, "prefer"), vec![1]);
        assert!(ranked(&commands, "missing").is_empty());
    }

    #[test]
    fn empty_query_includes_every_command_and_results_are_limited_to_ten() {
        let commands: Vec<_> = (0..12)
            .map(|index| command(&format!("Command {index}"), &[]))
            .collect();

        let rows = ranked(&commands, "");
        assert_eq!(rows.len(), 10);
        assert_eq!(rows[0], 0);
        assert_eq!(rows[9], 9);
    }
}
