//! Logical layout direction and physical-edge resolution.
//!
//! GPUI has no engine-level RTL mirroring. Logical APIs therefore resolve to
//! physical edges when styles are built. The global direction is the fallback
//! for macro-generated styles; [`DirectionProvider`] / [`provide_direction`]
//! supply a subtree override for component construction and explicit callers.
//!
//! Only logical APIs are mirrored. Physical `left`/`right` styles, including
//! raw `css!`/`tw!` physical utilities, keep their meaning.

use std::cell::Cell;

use gpui::{px, App, DefiniteLength, FlexDirection, Length, StyleRefinement, TextAlign};

use crate::context::{provide_context, use_context, Context, ProviderGuard};
use crate::reactive::{create_signal, on_cleanup, WriteSignal};

/// Horizontal reading and layout direction.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum Direction {
    /// Left-to-right; logical start is the physical left edge.
    #[default]
    Ltr,
    /// Right-to-left; logical start is the physical right edge.
    Rtl,
}

impl Direction {
    /// Whether logical start is the right edge.
    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Rtl)
    }

    /// Whether logical start is the left edge.
    pub const fn is_ltr(self) -> bool {
        matches!(self, Self::Ltr)
    }

    /// Resolve a BCP 47-ish locale (`ar-EG`, `he_IL.UTF-8`) to its direction.
    pub fn from_locale(locale: &str) -> Self {
        const RTL_LANGUAGES: &[&str] = &[
            "ar", "ckb", "dv", "fa", "he", "iw", "ks", "ps", "sd", "ug", "ur", "yi",
        ];
        let language = locale
            .split(['-', '_', '.', '@'])
            .next()
            .unwrap_or_default();
        if RTL_LANGUAGES
            .iter()
            .any(|rtl| language.eq_ignore_ascii_case(rtl))
        {
            Self::Rtl
        } else {
            Self::Ltr
        }
    }

    /// Physical side of a logical horizontal edge.
    pub const fn physical_edge(self, edge: LogicalEdge) -> PhysicalEdge {
        match (self, edge) {
            (Self::Ltr, LogicalEdge::Start) | (Self::Rtl, LogicalEdge::End) => PhysicalEdge::Left,
            (Self::Ltr, LogicalEdge::End) | (Self::Rtl, LogicalEdge::Start) => PhysicalEdge::Right,
        }
    }

    /// Reverse a horizontal flex row so its first child is at logical start.
    pub const fn row_direction(self) -> FlexDirection {
        match self {
            Self::Ltr => FlexDirection::Row,
            Self::Rtl => FlexDirection::RowReverse,
        }
    }

    /// Physical text alignment for a logical horizontal alignment.
    pub const fn text_align(self, align: LogicalTextAlign) -> TextAlign {
        match (self, align) {
            (_, LogicalTextAlign::Center) => TextAlign::Center,
            (_, LogicalTextAlign::Start) => match self {
                Self::Ltr => TextAlign::Left,
                Self::Rtl => TextAlign::Right,
            },
            (_, LogicalTextAlign::End) => match self {
                Self::Ltr => TextAlign::Right,
                Self::Rtl => TextAlign::Left,
            },
        }
    }
}

/// A logical horizontal edge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LogicalEdge {
    /// The reading start edge (left in LTR, right in RTL).
    Start,
    /// The reading end edge (right in LTR, left in RTL).
    End,
}

/// A physical horizontal edge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PhysicalEdge {
    Left,
    Right,
}

/// A logical horizontal text alignment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LogicalTextAlign {
    Start,
    Center,
    End,
}

/// Context marker for generic `<Provider>` values of [`Direction`].
pub type DirectionContext = Context<Direction>;

/// Context key for the generic `<Provider>` builtin.
pub static DIRECTION_CONTEXT: DirectionContext = DirectionContext::new();

thread_local! {
    static GLOBAL_DIRECTION: Cell<Direction> = const { Cell::new(Direction::Ltr) };
    static DIRECTION_REVISION: Cell<u64> = const { Cell::new(0) };
    static NEXT_SUBSCRIPTION_ID: Cell<u64> = const { Cell::new(1) };
    static SUBSCRIPTIONS: std::cell::RefCell<Vec<(u64, WriteSignal<u64>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The direction used by macro-generated logical styles outside a provider.
pub fn global_direction() -> Direction {
    GLOBAL_DIRECTION.with(Cell::get)
}

/// Set the fallback direction, notifying direction and i18n subscribers and
/// asking GPUI to redraw windows.
///
/// Returns `true` when the direction changed. Locale integration can therefore
/// emit exactly one i18n notification for a combined locale/direction change.
pub fn set_direction(cx: &mut App, direction: Direction) -> bool {
    let changed = GLOBAL_DIRECTION.with(|current| {
        if current.get() == direction {
            false
        } else {
            current.set(direction);
            true
        }
    });
    if !changed {
        return false;
    }

    let revision = DIRECTION_REVISION.with(|current| {
        let next = current.get().wrapping_add(1);
        current.set(next);
        next
    });
    let subscribers = SUBSCRIPTIONS.with(|subscriptions| {
        subscriptions
            .borrow()
            .iter()
            .map(|(_, writer)| writer.clone())
            .collect::<Vec<_>>()
    });
    for writer in subscribers {
        writer.set(cx, revision);
    }
    crate::i18n::notify_i18n(cx);
    cx.refresh_windows();
    true
}

/// Set the fallback direction without an `App` (for example before a window is
/// created). Existing render scopes are not notified; subsequent renders and
/// macro style closures observe the new value.
pub fn set_global_direction(direction: Direction) {
    let changed = GLOBAL_DIRECTION.with(|current| {
        if current.get() == direction {
            false
        } else {
            current.set(direction);
            true
        }
    });
    if changed {
        DIRECTION_REVISION.with(|revision| revision.set(revision.get().wrapping_add(1)));
    }
}

/// Read the nearest provided direction, falling back to [`global_direction`].
///
/// This function does not subscribe. Use [`use_direction`] in a render scope
/// when changing the global direction must rebuild component structure.
pub fn direction() -> Direction {
    use_context(&DIRECTION_CONTEXT).unwrap_or_else(global_direction)
}

/// The current row direction from the nearest provider or global setting.
pub fn row_direction() -> FlexDirection {
    direction().row_direction()
}

/// Subscribe the current render scope to global direction changes and return
/// the effective (provided or global) direction.
///
/// The returned revision signal is registered in the same scope as `use_i18n`.
/// Provider values are read on each render and take precedence over the global
/// value.
pub fn use_direction() -> Direction {
    if !crate::reactive::__try_current() {
        return direction();
    }
    let revision = DIRECTION_REVISION.with(Cell::get);
    let (reader, writer) = create_signal(revision);
    let id = NEXT_SUBSCRIPTION_ID.with(|next| {
        let id = next.get();
        next.set(id.wrapping_add(1));
        id
    });
    SUBSCRIPTIONS.with(|subscriptions| {
        subscriptions.borrow_mut().push((id, writer));
    });
    on_cleanup(move || {
        SUBSCRIPTIONS.with(|subscriptions| {
            subscriptions
                .borrow_mut()
                .retain(|(subscription_id, _)| *subscription_id != id);
        });
    });
    let _ = reader.get();
    direction()
}

/// Provide a direction to code run while the returned guard is alive.
pub fn provide_direction(direction: Direction) -> ProviderGuard {
    provide_context(&DIRECTION_CONTEXT, direction)
}

/// Run `f` with a scoped direction override.
pub fn with_direction<R>(direction: Direction, f: impl FnOnce() -> R) -> R {
    let _guard = provide_direction(direction);
    f()
}

/// A GPUI element wrapper that provides [`Direction`] to descendants while
/// constructing its child.
///
/// The provider guard lives only through child construction, matching vgui's
/// immediate-mode context model.
pub struct DirectionProvider {
    direction: Direction,
}

impl DirectionProvider {
    pub const fn new(direction: Direction) -> Self {
        Self { direction }
    }

    pub const fn ltr() -> Self {
        Self::new(Direction::Ltr)
    }

    pub const fn rtl() -> Self {
        Self::new(Direction::Rtl)
    }

    /// Construct `child` with this provider's direction active.
    pub fn child<E>(self, child: impl FnOnce() -> E) -> E {
        let _guard = provide_direction(self.direction);
        child()
    }
}

/// Resolve a logical edge against the current provided/global direction.
pub fn resolve_edge(edge: LogicalEdge) -> PhysicalEdge {
    direction().physical_edge(edge)
}

/// Write definite padding to the logical start or end edge.
pub fn set_logical_padding(style: &mut StyleRefinement, edge: LogicalEdge, value: DefiniteLength) {
    match resolve_edge(edge) {
        PhysicalEdge::Left => style.padding.left = Some(value),
        PhysicalEdge::Right => style.padding.right = Some(value),
    }
}

/// Write margin to the logical start or end edge.
pub fn set_logical_margin(style: &mut StyleRefinement, edge: LogicalEdge, value: Length) {
    match resolve_edge(edge) {
        PhysicalEdge::Left => style.margin.left = Some(value),
        PhysicalEdge::Right => style.margin.right = Some(value),
    }
}

/// Resolve padding for macro-generated code against the active provider or
/// global fallback.
#[doc(hidden)]
pub fn __set_logical_padding(
    style: &mut StyleRefinement,
    edge: LogicalEdge,
    value: DefiniteLength,
) {
    set_logical_padding(style, edge, value);
}

/// Resolve margin for macro-generated code against the active provider or
/// global fallback.
#[doc(hidden)]
pub fn __set_logical_margin(style: &mut StyleRefinement, edge: LogicalEdge, value: Length) {
    set_logical_margin(style, edge, value);
}

/// Apply a tree row's depth indentation to its logical start padding.
pub fn set_tree_indent(style: &mut StyleRefinement, depth: usize, indent: f32) {
    set_logical_padding(style, LogicalEdge::Start, px(depth as f32 * indent).into());
}

/// Resolve text alignment for CSS `text-align: start | end`.
#[doc(hidden)]
pub fn __resolve_logical_text_align(value: &str) -> TextAlign {
    let align = match value {
        "start" => LogicalTextAlign::Start,
        "end" => LogicalTextAlign::End,
        _ => panic!("unsupported logical text alignment: {value}"),
    };
    direction().text_align(align)
}

/// Runtime Tailwind adapter for `ps`.
#[doc(hidden)]
pub fn __tw_padding_start(
    style: &mut StyleRefinement,
    direction: Direction,
    value: DefiniteLength,
) {
    set_logical_padding_for(style, direction, LogicalEdge::Start, value);
}

/// Runtime Tailwind adapter for `pe`.
#[doc(hidden)]
pub fn __tw_padding_end(style: &mut StyleRefinement, direction: Direction, value: DefiniteLength) {
    set_logical_padding_for(style, direction, LogicalEdge::End, value);
}

/// Runtime Tailwind adapter for `ms`.
#[doc(hidden)]
pub fn __tw_margin_start(style: &mut StyleRefinement, direction: Direction, value: Length) {
    set_logical_margin_for(style, direction, LogicalEdge::Start, value);
}

/// Runtime Tailwind adapter for `me`.
#[doc(hidden)]
pub fn __tw_margin_end(style: &mut StyleRefinement, direction: Direction, value: Length) {
    set_logical_margin_for(style, direction, LogicalEdge::End, value);
}

/// A direction-aware extension for GPUI elements and component style builders.
pub trait LogicalDirectionExt: gpui::Styled + Sized {
    /// Set padding on the logical start edge for an explicit direction.
    fn ps_dir(mut self, direction: Direction, value: impl Into<DefiniteLength>) -> Self {
        set_logical_padding_for(
            &mut self.style(),
            direction,
            LogicalEdge::Start,
            value.into(),
        );
        self
    }

    /// Set padding on the logical end edge for an explicit direction.
    fn pe_dir(mut self, direction: Direction, value: impl Into<DefiniteLength>) -> Self {
        set_logical_padding_for(&mut self.style(), direction, LogicalEdge::End, value.into());
        self
    }

    /// Set margin on the logical start edge for an explicit direction.
    fn ms_dir(mut self, direction: Direction, value: impl Into<Length>) -> Self {
        set_logical_margin_for(
            &mut self.style(),
            direction,
            LogicalEdge::Start,
            value.into(),
        );
        self
    }

    /// Set margin on the logical end edge for an explicit direction.
    fn me_dir(mut self, direction: Direction, value: impl Into<Length>) -> Self {
        set_logical_margin_for(&mut self.style(), direction, LogicalEdge::End, value.into());
        self
    }

    /// Set text alignment to the logical start edge for an explicit direction.
    fn text_start_dir(mut self, direction: Direction) -> Self {
        self.style().text.text_align = Some(direction.text_align(LogicalTextAlign::Start));
        self
    }

    /// Set text alignment to the logical end edge for an explicit direction.
    fn text_end_dir(mut self, direction: Direction) -> Self {
        self.style().text.text_align = Some(direction.text_align(LogicalTextAlign::End));
        self
    }

    /// Set the row direction for an explicit direction.
    fn row_dir(mut self, direction: Direction) -> Self {
        self.style().flex_direction = Some(direction.row_direction());
        self
    }

    /// Set padding on the current logical start edge.
    fn ps(self, value: impl Into<DefiniteLength>) -> Self {
        self.ps_dir(direction(), value)
    }

    /// Set padding on the current logical end edge.
    fn pe(self, value: impl Into<DefiniteLength>) -> Self {
        self.pe_dir(direction(), value)
    }

    /// Set margin on the current logical start edge.
    fn ms(self, value: impl Into<Length>) -> Self {
        self.ms_dir(direction(), value)
    }

    /// Set margin on the current logical end edge.
    fn me(self, value: impl Into<Length>) -> Self {
        self.me_dir(direction(), value)
    }

    /// Reverse a horizontal row in RTL so its first child is at logical start.
    fn flex_row_dir(self) -> Self {
        self.row_dir(direction())
    }

    /// Align text to the current logical start edge.
    fn text_start(self) -> Self {
        self.text_start_dir(direction())
    }

    /// Align text to the current logical end edge.
    fn text_end(self) -> Self {
        self.text_end_dir(direction())
    }
}

impl<E: gpui::Styled> LogicalDirectionExt for E {}

fn set_logical_padding_for(
    style: &mut StyleRefinement,
    direction: Direction,
    edge: LogicalEdge,
    value: DefiniteLength,
) {
    match direction.physical_edge(edge) {
        PhysicalEdge::Left => style.padding.left = Some(value),
        PhysicalEdge::Right => style.padding.right = Some(value),
    }
}

fn set_logical_margin_for(
    style: &mut StyleRefinement,
    direction: Direction,
    edge: LogicalEdge,
    value: Length,
) {
    match direction.physical_edge(edge) {
        PhysicalEdge::Left => style.margin.left = Some(value),
        PhysicalEdge::Right => style.margin.right = Some(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Styled;

    #[test]
    fn locale_direction_detection_covers_rtl_languages_and_variants() {
        for locale in ["ar", "ar-EG", "he_IL.UTF-8", "fa-IR", "ur"] {
            assert_eq!(Direction::from_locale(locale), Direction::Rtl, "{locale}");
        }
        for locale in ["en", "zh-CN", "fr-FR", "ja_JP"] {
            assert_eq!(Direction::from_locale(locale), Direction::Ltr, "{locale}");
        }
    }

    #[test]
    fn logical_edges_and_flex_rows_mirror() {
        assert_eq!(
            Direction::Ltr.physical_edge(LogicalEdge::Start),
            PhysicalEdge::Left
        );
        assert_eq!(
            Direction::Ltr.physical_edge(LogicalEdge::End),
            PhysicalEdge::Right
        );
        assert_eq!(
            Direction::Rtl.physical_edge(LogicalEdge::Start),
            PhysicalEdge::Right
        );
        assert_eq!(
            Direction::Rtl.physical_edge(LogicalEdge::End),
            PhysicalEdge::Left
        );
        assert_eq!(Direction::Ltr.row_direction(), FlexDirection::Row);
        assert_eq!(Direction::Rtl.row_direction(), FlexDirection::RowReverse);
    }

    #[test]
    fn logical_text_alignment_mirrors() {
        assert_eq!(
            Direction::Ltr.text_align(LogicalTextAlign::Start),
            TextAlign::Left
        );
        assert_eq!(
            Direction::Rtl.text_align(LogicalTextAlign::Start),
            TextAlign::Right
        );
        assert_eq!(
            Direction::Ltr.text_align(LogicalTextAlign::End),
            TextAlign::Right
        );
        assert_eq!(
            Direction::Rtl.text_align(LogicalTextAlign::End),
            TextAlign::Left
        );
        assert_eq!(
            Direction::Rtl.text_align(LogicalTextAlign::Center),
            TextAlign::Center
        );
    }

    #[test]
    fn scoped_direction_shadows_global_and_restores() {
        let previous = global_direction();
        assert_eq!(direction(), previous);
        with_direction(Direction::Rtl, || {
            assert_eq!(direction(), Direction::Rtl);
            assert_eq!(resolve_edge(LogicalEdge::Start), PhysicalEdge::Right);
        });
        assert_eq!(direction(), previous);
    }

    #[test]
    fn logical_style_helpers_write_only_the_resolved_physical_edge() {
        let mut style = StyleRefinement::default();
        set_logical_padding_for(
            &mut style,
            Direction::Rtl,
            LogicalEdge::Start,
            gpui::px(12.).into(),
        );
        assert_eq!(style.padding.right, Some(gpui::px(12.).into()));
        assert_eq!(style.padding.left, None);

        set_logical_margin_for(
            &mut style,
            Direction::Ltr,
            LogicalEdge::End,
            gpui::px(8.).into(),
        );
        assert_eq!(style.margin.right, Some(gpui::px(8.).into()));
        assert_eq!(style.margin.left, None);
    }

    #[test]
    fn logical_css_and_tailwind_edges_resolve_at_apply_time() {
        fn assert_edges(direction: Direction, padding_left: f32, padding_right: f32) {
            with_direction(direction, || {
                let style = crate::css! {
                    padding-left: 11px;
                    padding-right: 13px;
                    padding-inline-start: 3px;
                    margin-left: 7px;
                    margin-right: 9px;
                    margin-inline-end: auto;
                }
                .refine(StyleRefinement::default());
                assert_eq!(style.padding.left, Some(px(padding_left).into()));
                assert_eq!(style.padding.right, Some(px(padding_right).into()));
                match direction {
                    Direction::Ltr => {
                        assert_eq!(style.margin.left, Some(px(7.).into()));
                        assert_eq!(style.margin.right, Some(Length::Auto));
                    }
                    Direction::Rtl => {
                        assert_eq!(style.margin.left, Some(Length::Auto));
                        assert_eq!(style.margin.right, Some(px(9.).into()));
                    }
                }

                let tw = crate::tw!("ps-3 pe-4 ms-2 me-6").refine(StyleRefinement::default());
                let (start, end) = match direction {
                    Direction::Ltr => (tw.padding.left, tw.padding.right),
                    Direction::Rtl => (tw.padding.right, tw.padding.left),
                };
                assert_eq!(start, Some(px(12.).into()));
                assert_eq!(end, Some(px(16.).into()));
                let (start, end) = match direction {
                    Direction::Ltr => (tw.margin.left, tw.margin.right),
                    Direction::Rtl => (tw.margin.right, tw.margin.left),
                };
                assert_eq!(start, Some(px(8.).into()));
                assert_eq!(end, Some(px(24.).into()));

                let dynamic = crate::tw_dynamic::tw_dynamic("ps-3 pe-4 ms-2 me-6")
                    .refine(StyleRefinement::default());
                assert_eq!(dynamic.padding, tw.padding);
                assert_eq!(dynamic.margin, tw.margin);
            });
        }

        assert_edges(Direction::Ltr, 3., 13.);
        assert_edges(Direction::Rtl, 11., 3.);
    }

    #[test]
    fn logical_css_var_edges_resolve_too() {
        with_direction(Direction::Rtl, || {
            let style = crate::css! {
                --inline-space: 7px;
                padding-inline-end: var(--inline-space);
                margin-inline-start: var(--inline-space);
            }
            .refine(StyleRefinement::default());
            assert_eq!(style.padding.left, Some(px(7.).into()));
            assert_eq!(style.margin.right, Some(px(7.).into()));
        });
    }

    #[test]
    fn logical_text_and_row_apis_follow_the_provider() {
        with_direction(Direction::Rtl, || {
            let css = crate::css! { text-align: start; }.refine(StyleRefinement::default());
            assert_eq!(css.text.text_align, Some(TextAlign::Right));

            let tw = crate::tw!("text-start text-end").refine(StyleRefinement::default());
            assert_eq!(tw.text.text_align, Some(TextAlign::Left));
            let dynamic =
                crate::tw_dynamic::tw_dynamic("text-start").refine(StyleRefinement::default());
            assert_eq!(dynamic.text.text_align, Some(TextAlign::Right));

            let row = gpui::div().flex_row_dir().style().flex_direction;
            assert_eq!(row, Some(FlexDirection::RowReverse));
            let text = gpui::div().text_start().style().text.text_align;
            assert_eq!(text, Some(TextAlign::Right));
        });
    }
}
