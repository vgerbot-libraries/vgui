//! Dock panel trees, split geometry, active tabs and resize behavior.
//!
//! Panel bodies and all tab/divider surfaces are supplied by the style layer.
//! This module keeps the serializable tree shape, ratio bounds, structural
//! hit-test geometry and reactive interaction state.

use std::rc::Rc;

use gpui::{AnyElement, App, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Window};
use vgui::{create_signal, ReadSignal, WriteSignal};

/// Minimum fraction retained for either side of a split.
pub const MIN_RATIO: f32 = 0.1;
/// Width of the split hit region in pixels.
pub const HANDLE: f32 = 6.0;
/// Height of the tab strip in pixels.
pub const TAB_H: f32 = 30.0;

/// A body factory for one dock panel.
pub type PanelBody = Rc<dyn Fn() -> AnyElement>;

/// One tabbed panel: a title and a factory producing its contents.
pub struct PanelView {
    /// Tab title.
    pub title: String,
    /// Builds the panel body each render.
    pub body: PanelBody,
}

impl PanelView {
    /// Create a named panel whose contents are produced by `body`.
    pub fn new(title: impl Into<String>, body: PanelBody) -> Rc<Self> {
        Rc::new(Self {
            title: title.into(),
            body,
        })
    }
}

/// A node in the dock layout: a tabbed leaf or a split of two children.
#[derive(Clone)]
pub enum DockNode {
    /// A tabbed panel stack; `active` is the initially selected index.
    Leaf {
        panels: Vec<Rc<PanelView>>,
        active: usize,
    },
    /// A split of `a` then `b`.
    Split {
        /// true = left/right, false = top/bottom.
        horizontal: bool,
        /// Fraction (0..1) of the extent given to `a`.
        ratio: f32,
        a: Rc<DockNode>,
        b: Rc<DockNode>,
    },
}

impl DockNode {
    /// A leaf showing the first of `panels`.
    pub fn leaf(panels: Vec<Rc<PanelView>>) -> Rc<Self> {
        Rc::new(DockNode::Leaf { panels, active: 0 })
    }

    /// A left/right split, `ratio` going to `left`.
    pub fn split_horizontal(left: Rc<DockNode>, right: Rc<DockNode>, ratio: f32) -> Rc<Self> {
        Rc::new(DockNode::Split {
            horizontal: true,
            ratio: clamp_ratio(ratio),
            a: left,
            b: right,
        })
    }

    /// A top/bottom split, `ratio` going to `top`.
    pub fn split_vertical(top: Rc<DockNode>, bottom: Rc<DockNode>, ratio: f32) -> Rc<Self> {
        Rc::new(DockNode::Split {
            horizontal: false,
            ratio: clamp_ratio(ratio),
            a: top,
            b: bottom,
        })
    }
}

/// A dock layout plus the fixed region it fills.
pub struct DockArea {
    root: Rc<DockNode>,
    width: f32,
    height: f32,
}

/// Owned geometry and tree of a [`DockArea`].
pub struct DockAreaParts {
    pub root: Rc<DockNode>,
    pub width: f32,
    pub height: f32,
}

/// Build the dock area descriptor.
pub fn dock_area(root: Rc<DockNode>, width: f32, height: f32) -> DockArea {
    DockArea {
        root,
        width,
        height,
    }
}

impl DockArea {
    /// Consume the descriptor into its root and region dimensions.
    pub fn into_parts(self) -> DockAreaParts {
        DockAreaParts {
            root: self.root,
            width: self.width,
            height: self.height,
        }
    }
}

/// Geometry of a split along its main axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitGeometry {
    pub first: f32,
    pub handle_at: f32,
    pub second_origin: f32,
    pub second: f32,
}

/// Calculate pane and divider positions for a split.
pub fn split_geometry(origin: f32, extent: f32, ratio: f32) -> SplitGeometry {
    let first = extent * ratio;
    let handle_at = origin + first;
    let second_origin = handle_at + HANDLE;
    let second = (extent - first - HANDLE).max(0.);
    SplitGeometry {
        first,
        handle_at,
        second_origin,
        second,
    }
}

/// Clamp a dragged ratio into the allowed range.
pub fn clamp_ratio(ratio: f32) -> f32 {
    ratio.clamp(MIN_RATIO, 1.0 - MIN_RATIO)
}

/// Clamp an initial active tab to the available panels.
pub fn clamp_active(active: usize, panel_count: usize) -> usize {
    active.min(panel_count.saturating_sub(1))
}

/// Reactive active-tab state for one leaf.
#[derive(Clone)]
pub struct DockTabs {
    active: ReadSignal<usize>,
    set_active: WriteSignal<usize>,
}

impl DockTabs {
    /// Create tab state, clamping the initial index to the panel count.
    pub fn new(initial_active: usize, panel_count: usize) -> Self {
        let (active, set_active) = create_signal(clamp_active(initial_active, panel_count));
        Self { active, set_active }
    }

    /// Current active index.
    pub fn active(&self) -> usize {
        self.active.get()
    }

    /// Select a tab.
    pub fn select(&self, index: usize, cx: &mut App) {
        self.set_active.set(cx, index);
    }
}

/// Pointer state and ratio for one split.
#[derive(Clone)]
pub struct DockSplit {
    ratio: ReadSignal<f32>,
    set_ratio: WriteSignal<f32>,
    anchor: ReadSignal<Option<f32>>,
    set_anchor: WriteSignal<Option<f32>>,
}

impl DockSplit {
    /// Create ratio state seeded from the tree node.
    pub fn new(ratio: f32) -> Self {
        let (ratio, set_ratio) = create_signal(clamp_ratio(ratio));
        let (anchor, set_anchor) = create_signal(None);
        Self {
            ratio,
            set_ratio,
            anchor,
            set_anchor,
        }
    }

    /// Current ratio.
    pub fn ratio(&self) -> f32 {
        self.ratio.get()
    }

    /// Handle pointer-down on the divider hit region.
    pub fn mouse_down(
        &self,
        event: &MouseDownEvent,
        horizontal: bool,
        geometry: SplitGeometry,
        cx: &mut App,
    ) {
        let position = pointer_position(event.position, horizontal);
        self.mouse_down_at(position, geometry, cx);
    }

    /// Start dragging from a pointer position local to the dock root.
    pub fn mouse_down_at(&self, position: f32, geometry: SplitGeometry, cx: &mut App) {
        if (position - geometry.handle_at).abs() <= HANDLE {
            self.set_anchor.set(cx, Some(position));
        }
    }

    /// Handle pointer movement while a divider is captured.
    pub fn mouse_move(&self, event: &MouseMoveEvent, horizontal: bool, extent: f32, cx: &mut App) {
        if event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let position = pointer_position(event.position, horizontal);
        self.mouse_move_at(position, extent, cx);
    }

    /// Apply a pointer position already local to the split root.
    pub fn mouse_move_at(&self, position: f32, extent: f32, cx: &mut App) {
        let Some(last) = self.anchor.get() else {
            return;
        };
        let current_extent = extent.max(1.);
        let next = clamp_ratio(self.ratio.get() + (position - last) / current_extent);
        self.set_ratio.set(cx, next);
        self.set_anchor.set(cx, Some(position));
    }

    /// Finish dragging on pointer-up.
    pub fn mouse_up(&self, _event: &MouseUpEvent, _window: &mut Window, cx: &mut App) {
        self.set_anchor.set(cx, None);
    }
}

fn pointer_position(point: gpui::Point<gpui::Pixels>, horizontal: bool) -> f32 {
    if horizontal {
        f32::from(point.x)
    } else {
        f32::from(point.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_geometry_divides_extent() {
        let geometry = split_geometry(0., 100., 0.25);
        assert_eq!(geometry.first, 25.);
        assert_eq!(geometry.handle_at, 25.);
        assert_eq!(geometry.second_origin, 31.);
        assert_eq!(geometry.second, 69.);
    }

    #[test]
    fn split_geometry_respects_offset_origin() {
        let geometry = split_geometry(80., 200., 0.5);
        assert_eq!(geometry.handle_at, 180.);
        assert_eq!(geometry.second_origin, 186.);
    }

    #[test]
    fn ratio_never_collapses_a_pane() {
        assert_eq!(clamp_ratio(0.0), MIN_RATIO);
        assert_eq!(clamp_ratio(1.0), 1.0 - MIN_RATIO);
        assert_eq!(clamp_ratio(0.5), 0.5);
    }

    #[test]
    fn node_builders_clamp_ratio() {
        let leaf = DockNode::leaf(vec![]);
        let split = DockNode::split_horizontal(leaf.clone(), leaf.clone(), 9.0);
        match split.as_ref() {
            DockNode::Split { ratio, .. } => assert_eq!(*ratio, 1.0 - MIN_RATIO),
            _ => panic!("expected split"),
        }
    }

    #[test]
    fn active_tab_is_clamped_to_panel_count() {
        assert_eq!(clamp_active(9, 3), 2);
        assert_eq!(clamp_active(2, 0), 0);
    }
}
