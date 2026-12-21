//! Programmatic AccessKit layer.
//!
//! The `view!` macro resolves string `role="..."` attributes directly onto
//! elements (see [`crate::aria`]). This module serves code that builds
//! elements imperatively: [`AccessibleNode`] is a typed description of an
//! accessible node's role and states that can be applied to any stateful
//! element, and [`A11yAction`] bridges the subset of `accesskit::Action` an
//! app can respond to (click, focus, expand/collapse, increment/decrement and
//! scroll-into-view) onto gpui's assistive-technology action dispatch.
//!
//! ```ignore
//! use gpui::{div, InteractiveElement, StatefulInteractiveElement};
//! use vgui::a11y::{AccessibleNode, A11yAction};
//!
//! let node = AccessibleNode::button("Submit");
//! node.apply_to(div().id(("submit", vgui::next_auto_id())))
//!     .on_a11y_action(A11yAction::Click, |_window, _cx| {
//!         // activate on assistive-tech click
//!     });
//! ```

use gpui::accesskit::{
    self, AutoComplete, HasPopup, Invalid, Live, Node, Role, SortDirection, Toggled,
};
use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, InteractiveElement,
    IntoElement, LayoutId, ParentElement, StatefulInteractiveElement, StyleRefinement, Styled,
    Window,
};

/// Additional AccessKit state applied after an element's own accessibility
/// information has been written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct A11yExtensions {
    label: Option<String>,
    description: Option<String>,
    keyshortcuts: Option<String>,
    selected: Option<bool>,
    expanded: Option<bool>,
    toggled: Option<Toggled>,
    numeric_value: Option<f64>,
    min_numeric_value: Option<f64>,
    max_numeric_value: Option<f64>,
    numeric_value_step: Option<f64>,
    value: Option<String>,
    placeholder: Option<String>,
    orientation: Option<accesskit::Orientation>,
    level: Option<usize>,
    position_in_set: Option<usize>,
    size_of_set: Option<usize>,
    row_index: Option<usize>,
    column_index: Option<usize>,
    row_count: Option<usize>,
    column_count: Option<usize>,
    live: Option<Live>,
    live_atomic: Option<bool>,
    busy: Option<bool>,
    modal: Option<bool>,
    hidden: Option<bool>,
    required: Option<bool>,
    read_only: Option<bool>,
    disabled: Option<bool>,
    invalid: Option<Invalid>,
    multiselectable: Option<bool>,
    auto_complete: Option<AutoComplete>,
    has_popup: Option<HasPopup>,
    row_span: Option<usize>,
    column_span: Option<usize>,
    language: Option<String>,
    role_description: Option<String>,
    tooltip: Option<String>,
    sort_direction: Option<SortDirection>,
}

impl A11yExtensions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn label(mut self, value: impl Into<String>) -> Self {
        self.label = Some(value.into());
        self
    }

    pub fn description(mut self, value: impl Into<String>) -> Self {
        self.description = Some(value.into());
        self
    }

    pub fn keyshortcuts(mut self, value: impl Into<String>) -> Self {
        self.keyshortcuts = Some(value.into());
        self
    }

    pub fn selected(mut self, value: bool) -> Self {
        self.selected = Some(value);
        self
    }

    pub fn expanded(mut self, value: bool) -> Self {
        self.expanded = Some(value);
        self
    }

    pub fn toggled(mut self, value: Toggled) -> Self {
        self.toggled = Some(value);
        self
    }

    pub fn numeric_value(mut self, value: f64) -> Self {
        self.numeric_value = Some(value);
        self
    }

    pub fn min_numeric_value(mut self, value: f64) -> Self {
        self.min_numeric_value = Some(value);
        self
    }

    pub fn max_numeric_value(mut self, value: f64) -> Self {
        self.max_numeric_value = Some(value);
        self
    }

    pub fn numeric_value_step(mut self, value: f64) -> Self {
        self.numeric_value_step = Some(value);
        self
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn placeholder(mut self, value: impl Into<String>) -> Self {
        self.placeholder = Some(value.into());
        self
    }

    pub fn orientation(mut self, value: accesskit::Orientation) -> Self {
        self.orientation = Some(value);
        self
    }

    pub fn level(mut self, value: usize) -> Self {
        self.level = Some(value);
        self
    }

    pub fn position_in_set(mut self, value: usize) -> Self {
        self.position_in_set = Some(value);
        self
    }

    pub fn size_of_set(mut self, value: usize) -> Self {
        self.size_of_set = Some(value);
        self
    }

    pub fn row_index(mut self, value: usize) -> Self {
        self.row_index = Some(value);
        self
    }

    pub fn column_index(mut self, value: usize) -> Self {
        self.column_index = Some(value);
        self
    }

    pub fn row_count(mut self, value: usize) -> Self {
        self.row_count = Some(value);
        self
    }

    pub fn column_count(mut self, value: usize) -> Self {
        self.column_count = Some(value);
        self
    }

    pub fn live(mut self, value: Live) -> Self {
        self.live = Some(value);
        self
    }
    pub fn live_atomic(mut self, value: bool) -> Self {
        self.live_atomic = Some(value);
        self
    }

    pub fn busy(mut self, value: bool) -> Self {
        self.busy = Some(value);
        self
    }

    pub fn modal(mut self, value: bool) -> Self {
        self.modal = Some(value);
        self
    }

    pub fn hidden(mut self, value: bool) -> Self {
        self.hidden = Some(value);
        self
    }

    pub fn required(mut self, value: bool) -> Self {
        self.required = Some(value);
        self
    }

    pub fn read_only(mut self, value: bool) -> Self {
        self.read_only = Some(value);
        self
    }

    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = Some(value);
        self
    }

    pub fn invalid(mut self, value: Option<Invalid>) -> Self {
        self.invalid = value;
        self
    }

    pub fn multiselectable(mut self, value: bool) -> Self {
        self.multiselectable = Some(value);
        self
    }

    pub fn auto_complete(mut self, value: AutoComplete) -> Self {
        self.auto_complete = Some(value);
        self
    }

    pub fn has_popup(mut self, value: HasPopup) -> Self {
        self.has_popup = Some(value);
        self
    }

    pub fn row_span(mut self, value: usize) -> Self {
        self.row_span = Some(value);
        self
    }

    pub fn column_span(mut self, value: usize) -> Self {
        self.column_span = Some(value);
        self
    }

    pub fn language(mut self, value: impl Into<String>) -> Self {
        self.language = Some(value.into());
        self
    }

    pub fn role_description(mut self, value: impl Into<String>) -> Self {
        self.role_description = Some(value.into());
        self
    }

    pub fn tooltip(mut self, value: impl Into<String>) -> Self {
        self.tooltip = Some(value.into());
        self
    }

    pub fn sort_direction(mut self, value: SortDirection) -> Self {
        self.sort_direction = Some(value);
        self
    }
    /// Write only the properties explicitly configured on this value.
    pub fn write_to_node(&self, node: &mut Node) {
        write_optional(&self.label, |value| node.set_label(value.clone()));
        write_optional(&self.description, |value| {
            node.set_description(value.clone())
        });
        write_optional(&self.keyshortcuts, |value| {
            node.set_keyboard_shortcut(value.clone())
        });
        if let Some(value) = self.selected {
            node.set_selected(value);
        }
        if let Some(value) = self.expanded {
            node.set_expanded(value);
        }
        if let Some(value) = self.toggled {
            node.set_toggled(value);
        }
        if let Some(value) = self.numeric_value {
            node.set_numeric_value(value);
        }
        if let Some(value) = self.min_numeric_value {
            node.set_min_numeric_value(value);
        }
        if let Some(value) = self.max_numeric_value {
            node.set_max_numeric_value(value);
        }
        if let Some(value) = self.numeric_value_step {
            node.set_numeric_value_step(value);
        }
        write_optional(&self.value, |value| node.set_value(value.clone()));
        write_optional(&self.placeholder, |value| {
            node.set_placeholder(value.clone())
        });
        if let Some(value) = self.orientation {
            node.set_orientation(value);
        }
        if let Some(value) = self.level {
            node.set_level(value);
        }
        if let Some(value) = self.position_in_set {
            node.set_position_in_set(value);
        }
        if let Some(value) = self.size_of_set {
            node.set_size_of_set(value);
        }
        if let Some(value) = self.row_index {
            node.set_row_index(value);
        }
        if let Some(value) = self.column_index {
            node.set_column_index(value);
        }
        if let Some(value) = self.row_count {
            node.set_row_count(value);
        }
        if let Some(value) = self.column_count {
            node.set_column_count(value);
        }
        if let Some(value) = self.live {
            node.set_live(value);
        }
        set_flag(
            node,
            self.live_atomic,
            Node::set_live_atomic,
            Node::clear_live_atomic,
        );
        set_flag(node, self.busy, Node::set_busy, Node::clear_busy);
        set_flag(node, self.modal, Node::set_modal, Node::clear_modal);
        set_flag(node, self.hidden, Node::set_hidden, Node::clear_hidden);
        set_flag(
            node,
            self.required,
            Node::set_required,
            Node::clear_required,
        );
        set_flag(
            node,
            self.read_only,
            Node::set_read_only,
            Node::clear_read_only,
        );
        set_flag(
            node,
            self.disabled,
            Node::set_disabled,
            Node::clear_disabled,
        );
        if let Some(value) = self.invalid {
            node.set_invalid(value);
        }
        set_flag(
            node,
            self.multiselectable,
            Node::set_multiselectable,
            Node::clear_multiselectable,
        );
        if let Some(value) = self.auto_complete {
            node.set_auto_complete(value);
        }
        if let Some(value) = self.has_popup {
            node.set_has_popup(value);
        }
        if let Some(value) = self.row_span {
            node.set_row_span(value);
        }
        if let Some(value) = self.column_span {
            node.set_column_span(value);
        }
        write_optional(&self.language, |value| node.set_language(value.clone()));
        write_optional(&self.role_description, |value| {
            node.set_role_description(value.clone())
        });
        write_optional(&self.tooltip, |value| node.set_tooltip(value.clone()));
        if let Some(value) = self.sort_direction {
            node.set_sort_direction(value);
        }
    }
}

fn write_optional<T>(value: &Option<T>, mut write: impl FnMut(&T)) {
    if let Some(value) = value {
        write(value);
    }
}

fn set_flag(node: &mut Node, value: Option<bool>, set: fn(&mut Node), clear: fn(&mut Node)) {
    match value {
        Some(true) => set(node),
        Some(false) => clear(node),
        None => {}
    }
}

/// An element wrapper that contributes [`A11yExtensions`] without erasing its
/// identity, focus handling, children, layout state, or painting behavior.
pub struct A11yElement<E> {
    inner: E,
    extensions: A11yExtensions,
}

impl<E> A11yElement<E> {
    pub fn new(inner: E, extensions: A11yExtensions) -> Self {
        Self { inner, extensions }
    }

    pub fn extensions(&self) -> &A11yExtensions {
        &self.extensions
    }
}

impl<E> IntoElement for A11yElement<E>
where
    E: Element,
{
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl<E> Element for A11yElement<E>
where
    E: Element,
{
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

    fn write_a11y_info(&self, node: &mut Node) {
        self.inner.write_a11y_info(node);
        self.extensions.write_to_node(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut gpui::A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(prepaint, builder);
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: gpui::Bounds<gpui::Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: gpui::Bounds<gpui::Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        );
    }
}

impl<E> InteractiveElement for A11yElement<E>
where
    E: InteractiveElement,
{
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.inner.interactivity()
    }
}

impl<E> StatefulInteractiveElement for A11yElement<E> where E: StatefulInteractiveElement {}

impl<E> ParentElement for A11yElement<E>
where
    E: ParentElement,
{
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.inner.extend(elements);
    }
}

impl<E> Styled for A11yElement<E>
where
    E: Styled,
{
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner.style()
    }
}

/// Capture the AccessKit node produced by an element without requiring the
/// platform accessibility bridge to be initialized.
pub struct A11yProbe<E> {
    inner: E,
    node: std::rc::Rc<std::cell::RefCell<Option<Node>>>,
}

impl<E> A11yProbe<E> {
    pub fn new(inner: E) -> Self {
        Self {
            inner,
            node: std::rc::Rc::new(std::cell::RefCell::new(None)),
        }
    }

    pub fn captured(&self) -> Option<Node> {
        self.node.borrow().clone()
    }
}

impl<E> IntoElement for A11yProbe<E>
where
    E: Element,
{
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl<E> Element for A11yProbe<E>
where
    E: Element,
{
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

    fn write_a11y_info(&self, node: &mut Node) {
        self.inner.write_a11y_info(node);
        *self.node.borrow_mut() = Some(node.clone());
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut gpui::A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(prepaint, builder);
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<gpui::Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<gpui::Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        );
    }
}

impl<E> InteractiveElement for A11yProbe<E>
where
    E: InteractiveElement,
{
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.inner.interactivity()
    }
}

impl<E> StatefulInteractiveElement for A11yProbe<E> where E: StatefulInteractiveElement {}

impl<E> ParentElement for A11yProbe<E>
where
    E: ParentElement,
{
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.inner.extend(elements);
    }
}

impl<E> Styled for A11yProbe<E>
where
    E: Styled,
{
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner.style()
    }
}

/// Priority of a persistent live-region container.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiveRegionPriority {
    Off,
    #[default]
    Polite,
    Assertive,
}

impl LiveRegionPriority {
    pub fn role(self) -> Option<Role> {
        match self {
            Self::Off => None,
            Self::Polite => Some(Role::Status),
            Self::Assertive => Some(Role::Alert),
        }
    }

    pub fn live(self) -> Live {
        match self {
            Self::Off => Live::Off,
            Self::Polite => Live::Polite,
            Self::Assertive => Live::Assertive,
        }
    }
}

/// A permanently mounted live region. Keep the same element identity across
/// renders and change only its children when announcements change.
pub fn live_region(
    id: impl Into<ElementId>,
    priority: LiveRegionPriority,
    content: impl IntoElement,
) -> impl IntoElement {
    let extensions = A11yExtensions::new()
        .live(priority.live())
        .live_atomic(true)
        .busy(false);
    let region = gpui::div().id(id);
    let region = match priority.role() {
        Some(role) => gpui::StatefulInteractiveElement::role(region, role),
        None => region,
    };
    A11yElement::new(region, extensions).child(content)
}

/// A polite status region suitable for transient component messages.
pub fn status_region(id: impl Into<ElementId>, content: impl IntoElement) -> impl IntoElement {
    live_region(id, LiveRegionPriority::Polite, content)
}

/// An assertive alert region. Use sparingly for urgent interruptions.
pub fn alert_region(id: impl Into<ElementId>, content: impl IntoElement) -> impl IntoElement {
    live_region(id, LiveRegionPriority::Assertive, content)
}

/// Apply additional accessibility state to a concrete stateful element.
pub fn with_a11y_extensions<E>(el: E, extensions: A11yExtensions) -> A11yElement<E>
where
    E: Element,
{
    A11yElement::new(el, extensions)
}

/// The assistive-technology actions vgui exposes a typed handler for.
///
/// Each variant maps to one `accesskit::Action`; use
/// [`accesskit_action`](A11yAction::accesskit_action) for the raw value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A11yAction {
    Click,
    Focus,
    Blur,
    Expand,
    Collapse,
    Increment,
    Decrement,
    ScrollIntoView,
}

impl A11yAction {
    /// The underlying [`accesskit::Action`].
    pub fn accesskit_action(self) -> accesskit::Action {
        match self {
            A11yAction::Click => accesskit::Action::Click,
            A11yAction::Focus => accesskit::Action::Focus,
            A11yAction::Blur => accesskit::Action::Blur,
            A11yAction::Expand => accesskit::Action::Expand,
            A11yAction::Collapse => accesskit::Action::Collapse,
            A11yAction::Increment => accesskit::Action::Increment,
            A11yAction::Decrement => accesskit::Action::Decrement,
            A11yAction::ScrollIntoView => accesskit::Action::ScrollIntoView,
        }
    }
}

/// A typed, reusable description of an accessible node: its role plus the
/// common states and labels assistive technology reads.
#[derive(Clone, Debug, Default)]
pub struct AccessibleNode {
    role: Role,
    label: Option<String>,
    description: Option<String>,
    toggled: Option<Toggled>,
    expanded: Option<bool>,
    selected: Option<bool>,
    focusable: bool,
}

impl AccessibleNode {
    /// A node with an explicit role.
    pub fn new(role: Role) -> Self {
        Self {
            role,
            ..Default::default()
        }
    }

    /// A `Button` node labelled `label`.
    pub fn button(label: impl Into<String>) -> Self {
        Self::new(Role::Button).label(label)
    }

    /// A `CheckBox`/toggle node with the given pressed state.
    pub fn checkbox(label: impl Into<String>, checked: bool) -> Self {
        Self::new(Role::CheckBox)
            .label(label)
            .toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            })
            .focusable()
    }

    /// Set the accessible name.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set the accessible description (longer help text).
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the toggle state (checkbox / switch).
    pub fn toggled(mut self, toggled: Toggled) -> Self {
        self.toggled = Some(toggled);
        self
    }

    /// Set the expanded state (disclosure / tree item / combobox).
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Set the selected state (list / tab / gridcell).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Mark the node focusable by assistive technology / keyboard.
    pub fn focusable(mut self) -> Self {
        self.focusable = true;
        self
    }

    /// The node's role.
    pub fn role(&self) -> Role {
        self.role
    }

    /// Apply this node's role, labels and states to a stateful element.
    pub fn apply_to<E>(&self, el: E) -> E
    where
        E: StatefulInteractiveElement,
    {
        let mut el = el;
        if self.role != Role::GenericContainer {
            el = el.role(self.role);
        }
        if let Some(label) = &self.label {
            el = el.aria_label(label.clone());
        }
        if let Some(description) = &self.description {
            el = el.aria_description(description.clone());
        }
        if let Some(toggled) = self.toggled {
            el = el.aria_toggled(toggled);
        }
        if let Some(expanded) = self.expanded {
            el = el.aria_expanded(expanded);
        }
        if let Some(selected) = self.selected {
            el = el.aria_selected(selected);
        }
        if self.focusable {
            el = el.focusable();
        }
        el
    }
}

/// Register a typed handler for one assistive-technology [`A11yAction`] on a
/// stateful element. The raw `ActionData` is intentionally not exposed: these
/// actions carry no payload.
pub fn on_accessible_action<E, F>(el: E, action: A11yAction, mut handler: F) -> E
where
    E: StatefulInteractiveElement,
    F: FnMut(&mut Window, &mut App) + 'static,
{
    el.on_a11y_action(action.accesskit_action(), move |_data, window, cx| {
        handler(window, cx);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_map_to_accesskit() {
        assert_eq!(
            A11yAction::Click.accesskit_action(),
            accesskit::Action::Click
        );
        assert_eq!(
            A11yAction::Expand.accesskit_action(),
            accesskit::Action::Expand
        );
        assert_eq!(
            A11yAction::ScrollIntoView.accesskit_action(),
            accesskit::Action::ScrollIntoView
        );
        assert_eq!(
            A11yAction::Decrement.accesskit_action(),
            accesskit::Action::Decrement
        );
    }

    #[test]
    fn node_records_states() {
        let node = AccessibleNode::checkbox("Agree", true).expanded(false);
        assert_eq!(node.role(), Role::CheckBox);
        assert_eq!(node.toggled, Some(Toggled::True));
        assert_eq!(node.selected, None);
        assert_eq!(node.expanded, Some(false));
        assert!(node.focusable);
    }

    /// Applying a node with an AccessKit action to an element must draw.
    #[test]
    fn live_regions_are_atomic_and_have_expected_roles() {
        let polite = A11yExtensions::new()
            .live(LiveRegionPriority::Polite.live())
            .live_atomic(true)
            .busy(false);
        assert_eq!(polite.live, Some(Live::Polite));
        assert_eq!(polite.live_atomic, Some(true));
        assert_eq!(polite.busy, Some(false));
        assert_eq!(LiveRegionPriority::Polite.role(), Some(Role::Status));
        assert_eq!(LiveRegionPriority::Assertive.role(), Some(Role::Alert));
        assert_eq!(LiveRegionPriority::Off.role(), None);

        let assertive = A11yExtensions::new().live(LiveRegionPriority::Assertive.live());
        assert_eq!(assertive.live, Some(Live::Assertive));
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn accessible_element_draws() {
        use crate::reactive::next_auto_id;
        use gpui::{div, InteractiveElement, IntoElement, Styled};

        crate::headless::run_headless(
            || {
                let node = AccessibleNode::button("OK");
                let el = node.apply_to(div().id(("ok", next_auto_id())));
                let el = on_accessible_action(el, A11yAction::Click, |_w, _cx| {});
                el.w(gpui::px(40.)).h(gpui::px(40.)).into_any_element()
            },
            |win| {
                win.draw();
            },
        );
    }
}
