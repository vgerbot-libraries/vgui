//! Carousel index state, wrapping and autoplay scheduling.
//!
//! The behavior owns the current slide and its reactive interval. Arrow and
//! dot rendering, including all colors and sizes, remain in the style layer.

use vgui::{create_signal, use_interval, ReadSignal, WriteSignal};

/// Reactive navigation state for a fixed number of slides.
#[derive(Clone)]
pub struct CarouselState {
    count: usize,
    index: ReadSignal<usize>,
    set_index: WriteSignal<usize>,
}

impl CarouselState {
    /// Create index state and, for multiple slides, the autoplay interval.
    ///
    /// `auto_advance_ms == 0` pauses autoplay. Empty and single-slide
    /// carousels never schedule a timer.
    pub fn new(count: usize, auto_advance_ms: u64) -> Self {
        let (index, set_index) = create_signal(0usize);
        let (delay, _set_delay) = create_signal(auto_advance_ms);

        if count > 1 {
            let tick_read = index.clone();
            let tick_write = set_index.clone();
            use_interval(
                move |cx| {
                    let current = tick_read.get();
                    tick_write.set(cx, next_index(current, count, false));
                },
                delay,
            );
        }

        Self {
            count,
            index,
            set_index,
        }
    }

    /// Number of slides in the carousel.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Current index, normalized for empty and changed slide counts.
    pub fn current(&self) -> usize {
        if self.count == 0 {
            0
        } else {
            self.index.get() % self.count
        }
    }

    /// Select an exact slide index.
    pub fn go_to(&self, index: usize, cx: &mut gpui::App) {
        self.set_index.set(cx, index);
    }

    /// Advance forward or backward with wraparound.
    pub fn navigate(&self, backwards: bool, cx: &mut gpui::App) {
        if self.count == 0 {
            return;
        }
        let next = next_index(self.index.get(), self.count, backwards);
        self.set_index.set(cx, next);
    }
}

/// Compute the next wrapping index for a non-empty carousel.
pub fn next_index(current: usize, count: usize, backwards: bool) -> usize {
    if count == 0 {
        return 0;
    }
    let current = current % count;
    if backwards {
        (current + count - 1) % count
    } else {
        (current + 1) % count
    }
}

#[cfg(test)]
mod tests {
    use super::next_index;

    #[test]
    fn forward_and_backward_wrap() {
        assert_eq!(next_index(0, 3, false), 1);
        assert_eq!(next_index(2, 3, false), 0);
        assert_eq!(next_index(0, 3, true), 2);
        assert_eq!(next_index(2, 3, true), 1);
    }

    #[test]
    fn single_and_empty_counts_are_stable() {
        assert_eq!(next_index(0, 1, false), 0);
        assert_eq!(next_index(0, 1, true), 0);
        assert_eq!(next_index(4, 0, false), 0);
    }
}
