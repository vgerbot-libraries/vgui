//! Structural tabs, collapsible regions, and sidebar navigation.

use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use gpui::{
    div, AnyElement, App, Bounds, Element, ElementId, FocusHandle, GlobalElementId,
    InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent, LayoutId, ParentElement,
    Pixels, Role, StatefulInteractiveElement, Styled, Window,
};
use vgui::{
    click, create_store, next_auto_id, provide_context, show, use_context, Context, Css, NodeRef,
    ProviderGuard,
};

use super::button::ButtonClickHandler;

/// Called when a navigation selection is activated.
pub type NavigationActivateHandler = Rc<dyn Fn(&mut App)>;

/// Props for a tab column.
pub struct TabsProps {
    pub children: Vec<AnyElement>,
    pub style: Css,
}

/// Render the tab column.
pub fn tabs(props: TabsProps) -> AnyElement {
    let (store, _) = create_store(TabsRegistry::new());
    let registry = store.get();
    let inner = props
        .style
        .apply(gpui::div().flex().flex_col().children(props.children))
        .into_any_element();
    TabsScope { registry, inner }.into_any_element()
}

/// Registry shared by tab lists, triggers, and panels during layout.
///
/// Selection remains controlled by the host. The registry tracks the currently
/// rendered focus handles and panel IDs needed for roving focus and ARIA
/// relationships.
#[derive(Clone, Default)]
pub struct TabsRegistry {
    runtime: Rc<RefCell<TabsRuntime>>,
}

#[derive(Default)]
struct TabsRuntime {
    tabs: Vec<TabEntry>,
    panels: Vec<PanelEntry>,
}

struct TabEntry {
    value: Option<String>,
    active: bool,
    disabled: bool,
    focus: Option<FocusHandle>,
    activate: Option<NavigationActivateHandler>,
    controls: Rc<RefCell<Option<gpui::accesskit::NodeId>>>,
}

struct PanelEntry {
    value: String,
    node_id: gpui::accesskit::NodeId,
}

static TABS_CONTEXT: Context<TabsRegistry> = Context::new();

/// Return the nearest explicitly provided tabs registry.
pub fn use_tabs() -> Option<TabsRegistry> {
    use_context(&TABS_CONTEXT)
}

/// Provide a tabs registry while constructing an explicit tabs subtree.
pub fn provide_tabs(registry: TabsRegistry) -> ProviderGuard {
    provide_context(&TABS_CONTEXT, registry)
}

impl TabsRegistry {
    /// Create an empty registry outside a render scope.
    pub fn new() -> Self {
        Self::default()
    }

    fn begin_layout(&self) {
        let mut runtime = self.runtime.borrow_mut();
        runtime.tabs.clear();
        runtime.panels.clear();
    }

    fn register_tab(&self, entry: TabEntry) {
        self.runtime.borrow_mut().tabs.push(entry);
    }

    fn register_panel(&self, value: String, node_id: gpui::accesskit::NodeId) {
        self.runtime
            .borrow_mut()
            .panels
            .push(PanelEntry { value, node_id });
    }

    fn reconcile(&self, window: &Window) {
        let runtime = self.runtime.borrow();
        for (index, tab) in runtime.tabs.iter().enumerate() {
            let panel = tab
                .value
                .as_ref()
                .and_then(|value| runtime.panels.iter().find(|panel| &panel.value == value))
                .or_else(|| runtime.panels.get(index));
            *tab.controls.borrow_mut() = panel.map(|panel| panel.node_id);
        }

        let focused = runtime.tabs.iter().position(|tab| {
            tab.focus
                .as_ref()
                .is_some_and(|focus| focus.is_focused(window))
        });
        let selected = runtime
            .tabs
            .iter()
            .position(|tab| tab.active && !tab.disabled);
        let first_enabled = runtime.tabs.iter().position(|tab| !tab.disabled);
        let stop = focused.or(selected).or(first_enabled);
        for (index, tab) in runtime.tabs.iter().enumerate() {
            if let Some(focus) = &tab.focus {
                focus.clone().tab_stop(!tab.disabled && stop == Some(index));
            }
        }
    }

    fn move_focus(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        if event.keystroke.modifiers.modified() {
            return false;
        }
        let runtime = self.runtime.borrow();
        if runtime.tabs.is_empty() {
            return false;
        }
        let current = runtime.tabs.iter().position(|tab| {
            tab.focus
                .as_ref()
                .is_some_and(|focus| focus.is_focused(window))
        });

        match event.keystroke.key.as_str() {
            "left" | "right" | "up" | "down" | "home" | "end" => {
                let disabled: Vec<bool> = runtime.tabs.iter().map(|tab| tab.disabled).collect();
                let Some(target) = next_enabled_tab(&disabled, current, &event.keystroke.key)
                else {
                    return false;
                };
                let tab = &runtime.tabs[target];
                if let Some(activate) = &tab.activate {
                    activate(cx);
                }
                if let Some(focus) = &tab.focus {
                    window.focus(focus, cx);
                }
                cx.stop_propagation();
                true
            }
            "enter" | " " => {
                let index = current
                    .unwrap_or_else(|| runtime.tabs.iter().position(|tab| tab.active).unwrap_or(0));
                let tab = &runtime.tabs[index];
                if !tab.disabled {
                    if let Some(activate) = &tab.activate {
                        activate(cx);
                    }
                    cx.stop_propagation();
                }
                true
            }
            _ => false,
        }
    }
}

thread_local! {
    static LAYOUT_TABS: RefCell<Vec<TabsRegistry>> = const { RefCell::new(Vec::new()) };
}

fn layout_registry() -> Option<TabsRegistry> {
    LAYOUT_TABS.with(|stack| stack.borrow().last().cloned())
}

/// Pure roving-index calculation for horizontal and vertical tab keys.
/// Left/Up move backward, Right/Down move forward, and arrows wrap.
pub fn next_enabled_tab(disabled: &[bool], current: Option<usize>, key: &str) -> Option<usize> {
    let enabled: Vec<usize> = disabled
        .iter()
        .enumerate()
        .filter_map(|(index, disabled)| (!disabled).then_some(index))
        .collect();
    if enabled.is_empty() {
        return None;
    }
    match key {
        "home" => enabled.first().copied(),
        "end" => enabled.last().copied(),
        "left" | "up" => {
            let current = current.unwrap_or(enabled[0]);
            enabled
                .iter()
                .rev()
                .copied()
                .find(|&index| index < current)
                .or_else(|| enabled.last().copied())
        }
        "right" | "down" => {
            let current = current.unwrap_or(enabled[0]);
            enabled
                .iter()
                .copied()
                .find(|&index| index > current)
                .or_else(|| enabled.first().copied())
        }
        _ => None,
    }
}

/// Props for a tab list.
pub struct TabsListProps {
    pub children: Vec<AnyElement>,
    pub style: Css,
}

/// Render a tab list row with horizontal tab-list semantics.
pub fn tabs_list(props: TabsListProps) -> AnyElement {
    let (store, _) = create_store(TabsRegistry::new());
    let fallback = store.get();
    let effective = Rc::new(RefCell::new(None));
    let list = props.style.apply(
        div()
            .id(("vgui-base-tab-list", next_auto_id()))
            .role(Role::TabList)
            .aria_orientation(gpui::accesskit::Orientation::Horizontal)
            .flex()
            .flex_row()
            .children(props.children),
    );
    TabsListScope {
        fallback,
        effective,
        inner: list.into_any_element(),
    }
    .into_any_element()
}

/// Props for one controlled tab trigger.
pub struct TabsTriggerProps {
    pub active: bool,
    pub active_style: Css,
    pub inactive_style: Css,
    pub on_click: Option<ButtonClickHandler>,
    pub children: Vec<AnyElement>,
}

/// Optional value and disabled state for a tab trigger.
#[derive(Clone, Debug, Default)]
pub struct TabsTriggerOptions {
    /// Matches a [`tabs_content`] value. When omitted, panel association is
    /// positional for backwards-compatible tab lists.
    pub value: Option<String>,
    pub disabled: bool,
}

/// Render a controlled tab trigger with selection semantics and activation.
pub fn tabs_trigger(props: TabsTriggerProps) -> AnyElement {
    tabs_trigger_with_options(props, TabsTriggerOptions::default())
}

/// Render a controlled tab trigger with explicit panel value and disabled
/// behavior.
pub fn tabs_trigger_with_options(
    props: TabsTriggerProps,
    options: TabsTriggerOptions,
) -> AnyElement {
    let focus_ref = if vgui::__try_current() {
        let (store, _) = create_store(NodeRef::new());
        store.get()
    } else {
        NodeRef::new()
    };
    let active = props.active;
    let disabled = options.disabled;
    let activate = props
        .on_click
        .map(|handler| Rc::new(move |cx: &mut App| handler(cx)) as Rc<dyn Fn(&mut App)>);
    let click_handler = if disabled {
        None
    } else {
        activate
            .clone()
            .map(|activate| Box::new(move |cx: &mut App| activate(cx)) as ButtonClickHandler)
    };
    let key_context = Rc::new(RefCell::new(use_tabs()));
    let controls = Rc::new(RefCell::new(None));
    let bound = vgui::__bind_ref(&focus_ref);
    let focus = bound.then(|| focus_ref.focus_handle());
    let context = use_tabs();
    let trigger = selection_button(
        Role::Tab,
        active,
        props.active_style,
        props.inactive_style,
        None,
        click_handler,
        props.children,
        focus.clone(),
        Some(key_context.clone()),
    );
    TabParticipant {
        inner: trigger,
        kind: ParticipantKind::Tab {
            value: options.value,
            active,
            disabled,
            focus,
            activate,
            controls: controls.clone(),
            key_context,
        },
        context,
    }
    .into_any_element()
}

/// Render a tab panel. Inactive panels stay in the tree with `display: none`
/// so their value and stable ID remain registered.
pub fn tabs_content(
    value: impl Into<String>,
    active: bool,
    children: Vec<AnyElement>,
) -> AnyElement {
    let value = value.into();
    let mut panel = div()
        .id(("vgui-base-tab-panel", next_auto_id()))
        .role(Role::TabPanel)
        .flex()
        .flex_col()
        .children(children);
    if !active {
        panel.style().display = Some(gpui::Display::None);
    }
    TabParticipant {
        inner: panel,
        kind: ParticipantKind::Panel { value },
        context: use_tabs(),
    }
    .into_any_element()
}

struct TabsScope {
    registry: TabsRegistry,
    inner: AnyElement,
}

impl IntoElement for TabsScope {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TabsScope {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        self.registry.begin_layout();
        LAYOUT_TABS.with(|stack| stack.borrow_mut().push(self.registry.clone()));
        let layout_id = self.inner.request_layout(window, cx);
        LAYOUT_TABS.with(|stack| stack.borrow_mut().pop());
        self.registry.reconcile(window);
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.registry.reconcile(window);
        self.inner.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner.paint(window, cx);
    }
}

struct TabsListScope {
    fallback: TabsRegistry,
    effective: Rc<RefCell<Option<TabsRegistry>>>,
    inner: AnyElement,
}

impl IntoElement for TabsListScope {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TabsListScope {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let parent = layout_registry();
        let pushed = parent.is_none();
        let registry = parent.unwrap_or_else(|| self.fallback.clone());
        *self.effective.borrow_mut() = Some(registry.clone());
        if pushed {
            registry.begin_layout();
            LAYOUT_TABS.with(|stack| stack.borrow_mut().push(registry.clone()));
        }
        let layout_id = self.inner.request_layout(window, cx);
        if pushed {
            LAYOUT_TABS.with(|stack| stack.borrow_mut().pop());
        }
        registry.reconcile(window);
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(registry) = self.effective.borrow().as_ref() {
            registry.reconcile(window);
        }
        self.inner.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner.paint(window, cx);
    }
}

enum ParticipantKind {
    Tab {
        value: Option<String>,
        active: bool,
        disabled: bool,
        focus: Option<FocusHandle>,
        activate: Option<NavigationActivateHandler>,
        controls: Rc<RefCell<Option<gpui::accesskit::NodeId>>>,
        key_context: Rc<RefCell<Option<TabsRegistry>>>,
    },
    Panel {
        value: String,
    },
}

struct TabParticipant<E> {
    inner: E,
    kind: ParticipantKind,
    context: Option<TabsRegistry>,
}

impl<E: Element> IntoElement for TabParticipant<E> {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl<E: Element> Element for TabParticipant<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.inner.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn a11y_role(&self) -> Option<Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        self.inner.write_a11y_info(node);
        if let ParticipantKind::Tab {
            disabled, controls, ..
        } = &self.kind
        {
            if *disabled {
                node.set_disabled();
            }
            if let Some(controls) = controls.borrow().as_ref() {
                node.set_controls(vec![*controls]);
            }
        }
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        if let Some(registry) = layout_registry().or_else(|| self.context.clone()) {
            match &self.kind {
                ParticipantKind::Tab {
                    value,
                    active,
                    disabled,
                    focus,
                    activate,
                    controls,
                    key_context,
                } => {
                    *key_context.borrow_mut() = Some(registry.clone());
                    registry.register_tab(TabEntry {
                        value: value.clone(),
                        active: *active,
                        disabled: *disabled,
                        focus: focus.clone(),
                        activate: activate.clone(),
                        controls: controls.clone(),
                    });
                }
                ParticipantKind::Panel { value } => {
                    if let Some(id) = id {
                        registry.register_panel(value.clone(), accesskit_node_id(id));
                    }
                }
            }
        }
        self.inner.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner
            .prepaint(id, inspector_id, bounds, state, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner
            .paint(id, inspector_id, bounds, request, prepaint, window, cx);
    }
}

fn accesskit_node_id(id: &GlobalElementId) -> gpui::accesskit::NodeId {
    let mut hasher = std::hash::DefaultHasher::default();
    id.hash(&mut hasher);
    gpui::accesskit::NodeId(hasher.finish())
}

/// Props for a collapsible container.
pub struct CollapsibleProps {
    /// When false, the root children are omitted and the region is collapsed.
    pub open: bool,
    pub children: Vec<AnyElement>,
    pub style: Css,
}

pub fn collapsible(props: CollapsibleProps) -> AnyElement {
    let CollapsibleProps {
        open,
        children,
        style,
    } = props;
    let mut root = style.apply(
        div()
            .id(("vgui-base-collapsible", next_auto_id()))
            .role(Role::Details)
            .aria_expanded(open)
            .flex()
            .flex_col(),
    );
    if open {
        root = root.children(children);
    }
    root.into_any_element()
}

/// Props for collapsible content.
pub struct CollapsibleContentProps {
    pub open: bool,
    pub children: Vec<AnyElement>,
    pub style: Css,
}

/// Render content only while `open`.
pub fn collapsible_content(props: CollapsibleContentProps) -> AnyElement {
    let CollapsibleContentProps {
        open,
        children,
        style,
    } = props;
    show(
        open,
        style.apply(gpui::div().flex().flex_col().children(children)),
        gpui::Empty,
    )
    .into_any_element()
}

/// Props for a sidebar surface.
pub struct SidebarProps {
    pub children: Vec<AnyElement>,
    pub style: Css,
}

/// Render a navigation landmark.
pub fn sidebar(props: SidebarProps) -> AnyElement {
    props
        .style
        .apply(
            div()
                .id(("vgui-base-sidebar", next_auto_id()))
                .role(Role::Navigation)
                .flex()
                .flex_col()
                .children(props.children),
        )
        .into_any_element()
}

/// Width behavior for a controlled collapsible sidebar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarOptions {
    pub width: f32,
    pub collapsed_width: f32,
    pub collapsible: bool,
}

impl Default for SidebarOptions {
    fn default() -> Self {
        Self {
            width: 240.0,
            collapsed_width: 56.0,
            collapsible: true,
        }
    }
}

impl SidebarOptions {
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(0.0);
        self
    }

    pub fn collapsed_width(mut self, width: f32) -> Self {
        self.collapsed_width = width.max(0.0);
        self
    }

    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    pub fn active_width(&self, collapsed: bool) -> f32 {
        if collapsed && self.collapsible {
            self.collapsed_width
        } else {
            self.width
        }
    }
}

/// Optional presentation and interaction state for a sidebar item.
#[derive(Clone, Debug, Default)]
pub struct SidebarItemOptions {
    pub disabled: bool,
    pub badge: Option<String>,
    pub tooltip: Option<String>,
}

/// Props for a sidebar navigation button.
pub struct SidebarItemProps {
    pub label: String,
    pub icon: String,
    pub active: bool,
    pub active_style: Css,
    pub inactive_style: Css,
    pub hover_style: Css,
    pub inner_style: Css,
    pub on_click: Option<ButtonClickHandler>,
}

/// Render a sidebar navigation item with default options.
pub fn sidebar_item(props: SidebarItemProps) -> AnyElement {
    sidebar_item_with_options(props, SidebarItemOptions::default())
}

/// Render a sidebar navigation item with disabled and badge options.
pub fn sidebar_item_with_options(
    props: SidebarItemProps,
    options: SidebarItemOptions,
) -> AnyElement {
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(props.icon)
        .child(props.label);
    if let Some(badge) = options.badge {
        row = row.child(div().ml_auto().text_xs().child(badge));
    }
    let inner = props.inner_style.apply(row);
    let item = selection_button(
        Role::Button,
        props.active,
        props.active_style,
        props.inactive_style,
        Some(props.hover_style),
        if options.disabled {
            None
        } else {
            props.on_click
        },
        vec![inner.into_any_element()],
        None,
        None,
    );
    if let Some(text) = options.tooltip.filter(|text| !text.is_empty()) {
        super::overlay::hover_tooltip(item, text, Css::new(|_| {}))
    } else {
        item
    }
}

#[allow(clippy::too_many_arguments)]
fn selection_button(
    role: Role,
    selected: bool,
    selected_style: Css,
    unselected_style: Css,
    hover_style: Option<Css>,
    on_click: Option<ButtonClickHandler>,
    children: Vec<AnyElement>,
    focus: Option<FocusHandle>,
    key_registry: Option<Rc<RefCell<Option<TabsRegistry>>>>,
) -> AnyElement {
    let mut element = div()
        .id(("vgui-base-selection-button", next_auto_id()))
        .role(role)
        .tab_index(0)
        .aria_selected(selected)
        .children(children);
    element = if selected {
        selected_style.apply(element)
    } else {
        unselected_style.apply(element)
    };
    if let Some(hover_style) = hover_style {
        element = element.hover(move |style| hover_style.refine(style));
    }
    if let Some(on_click) = on_click {
        element = element.on_click(click(move |cx| on_click(cx)));
    }
    if let Some(focus) = focus {
        element = element.track_focus(&focus).focusable();
    }
    if let Some(registry) = key_registry {
        element = element.on_key_down(move |event, window, cx| {
            if let Some(registry) = registry.borrow().clone() {
                registry.move_focus(event, window, cx);
            }
        });
    }
    element.into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{ClickEvent, MouseButton};

    use super::*;
    use crate::test_support::run_headless;

    fn empty_css() -> Css {
        Css::new(|_| {})
    }

    #[test]
    fn closed_collapsible_omits_children_until_opened() {
        let open = Rc::new(Cell::new(false));
        let clicked = Rc::new(Cell::new(0));
        let render_open = open.clone();
        let render_clicked = clicked.clone();
        run_headless(
            move || {
                let clicked = render_clicked.clone();
                let probe = div()
                    .id(("collapsible-probe", 0u64))
                    .w(gpui::px(120.))
                    .h(gpui::px(30.))
                    .on_click(move |_: &ClickEvent, _, _| clicked.set(clicked.get() + 1))
                    .into_any_element();
                collapsible(CollapsibleProps {
                    open: render_open.get(),
                    children: vec![probe],
                    style: empty_css(),
                })
            },
            |win| {
                win.draw();
                win.click(10., 10.);
                assert_eq!(clicked.get(), 0);

                open.set(true);
                win.draw();
                win.mouse_down_button(10., 10., MouseButton::Left, 1);
                win.mouse_up_button(10., 10., MouseButton::Left, 1);
                assert_eq!(clicked.get(), 1);
            },
        );
    }
}
