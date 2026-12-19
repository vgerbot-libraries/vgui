//! Virtual list support — exposes gpui's `uniform_list` primitive for
//! rendering large fixed-height lists with only visible items materialised.
//!
//! The `view!` macro emits calls to `gpui::uniform_list` directly; this
//! module provides the [`use_scroll_handle`] hook for programmatic scroll
//! control and re-exports the gpui types users need.

pub use gpui::{ScrollStrategy, UniformListScrollHandle};

/// Get-or-create a persistent [`UniformListScrollHandle`] cached in the
/// current reactive scope slot.
///
/// On the first render a new handle is created and stored; subsequent
/// re-renders return the same handle so scroll position persists. The
/// handle can be passed to `<uniform_list scroll_handle={...}>` and used
/// between renders to call `.scroll_to_item(ix, ScrollStrategy::Top)`,
/// `.scroll_to_bottom()`, `.is_scrolled_to_end()`, etc.
///
/// Must be called inside a `VguiRoot` render scope (same precondition as
/// `create_signal`).
pub fn use_scroll_handle() -> UniformListScrollHandle {
    crate::reactive::get_or_create_slot(|_cx| UniformListScrollHandle::new())
}

/// Measured, variable-height windowing state for a long list.
///
/// Unlike gpui's `uniform_list` (one fixed row height), [`VirtualListState`]
/// stores a per-item height and a prefix-sum offset table, virtualising rows
/// whose heights differ. The state is rendering-agnostic: the UI layer owns
/// the scroll offset and asks [`visible_range`](VirtualListState::visible_range)
/// which items to materialise, plus [`top_spacer`](VirtualListState::top_spacer)
/// / [`bottom_spacer`](VirtualListState::bottom_spacer) to preserve the scroll
/// track height by offsetting the windowed rows.
#[derive(Clone, Debug, PartialEq)]
pub struct VirtualListState {
    heights: Vec<f32>,
    offsets: Vec<f32>,
    total: f32,
    estimated_height: f32,
    overscan: f32,
}

impl VirtualListState {
    /// State for `count` items all assumed to be `estimated_height` px tall.
    pub fn new(count: usize, estimated_height: f32) -> Self {
        let estimated_height = estimated_height.max(1.0);
        let heights = vec![estimated_height; count];
        let mut state = Self {
            heights,
            offsets: vec![0.0; count + 1],
            total: estimated_height * count as f32,
            estimated_height,
            overscan: 0.0,
        };
        state.rebuild_offsets();
        state
    }

    /// Number of items.
    pub fn len(&self) -> usize {
        self.heights.len()
    }

    /// Whether there are no items.
    pub fn is_empty(&self) -> bool {
        self.heights.is_empty()
    }

    /// Change the number of items. New items take the estimated height;
    /// removed items drop their measurement.
    pub fn resize(&mut self, count: usize) {
        if self.heights.len() == count {
            return;
        }
        self.heights.resize(count, self.estimated_height);
        self.offsets.resize(count + 1, 0.0);
        self.rebuild_offsets();
    }

    /// Render extra pixels of content above and below the visible window.
    pub fn with_overscan(mut self, overscan: f32) -> Self {
        self.overscan = overscan.max(0.0);
        self
    }

    /// Record the measured height of item `index`.
    pub fn set_height(&mut self, index: usize, height: f32) {
        let Some(slot) = self.heights.get_mut(index) else {
            return;
        };
        let height = height.max(0.0);
        if (*slot - height).abs() < f32::EPSILON {
            return;
        }
        *slot = height;
        self.rebuild_offsets();
    }

    /// Measured height of one item.
    pub fn item_height(&self, index: usize) -> f32 {
        self.heights
            .get(index)
            .copied()
            .unwrap_or(self.estimated_height)
    }

    /// Total content height (sum of every item).
    pub fn total_height(&self) -> f32 {
        self.total
    }

    /// Offset of item `index` from the top of the content (prefix sum).
    pub fn offset(&self, index: usize) -> f32 {
        self.offsets
            .get(index.min(self.heights.len()))
            .copied()
            .unwrap_or(self.total)
    }

    /// Px of content to place above the first visible row.
    pub fn top_spacer(&self, first: usize) -> f32 {
        self.offset(first)
    }

    /// Px of content to place below the last visible row.
    pub fn bottom_spacer(&self, last_inclusive: usize) -> f32 {
        let end = (last_inclusive + 1).min(self.heights.len());
        self.total_height() - self.offset(end)
    }

    /// Half-open `[start, end)` index range visible for a viewport spanning
    /// `scroll_offset .. scroll_offset + viewport_height`, expanded by the
    /// configured overscan.
    pub fn visible_range(&self, scroll_offset: f32, viewport_height: f32) -> (usize, usize) {
        if self.heights.is_empty() || viewport_height <= 0.0 {
            return (0, 0);
        }
        let top = (scroll_offset - self.overscan).max(0.0);
        let bottom = (scroll_offset + viewport_height + self.overscan).min(self.total_height());
        let start = self.index_at(top);
        let mut end = self.index_at(bottom);
        if end < self.heights.len() && self.offset(end) < bottom {
            end += 1;
        }
        (start, end.max(start))
    }

    /// Index of the item whose vertical extent contains `y`. Out-of-range `y`
    /// clamps to the first / last item.
    pub fn index_at(&self, y: f32) -> usize {
        if self.heights.is_empty() {
            return 0;
        }
        if y <= 0.0 {
            return 0;
        }
        if y >= self.total_height() {
            return self.heights.len().saturating_sub(1);
        }
        // Prefix sums are monotonic: binary search for the first offset > y,
        // then step back to the item straddling it.
        let mut lo = 0usize;
        let mut hi = self.heights.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.offset(mid) <= y {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.saturating_sub(1)
    }

    /// Scroll offset (px) that brings item `index` to the top of the viewport.
    pub fn scroll_offset_for(&self, index: usize) -> f32 {
        self.offset(index.min(self.heights.len()))
    }

    fn rebuild_offsets(&mut self) {
        self.offsets.clear();
        self.offsets.reserve(self.heights.len() + 1);
        self.offsets.push(0.0);
        let mut sum = 0.0;
        for height in &self.heights {
            sum += *height;
            self.offsets.push(sum);
        }
        self.total = sum;
    }
}

/// Persistent scroll and measurement controller for a virtual list.
#[derive(Clone)]
pub struct VirtualListController {
    store: crate::Store<VirtualListState>,
    set_store: crate::SetStore<VirtualListState>,
    scroll_offset: crate::ReadSignal<f32>,
    set_scroll_offset: crate::WriteSignal<f32>,
}

impl VirtualListController {
    /// Must be called inside a VguiRoot render scope.
    pub fn new(count: usize, estimated_height: f32) -> Self {
        let (store, set_store) =
            crate::create_store(VirtualListState::new(count, estimated_height));
        let (scroll_offset, set_scroll_offset) = crate::create_signal(0.0_f32);
        Self {
            store,
            set_store,
            scroll_offset,
            set_scroll_offset,
        }
    }

    /// Read current geometry without cloning it.
    pub fn with_state<R>(&self, f: impl FnOnce(&VirtualListState) -> R) -> R {
        self.store.with(f)
    }

    /// Update the item count while retaining measured extents.
    pub fn resize(&self, count: usize, cx: &mut gpui::App) {
        if self.store.with(|state| state.len() != count) {
            self.set_store.update(cx, |state| state.resize(count));
        }
    }

    /// Apply measured extents beginning at `first`.
    pub fn apply_measurements(&self, first: usize, extents: &[f32], cx: &mut gpui::App) {
        let changed = self.store.with(|state| {
            extents.iter().enumerate().any(|(offset, extent)| {
                state
                    .heights
                    .get(first + offset)
                    .is_some_and(|current| (*current - extent.max(0.0)).abs() >= 0.5)
            })
        });
        if changed {
            self.set_store.update(cx, |state| {
                for (offset, extent) in extents.iter().enumerate() {
                    let index = first + offset;
                    if state
                        .heights
                        .get(index)
                        .is_some_and(|current| (*current - extent.max(0.0)).abs() >= 0.5)
                    {
                        state.set_height(index, *extent);
                    }
                }
            });
        }
    }

    /// Set the content offset.
    pub fn set_scroll_offset(&self, offset: f32, cx: &mut gpui::App) {
        if (self.scroll_offset.get_with(cx) - offset).abs() >= f32::EPSILON {
            self.set_scroll_offset.set(cx, offset);
        }
    }

    /// Current content offset.
    pub fn scroll_offset(&self) -> f32 {
        self.scroll_offset.get()
    }

    /// Clamp the offset for a viewport of `viewport` pixels.
    pub fn clamp(&self, viewport: f32, cx: &mut gpui::App) -> f32 {
        let max_offset = self
            .store
            .with(|state| (state.total_height() - viewport).max(0.0));
        let next = self.scroll_offset.get_with(cx).clamp(0.0, max_offset);
        self.set_scroll_offset(next, cx);
        next
    }

    /// Scroll an item to the top, then clamp to the content end.
    pub fn scroll_to_index(&self, index: usize, viewport: f32, cx: &mut gpui::App) {
        let target = self.store.with(|state| state.scroll_offset_for(index));
        let max_offset = self
            .store
            .with(|state| (state.total_height() - viewport).max(0.0));
        self.set_scroll_offset(target.min(max_offset).max(0.0), cx);
    }

    /// Reactive scroll accessor for renderers.
    pub fn scroll_signal(&self) -> crate::ReadSignal<f32> {
        self.scroll_offset.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_heights_window_as_expected() {
        let s = VirtualListState::new(100, 20.0);
        assert_eq!(s.total_height(), 2000.0);
        assert_eq!(s.offset(5), 100.0);
        assert_eq!(s.visible_range(0.0, 100.0), (0, 5));
        assert_eq!(s.visible_range(200.0, 100.0), (10, 15));
    }

    #[test]
    fn variable_heights_use_prefix_offsets() {
        let mut s = VirtualListState::new(4, 10.0);
        s.set_height(0, 40.0);
        s.set_height(1, 10.0);
        s.set_height(2, 100.0);
        s.set_height(3, 50.0);
        assert_eq!(s.total_height(), 200.0);
        assert_eq!(s.offset(2), 50.0);
        assert_eq!(s.index_at(45.0), 1);
        assert_eq!(s.index_at(60.0), 2);
        assert_eq!(s.visible_range(40.0, 50.0), (1, 3));
        assert_eq!(s.top_spacer(1), 40.0);
        assert_eq!(s.bottom_spacer(2), 50.0);
    }

    #[test]
    fn overscan_expands_the_window() {
        let s = VirtualListState::new(100, 20.0).with_overscan(20.0);
        // window 200..300, overscan 20 -> 180..320 -> items 9..16
        assert_eq!(s.visible_range(200.0, 100.0), (9, 16));
    }

    #[test]
    fn scroll_to_index_uses_offset() {
        let mut s = VirtualListState::new(3, 20.0);
        s.set_height(0, 100.0);
        assert_eq!(s.scroll_offset_for(1), 100.0);
    }

    #[test]
    fn resize_preserves_known_heights() {
        let mut s = VirtualListState::new(2, 20.0);
        s.set_height(0, 80.0);
        s.resize(3);
        assert_eq!(s.item_height(0), 80.0);
        assert_eq!(s.item_height(2), 20.0);
        assert_eq!(s.len(), 3);
    }

    #[test]
    fn offsets_survive_resize_and_measurements() {
        let mut state = VirtualListState::new(3, 10.0);
        state.set_height(1, 25.0);
        assert_eq!(state.offset(2), 35.0);
        assert_eq!(state.total_height(), 45.0);
        state.resize(5);
        assert_eq!(state.offset(3), 45.0);
        assert_eq!(state.total_height(), 65.0);
        state.resize(2);
        assert_eq!(state.offset(2), 35.0);
        assert_eq!(state.total_height(), 35.0);
    }

    #[test]
    fn zero_estimated_height_is_at_least_one() {
        let state = VirtualListState::new(2, 0.0);
        assert_eq!(state.item_height(0), 1.0);
        assert_eq!(state.total_height(), 2.0);
    }
}
