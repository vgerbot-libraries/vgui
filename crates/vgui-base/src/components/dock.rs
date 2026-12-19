//! Serializable dock workspaces, panel registries and interaction commands.
//!
//! Panel ids identify an instance, while [`PanelState::name`] identifies the
//! factory that reconstructs it. The layout is data; transient drag, focus and
//! zoom state lives in a single controller store.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{AnyElement, App, Window};
use serde::{Deserialize, Serialize};
use vgui::{create_store, NodeRef, SetStore, Store};

/// Minimum fraction retained for either side of a split.
pub const MIN_RATIO: f32 = 0.1;
/// Width of the split hit region in pixels.
pub const HANDLE: f32 = 6.0;
/// Height of the tab strip in pixels.
pub const TAB_H: f32 = 30.0;
/// Default edge size in pixels.
pub const DEFAULT_EDGE_SIZE: f32 = 280.0;

/// A body factory for one dock panel.
pub type PanelBody = Rc<dyn Fn() -> AnyElement>;

/// Immutable factory product for a panel instance.
pub struct PanelView {
    /// Tab title.
    pub title: String,
    /// Builds the panel body each render.
    pub body: PanelBody,
    /// Whether the close button is available.
    pub closable: bool,
}

impl PanelView {
    /// Create a closable panel whose contents are produced by `body`.
    pub fn new(title: impl Into<String>, body: PanelBody) -> Rc<Self> {
        Rc::new(Self {
            title: title.into(),
            body,
            closable: true,
        })
    }

    /// Set whether the user can close this panel.
    pub fn closable(self: Rc<Self>, closable: bool) -> Rc<Self> {
        Rc::new(Self {
            title: self.title.clone(),
            body: self.body.clone(),
            closable,
        })
    }
}

/// Persisted identity and type of one panel instance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PanelState {
    /// Stable instance id.
    pub id: String,
    /// Registry type key.
    pub name: String,
    /// Panel-owned persisted data.
    #[serde(default)]
    pub info: serde_json::Value,
}

impl PanelState {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            info: serde_json::Value::Null,
        }
    }

    pub fn with_info(mut self, info: serde_json::Value) -> Self {
        self.info = info;
        self
    }
}

/// Horizontal or vertical split direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockDirection {
    #[default]
    Horizontal,
    Vertical,
}

/// Center or one of the three edge docks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DockRegion {
    #[default]
    Center,
    Left,
    Right,
    Bottom,
}

impl DockRegion {
    pub const fn is_edge(self) -> bool {
        !matches!(self, Self::Center)
    }
}

/// Placement relative to a leaf during a panel drop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DockDropPosition {
    #[default]
    Center,
    Left,
    Right,
    Top,
    Bottom,
}

impl DockDropPosition {
    pub const fn direction(self) -> Option<DockDirection> {
        match self {
            Self::Left | Self::Right => Some(DockDirection::Horizontal),
            Self::Top | Self::Bottom => Some(DockDirection::Vertical),
            Self::Center => None,
        }
    }

    pub const fn is_first(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }
}

/// A tabbed leaf or a binary split.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DockNode {
    Leaf {
        id: String,
        #[serde(default)]
        panels: Vec<PanelState>,
        #[serde(default)]
        active: usize,
    },
    Split {
        id: String,
        #[serde(default)]
        direction: DockDirection,
        #[serde(default = "default_ratio")]
        ratio: f32,
        first: Box<DockNode>,
        second: Box<DockNode>,
    },
}

fn default_ratio() -> f32 {
    0.5
}

impl DockNode {
    pub fn leaf(id: impl Into<String>, panels: Vec<PanelState>) -> Self {
        Self::Leaf {
            id: id.into(),
            panels,
            active: 0,
        }
    }

    pub fn split(
        id: impl Into<String>,
        direction: DockDirection,
        ratio: f32,
        first: DockNode,
        second: DockNode,
    ) -> Self {
        Self::Split {
            id: id.into(),
            direction,
            ratio: sanitize_ratio(ratio),
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    pub fn horizontal(
        id: impl Into<String>,
        first: DockNode,
        second: DockNode,
        ratio: f32,
    ) -> Self {
        Self::split(id, DockDirection::Horizontal, ratio, first, second)
    }

    pub fn vertical(id: impl Into<String>, first: DockNode, second: DockNode, ratio: f32) -> Self {
        Self::split(id, DockDirection::Vertical, ratio, first, second)
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Leaf { id, .. } | Self::Split { id, .. } => id,
        }
    }

    pub fn leaf_id(&self) -> Option<&str> {
        match self {
            Self::Leaf { id, .. } => Some(id),
            Self::Split { .. } => None,
        }
    }
}

/// One collapsible edge region.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdgeDock {
    #[serde(default)]
    pub open: bool,
    #[serde(default = "default_edge_size")]
    pub size: f32,
    #[serde(default)]
    pub root: Option<Box<DockNode>>,
}

fn default_edge_size() -> f32 {
    DEFAULT_EDGE_SIZE
}

impl Default for EdgeDock {
    fn default() -> Self {
        Self {
            open: false,
            size: DEFAULT_EDGE_SIZE,
            root: None,
        }
    }
}

impl EdgeDock {
    pub fn closed() -> Self {
        Self::default()
    }

    pub fn open(root: DockNode) -> Self {
        Self {
            open: true,
            root: Some(Box::new(root)),
            ..Self::default()
        }
    }
}

/// Versioned persisted layout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DockLayout {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub center: Option<Box<DockNode>>,
    #[serde(default)]
    pub left: EdgeDock,
    #[serde(default)]
    pub right: EdgeDock,
    #[serde(default)]
    pub bottom: EdgeDock,
}

fn default_version() -> u32 {
    1
}

impl Default for DockLayout {
    fn default() -> Self {
        Self {
            version: 1,
            center: None,
            left: EdgeDock::default(),
            right: EdgeDock::default(),
            bottom: EdgeDock::default(),
        }
    }
}

impl DockLayout {
    pub fn new(center: DockNode) -> Self {
        Self {
            center: Some(Box::new(center)),
            ..Self::default()
        }
    }

    pub fn with_left(mut self, edge: EdgeDock) -> Self {
        self.left = edge;
        self
    }

    pub fn with_right(mut self, edge: EdgeDock) -> Self {
        self.right = edge;
        self
    }

    pub fn with_bottom(mut self, edge: EdgeDock) -> Self {
        self.bottom = edge;
        self
    }

    /// Parse and normalize a persisted layout.
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        let mut layout: Self = serde_json::from_str(json)?;
        layout.normalize();
        Ok(layout)
    }

    pub fn to_json_string(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn to_json_pretty_string(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn edge(&self, region: DockRegion) -> Option<&EdgeDock> {
        match region {
            DockRegion::Center => None,
            DockRegion::Left => Some(&self.left),
            DockRegion::Right => Some(&self.right),
            DockRegion::Bottom => Some(&self.bottom),
        }
    }

    pub(crate) fn edge_mut(&mut self, region: DockRegion) -> Option<&mut EdgeDock> {
        match region {
            DockRegion::Center => None,
            DockRegion::Left => Some(&mut self.left),
            DockRegion::Right => Some(&mut self.right),
            DockRegion::Bottom => Some(&mut self.bottom),
        }
    }

    #[doc(hidden)]
    pub fn root(&self, region: DockRegion) -> Option<&DockNode> {
        match region {
            DockRegion::Center => self.center.as_deref(),
            _ => self.edge(region).and_then(|edge| edge.root.as_deref()),
        }
    }

    pub(crate) fn root_mut(&mut self, region: DockRegion) -> &mut Option<Box<DockNode>> {
        match region {
            DockRegion::Center => &mut self.center,
            _ => &mut self.edge_mut(region).expect("edge region").root,
        }
    }

    pub fn panel(&self, id: &str) -> Option<&PanelState> {
        self.panels().into_iter().find(|panel| panel.id == id)
    }

    pub fn panels(&self) -> Vec<&PanelState> {
        let mut result = Vec::new();
        for region in [
            DockRegion::Center,
            DockRegion::Left,
            DockRegion::Right,
            DockRegion::Bottom,
        ] {
            if let Some(root) = self.root(region) {
                collect_panels(root, &mut result);
            }
        }
        result
    }

    /// Repair malformed ids, ratios, active indexes and empty/redundant nodes.
    /// Unknown panel types are deliberately retained.
    pub fn normalize(&mut self) {
        self.version = 1;
        let mut used_nodes = HashSet::new();
        let mut used_panels = HashSet::new();
        let mut next = 0u64;
        for region in [
            DockRegion::Center,
            DockRegion::Left,
            DockRegion::Right,
            DockRegion::Bottom,
        ] {
            let slot = self.root_mut(region);
            if let Some(root) = slot.take() {
                *slot = normalize_node(*root, &mut used_nodes, &mut used_panels, &mut next)
                    .map(Box::new);
            }
            if region != DockRegion::Center {
                let edge = self.edge_mut(region).expect("edge");
                if edge.root.is_none() {
                    edge.open = false;
                }
                if !edge.size.is_finite() {
                    edge.size = DEFAULT_EDGE_SIZE;
                }
            }
        }
    }
}

fn collect_panels<'a>(node: &'a DockNode, output: &mut Vec<&'a PanelState>) {
    match node {
        DockNode::Leaf { panels, .. } => output.extend(panels),
        DockNode::Split { first, second, .. } => {
            collect_panels(first, output);
            collect_panels(second, output);
        }
    }
}

fn fresh_id(prefix: &str, used: &mut HashSet<String>, next: &mut u64, candidate: &str) -> String {
    loop {
        let id = if candidate.is_empty() || used.contains(candidate) {
            *next += 1;
            format!("{prefix}-{next}")
        } else {
            candidate.to_string()
        };
        if used.insert(id.clone()) {
            return id;
        }
    }
}

fn normalize_node(
    node: DockNode,
    used_nodes: &mut HashSet<String>,
    used_panels: &mut HashSet<String>,
    next: &mut u64,
) -> Option<DockNode> {
    match node {
        DockNode::Leaf { id, panels, active } => {
            let id = fresh_id("leaf", used_nodes, next, &id);
            let mut unique = Vec::new();
            for panel in panels {
                if panel.id.is_empty() || used_panels.contains(&panel.id) {
                    let mut panel = panel;
                    panel.id = fresh_id("panel", used_panels, next, "");
                    unique.push(panel);
                } else if used_panels.insert(panel.id.clone()) {
                    unique.push(panel);
                }
            }
            if unique.is_empty() {
                return None;
            }
            let active = active.min(unique.len() - 1);
            Some(DockNode::Leaf {
                id,
                panels: unique,
                active,
            })
        }
        DockNode::Split {
            id,
            direction,
            ratio,
            first,
            second,
        } => {
            let first = normalize_node(*first, used_nodes, used_panels, next);
            let second = normalize_node(*second, used_nodes, used_panels, next);
            match (first, second) {
                (Some(first), Some(second)) => Some(DockNode::Split {
                    id: fresh_id("split", used_nodes, next, &id),
                    direction,
                    ratio: sanitize_ratio(ratio),
                    first: Box::new(first),
                    second: Box::new(second),
                }),
                (Some(child), None) | (None, Some(child)) => Some(child),
                (None, None) => None,
            }
        }
    }
}

pub fn sanitize_ratio(ratio: f32) -> f32 {
    if ratio.is_finite() {
        clamp_ratio(ratio)
    } else {
        0.5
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
    let first = (extent * sanitize_ratio(ratio)).max(0.0);
    let handle_at = origin + first;
    let second_origin = handle_at + HANDLE;
    let second = (extent - first - HANDLE).max(0.0);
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

/// Clamp an active tab to the available panels.
pub fn clamp_active(active: usize, panel_count: usize) -> usize {
    active.min(panel_count.saturating_sub(1))
}

/// Build context passed to an instance panel factory.
#[derive(Clone, Debug)]
pub struct PanelBuildContext {
    pub id: String,
    pub name: String,
    pub info: serde_json::Value,
}

impl PanelBuildContext {
    pub fn from_state(state: &PanelState) -> Self {
        Self {
            id: state.id.clone(),
            name: state.name.clone(),
            info: state.info.clone(),
        }
    }
}

type PanelFactory = Rc<dyn Fn(PanelBuildContext, &mut Window, &mut App) -> Rc<PanelView>>;

/// Per-dock mapping from persisted type names to panel factories.
#[derive(Clone, Default)]
pub struct DockPanelRegistry {
    factories: HashMap<String, PanelFactory>,
}

impl DockPanelRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<F>(&mut self, name: impl Into<String>, factory: F) -> &mut Self
    where
        F: Fn(PanelBuildContext, &mut Window, &mut App) -> Rc<PanelView> + 'static,
    {
        self.factories.insert(name.into(), Rc::new(factory));
        self
    }

    pub fn contains(&self, name: &str) -> bool {
        self.factories.contains_key(name)
    }

    pub(crate) fn build(
        &self,
        state: &PanelState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Rc<PanelView>> {
        let factory = self.factories.get(&state.name)?;
        Some(factory(PanelBuildContext::from_state(state), window, cx))
    }
}

#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct DragState {
    pub panel_id: String,
    pub source_region: DockRegion,
    pub start_x: f32,
    pub start_y: f32,
    pub active: bool,
}

#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct SplitGesture {
    pub node_id: String,
    pub start_ratio: f32,
    pub start_position: f32,
    pub extent: f32,
    pub node_origin: f32,
    pub ratio: f32,
}

#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct EdgeGesture {
    pub region: DockRegion,
    pub start_size: f32,
    pub start_position: f32,
    pub size: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct ColumnGesture {
    pub node_id: String,
    pub panel_id: String,
    pub start_x: f32,
    pub start_order: Vec<String>,
    pub order: Vec<String>,
}

#[doc(hidden)]
#[derive(Clone)]
pub struct TabHit {
    pub panel_id: String,
    pub index: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct LeafHit {
    pub leaf_id: String,
    pub region: DockRegion,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub tabs: Vec<TabHit>,
}

impl std::fmt::Debug for TabHit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TabHit")
            .field("panel", &self.panel_id)
            .finish()
    }
}

#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum DockHit {
    Tab {
        leaf_id: String,
        index: usize,
    },
    Drop {
        leaf_id: String,
        position: DockDropPosition,
    },
}

#[doc(hidden)]
#[derive(Clone)]
pub struct DockRuntime {
    pub layout: DockLayout,
    pub active_leaf: Option<String>,
    pub drag: Option<DragState>,
    pub drop_target: Option<(String, DockDropPosition)>,
    pub split: Option<SplitGesture>,
    pub edge: Option<EdgeGesture>,
    pub focused_split: Option<String>,
    pub focused_edge: Option<DockRegion>,
    pub column: Option<ColumnGesture>,
    pub tab_insert: Option<(String, usize)>,
    pub zoomed_leaf: Option<String>,
    pub edge_rails: Vec<DockRegion>,
    pub focus: NodeRef,
    pub tab_refs: Rc<std::cell::RefCell<HashMap<String, NodeRef>>>,
    pub tab_focus: Rc<std::cell::RefCell<HashMap<String, gpui::FocusHandle>>>,
    pub hits: Rc<std::cell::RefCell<Vec<LeafHit>>>,
    pub views: Rc<std::cell::RefCell<HashMap<String, (String, serde_json::Value, Rc<PanelView>)>>>,
    pub root_bounds: Option<gpui::Bounds<gpui::Pixels>>,
    instance: Rc<()>,
    pub width: f32,
    pub height: f32,
    pub on_change: Rc<std::cell::RefCell<Option<Rc<dyn Fn(DockLayout, &mut App)>>>>,
    pub on_detach: Rc<std::cell::RefCell<Option<Rc<dyn Fn(String, &mut App)>>>>,
}

impl DockRuntime {
    fn new(layout: DockLayout) -> Self {
        let edge_rails = [DockRegion::Left, DockRegion::Right, DockRegion::Bottom]
            .into_iter()
            .filter(|region| {
                layout
                    .edge(*region)
                    .is_some_and(|edge| edge.root.is_some() || edge.open)
            })
            .collect();
        Self {
            layout,
            active_leaf: None,
            drag: None,
            drop_target: None,
            split: None,
            edge: None,
            focused_split: None,
            focused_edge: None,
            column: None,
            tab_insert: None,
            zoomed_leaf: None,
            edge_rails,
            focus: NodeRef::new(),
            tab_refs: Rc::new(std::cell::RefCell::new(HashMap::new())),
            tab_focus: Rc::new(std::cell::RefCell::new(HashMap::new())),
            hits: Rc::new(std::cell::RefCell::new(Vec::new())),
            views: Rc::new(std::cell::RefCell::new(HashMap::new())),
            root_bounds: None,
            instance: Rc::new(()),
            width: 0.0,
            height: 0.0,
            on_change: Rc::new(std::cell::RefCell::new(None)),
            on_detach: Rc::new(std::cell::RefCell::new(None)),
        }
    }
}

/// Persistent commands and transient interaction state for one dock.
#[derive(Clone)]
pub struct DockController {
    store: Store<DockRuntime>,
    set_store: SetStore<DockRuntime>,
}

impl DockController {
    /// Create the controller in the current VguiRoot render scope.
    pub fn new(mut layout: DockLayout) -> Self {
        layout.normalize();
        let active_leaf = first_leaf(layout.center.as_deref())
            .or_else(|| first_leaf(layout.left.root.as_deref()))
            .or_else(|| first_leaf(layout.right.root.as_deref()))
            .or_else(|| first_leaf(layout.bottom.root.as_deref()));
        let mut runtime = DockRuntime::new(layout);
        runtime.active_leaf = active_leaf;
        let (store, set_store) = create_store(runtime);
        Self { store, set_store }
    }

    pub fn snapshot(&self) -> DockLayout {
        self.store.get().layout
    }

    pub fn layout(&self) -> DockLayout {
        self.snapshot()
    }

    #[doc(hidden)]
    pub fn with_state<R>(&self, f: impl FnOnce(&DockRuntime) -> R) -> R {
        self.store.with(f)
    }

    pub(crate) fn current(&self, cx: &App) -> DockRuntime {
        self.store.get_with(cx)
    }

    pub fn to_json_string(&self) -> Result<String, serde_json::Error> {
        self.snapshot().to_json_string()
    }

    /// Replace the complete document without emitting `on_change`.
    pub fn set_layout(&self, mut layout: DockLayout, cx: &mut App) {
        layout.normalize();
        self.set_store.update(cx, |state| {
            let zoom_valid = state.zoomed_leaf.as_ref().is_some_and(|id| {
                regions(&layout).into_iter().any(|region| {
                    layout
                        .root(region)
                        .is_some_and(|root| contains_leaf(root, id))
                })
            });
            state.layout = layout;
            state.drag = None;
            state.drop_target = None;
            state.split = None;
            state.edge = None;
            state.column = None;
            state.tab_insert = None;
            if !zoom_valid {
                state.zoomed_leaf = None;
            }
            if !state.active_leaf.as_ref().is_some_and(|id| {
                regions(&state.layout).into_iter().any(|region| {
                    state
                        .layout
                        .root(region)
                        .is_some_and(|root| contains_leaf(root, id))
                })
            }) {
                state.active_leaf = first_leaf(state.layout.center.as_deref());
            }
        });
    }

    pub fn on_change(self, handler: impl Fn(DockLayout, &mut App) + 'static) -> Self {
        let sink = self.store.with(|state| state.on_change.clone());
        *sink.borrow_mut() = Some(Rc::new(handler));
        self
    }

    pub fn on_detach_request(self, handler: impl Fn(String, &mut App) + 'static) -> Self {
        let sink = self.store.with(|state| state.on_detach.clone());
        *sink.borrow_mut() = Some(Rc::new(handler));
        self
    }

    pub fn detach_requested(&self, panel_id: &str, cx: &mut App) {
        if let Some(handler) = self.store.with(|state| state.on_detach.borrow().clone()) {
            handler(panel_id.to_string(), cx);
        }
    }

    fn changed(&self, cx: &mut App) {
        let (layout, handler) = self
            .store
            .with(|state| (state.layout.clone(), state.on_change.borrow().clone()));
        if let Some(handler) = handler {
            handler(layout, cx);
        }
    }

    fn commit_if(&self, cx: &mut App, changed: bool) -> bool {
        if changed {
            self.changed(cx);
        }
        changed
    }

    pub fn select_panel(&self, panel_id: &str, cx: &mut App) -> bool {
        let mut changed = false;
        self.set_store.update(cx, |state| {
            for region in regions(&state.layout) {
                let Some(root) = state.layout.root_mut(region).as_deref_mut() else {
                    continue;
                };
                if let Some((leaf_id, active_changed)) = select_in_node(root, panel_id) {
                    state.active_leaf = Some(leaf_id);
                    changed = active_changed;
                    return;
                }
            }
        });
        if changed {
            self.changed(cx);
        }
        changed
    }

    pub fn set_active_leaf(&self, leaf_id: &str, cx: &mut App) {
        self.set_store.update(cx, |state| {
            if find_leaf(&state.layout, leaf_id).is_some() {
                state.active_leaf = Some(leaf_id.to_string());
            }
        });
    }

    pub fn set_ratio(&self, split_id: &str, ratio: f32, cx: &mut App) -> bool {
        let ratio = sanitize_ratio(ratio);
        let mut changed = false;
        self.set_store.update(cx, |state| {
            for region in regions(&state.layout) {
                if let Some(root) = state.layout.root_mut(region).as_deref_mut() {
                    if let Some(current) = find_ratio_mut(root, split_id) {
                        if (*current - ratio).abs() > f32::EPSILON {
                            *current = ratio;
                            changed = true;
                        }
                        return;
                    }
                }
            }
        });
        self.commit_if(cx, changed)
    }

    pub fn set_edge_size(&self, region: DockRegion, size: f32, cx: &mut App) -> bool {
        if region == DockRegion::Center {
            return false;
        }
        let mut changed = false;
        self.set_store.update(cx, |state| {
            if let Some(edge) = state.layout.edge_mut(region) {
                let max = if region == DockRegion::Bottom {
                    state.height * 0.45
                } else {
                    state.width * 0.45
                };
                let clamped = if max > 120.0 {
                    size.clamp(120.0, max)
                } else {
                    size.max(0.0)
                };
                if edge.size != clamped {
                    edge.size = clamped;
                    changed = true;
                }
            }
        });
        self.commit_if(cx, changed)
    }

    pub fn set_edge_open(&self, region: DockRegion, open: bool, cx: &mut App) -> bool {
        if region == DockRegion::Center {
            return false;
        }
        let mut changed = false;
        self.set_store.update(cx, |state| {
            let id = if open
                && state
                    .layout
                    .edge(region)
                    .is_some_and(|edge| edge.root.is_none())
            {
                Some(unique_id("leaf", &state.layout))
            } else {
                None
            };
            let Some(edge) = state.layout.edge_mut(region) else {
                return;
            };
            if let Some(id) = id.clone() {
                edge.root = Some(Box::new(DockNode::Leaf {
                    id,
                    panels: Vec::new(),
                    active: 0,
                }));
            }
            if edge.open != open {
                edge.open = open;
                changed = true;
            } else if id.is_some() {
                changed = true;
            }
            if !open
                && edge
                    .root
                    .as_ref()
                    .is_none_or(|root| count_panels(root) == 0)
            {
                edge.open = false;
                edge.root = None;
            }
        });
        changed
    }

    pub fn move_panel(
        &self,
        panel_id: &str,
        target_leaf: &str,
        position: DockDropPosition,
        cx: &mut App,
    ) -> bool {
        let result = self
            .store
            .with(|state| plan_move(&state.layout, panel_id, target_leaf, position));
        let Some(mut layout) = result else {
            return false;
        };
        layout.normalize();
        let changed = layout != self.snapshot();
        if changed {
            self.set_store.update(cx, |state| {
                state.layout = layout;
                state.drag = None;
                state.drop_target = None;
                state.active_leaf = Some(target_leaf.to_string());
                if position != DockDropPosition::Center {
                    if let Some(region) = leaf_region(&state.layout, target_leaf) {
                        if region.is_edge() {
                            state.layout.edge_mut(region).expect("edge").open = true;
                        }
                    }
                }
            });
            self.changed(cx);
        }
        changed
    }

    pub fn reorder_panel(
        &self,
        panel_id: &str,
        target_leaf: &str,
        index: usize,
        cx: &mut App,
    ) -> bool {
        let result = self
            .store
            .with(|state| plan_reorder(&state.layout, panel_id, target_leaf, index));
        let Some(layout) = result else {
            return false;
        };
        if layout == self.snapshot() {
            return false;
        }
        self.set_store.update(cx, |state| {
            for region in [DockRegion::Left, DockRegion::Right, DockRegion::Bottom] {
                if state.layout.root(region).is_some() && !state.edge_rails.contains(&region) {
                    state.edge_rails.push(region);
                }
            }
            state.layout = layout;
            state.drag = None;
            state.drop_target = None;
            state.active_leaf = Some(target_leaf.to_string());
        });
        self.changed(cx);
        true
    }

    pub fn close_panel(&self, panel_id: &str, cx: &mut App) -> bool {
        let Some(layout) = self
            .store
            .with(|state| remove_panel(&state.layout, panel_id))
        else {
            return false;
        };
        self.set_store.update(cx, |state| {
            let zoom_removed = state
                .zoomed_leaf
                .as_ref()
                .is_some_and(|id| !layout_root_has_leaf(&layout, id));
            for region in [DockRegion::Left, DockRegion::Right, DockRegion::Bottom] {
                if state.layout.root(region).is_some() && !state.edge_rails.contains(&region) {
                    state.edge_rails.push(region);
                }
            }
            state.layout = layout;
            state.drag = None;
            if zoom_removed {
                state.zoomed_leaf = None;
            }
            if state
                .active_leaf
                .as_ref()
                .is_some_and(|id| !layout_root_has_leaf(&state.layout, id))
            {
                state.active_leaf = first_leaf(state.layout.center.as_deref());
            }
        });
        self.changed(cx);
        true
    }

    pub fn open_panel(
        &self,
        panel: PanelState,
        region: DockRegion,
        target_leaf: Option<&str>,
        cx: &mut App,
    ) -> bool {
        if self.snapshot().panel(&panel.id).is_some() {
            return false;
        }
        let mut layout = self.snapshot();
        let target = target_leaf.map(str::to_string);
        let has_target = layout.root(region).is_some_and(|root| {
            target
                .as_deref()
                .is_some_and(|target| contains_leaf(root, target))
        });
        if has_target {
            let root = layout
                .root_mut(region)
                .as_deref_mut()
                .expect("root checked");
            insert_into_leaf(root, target.as_deref().expect("target checked"), panel);
        } else if layout.root(region).is_some() {
            let root = layout
                .root_mut(region)
                .as_deref_mut()
                .expect("root checked");
            let target = target
                .filter(|target| contains_leaf(root, target))
                .or_else(|| first_leaf(Some(root)))
                .unwrap_or_default();
            insert_into_leaf(root, &target, panel);
        } else {
            let leaf = DockNode::Leaf {
                id: unique_id("leaf", &layout),
                panels: vec![panel],
                active: 0,
            };
            *layout.root_mut(region) = Some(Box::new(leaf));
        }
        layout.normalize();
        self.set_store.update(cx, |state| {
            state.layout = layout;
            if region.is_edge() {
                state.layout.edge_mut(region).expect("edge").open = true;
            }
        });
        self.changed(cx);
        true
    }

    pub fn toggle_zoom(&self, leaf_id: &str, cx: &mut App) -> bool {
        let mut changed = false;
        self.set_store.update(cx, |state| {
            if find_leaf(&state.layout, leaf_id).is_none() {
                return;
            }
            changed = if state.zoomed_leaf.as_deref() == Some(leaf_id) {
                state.zoomed_leaf = None;
                false
            } else {
                state.zoomed_leaf = Some(leaf_id.to_string());
                true
            };
        });
        // Zoom is intentionally transient and does not persist or notify.
        let _ = changed;
        changed
    }

    pub fn exit_zoom(&self, cx: &mut App) {
        self.set_store.update(cx, |state| state.zoomed_leaf = None);
    }

    pub fn zoomed_leaf(&self) -> Option<String> {
        self.store.get().zoomed_leaf.clone()
    }

    #[doc(hidden)]
    pub fn begin_drag(&self, panel_id: &str, region: DockRegion, x: f32, y: f32, cx: &mut App) {
        self.set_store.update(cx, |state| {
            state.drag = Some(DragState {
                panel_id: panel_id.to_string(),
                source_region: region,
                start_x: x,
                start_y: y,
                active: false,
            });
            state.active_leaf = leaf_for_panel(&state.layout, panel_id);
            state.drop_target = None;
        });
    }

    #[doc(hidden)]
    #[doc(hidden)]
    pub fn activate_drag(&self, cx: &mut App) {
        self.set_store.update(cx, |state| {
            if let Some(drag) = &mut state.drag {
                drag.active = true;
            }
        });
    }

    #[doc(hidden)]
    pub fn drag_start(&self) -> Option<(f32, f32, bool)> {
        self.store.with(|state| {
            state
                .drag
                .as_ref()
                .map(|drag| (drag.start_x, drag.start_y, drag.active))
        })
    }

    pub fn update_drop(&self, target: Option<(String, DockDropPosition)>, cx: &mut App) {
        self.set_store.update(cx, |state| {
            let has_target = target.is_some();
            state.drop_target = target;
            if has_target {
                state.tab_insert = None;
            }
        });
    }

    #[doc(hidden)]
    pub fn update_tab_insert(&self, target: Option<(String, usize)>, cx: &mut App) {
        self.set_store.update(cx, |state| {
            let has_target = target.is_some();
            state.tab_insert = target;
            if has_target {
                state.drop_target = None;
            }
        });
    }

    #[doc(hidden)]
    pub fn finish_drag(&self, cx: &mut App) -> bool {
        let drag = self.store.with(|state| state.drag.clone());
        let Some(drag) = drag else { return false };
        if let Some((leaf, index)) = self.store.with(|state| state.tab_insert.clone()) {
            let _ = self.reorder_panel(&drag.panel_id, &leaf, index, cx);
        } else if let Some((leaf, position)) = self.store.with(|state| state.drop_target.clone()) {
            let _ = self.move_panel(&drag.panel_id, &leaf, position, cx);
        }
        self.set_store.update(cx, |state| {
            state.drag = None;
            state.drop_target = None;
            state.tab_insert = None;
        });
        true
    }

    #[doc(hidden)]
    pub fn cancel_drag(&self, cx: &mut App) {
        self.set_store.update(cx, |state| {
            state.drag = None;
            state.drop_target = None;
            state.column = None;
            state.tab_insert = None;
            state.split = None;
            state.edge = None;
        });
    }

    #[doc(hidden)]
    pub fn dragging_panel(&self) -> Option<String> {
        self.store
            .with(|state| state.drag.as_ref().map(|drag| drag.panel_id.clone()))
    }

    #[doc(hidden)]
    pub fn drop_target(&self) -> Option<(String, DockDropPosition)> {
        self.store.get().drop_target
    }

    #[doc(hidden)]
    pub fn set_viewport(&self, width: f32, height: f32, cx: &mut App) {
        if self
            .store
            .with(|state| (state.width, state.height) != (width, height))
        {
            self.set_store.update(cx, |state| {
                state.width = width;
                state.height = height;
            });
        }
    }

    #[doc(hidden)]
    pub fn set_root_bounds(&self, bounds: gpui::Bounds<gpui::Pixels>, cx: &mut App) {
        if self.store.with(|state| state.root_bounds != Some(bounds)) {
            self.set_store
                .update(cx, |state| state.root_bounds = Some(bounds));
        }
    }

    #[doc(hidden)]
    pub fn root_bounds(&self) -> Option<gpui::Bounds<gpui::Pixels>> {
        self.store.get().root_bounds
    }

    #[doc(hidden)]
    pub fn begin_split(
        &self,
        id: &str,
        position: f32,
        extent: f32,
        node_origin: f32,
        cx: &mut App,
    ) {
        let ratio = self.store.with(|state| {
            regions(&state.layout).into_iter().find_map(|region| {
                state
                    .layout
                    .root(region)
                    .and_then(|root| find_ratio(root, id))
            })
        });
        if let Some(ratio) = ratio {
            self.set_store.update(cx, |state| {
                state.split = Some(SplitGesture {
                    node_id: id.to_string(),
                    start_ratio: ratio,
                    start_position: position,
                    extent,
                    node_origin,
                    ratio,
                });
            });
        }
    }

    #[doc(hidden)]
    pub fn preview_split(&self, position: f32, extent: f32, cx: &mut App) {
        self.set_store.update(cx, |state| {
            if let Some(gesture) = &mut state.split {
                let delta = position - gesture.start_position;
                let extent = gesture.extent;
                gesture.ratio = sanitize_ratio(gesture.start_ratio + delta / extent.max(1.0));
                let id = gesture.node_id.clone();
                let ratio = gesture.ratio;
                for region in regions(&state.layout) {
                    if let Some(root) = state.layout.root_mut(region).as_deref_mut() {
                        if let Some(current) = find_ratio_mut(root, &id) {
                            *current = ratio;
                            break;
                        }
                    }
                }
            }
        });
    }

    #[doc(hidden)]
    pub fn finish_split(&self, cancel: bool, cx: &mut App) {
        let gesture = self.store.get().split;
        let Some(gesture) = gesture else { return };
        if cancel {
            self.set_store.update(cx, |state| {
                for region in regions(&state.layout) {
                    if let Some(root) = state.layout.root_mut(region).as_deref_mut() {
                        if let Some(current) = find_ratio_mut(root, &gesture.node_id) {
                            *current = gesture.start_ratio;
                            break;
                        }
                    }
                }
                state.split = None;
            });
            return;
        } else if (gesture.ratio - gesture.start_ratio).abs() > f32::EPSILON {
            self.changed(cx);
        }
        self.set_store.update(cx, |state| state.split = None);
    }

    #[doc(hidden)]
    pub fn nudge_split(&self, id: &str, delta: f32, cx: &mut App) -> bool {
        let Some(ratio) = self.store.with(|state| {
            regions(&state.layout).into_iter().find_map(|region| {
                state
                    .layout
                    .root(region)
                    .and_then(|root| find_ratio(root, id))
            })
        }) else {
            return false;
        };
        self.set_ratio(id, ratio + delta, cx)
    }

    #[doc(hidden)]
    pub fn begin_edge(&self, region: DockRegion, position: f32, cx: &mut App) {
        let size = self
            .store
            .with(|state| state.layout.edge(region).map(|edge| edge.size));
        if let Some(size) = size {
            self.set_store.update(cx, |state| {
                state.edge = Some(EdgeGesture {
                    region,
                    start_size: size,
                    start_position: position,
                    size,
                });
            });
        }
    }

    #[doc(hidden)]
    pub fn preview_edge(&self, position: f32, cx: &mut App) {
        self.set_store.update(cx, |state| {
            let Some(gesture) = &mut state.edge else {
                return;
            };
            let delta = match gesture.region {
                DockRegion::Left => position - gesture.start_position,
                DockRegion::Right => gesture.start_position - position,
                DockRegion::Bottom => gesture.start_position - position,
                DockRegion::Center => 0.0,
            };
            gesture.size = (gesture.start_size + delta).max(0.0);
            let region = gesture.region;
            let size = gesture.size;
            if let Some(edge) = state.layout.edge_mut(region) {
                edge.size = size;
            }
        });
    }

    #[doc(hidden)]
    pub fn finish_edge(&self, cancel: bool, cx: &mut App) {
        let gesture = self.store.get().edge;
        let Some(gesture) = gesture else { return };
        if cancel {
            self.set_store.update(cx, |state| {
                if let Some(edge) = state.layout.edge_mut(gesture.region) {
                    edge.size = gesture.start_size;
                }
                state.edge = None;
            });
            return;
        }
        let changed = (gesture.size - gesture.start_size).abs() > f32::EPSILON;
        self.set_store.update(cx, |state| {
            if let Some(edge) = state.layout.edge_mut(gesture.region) {
                let max = if gesture.region == DockRegion::Bottom {
                    state.height * 0.45
                } else {
                    state.width * 0.45
                };
                edge.size = if max > 120.0 {
                    gesture.size.clamp(120.0, max)
                } else {
                    gesture.size.max(0.0)
                };
            }
            state.edge = None;
        });
        if changed {
            self.changed(cx);
        }
    }

    pub(crate) fn begin_column(&self, node_id: &str, panel_id: &str, start_x: f32, cx: &mut App) {
        let order = self.store.with(|state| {
            find_leaf(&state.layout, node_id).map(|node| match node {
                DockNode::Leaf { panels, .. } => {
                    panels.iter().map(|panel| panel.id.clone()).collect()
                }
                DockNode::Split { .. } => Vec::new(),
            })
        });
        if let Some(order) = order {
            self.set_store.update(cx, |state| {
                state.column = Some(ColumnGesture {
                    node_id: node_id.to_string(),
                    panel_id: panel_id.to_string(),
                    start_x,
                    start_order: order.clone(),
                    order,
                });
            });
        }
    }

    #[doc(hidden)]
    pub fn cancel_column(&self, cx: &mut App) {
        self.set_store.update(cx, |state| {
            if let Some(gesture) = state.column.take() {
                if let Some(DockNode::Leaf { panels, .. }) =
                    find_leaf_mut(&mut state.layout, &gesture.node_id)
                {
                    reorder_panels_by_ids(panels, &gesture.start_order);
                }
            }
        });
    }

    #[doc(hidden)]
    pub fn finish_column(&self, cx: &mut App) {
        let gesture = self.store.get().column;
        let Some(gesture) = gesture else { return };
        let changed = gesture.start_order != gesture.order;
        self.set_store.update(cx, |state| state.column = None);
        if changed {
            self.changed(cx);
        }
    }

    #[doc(hidden)]
    pub fn move_tab_keyboard(
        &self,
        leaf_id: &str,
        panel_id: &str,
        forward: bool,
        cx: &mut App,
    ) -> bool {
        let Some(index) = self.store.with(|state| {
            find_leaf(&state.layout, leaf_id)
                .and_then(|node| leaf_panels(node))
                .and_then(|panels| panels.iter().position(|panel| panel.id == panel_id))
        }) else {
            return false;
        };
        let len = self.store.with(|state| {
            find_leaf(&state.layout, leaf_id)
                .and_then(|node| leaf_panels(node))
                .map(<[PanelState]>::len)
                .unwrap_or(0)
        });
        let target = if forward {
            (index + 1).min(len.saturating_sub(1))
        } else {
            index.saturating_sub(1)
        };
        self.reorder_panel(panel_id, leaf_id, target, cx)
    }

    #[doc(hidden)]
    pub fn panel_view(
        &self,
        state: &PanelState,
        registry: &DockPanelRegistry,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Rc<PanelView>> {
        let cache = self.store.with(|runtime| runtime.views.clone());
        if let Some((name, info, view)) = cache.borrow().get(&state.id) {
            if name == &state.name && info == &state.info {
                return Some(view.clone());
            }
        }
        let view = registry.build(state, window, cx)?;
        cache.borrow_mut().insert(
            state.id.clone(),
            (state.name.clone(), state.info.clone(), view.clone()),
        );
        Some(view)
    }

    #[doc(hidden)]
    #[doc(hidden)]
    pub fn prune_panel_views(&self) {
        let panels = self
            .snapshot()
            .panels()
            .into_iter()
            .map(|panel| panel.id.clone())
            .collect::<HashSet<_>>();
        let cache = self.store.with(|state| state.views.clone());
        cache.borrow_mut().retain(|id, _| panels.contains(id));
    }

    pub fn set_leaf_hits(&self, hits: Vec<LeafHit>) {
        let storage = self.store.with(|state| state.hits.clone());
        *storage.borrow_mut() = hits;
    }

    #[doc(hidden)]
    pub fn hit_test(&self, x: f32, y: f32) -> Option<DockHit> {
        let hits = self.store.with(|state| state.hits.borrow().clone());
        for leaf in hits.iter().rev() {
            if x < leaf.x || y < leaf.y || x > leaf.x + leaf.width || y > leaf.y + leaf.height {
                continue;
            }
            if y < leaf.y + TAB_H {
                let mut index = leaf.tabs.len();
                for tab in &leaf.tabs {
                    if x < tab.x + tab.width / 2.0 {
                        index = tab.index;
                        break;
                    }
                }
                return Some(DockHit::Tab {
                    leaf_id: leaf.leaf_id.clone(),
                    index,
                });
            }
            let rel_x = (x - leaf.x) / leaf.width.max(1.0);
            let rel_y = (y - leaf.y) / leaf.height.max(1.0);
            let position = if rel_x < 0.25 {
                DockDropPosition::Left
            } else if rel_x > 0.75 {
                DockDropPosition::Right
            } else if rel_y < 0.25 {
                DockDropPosition::Top
            } else if rel_y > 0.75 {
                DockDropPosition::Bottom
            } else {
                DockDropPosition::Center
            };
            return Some(DockHit::Drop {
                leaf_id: leaf.leaf_id.clone(),
                position,
            });
        }
        None
    }

    #[doc(hidden)]
    pub fn tab_focus(&self, panel_id: &str, cx: &App) -> gpui::FocusHandle {
        let handles = self.store.with(|state| state.tab_focus.clone());
        let mut handles = handles.borrow_mut();
        if let Some(handle) = handles.get(panel_id) {
            return handle.clone();
        }
        let handle = cx.focus_handle().tab_stop(true);
        handles.insert(panel_id.to_string(), handle.clone());
        handle
    }

    #[doc(hidden)]
    pub fn neighbor_leaf(
        &self,
        leaf_id: &str,
        direction: DockDirection,
        forward: bool,
    ) -> Option<String> {
        let hits = self.store.with(|state| state.hits.borrow().clone());
        let current = hits.iter().find(|hit| hit.leaf_id == leaf_id)?;
        let cx = current.x + current.width / 2.0;
        let cy = current.y + current.height / 2.0;
        hits.iter()
            .filter(|hit| hit.leaf_id != leaf_id)
            .filter(|hit| {
                let dx = hit.x + hit.width / 2.0 - cx;
                let dy = hit.y + hit.height / 2.0 - cy;
                match (direction, forward) {
                    (DockDirection::Horizontal, true) => {
                        dx > 8.0 && dy.abs() < current.height.max(hit.height)
                    }
                    (DockDirection::Horizontal, false) => {
                        dx < -8.0 && dy.abs() < current.height.max(hit.height)
                    }
                    (DockDirection::Vertical, true) => {
                        dy > 8.0 && dx.abs() < current.width.max(hit.width)
                    }
                    (DockDirection::Vertical, false) => {
                        dy < -8.0 && dx.abs() < current.width.max(hit.width)
                    }
                }
            })
            .min_by(|a, b| {
                let distance = |hit: &LeafHit| {
                    let dx = hit.x + hit.width / 2.0 - cx;
                    let dy = hit.y + hit.height / 2.0 - cy;
                    dx * dx + dy * dy
                };
                distance(a).total_cmp(&distance(b))
            })
            .map(|hit| hit.leaf_id.clone())
    }

    #[doc(hidden)]
    #[doc(hidden)]
    pub fn set_focused_split(&self, id: Option<String>, cx: &mut App) {
        self.set_store.update(cx, |state| state.focused_split = id);
    }

    #[doc(hidden)]
    pub fn focused_split(&self) -> Option<String> {
        self.store.get().focused_split
    }

    #[doc(hidden)]
    pub fn set_focused_edge(&self, region: Option<DockRegion>, cx: &mut App) {
        self.set_store
            .update(cx, |state| state.focused_edge = region);
    }

    #[doc(hidden)]
    pub fn focused_edge(&self) -> Option<DockRegion> {
        self.store.get().focused_edge
    }

    #[doc(hidden)]
    pub fn focus(&self) -> NodeRef {
        self.store.get().focus.clone()
    }

    #[doc(hidden)]
    pub fn root_element_id(&self) -> gpui::ElementId {
        let instance = self.store.with(|state| Rc::as_ptr(&state.instance) as u64);
        ("dock-root", instance).into()
    }

    #[doc(hidden)]
    pub fn active_leaf(&self) -> Option<String> {
        self.store.get().active_leaf
    }

    #[doc(hidden)]
    pub fn activate_first_panel(&self, leaf_id: &str, cx: &mut App) {
        let panel = self.store.with(|state| {
            find_leaf(&state.layout, leaf_id)
                .and_then(|node| leaf_panels(node))
                .and_then(|panels| panels.first().map(|panel| panel.id.clone()))
        });
        if let Some(panel) = panel {
            self.select_panel(&panel, cx);
        }
    }
}

#[doc(hidden)]
pub fn regions(_layout: &DockLayout) -> [DockRegion; 4] {
    [
        DockRegion::Center,
        DockRegion::Left,
        DockRegion::Right,
        DockRegion::Bottom,
    ]
}

#[doc(hidden)]
pub fn leaf_panels(node: &DockNode) -> Option<&[PanelState]> {
    match node {
        DockNode::Leaf { panels, .. } => Some(panels),
        DockNode::Split { .. } => None,
    }
}

fn leaf_panels_mut(node: &mut DockNode) -> Option<&mut Vec<PanelState>> {
    match node {
        DockNode::Leaf { panels, .. } => Some(panels),
        DockNode::Split { .. } => None,
    }
}

#[doc(hidden)]
pub fn find_leaf<'a>(layout: &'a DockLayout, id: &str) -> Option<&'a DockNode> {
    regions(layout)
        .into_iter()
        .find_map(|region| layout.root(region).and_then(|root| find_node(root, id)))
}

fn find_leaf_mut<'a>(layout: &'a mut DockLayout, id: &str) -> Option<&'a mut DockNode> {
    for region in regions(layout) {
        if let Some(root) = layout.root_mut(region).as_deref_mut() {
            if let Some(node) = find_node_mut(root, id) {
                return Some(node);
            }
        }
    }
    None
}

fn find_node<'a>(node: &'a DockNode, id: &str) -> Option<&'a DockNode> {
    if node.id() == id {
        return Some(node);
    }
    match node {
        DockNode::Leaf { .. } => None,
        DockNode::Split { first, second, .. } => {
            find_node(first, id).or_else(|| find_node(second, id))
        }
    }
}

fn find_node_mut<'a>(node: &'a mut DockNode, id: &str) -> Option<&'a mut DockNode> {
    if node.id() == id {
        return Some(node);
    }
    match node {
        DockNode::Leaf { .. } => None,
        DockNode::Split { first, second, .. } => {
            if first.id() == id {
                return Some(first);
            }
            if second.id() == id {
                return Some(second);
            }
            find_node_mut(first, id).or_else(|| find_node_mut(second, id))
        }
    }
}

fn find_ratio(node: &DockNode, id: &str) -> Option<f32> {
    match node {
        DockNode::Split {
            id: node_id,
            ratio,
            first,
            second,
            ..
        } => {
            if node_id == id {
                Some(*ratio)
            } else {
                find_ratio(first, id).or_else(|| find_ratio(second, id))
            }
        }
        DockNode::Leaf { .. } => None,
    }
}

fn find_ratio_mut<'a>(node: &'a mut DockNode, id: &str) -> Option<&'a mut f32> {
    match node {
        DockNode::Split {
            id: node_id,
            ratio,
            first,
            second,
            ..
        } => {
            if node_id == id {
                Some(ratio)
            } else if let Some(found) = find_ratio_mut(first, id) {
                Some(found)
            } else {
                find_ratio_mut(second, id)
            }
        }
        DockNode::Leaf { .. } => None,
    }
}

fn select_in_node(node: &mut DockNode, panel_id: &str) -> Option<(String, bool)> {
    match node {
        DockNode::Leaf { id, panels, active } => panels
            .iter()
            .position(|panel| panel.id == panel_id)
            .map(|index| {
                let changed = *active != index;
                *active = index;
                (id.clone(), changed)
            }),
        DockNode::Split { first, second, .. } => {
            select_in_node(first, panel_id).or_else(|| select_in_node(second, panel_id))
        }
    }
}

fn leaf_for_panel(layout: &DockLayout, panel_id: &str) -> Option<String> {
    fn visit(node: &DockNode, panel_id: &str) -> Option<String> {
        match node {
            DockNode::Leaf { id, panels, .. } => panels
                .iter()
                .any(|panel| panel.id == panel_id)
                .then(|| id.clone()),
            DockNode::Split { first, second, .. } => {
                visit(first, panel_id).or_else(|| visit(second, panel_id))
            }
        }
    }
    regions(layout)
        .into_iter()
        .find_map(|region| layout.root(region).and_then(|root| visit(root, panel_id)))
}

fn region_of_leaf(layout: &DockLayout, leaf_id: &str) -> Option<DockRegion> {
    leaf_region(layout, leaf_id)
}

fn leaf_region(layout: &DockLayout, leaf_id: &str) -> Option<DockRegion> {
    regions(layout).into_iter().find(|region| {
        layout
            .root(*region)
            .is_some_and(|root| contains_leaf(root, leaf_id))
    })
}

fn contains_leaf(node: &DockNode, id: &str) -> bool {
    find_node(node, id).is_some_and(|node| matches!(node, DockNode::Leaf { .. }))
}

fn first_leaf(node: Option<&DockNode>) -> Option<String> {
    match node? {
        DockNode::Leaf { id, .. } => Some(id.clone()),
        DockNode::Split { first, second, .. } => {
            first_leaf(Some(first)).or_else(|| first_leaf(Some(second)))
        }
    }
}

fn count_panels(node: &DockNode) -> usize {
    match node {
        DockNode::Leaf { panels, .. } => panels.len(),
        DockNode::Split { first, second, .. } => count_panels(first) + count_panels(second),
    }
}

fn layout_root_has_leaf(layout: &DockLayout, id: &str) -> bool {
    find_leaf(layout, id).is_some()
}

fn unique_id(prefix: &str, layout: &DockLayout) -> String {
    let mut used_nodes = HashSet::new();
    let mut used_panels = HashSet::new();
    for region in regions(layout) {
        if let Some(root) = layout.root(region) {
            collect_ids(root, &mut used_nodes, &mut used_panels);
        }
    }
    let mut next = 0;
    fresh_id(prefix, &mut used_nodes, &mut next, "")
}

fn collect_ids(node: &DockNode, nodes: &mut HashSet<String>, panels: &mut HashSet<String>) {
    nodes.insert(node.id().to_string());
    match node {
        DockNode::Leaf { panels: states, .. } => {
            panels.extend(states.iter().map(|panel| panel.id.clone()))
        }
        DockNode::Split { first, second, .. } => {
            collect_ids(first, nodes, panels);
            collect_ids(second, nodes, panels);
        }
    }
}

fn remove_panel(layout: &DockLayout, panel_id: &str) -> Option<DockLayout> {
    if layout.panel(panel_id).is_none() {
        return None;
    }
    let mut next = layout.clone();
    for region in regions(&next) {
        if let Some(root) = next.root_mut(region).take() {
            *next.root_mut(region) = remove_from_node(*root, panel_id);
        }
    }
    next.normalize();
    Some(next)
}

fn remove_from_node(node: DockNode, panel_id: &str) -> Option<Box<DockNode>> {
    match node {
        DockNode::Leaf {
            id,
            mut panels,
            active,
        } => {
            let old_len = panels.len();
            panels.retain(|panel| panel.id != panel_id);
            if panels.len() == old_len {
                return Some(Box::new(DockNode::Leaf { id, panels, active }));
            }
            if panels.is_empty() {
                None
            } else {
                Some(Box::new(DockNode::Leaf {
                    id,
                    active: active.min(panels.len() - 1),
                    panels,
                }))
            }
        }
        DockNode::Split {
            id,
            direction,
            ratio,
            first,
            second,
        } => {
            let first = remove_from_node(*first, panel_id);
            let second = remove_from_node(*second, panel_id);
            match (first, second) {
                (Some(first), Some(second)) => Some(Box::new(DockNode::Split {
                    id,
                    direction,
                    ratio,
                    first,
                    second,
                })),
                (Some(child), None) | (None, Some(child)) => Some(child),
                (None, None) => None,
            }
        }
    }
}

fn plan_reorder(
    layout: &DockLayout,
    panel_id: &str,
    target_leaf: &str,
    index: usize,
) -> Option<DockLayout> {
    let source_leaf = leaf_for_panel(layout, panel_id)?;
    if find_leaf(layout, target_leaf).is_none() {
        return None;
    }
    if source_leaf == target_leaf {
        let mut next = layout.clone();
        let leaf = find_leaf_mut(&mut next, target_leaf)?;
        let DockNode::Leaf { panels, active, .. } = leaf else {
            return None;
        };
        let from = panels.iter().position(|panel| panel.id == panel_id)?;
        let panel = panels.remove(from);
        let index = index.min(panels.len());
        panels.insert(index, panel);
        *active = index;
        return Some(next);
    }
    let target_region = leaf_region(layout, target_leaf)?;
    let mut next = layout.clone();
    let panel = take_panel(&mut next, panel_id)?;
    if let Some(root) = next.root_mut(target_region).as_deref_mut() {
        insert_into_leaf(root, target_leaf, panel);
    }
    if let Some(DockNode::Leaf { panels, active, .. }) = find_leaf_mut(&mut next, target_leaf) {
        let position = panels.len().saturating_sub(1);
        let panel = panels.remove(position);
        let index = index.min(panels.len());
        panels.insert(index, panel);
        *active = index;
    }
    next.normalize();
    Some(next)
}

fn plan_move(
    layout: &DockLayout,
    panel_id: &str,
    target_leaf: &str,
    position: DockDropPosition,
) -> Option<DockLayout> {
    if layout.panel(panel_id).is_none() || find_leaf(layout, target_leaf).is_none() {
        return None;
    }
    if position == DockDropPosition::Center
        && leaf_for_panel(layout, panel_id).as_deref() == Some(target_leaf)
    {
        return None;
    }
    let target_region = leaf_region(layout, target_leaf)?;
    if position != DockDropPosition::Center
        && leaf_for_panel(layout, panel_id).as_deref() == Some(target_leaf)
        && find_leaf(layout, target_leaf)
            .and_then(leaf_panels)
            .is_some_and(|panels| panels.len() == 1)
    {
        return None;
    }
    let mut next = layout.clone();
    let panel = take_panel(&mut next, panel_id)?;
    if position == DockDropPosition::Center {
        let root = next.root_mut(target_region).as_deref_mut()?;
        insert_into_leaf(root, target_leaf, panel);
    } else if next
        .root(target_region)
        .is_some_and(|root| contains_leaf(root, target_leaf))
    {
        split_leaf(&mut next, target_leaf, panel, position);
    } else {
        return None;
    }
    next.normalize();
    Some(next)
}

fn take_panel(layout: &mut DockLayout, panel_id: &str) -> Option<PanelState> {
    let panel = layout.panel(panel_id).cloned()?;
    for region in regions(layout) {
        if let Some(root) = layout.root_mut(region).take() {
            *layout.root_mut(region) = remove_from_node(*root, panel_id);
        }
    }
    Some(panel)
}

fn insert_into_leaf(node: &mut DockNode, leaf_id: &str, panel: PanelState) -> bool {
    if node.id() == leaf_id {
        if let DockNode::Leaf { panels, active, .. } = node {
            panels.push(panel);
            *active = panels.len() - 1;
            return true;
        }
    }
    match node {
        DockNode::Leaf { .. } => false,
        DockNode::Split { first, second, .. } => {
            insert_into_leaf(first, leaf_id, panel.clone())
                || insert_into_leaf(second, leaf_id, panel)
        }
    }
}

fn split_leaf(
    layout: &mut DockLayout,
    target_leaf: &str,
    panel: PanelState,
    position: DockDropPosition,
) -> bool {
    fn visit(
        node: &mut DockNode,
        target: &str,
        panel: PanelState,
        position: DockDropPosition,
        split_id: &str,
        leaf_id: &str,
    ) -> Result<(), PanelState> {
        if node.id() == target && matches!(node, DockNode::Leaf { .. }) {
            let old = std::mem::replace(
                node,
                DockNode::Leaf {
                    id: String::new(),
                    panels: Vec::new(),
                    active: 0,
                },
            );
            let new_leaf = DockNode::Leaf {
                id: leaf_id.to_string(),
                panels: vec![panel],
                active: 0,
            };
            let (first, second) = if position.is_first() {
                (new_leaf, old)
            } else {
                (old, new_leaf)
            };
            *node = DockNode::Split {
                id: split_id.to_string(),
                direction: position.direction().unwrap_or(DockDirection::Horizontal),
                ratio: 0.5,
                first: Box::new(first),
                second: Box::new(second),
            };
            return Ok(());
        }
        match node {
            DockNode::Leaf { .. } => Err(panel),
            DockNode::Split { first, second, .. } => {
                match visit(first, target, panel.clone(), position, split_id, leaf_id) {
                    Ok(()) => Ok(()),
                    Err(panel) => visit(second, target, panel, position, split_id, leaf_id),
                }
            }
        }
    }

    let split_id = unique_id("split", layout);
    let leaf_id = unique_id("leaf", layout);
    for region in regions(layout) {
        if let Some(root) = layout.root_mut(region).as_deref_mut() {
            if contains_leaf(root, target_leaf) {
                return visit(root, target_leaf, panel, position, &split_id, &leaf_id).is_ok();
            }
        }
    }
    false
}

pub(crate) fn reorder_panels_by_ids(panels: &mut Vec<PanelState>, order: &[String]) {
    let mut sorted = Vec::with_capacity(panels.len());
    for id in order {
        if let Some(panel) = panels.iter().find(|panel| panel.id == *id) {
            sorted.push(panel.clone());
        }
    }
    for panel in panels.iter() {
        if !order.contains(&panel.id) {
            sorted.push(panel.clone());
        }
    }
    *panels = sorted;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(id: &str) -> PanelState {
        PanelState::new(id, "test")
    }

    fn leaf(id: &str, ids: &[&str]) -> DockNode {
        DockNode::Leaf {
            id: id.into(),
            panels: ids.iter().map(|id| panel(id)).collect(),
            active: 0,
        }
    }

    fn make_layout() -> DockLayout {
        DockLayout::new(DockNode::horizontal(
            "root",
            leaf("a", &["p1", "p2"]),
            leaf("b", &["p3"]),
            0.4,
        ))
    }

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
        assert_eq!(sanitize_ratio(f32::NAN), 0.5);
    }

    #[test]
    fn active_tab_is_clamped_to_panel_count() {
        assert_eq!(clamp_active(9, 3), 2);
        assert_eq!(clamp_active(2, 0), 0);
    }

    #[test]
    fn json_roundtrip_keeps_stable_ids_and_unknown_types() {
        let mut original = make_layout();
        original.left = EdgeDock::open(leaf("left", &["unknown"]));
        let json = original.to_json_string().unwrap();
        let restored = DockLayout::from_json_str(&json).unwrap();
        assert_eq!(original, restored);
        assert_eq!(restored.panels().len(), 4);
        assert_eq!(restored.left.root.as_ref().unwrap().id(), "left");
        assert!(restored.panel("unknown").is_some());
    }

    #[test]
    fn normalize_repairs_duplicates_and_empty_splits_without_dropping_unknown_names() {
        let mut layout = DockLayout::new(DockNode::Split {
            id: String::new(),
            direction: DockDirection::Horizontal,
            ratio: f32::INFINITY,
            first: Box::new(leaf("a", &["p1", "p1", ""])),
            second: Box::new(DockNode::Leaf {
                id: "empty".into(),
                panels: vec![],
                active: 99,
            }),
        });
        layout.normalize();
        let root = layout.center.unwrap();
        assert!(matches!(*root, DockNode::Leaf { .. }));
        assert_eq!(root.id(), "a");
        let DockNode::Leaf { panels, active, .. } = *root else {
            unreachable!()
        };
        assert_eq!(panels.len(), 3);
        assert_eq!(
            panels
                .iter()
                .map(|panel| &panel.id)
                .collect::<HashSet<_>>()
                .len(),
            3
        );
        assert!(panels.iter().all(|panel| panel.name == "test"));
        assert_eq!(active, 0);

        let mut unknown = make_layout();
        unknown.center.as_mut().unwrap().as_mut();
        if let DockNode::Split { first, .. } = unknown.center.as_deref_mut().unwrap() {
            if let DockNode::Leaf { panels, .. } = first.as_mut() {
                panels[0].name = "missing.registry".into();
            }
        }
        unknown.normalize();
        assert!(unknown.panel("p1").is_some());
        assert_eq!(unknown.panel("p1").unwrap().name, "missing.registry");
    }

    #[test]
    fn close_prunes_empty_leaves_and_collapses_redundant_splits() {
        let next = remove_panel(&make_layout(), "p3").unwrap();
        let root = next.center.as_ref().unwrap();
        assert_eq!(root.id(), "a");
        assert_eq!(count_panels(root), 2);
        assert!(remove_panel(&next, "missing").is_none());
    }

    #[test]
    fn move_to_other_leaf_moves_instance_once() {
        let next = plan_move(&make_layout(), "p1", "b", DockDropPosition::Center).unwrap();
        assert!(next.panel("p1").is_some());
        assert_eq!(
            next.panels()
                .iter()
                .filter(|panel| panel.id == "p1")
                .count(),
            1
        );
        let DockNode::Leaf { panels, .. } = find_leaf(&next, "b").unwrap() else {
            panic!()
        };
        assert_eq!(panels.last().unwrap().id, "p1");
    }

    #[test]
    fn directional_drop_places_new_leaf_on_requested_side() {
        let next = plan_move(&make_layout(), "p3", "a", DockDropPosition::Left).unwrap();
        let root = next.center.unwrap();
        let DockNode::Split {
            first,
            second,
            direction,
            ..
        } = *root
        else {
            panic!()
        };
        assert_eq!(direction, DockDirection::Horizontal);
        assert_eq!(count_panels(&first), 1);
        assert_eq!(count_panels(&second), 2);
        assert_eq!(leaf_panels(&first).unwrap()[0].id, "p3");
    }

    #[test]
    fn reorder_uses_stable_panel_ids() {
        let next = plan_reorder(&make_layout(), "p2", "a", 0).unwrap();
        let DockNode::Leaf { panels, active, .. } = find_leaf(&next, "a").unwrap() else {
            panic!()
        };
        assert_eq!(
            panels
                .iter()
                .map(|panel| panel.id.as_str())
                .collect::<Vec<_>>(),
            ["p2", "p1"]
        );
        assert_eq!(*active, 0);
    }

    #[test]
    fn edges_close_only_when_last_panel_leaves() {
        let mut layout = make_layout().with_left(EdgeDock::open(leaf("l", &["lp"])));
        layout.left.open = true;
        let next = remove_panel(&layout, "lp").unwrap();
        assert!(next.left.root.is_none());
        assert!(!next.left.open);
        assert_eq!(next.left.size, DEFAULT_EDGE_SIZE);
    }

    #[test]
    fn new_empty_edge_can_receive_a_panel_and_keep_its_size() {
        let mut layout = DockLayout::default();
        layout.left.size = 321.0;
        layout.left.open = true;
        assert!(layout.left.root.is_none());
        layout = layout.with_left(EdgeDock {
            open: true,
            size: 321.0,
            root: None,
        });
        let mut next = layout.clone();
        next.left.root = Some(Box::new(leaf("new", &["p"])));
        next.normalize();
        assert_eq!(next.left.size, 321.0);
        assert!(next.left.open);
    }

    #[test]
    fn malformed_edge_size_gets_default_without_dropping_root() {
        let mut layout = make_layout().with_right(EdgeDock {
            open: true,
            size: f32::NAN,
            root: Some(Box::new(leaf("r", &["rp"]))),
        });
        layout.normalize();
        assert_eq!(layout.right.size, DEFAULT_EDGE_SIZE);
        assert!(layout.right.root.is_some());
    }
}
