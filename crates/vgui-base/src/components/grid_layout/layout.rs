//! Cell-based grid normalization, compaction, collision response and geometry.

use serde::{Deserialize, Serialize};

/// One item's position and resize limits in zero-based grid cells.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridArea {
    pub id: String,
    pub col: usize,
    pub row: usize,
    #[serde(default = "one")]
    pub col_span: usize,
    #[serde(default = "one")]
    pub row_span: usize,
    #[serde(default = "one")]
    pub min_col_span: usize,
    #[serde(default = "one")]
    pub min_row_span: usize,
    #[serde(default)]
    pub max_col_span: Option<usize>,
    #[serde(default)]
    pub max_row_span: Option<usize>,
    #[serde(default)]
    pub locked: bool,
}

fn one() -> usize {
    1
}

impl GridArea {
    pub fn new(id: impl Into<String>, col: usize, row: usize) -> Self {
        Self {
            id: id.into(),
            col,
            row,
            col_span: 1,
            row_span: 1,
            min_col_span: 1,
            min_row_span: 1,
            max_col_span: None,
            max_row_span: None,
            locked: false,
        }
    }

    pub fn col_span(mut self, span: usize) -> Self {
        self.col_span = span;
        self
    }

    pub fn row_span(mut self, span: usize) -> Self {
        self.row_span = span;
        self
    }

    pub fn min_spans(mut self, columns: usize, rows: usize) -> Self {
        self.min_col_span = columns;
        self.min_row_span = rows;
        self
    }

    pub fn max_spans(mut self, columns: Option<usize>, rows: Option<usize>) -> Self {
        self.max_col_span = columns;
        self.max_row_span = rows;
        self
    }

    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub(crate) fn col_end(&self) -> usize {
        self.col.saturating_add(self.col_span)
    }

    pub(crate) fn row_end(&self) -> usize {
        self.row.saturating_add(self.row_span)
    }

    pub(crate) fn rect(&self) -> Rect {
        Rect {
            col: self.col,
            row: self.row,
            col_span: self.col_span,
            row_span: self.row_span,
        }
    }

    fn normalize_limits(&mut self, columns: usize) {
        let min_col = self.min_col_span.max(1);
        let min_row = self.min_row_span.max(1);
        let max_col = self
            .max_col_span
            .unwrap_or(usize::MAX)
            .max(min_col)
            .min(columns)
            .max(1);
        let max_row = self.max_row_span.unwrap_or(usize::MAX).max(min_row).max(1);
        self.col_span = self.col_span.clamp(min_col.min(max_col), max_col);
        self.row_span = self.row_span.clamp(min_row.min(max_row), max_row);
    }

    fn resize_limits(&self, columns: usize) -> (usize, usize, usize, usize) {
        let min_col = self.min_col_span.max(1);
        let min_row = self.min_row_span.max(1);
        let max_col = self
            .max_col_span
            .unwrap_or(usize::MAX)
            .max(min_col)
            .min(columns.saturating_sub(self.col))
            .max(1);
        let max_row = self.max_row_span.unwrap_or(usize::MAX).max(min_row).max(1);
        (min_col.min(max_col), max_col, min_row.min(max_row), max_row)
    }
}

/// The axis toward which unlocked areas compact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridCompaction {
    None,
    #[default]
    Vertical,
    Horizontal,
}

/// A serializable grid document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridLayout {
    #[serde(default = "version")]
    pub version: u32,
    #[serde(default = "default_columns")]
    pub columns: usize,
    #[serde(default)]
    pub compaction: GridCompaction,
    #[serde(default)]
    pub prevent_collision: bool,
    #[serde(default)]
    pub areas: Vec<GridArea>,
}

fn version() -> u32 {
    1
}

fn default_columns() -> usize {
    12
}

impl Default for GridLayout {
    fn default() -> Self {
        Self {
            version: 1,
            columns: 12,
            compaction: GridCompaction::Vertical,
            prevent_collision: false,
            areas: Vec::new(),
        }
    }
}

impl GridLayout {
    pub fn new(columns: usize) -> Self {
        Self {
            columns: columns.max(1),
            ..Self::default()
        }
    }

    pub fn normalized(mut self) -> Self {
        normalize(&mut self);
        self
    }
}
impl AsRef<[GridArea]> for GridLayout {
    fn as_ref(&self) -> &[GridArea] {
        &self.areas
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutRules {
    pub columns: usize,
    pub compaction: GridCompaction,
    pub prevent_collision: bool,
}

impl LayoutRules {
    pub fn from_layout(layout: &GridLayout) -> Self {
        Self {
            columns: layout.columns,
            compaction: layout.compaction,
            prevent_collision: layout.prevent_collision,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rect {
    pub col: usize,
    pub row: usize,
    pub col_span: usize,
    pub row_span: usize,
}

impl Rect {
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.col < other.col.saturating_add(other.col_span)
            && other.col < self.col.saturating_add(self.col_span)
            && self.row < other.row.saturating_add(other.row_span)
            && other.row < self.row.saturating_add(self.row_span)
    }
}

/// Number of grid rows occupied by `areas`.
pub fn grid_rows(areas: &[GridArea]) -> usize {
    areas.iter().map(GridArea::row_end).max().unwrap_or(0)
}

/// Restore valid spans, unique ids, column bounds and non-overlapping areas.
/// Locked areas are settled first and never moved by an unlocked area.
pub fn normalize(layout: &mut GridLayout) {
    layout.columns = layout.columns.max(1);
    layout.version = layout.version.max(1);

    let mut seen = std::collections::HashSet::new();
    layout.areas.retain(|area| seen.insert(area.id.clone()));
    for area in &mut layout.areas {
        area.min_col_span = area.min_col_span.max(1);
        area.min_row_span = area.min_row_span.max(1);
        if let Some(max) = &mut area.max_col_span {
            *max = (*max).max(1);
        }
        if let Some(max) = &mut area.max_row_span {
            *max = (*max).max(1);
        }
        area.normalize_limits(layout.columns);
        if area.col > layout.columns.saturating_sub(area.col_span) {
            area.col = layout.columns.saturating_sub(area.col_span);
        }
    }

    let rules = LayoutRules::from_layout(layout);
    let locked = sorted_indices(&layout.areas, GridCompaction::Vertical)
        .into_iter()
        .filter(|&ix| layout.areas[ix].locked)
        .collect::<Vec<_>>();
    for (position, &ix) in locked.iter().enumerate() {
        while let Some(other) = first_collision(
            &layout.areas,
            &locked[..position],
            layout.areas[ix].rect(),
            ix,
        ) {
            layout.areas[ix].row = layout.areas[other].row_end();
        }
    }
    settle(&mut layout.areas, rules, None);
}

/// Produce a display-only compact layout at `columns`. Locks are removed on
/// this clone so wide-layout pins cannot open gaps in a narrow reflow.
pub fn reflowed(areas: &[GridArea], columns: usize) -> Vec<GridArea> {
    let mut reflowed = areas.to_vec();
    reflowed.sort_by_key(|area| (area.row, area.col));
    for area in &mut reflowed {
        area.locked = false;
    }
    let mut layout = GridLayout {
        columns: columns.max(1),
        compaction: GridCompaction::Vertical,
        prevent_collision: false,
        areas: reflowed,
        ..GridLayout::default()
    };
    normalize(&mut layout);
    layout.areas
}

/// Move one area to a cell, cascading collisions into unlocked areas.
/// Returns `None` for an unknown or locked id, or a prevented collision.
pub fn move_area(layout: &GridLayout, id: &str, col: usize, row: usize) -> Option<Vec<GridArea>> {
    let ix = layout.areas.iter().position(|area| area.id == id)?;
    if layout.areas[ix].locked {
        return None;
    }
    let rules = LayoutRules::from_layout(layout);
    let mut next = layout.areas.clone();
    let col = col.min(rules.columns.saturating_sub(next[ix].col_span));
    if rules.prevent_collision {
        let mut probe = next[ix].rect();
        probe.col = col;
        probe.row = row;
        if any_collision(&next, probe, ix) {
            return None;
        }
    }

    Push::new(rules, next.len()).move_element(&mut next, ix, Some(col), Some(row), true);
    settle(&mut next, rules, Some(ix));
    Some(next)
}

/// Resize one area, clamped to its limits and available columns. If a locked
/// wall blocks both dimensions, the other original dimension is retained.
pub fn resize_area(
    layout: &GridLayout,
    id: &str,
    col_span: usize,
    row_span: usize,
) -> Option<Vec<GridArea>> {
    let ix = layout.areas.iter().position(|area| area.id == id)?;
    if layout.areas[ix].locked {
        return None;
    }
    let rules = LayoutRules::from_layout(layout);
    let mut next = layout.areas.clone();
    let start = next[ix].clone();
    let (min_col, max_col, min_row, max_row) = start.resize_limits(rules.columns);
    let col_span = col_span.clamp(min_col, max_col);
    let row_span = row_span.clamp(min_row, max_row);

    let fits = |w: usize, h: usize| {
        let probe = Rect {
            col_span: w,
            row_span: h,
            ..start.rect()
        };
        !next
            .iter()
            .enumerate()
            .any(|(other, area)| other != ix && area.locked && probe.overlaps(&area.rect()))
    };
    let (col_span, row_span) = [
        (col_span, row_span),
        (col_span, start.row_span),
        (start.col_span, row_span),
    ]
    .into_iter()
    .find(|&(w, h)| fits(w, h))?;

    next[ix].col_span = col_span;
    next[ix].row_span = row_span;
    if rules.prevent_collision && any_collision(&next, next[ix].rect(), ix) {
        return None;
    }

    let mut push = Push::new(rules, next.len());
    push.moved[ix] = true;
    for other in collisions(&next, sorted_indices(&next, rules.compaction), ix) {
        let below = next[ix].row_end();
        push.move_element(&mut next, other, None, Some(below), false);
    }
    settle(&mut next, rules, Some(ix));
    Some(next)
}

/// Pixel geometry at one measured surface width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridMetrics {
    pub width: f32,
    pub columns: usize,
    pub row_height: f32,
    pub column_gap: f32,
    pub row_gap: f32,
    pub column_width: f32,
}

impl GridMetrics {
    pub fn new(width: f32, columns: usize, row_height: f32, column_gap: f32, row_gap: f32) -> Self {
        let columns = columns.max(1);
        let column_width =
            ((width - column_gap * columns.saturating_sub(1) as f32) / columns as f32).max(0.0);
        Self {
            width,
            columns,
            row_height: row_height.max(0.0),
            column_gap: column_gap.max(0.0),
            row_gap: row_gap.max(0.0),
            column_width,
        }
    }

    pub fn left(&self, col: usize) -> f32 {
        (self.column_width + self.column_gap) * col as f32
    }

    pub fn top(&self, row: usize) -> f32 {
        (self.row_height + self.row_gap) * row as f32
    }

    pub fn span_width(&self, span: usize) -> f32 {
        self.column_width * span as f32 + self.column_gap * span.saturating_sub(1) as f32
    }

    pub fn span_height(&self, span: usize) -> f32 {
        self.row_height * span as f32 + self.row_gap * span.saturating_sub(1) as f32
    }

    pub fn surface_height(&self, areas: &[GridArea]) -> f32 {
        let rows = grid_rows(areas);
        self.row_height * rows as f32 + self.row_gap * rows.saturating_sub(1) as f32
    }

    pub fn column_at(&self, x: f32) -> usize {
        snap(x, self.column_width + self.column_gap).min(self.columns.saturating_sub(1))
    }

    pub fn row_at(&self, y: f32) -> usize {
        snap(y, self.row_height + self.row_gap)
    }

    pub fn columns_spanning(&self, width: f32) -> usize {
        snap(width + self.column_gap, self.column_width + self.column_gap).max(1)
    }

    pub fn rows_spanning(&self, height: f32) -> usize {
        snap(height + self.row_gap, self.row_height + self.row_gap).max(1)
    }
}

fn snap(length: f32, step: f32) -> usize {
    if !length.is_finite() || !step.is_finite() || step <= 0.0 {
        return 0;
    }
    (length / step).round().max(0.0) as usize
}

fn settle(items: &mut [GridArea], rules: LayoutRules, priority: Option<usize>) {
    if rules.compaction != GridCompaction::None {
        compact(items, rules);
        return;
    }
    let mut placed = (0..items.len())
        .filter(|&ix| items[ix].locked)
        .collect::<Vec<_>>();
    if let Some(priority) = priority.filter(|&ix| !items[ix].locked) {
        placed.push(priority);
    }
    for ix in sorted_indices(items, GridCompaction::None) {
        if placed.contains(&ix) {
            continue;
        }
        while let Some(other) = first_collision(items, &placed, items[ix].rect(), ix) {
            items[ix].row = items[other].row_end();
        }
        placed.push(ix);
    }
}

fn compact(items: &mut [GridArea], rules: LayoutRules) {
    let mut placed = (0..items.len())
        .filter(|&ix| items[ix].locked)
        .collect::<Vec<_>>();
    for ix in sorted_indices(items, rules.compaction) {
        if items[ix].locked {
            continue;
        }
        compact_item(items, &placed, ix, rules);
        placed.push(ix);
    }
}

fn compact_item(items: &mut [GridArea], placed: &[usize], ix: usize, rules: LayoutRules) {
    if rules.compaction == GridCompaction::Vertical {
        let floor = placed
            .iter()
            .map(|&p| items[p].row_end())
            .max()
            .unwrap_or(0);
        items[ix].row = items[ix].row.min(floor);
        loop {
            while items[ix].row > 0 {
                let mut probe = items[ix].rect();
                probe.row -= 1;
                if first_collision(items, placed, probe, ix).is_some() {
                    break;
                }
                items[ix].row -= 1;
            }
            match first_collision(items, placed, items[ix].rect(), ix) {
                Some(other) => items[ix].row = items[other].row_end(),
                None => break,
            }
        }
    } else {
        loop {
            while items[ix].col > 0 {
                let mut probe = items[ix].rect();
                probe.col -= 1;
                if first_collision(items, placed, probe, ix).is_some() {
                    break;
                }
                items[ix].col -= 1;
            }
            if items[ix].col_end() > rules.columns {
                items[ix].col = 0;
                items[ix].row += 1;
                continue;
            }
            match first_collision(items, placed, items[ix].rect(), ix) {
                Some(other) => {
                    items[ix].col = items[other].col_end();
                    if items[ix].col_end() > rules.columns {
                        items[ix].col = 0;
                        items[ix].row += 1;
                    }
                }
                None => break,
            }
        }
    }
}

struct Push {
    rules: LayoutRules,
    moved: Vec<bool>,
}

impl Push {
    fn new(rules: LayoutRules, len: usize) -> Self {
        Self {
            rules,
            moved: vec![false; len],
        }
    }

    fn move_element(
        &mut self,
        items: &mut [GridArea],
        ix: usize,
        col: Option<usize>,
        row: Option<usize>,
        user_action: bool,
    ) {
        if items[ix].locked {
            return;
        }
        let old_col = items[ix].col;
        let old_row = items[ix].row;
        let col = col.unwrap_or(old_col);
        let row = row.unwrap_or(old_row);
        if (col, row) == (old_col, old_row) {
            return;
        }
        items[ix].col = col;
        items[ix].row = row;
        self.moved[ix] = true;

        let mut order = sorted_indices(items, self.rules.compaction);
        let moving_back = match self.rules.compaction {
            GridCompaction::Horizontal => old_col >= col,
            _ => old_row >= row,
        };
        if moving_back {
            order.reverse();
        }
        for other in collisions(items, order, ix) {
            if self.moved[other] {
                continue;
            }
            if items[other].locked {
                self.away(items, other, ix, user_action);
            } else {
                self.away(items, ix, other, user_action);
            }
        }
    }

    fn away(&mut self, items: &mut [GridArea], obstacle: usize, mover: usize, user_action: bool) {
        let horizontal = self.rules.compaction == GridCompaction::Horizontal;
        if user_action {
            let probe = Rect {
                col: if horizontal {
                    items[obstacle].col.saturating_sub(items[mover].col_span)
                } else {
                    items[mover].col
                },
                row: if horizontal {
                    items[mover].row
                } else {
                    items[obstacle].row.saturating_sub(items[mover].row_span)
                },
                ..items[mover].rect()
            };
            let blocker = (0..items.len()).find(|&other| {
                other != mover && other != obstacle && probe.overlaps(&items[other].rect())
            });
            if blocker.is_none() && !probe.overlaps(&items[obstacle].rect()) {
                let (col, row) = if horizontal {
                    (Some(probe.col), None)
                } else {
                    (None, Some(probe.row))
                };
                return self.move_element(items, mover, col, row, false);
            }
        }

        let (col, row) = if horizontal {
            (Some(items[obstacle].col_end()), None)
        } else {
            (None, Some(items[obstacle].row_end()))
        };
        self.move_element(items, mover, col, row, false);
    }
}

fn sorted_indices(items: &[GridArea], compaction: GridCompaction) -> Vec<usize> {
    let mut order = (0..items.len()).collect::<Vec<_>>();
    if compaction == GridCompaction::Horizontal {
        order.sort_by_key(|&ix| (items[ix].col, items[ix].row));
    } else {
        order.sort_by_key(|&ix| (items[ix].row, items[ix].col));
    }
    order
}

fn first_collision(items: &[GridArea], among: &[usize], rect: Rect, skip: usize) -> Option<usize> {
    among
        .iter()
        .copied()
        .find(|&other| other != skip && rect.overlaps(&items[other].rect()))
}

fn any_collision(items: &[GridArea], rect: Rect, skip: usize) -> bool {
    items
        .iter()
        .enumerate()
        .any(|(other, area)| other != skip && rect.overlaps(&area.rect()))
}

fn collisions(items: &[GridArea], order: Vec<usize>, ix: usize) -> Vec<usize> {
    let rect = items[ix].rect();
    order
        .into_iter()
        .filter(|&other| other != ix && rect.overlaps(&items[other].rect()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(id: &str, col: usize, row: usize, w: usize, h: usize) -> GridArea {
        GridArea::new(id, col, row).col_span(w).row_span(h)
    }

    fn layout(areas: Vec<GridArea>, compaction: GridCompaction) -> GridLayout {
        GridLayout {
            columns: 12,
            compaction,
            areas,
            ..GridLayout::default()
        }
    }

    fn pos(layout: &impl AsRef<[GridArea]>, id: &str) -> (usize, usize) {
        let area = layout.as_ref().iter().find(|area| area.id == id).unwrap();
        (area.col, area.row)
    }

    fn assert_no_overlaps(layout: &impl AsRef<[GridArea]>) {
        let areas = layout.as_ref();
        for (ix, area) in areas.iter().enumerate() {
            for other in &areas[ix + 1..] {
                assert!(
                    !area.rect().overlaps(&other.rect()),
                    "{} overlaps {}",
                    area.id,
                    other.id
                );
            }
        }
    }

    #[test]
    fn geometry_includes_gaps_in_tracks_and_spans() {
        let metrics = GridMetrics::new(1190.0, 12, 40.0, 10.0, 20.0);
        assert_eq!(metrics.column_width, 90.0);
        assert_eq!(metrics.left(1), 100.0);
        assert_eq!(metrics.span_width(12), 1190.0);
        assert_eq!(metrics.top(1), 60.0);
        assert_eq!(metrics.span_height(2), 100.0);
        assert_eq!(metrics.surface_height(&[area("a", 0, 2, 2, 3)]), 280.0);
        assert_eq!(metrics.column_at(140.0), 1);
        assert_eq!(metrics.column_at(160.0), 2);
        assert_eq!(metrics.columns_spanning(metrics.span_width(3) + 20.0), 3);
        assert_eq!(metrics.rows_spanning(0.0), 1);
    }

    #[test]
    fn vertical_and_horizontal_compaction_close_gaps() {
        let mut vertical = layout(
            vec![
                area("a", 0, 3, 4, 2),
                area("b", 0, 9, 4, 2),
                area("c", 4, 7, 4, 1),
            ],
            GridCompaction::Vertical,
        );
        normalize(&mut vertical);
        assert_eq!(pos(&vertical, "a"), (0, 0));
        assert_eq!(pos(&vertical, "b"), (0, 2));
        assert_eq!(pos(&vertical, "c"), (4, 0));

        let mut horizontal = layout(
            vec![area("a", 5, 0, 2, 2), area("b", 9, 0, 2, 2)],
            GridCompaction::Horizontal,
        );
        normalize(&mut horizontal);
        assert_eq!(pos(&horizontal, "a"), (0, 0));
        assert_eq!(pos(&horizontal, "b"), (2, 0));
    }

    #[test]
    fn cascade_pushes_direct_and_indirect_collisions() {
        let initial = layout(
            vec![
                area("a", 0, 0, 2, 1),
                area("b", 2, 0, 2, 1),
                area("c", 4, 0, 2, 1),
            ],
            GridCompaction::None,
        );
        let moved = move_area(&initial, "a", 2, 0).unwrap();
        assert_eq!(pos(&moved, "a"), (2, 0));
        assert!(pos(&moved, "b").1 >= 1);
        assert_eq!(pos(&moved, "c"), (4, 0));
        assert_no_overlaps(&moved);
    }

    #[test]
    fn locked_areas_are_immovable_walls() {
        let mut initial = layout(
            vec![area("wall", 4, 0, 4, 2).locked(true), area("a", 0, 0, 4, 2)],
            GridCompaction::None,
        );
        normalize(&mut initial);
        assert!(move_area(&initial, "wall", 0, 4).is_none());
        let moved = move_area(&initial, "a", 4, 0).unwrap();
        assert_eq!(pos(&moved, "wall"), (4, 0));
        assert_no_overlaps(&moved);

        let resized = resize_area(&initial, "a", 6, 3).unwrap();
        let a = resized.iter().find(|a| a.id == "a").unwrap();
        assert_eq!((a.col_span, a.row_span), (4, 3));
        assert_no_overlaps(&resized);
    }

    #[test]
    fn prevent_collision_rejects_overlapping_commands() {
        let initial = layout(
            vec![area("a", 0, 0, 4, 2), area("b", 4, 0, 4, 2)],
            GridCompaction::None,
        );
        let mut prevented = initial.clone();
        prevented.prevent_collision = true;
        assert!(move_area(&prevented, "a", 2, 0).is_none());
        assert_eq!(pos(&move_area(&prevented, "a", 0, 3).unwrap(), "a"), (0, 3));
        assert!(resize_area(&prevented, "a", 6, 2).is_none());
    }

    #[test]
    fn normalize_clamps_spans_columns_and_duplicate_ids() {
        let mut initial = layout(
            vec![
                area("a", 4, 0, 20, 0)
                    .min_spans(4, 0)
                    .max_spans(Some(8), Some(3)),
                area("a", 0, 8, 1, 1),
                area("b", 0, 0, 2, 1),
            ],
            GridCompaction::None,
        );
        normalize(&mut initial);
        assert_eq!(initial.areas.len(), 2);
        let a = &initial.areas[0];
        assert_eq!((a.col_span, a.row_span), (8, 1));
        assert!(a.col + a.col_span <= 12);
        assert_eq!(a.min_row_span, 1);
        assert_eq!(grid_rows(&[]), 0);
    }

    #[test]
    fn resize_clamps_to_min_max_and_grid_width() {
        let initial = layout(
            vec![area("a", 0, 0, 4, 2)
                .min_spans(2, 2)
                .max_spans(Some(8), Some(4))],
            GridCompaction::Vertical,
        );
        let enlarged = resize_area(&initial, "a", 20, 1).unwrap();
        let a = enlarged.iter().find(|a| a.id == "a").unwrap();
        assert_eq!((a.col_span, a.row_span), (8, 2));
        let mut enlarged_doc = initial.clone();
        enlarged_doc.areas = enlarged;
        let shrunk = resize_area(&enlarged_doc, "a", 0, 0).unwrap();
        let a = shrunk.iter().find(|a| a.id == "a").unwrap();
        assert_eq!((a.col_span, a.row_span), (2, 2));

        let wide = layout(vec![area("b", 10, 0, 1, 1)], GridCompaction::None);
        let resized = resize_area(&wide, "b", 100, 1).unwrap();
        assert_eq!(resized[0].col_span, 2);
        assert_eq!(resized[0].col, 10);
    }

    #[test]
    fn reflow_is_a_display_copy_and_clears_locks() {
        let original = vec![
            area("a", 0, 0, 6, 3),
            area("b", 6, 0, 6, 2),
            area("c", 0, 3, 12, 1).locked(true),
        ];
        let stacked = reflowed(&original, 1);
        let as_layout = GridLayout {
            areas: stacked.clone(),
            ..GridLayout::default()
        };
        assert_eq!(pos(&as_layout, "a"), (0, 0));
        assert_eq!(pos(&as_layout, "b"), (0, 3));
        assert_eq!(pos(&as_layout, "c"), (0, 5));
        assert!(stacked
            .iter()
            .all(|area| area.col_span == 1 && !area.locked));
        assert_eq!(original[0].col_span, 6);
        assert!(original[2].locked);
    }

    #[test]
    fn missing_ids_are_noops_and_moves_clamp_to_columns() {
        let initial = layout(vec![area("a", 0, 0, 4, 1)], GridCompaction::None);
        assert!(move_area(&initial, "missing", 1, 1).is_none());
        assert!(resize_area(&initial, "missing", 2, 2).is_none());
        let moved = move_area(&initial, "a", 100, 0).unwrap();
        assert_eq!(pos(&moved, "a"), (8, 0));
    }

    #[test]
    fn serde_defaults_and_roundtrip_are_stable() {
        let saved = r#"{"id":"a","col":1,"row":2,"col_span":3,"row_span":4}"#;
        let a: GridArea = serde_json::from_str(saved).unwrap();
        assert_eq!(a, area("a", 1, 2, 3, 4));
        let document: GridLayout = serde_json::from_str(r#"{"areas":[]}"#).unwrap();
        assert_eq!(document.version, 1);
        assert_eq!(document.columns, 12);
        assert_eq!(document.compaction, GridCompaction::Vertical);
        assert!(!document.prevent_collision);
        let encoded = serde_json::to_string(&document).unwrap();
        assert_eq!(
            serde_json::from_str::<GridLayout>(&encoded).unwrap(),
            document
        );
    }
}
