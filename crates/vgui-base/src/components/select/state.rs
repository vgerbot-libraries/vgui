//! Filtering, cursor navigation and popup interaction state.
//!
//! The pure helpers are independent of rendering; the [`Interaction`] struct
//! owns the reactive signals and focus/scroll handles shared by the trigger,
//! search input and option list.

use std::rc::Rc;

use gpui::{App, Entity, Focusable, Window};
use vgui::{NodeRef, ReadSignal, ScrollStrategy, TextInput, UniformListScrollHandle, WriteSignal};

use super::types::{ChangeHandler, DismissHandler, Matcher, SelectItems, VisibleRow};

pub(crate) fn filtered_rows<V>(
    items: &SelectItems<V>,
    query: &str,
    matcher: Option<&Matcher<V>>,
) -> Vec<VisibleRow> {
    let query = query.to_lowercase();
    let matches = |item: &super::types::SelectItem<V>| {
        if query.is_empty() {
            true
        } else if let Some(matcher) = matcher {
            matcher(item, &query)
        } else {
            item.title.to_lowercase().contains(&query)
        }
    };

    let mut rows = Vec::new();
    match items {
        SelectItems::Flat(items) => {
            rows.extend(
                items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| matches(item))
                    .map(|(index, _)| VisibleRow::Item(index)),
            );
        }
        SelectItems::Grouped(groups) => {
            let mut base = 0;
            for group in groups {
                let matched: Vec<usize> = group
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| matches(item))
                    .map(|(index, _)| base + index)
                    .collect();
                if !matched.is_empty() {
                    rows.push(VisibleRow::Header(group.title.clone()));
                    rows.extend(matched.into_iter().map(VisibleRow::Item));
                }
                base += group.items.len();
            }
        }
    }
    rows
}

pub(crate) fn first_item(rows: &[VisibleRow]) -> Option<usize> {
    rows.iter().find_map(|row| match row {
        VisibleRow::Item(index) => Some(*index),
        VisibleRow::Header(_) => None,
    })
}

pub(crate) fn effective_item<V: PartialEq>(
    items: &SelectItems<V>,
    rows: &[VisibleRow],
    cursor: Option<&V>,
    committed: Option<&V>,
) -> Option<usize> {
    cursor
        .and_then(|value| items.position(value))
        .filter(|index| rows.contains(&VisibleRow::Item(*index)))
        .or_else(|| {
            committed
                .and_then(|value| items.position(value))
                .filter(|index| rows.contains(&VisibleRow::Item(*index)))
        })
        .or_else(|| first_item(rows))
}

pub(crate) fn moved_item(
    rows: &[VisibleRow],
    current: Option<usize>,
    forward: bool,
) -> Option<usize> {
    let positions: Vec<usize> = rows
        .iter()
        .filter_map(|row| match row {
            VisibleRow::Item(index) => Some(*index),
            VisibleRow::Header(_) => None,
        })
        .collect();
    if positions.is_empty() {
        return None;
    }
    let position =
        current.and_then(|index| positions.iter().position(|candidate| *candidate == index));
    let next = match (position, forward) {
        (Some(position), true) => (position + 1) % positions.len(),
        (Some(position), false) => (position + positions.len() - 1) % positions.len(),
        (None, true) => 0,
        (None, false) => positions.len() - 1,
    };
    positions.get(next).copied()
}

#[derive(Clone)]
pub(crate) struct Interaction<V> {
    pub items: Rc<SelectItems<V>>,
    pub committed: Option<V>,
    pub disabled: bool,
    pub searchable: bool,
    pub matcher: Option<Matcher<V>>,
    pub open: ReadSignal<bool>,
    pub set_open: WriteSignal<bool>,
    pub query: ReadSignal<String>,
    pub set_query: WriteSignal<String>,
    pub cursor: ReadSignal<Option<V>>,
    pub set_cursor: WriteSignal<Option<V>>,
    pub on_change: ChangeHandler<V>,
    pub on_dismiss: Option<DismissHandler>,
    pub trigger_ref: NodeRef,
    pub popup_ref: NodeRef,
    pub search: Entity<TextInput>,
    pub scroll: UniformListScrollHandle,
}

impl<V: Clone + PartialEq + 'static> Interaction<V> {
    pub fn rows(&self, query: &str) -> Vec<VisibleRow> {
        filtered_rows(&self.items, query, self.matcher.as_ref())
    }

    pub fn current_item(&self, rows: &[VisibleRow]) -> Option<usize> {
        effective_item(
            &self.items,
            rows,
            self.cursor.get().as_ref(),
            self.committed.as_ref(),
        )
    }

    pub fn scroll_to(&self, rows: &[VisibleRow], item: Option<usize>) {
        if let Some(row) = item.and_then(|item| {
            rows.iter()
                .position(|candidate| *candidate == VisibleRow::Item(item))
        }) {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    pub fn open(&self, window: &mut Window, cx: &mut App) {
        if self.disabled {
            return;
        }
        self.set_query.set(cx, String::new());
        let rows = self.rows("");
        let item = self.current_item(&rows);
        self.set_cursor.set(
            cx,
            item.and_then(|index| self.items.get(index))
                .map(|item| item.value.clone()),
        );
        self.scroll_to(&rows, item);
        self.set_open.set(cx, true);
        if self.searchable {
            self.search.focus_handle(cx).focus(window, cx);
        } else {
            self.popup_ref.focus(window, cx);
        }
    }

    pub fn close(&self, cursor: Option<V>, window: &mut Window, cx: &mut App) {
        if !self.open.get() {
            return;
        }
        self.set_open.set(cx, false);
        self.set_query.set(cx, String::new());
        self.set_cursor.set(cx, cursor);
        self.trigger_ref.focus(window, cx);
        if let Some(on_dismiss) = &self.on_dismiss {
            on_dismiss(cx);
        }
    }

    pub fn toggle(&self, window: &mut Window, cx: &mut App) {
        if self.open.get() {
            self.close(self.committed.clone(), window, cx);
        } else {
            self.open(window, cx);
        }
    }

    pub fn cancel(&self, window: &mut Window, cx: &mut App) {
        self.close(self.committed.clone(), window, cx);
    }

    pub fn confirm(&self, index: usize, window: &mut Window, cx: &mut App) {
        let Some(item) = self.items.get(index) else {
            return;
        };
        if item.disabled {
            return;
        }
        let value = item.value.clone();
        (self.on_change)(Some(value.clone()), cx);
        self.close(Some(value), window, cx);
    }

    pub fn confirm_cursor(&self, window: &mut Window, cx: &mut App) {
        let rows = self.rows(&self.query.get());
        if let Some(index) = self.current_item(&rows) {
            self.confirm(index, window, cx);
        }
    }

    pub fn move_cursor(&self, forward: bool, cx: &mut App) {
        let rows = self.rows(&self.query.get());
        let current = self.current_item(&rows);
        let next = moved_item(&rows, current, forward);
        if let Some(index) = next {
            if let Some(item) = self.items.get(index) {
                self.set_cursor.set(cx, Some(item.value.clone()));
            }
        }
        self.scroll_to(&rows, next);
    }

    pub fn clear(&self, cx: &mut App) {
        if self.disabled {
            return;
        }
        self.set_cursor.set(cx, None);
        (self.on_change)(None, cx);
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::components::select::types::{SelectGroup, SelectItem, SelectItems};

    fn grouped() -> SelectItems<u32> {
        SelectItems::grouped(vec![
            SelectGroup::new(
                "Fruit",
                vec![
                    SelectItem::new("Apple", 1),
                    SelectItem::new("Banana", 2).disabled(true),
                ],
            ),
            SelectGroup::new("Empty", vec![SelectItem::new("Celery", 3)]),
            SelectGroup::new(
                "Other",
                vec![SelectItem::new("Apricot", 4), SelectItem::new("Cherry", 5)],
            ),
        ])
    }

    #[test]
    fn filtering_hides_empty_groups_and_preserves_full_indices() {
        let rows = filtered_rows(&grouped(), "ap", None);
        assert_eq!(
            rows,
            vec![
                VisibleRow::Header("Fruit".into()),
                VisibleRow::Item(0),
                VisibleRow::Header("Other".into()),
                VisibleRow::Item(3),
            ]
        );
        assert_eq!(first_item(&rows), Some(0));
        assert_eq!(moved_item(&rows, Some(0), true), Some(3));
        assert_eq!(moved_item(&rows, Some(3), true), Some(0));
        assert_eq!(moved_item(&rows, Some(0), false), Some(3));
    }

    #[test]
    fn cursor_uses_value_after_items_are_reordered() {
        let rows = filtered_rows(&grouped(), "", None);
        let items = SelectItems::flat(vec![
            SelectItem::new("Cherry", 5),
            SelectItem::new("Apple", 1),
        ]);
        let reordered = filtered_rows(&items, "", None);
        assert_eq!(effective_item(&items, &reordered, Some(&1), None), Some(1));
        assert_eq!(effective_item(&items, &reordered, Some(&99), None), Some(0));
        assert_eq!(effective_item(&grouped(), &rows, None, Some(&4)), Some(3));
    }

    #[test]
    fn custom_matcher_receives_the_normalized_query() {
        let items = SelectItems::flat(vec![SelectItem::new("Alpha", 1)]);
        let matcher: Matcher<u32> = Rc::new(|item, query| item.title == "Alpha" && query == "zz");
        assert_eq!(
            filtered_rows(&items, "ZZ", Some(&matcher)),
            vec![VisibleRow::Item(0)]
        );
        assert!(filtered_rows(&items, "other", Some(&matcher)).is_empty());
    }

    #[test]
    fn empty_data_has_no_cursor_or_navigation_target() {
        let items = SelectItems::<u32>::flat(Vec::new());
        let rows = filtered_rows(&items, "", None);
        assert_eq!(first_item(&rows), None);
        assert_eq!(moved_item(&rows, None, true), None);
        assert_eq!(effective_item(&items, &rows, None, Some(&1)), None);
    }
}
