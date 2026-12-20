//! Toast data, managed auto-dismissal and portal viewport behavior.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    accesskit::Role, AnyElement, App, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement,
};
use vgui::{create_store, next_auto_id, portal, Css, SetStore, Store, TimeoutHandle};

use super::button::{button, ButtonProps, ButtonStyles};

/// Semantic tone controlling toast styling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ToastTone {
    #[default]
    Default,
    Success,
    Info,
    Warning,
    Error,
}

/// Called with the id of the activated toast.
pub type ToastClickHandler = Rc<dyn Fn(u64, &mut App)>;

/// Optional action rendered beside the dismiss control.
#[derive(Clone)]
pub struct ToastAction {
    pub label: String,
    pub on_click: ToastClickHandler,
}

impl std::fmt::Debug for ToastAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToastAction")
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

/// One toast row supplied to the legacy controlled viewport.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastEntry {
    pub id: u64,
    pub title: String,
    pub description: Option<String>,
    pub destructive: bool,
}

/// A managed toast, including presentation and lifetime options.
#[derive(Clone)]
pub struct ToastItem {
    pub id: u64,
    pub title: String,
    pub description: Option<String>,
    pub tone: ToastTone,
    pub action: Option<ToastAction>,
    pub options: ToastOptions,
}

impl ToastItem {
    /// Create a toast with default options.
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            description: None,
            tone: ToastTone::Default,
            action: None,
            options: ToastOptions::default(),
        }
    }

    /// Set the description.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the semantic tone.
    pub fn tone(mut self, tone: ToastTone) -> Self {
        self.tone = tone;
        self
    }

    /// Mark the toast as an error.
    pub fn destructive(mut self) -> Self {
        self.tone = ToastTone::Error;
        self
    }

    /// Attach an action.
    pub fn action(
        mut self,
        label: impl Into<String>,
        on_click: impl Fn(u64, &mut App) + 'static,
    ) -> Self {
        self.action = Some(ToastAction {
            label: label.into(),
            on_click: Rc::new(on_click),
        });
        self
    }

    /// Replace all lifetime/position options.
    pub fn options(mut self, options: ToastOptions) -> Self {
        self.options = options;
        self
    }

    /// Override the auto-dismiss duration. `None` keeps the toast until closed.
    pub fn duration(mut self, duration: Option<Duration>) -> Self {
        self.options.duration = duration;
        self
    }

    /// Convert to the legacy controlled entry.
    pub fn to_entry(&self) -> ToastEntry {
        ToastEntry {
            id: self.id,
            title: self.title.clone(),
            description: self.description.clone(),
            destructive: self.tone == ToastTone::Error,
        }
    }
}

impl std::fmt::Debug for ToastItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToastItem")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("description", &self.description)
            .field("tone", &self.tone)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

/// Viewport corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ToastPosition {
    TopLeft,
    TopCenter,
    #[default]
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

/// Per-toast lifetime and dismissal options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastOptions {
    /// Defaults to five seconds. `None` disables auto-dismissal.
    pub duration: Option<Duration>,
    pub position: ToastPosition,
    pub closable: bool,
}

impl Default for ToastOptions {
    fn default() -> Self {
        Self {
            duration: Some(Duration::from_secs(5)),
            position: ToastPosition::TopRight,
            closable: true,
        }
    }
}

/// Dismiss callback receiving the toast id.
pub type DismissToast = Rc<dyn Fn(u64, &mut App)>;
/// Stateless style factory used for each toast row.
pub type ToastCss = Rc<dyn Fn() -> Css>;
/// Tone-dependent style factory.
pub type ToastVariantCss = Rc<dyn Fn(ToastTone) -> Css>;

fn empty_css() -> Css {
    Css::new(|_| {})
}

/// Visual slots for the viewport and each toast row.
pub struct ToastStyles {
    /// Outer toast container (width, stacking and card layout).
    pub viewport: Css,
    /// Card surface for each tone.
    pub card: ToastVariantCss,
    /// Header row containing title and controls.
    pub header: ToastCss,
    /// Title content for each tone.
    pub title: ToastVariantCss,
    /// Close button.
    pub close: ToastCss,
    /// Optional description text.
    pub description: ToastCss,
    /// Action button.
    pub action: ToastCss,
    /// Close icon content, called once per toast.
    pub close_icon: Rc<dyn Fn() -> AnyElement>,
}

impl Default for ToastStyles {
    fn default() -> Self {
        Self {
            viewport: empty_css(),
            card: Rc::new(|_| empty_css()),
            header: Rc::new(empty_css),
            title: Rc::new(|_| empty_css()),
            close: Rc::new(empty_css),
            description: Rc::new(empty_css),
            action: Rc::new(empty_css),
            close_icon: Rc::new(|| gpui::Empty.into_any_element()),
        }
    }
}

/// Props for [`toast_viewport`].
pub struct ToastViewportProps {
    pub toasts: Vec<ToastEntry>,
    pub on_dismiss: DismissToast,
    pub styles: ToastStyles,
}

/// Render active legacy toasts. Host-controlled entries do not auto-dismiss.
pub fn toast_viewport(props: ToastViewportProps) -> AnyElement {
    let items = props
        .toasts
        .into_iter()
        .map(|entry| ToastItem {
            id: entry.id,
            title: entry.title,
            description: entry.description,
            tone: if entry.destructive {
                ToastTone::Error
            } else {
                ToastTone::Default
            },
            action: None,
            options: ToastOptions {
                duration: None,
                ..ToastOptions::default()
            },
        })
        .collect();
    managed_toast_viewport(ManagedToastViewportProps {
        toasts: items,
        on_dismiss: props.on_dismiss,
        styles: props.styles,
        region: ToastLiveRegion::default(),
    })
}

/// Small LiveRegion integration boundary. A11yF's persistent LiveRegion can
/// replace the status role here without changing manager/timer behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToastLiveRegion {
    /// Keep the polite region mounted when its contents are empty.
    pub persistent_polite: bool,
}

impl Default for ToastLiveRegion {
    fn default() -> Self {
        Self {
            persistent_polite: true,
        }
    }
}

/// Props for [`managed_toast_viewport`].
pub struct ManagedToastViewportProps {
    pub toasts: Vec<ToastItem>,
    pub on_dismiss: DismissToast,
    pub styles: ToastStyles,
    pub region: ToastLiveRegion,
}

/// Reactive toast collection, id allocator and one timer per live id.
#[derive(Clone)]
pub struct ToastManager {
    toasts: Store<Vec<ToastItem>>,
    set_toasts: SetStore<Vec<ToastItem>>,
    next_id: Rc<RefCell<u64>>,
    timers: Rc<RefCell<Vec<(u64, TimeoutHandle)>>>,
}

impl Default for ToastManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastManager {
    /// Create an empty manager inside a vgui render scope.
    pub fn new() -> Self {
        let (toasts, set_toasts) = create_store(Vec::new());
        Self {
            toasts,
            set_toasts,
            next_id: Rc::new(RefCell::new(1)),
            timers: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// Current toast list, tracked during rendering.
    pub fn toasts(&self) -> Vec<ToastItem> {
        self.toasts.get()
    }

    /// Allocate an id and append a toast.
    pub fn push(&self, mut toast: ToastItem, cx: &mut App) -> u64 {
        let id = {
            let mut next = self.next_id.borrow_mut();
            let id = *next;
            *next = next.wrapping_add(1).max(1);
            id
        };
        toast.id = id;
        self.set_toasts.update(cx, |items| items.push(toast));
        id
    }

    /// Push a caller-allocated entry. Returns `false` when its id already exists.
    pub fn push_with_id(&self, toast: ToastItem, cx: &mut App) -> bool {
        if self
            .toasts
            .get_with(cx)
            .iter()
            .any(|item| item.id == toast.id)
        {
            return false;
        }
        let id = toast.id;
        let next_id = self.next_id.borrow().max(id.saturating_add(1));
        *self.next_id.borrow_mut() = next_id;
        self.set_toasts.update(cx, |items| items.push(toast));
        true
    }

    /// Dismiss one toast and cancel its timer.
    pub fn dismiss(&self, id: u64, cx: &mut App) {
        self.cancel_timer(id);
        self.set_toasts
            .update(cx, |items| items.retain(|item| item.id != id));
    }

    /// Remove every toast and cancel all timers.
    pub fn clear(&self, cx: &mut App) {
        self.timers.borrow_mut().clear();
        self.set_toasts.set(cx, Vec::new());
    }

    /// Update a toast in place. Timers are not restarted for content changes;
    /// changing `options.duration` rearms that id once.
    pub fn update(&self, id: u64, update: impl FnOnce(&mut ToastItem), cx: &mut App) {
        let previous_duration = self
            .toasts
            .get_with(cx)
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.options.duration);
        let Some(previous_duration) = previous_duration else {
            return;
        };
        let mut update = Some(update);
        self.set_toasts.update(cx, |items| {
            if let Some(item) = items.iter_mut().find(|item| item.id == id) {
                update.take().expect("toast update once")(item);
            }
        });
        let next_duration = self
            .toasts
            .get_with(cx)
            .iter()
            .find(|item| item.id == id)
            .and_then(|item| item.options.duration);
        if previous_duration != next_duration {
            self.cancel_timer(id);
        }
    }

    fn cancel_timer(&self, id: u64) {
        self.timers
            .borrow_mut()
            .retain(|(candidate, _)| *candidate != id);
    }

    fn arm_timer(&self, id: u64, duration: Duration) {
        let manager = self.clone();
        let handle = vgui::set_timeout(
            move |cx| {
                manager
                    .timers
                    .borrow_mut()
                    .retain(|(candidate, _)| *candidate != id);
                cx.update(|cx| {
                    manager
                        .set_toasts
                        .update(cx, |items| items.retain(|item| item.id != id));
                });
            },
            duration,
        );
        self.timers.borrow_mut().push((id, handle));
    }

    /// Render the managed viewport. Timers are armed at most once per live id.
    pub fn viewport(&self, styles: ToastStyles) -> AnyElement {
        let toasts = self.toasts();
        for toast in &toasts {
            let armed = self.timers.borrow().iter().any(|(id, _)| *id == toast.id);
            if let Some(duration) = toast.options.duration {
                if !armed {
                    self.arm_timer(toast.id, duration);
                }
            }
        }
        let manager = self.clone();
        managed_toast_viewport(ManagedToastViewportProps {
            toasts,
            on_dismiss: Rc::new(move |id, cx| manager.dismiss(id, cx)),
            styles,
            region: ToastLiveRegion::default(),
        })
    }
}

/// Render toast items with host-controlled dismissal.
pub fn managed_toast_viewport(props: ManagedToastViewportProps) -> AnyElement {
    let ManagedToastViewportProps {
        toasts,
        on_dismiss,
        styles,
        region,
    } = props;
    let ToastStyles {
        viewport,
        card,
        header,
        title,
        close,
        description,
        action,
        close_icon,
    } = styles;

    let mut polite = gpui::div()
        .id(("toast-status", next_auto_id()))
        .role(Role::Status);
    let mut assertive = gpui::div().id(("toast-alerts", next_auto_id()));
    for toast in toasts {
        let on_dismiss = on_dismiss.clone();
        let id = toast.id;
        let tone = toast.tone;

        let title_element = title(tone).apply(gpui::div().child(toast.title));
        let mut header_element = header().apply(gpui::div().child(title_element));
        if let Some(action_item) = toast.action {
            let handler = action_item.on_click.clone();
            let action = button(ButtonProps {
                disabled: false,
                accessibility_label: Some(action_item.label.clone().into()),
                selected: false,
                styles: ButtonStyles {
                    base: action(),
                    ..ButtonStyles::default()
                },
                on_click: Some(Box::new(move |cx| handler(id, cx))),
                children: vec![gpui::SharedString::from(action_item.label).into_any_element()],
            });
            header_element = header_element.child(action);
        }
        if toast.options.closable {
            let dismiss = button(ButtonProps {
                disabled: false,
                accessibility_label: Some("Dismiss notification".into()),
                selected: false,
                styles: ButtonStyles {
                    base: close(),
                    ..ButtonStyles::default()
                },
                on_click: Some(Box::new(move |cx| on_dismiss(id, cx))),
                children: vec![close_icon()],
            });
            header_element = header_element.child(dismiss);
        }

        let mut card_element = gpui::div()
            .id(("toast-card", next_auto_id()))
            .child(header_element);
        if let Some(text) = toast.description {
            card_element = card_element.child(description().apply(gpui::div().child(text)));
        }
        card_element = position_style(toast.options.position)
            .apply(card(tone).apply(viewport.clone().apply(card_element)));
        if tone == ToastTone::Error {
            card_element = card_element.role(Role::Alert);
            assertive = assertive.child(card_element);
        } else {
            polite = polite.child(card_element);
        }
    }

    let mut layer = gpui::div().child(polite);
    if !region.persistent_polite {
        // The default path keeps the empty status mount; this branch exists so
        // a host can explicitly opt out when supplying its own LiveRegion.
        layer = gpui::div();
    }
    layer = layer.child(assertive);
    portal(layer, 200)
}

fn position_style(position: ToastPosition) -> Css {
    match position {
        ToastPosition::TopLeft => vgui::css! {
            position: absolute; top: 16px; left: 16px;
        },
        ToastPosition::TopCenter => vgui::css! {
            position: absolute; top: 16px; left: 50%;
        },
        ToastPosition::TopRight => vgui::css! {
            position: absolute; top: 16px; right: 16px;
        },
        ToastPosition::BottomLeft => vgui::css! {
            position: absolute; bottom: 16px; left: 16px;
        },
        ToastPosition::BottomCenter => vgui::css! {
            position: absolute; bottom: 16px; left: 50%;
        },
        ToastPosition::BottomRight => vgui::css! {
            position: absolute; bottom: 16px; right: 16px;
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_entries_map_errors_and_preserve_ids() {
        let entry = ToastItem::new(7, "Saved")
            .description("done")
            .tone(ToastTone::Error)
            .to_entry();
        assert_eq!(
            entry,
            ToastEntry {
                id: 7,
                title: "Saved".into(),
                description: Some("done".into()),
                destructive: true,
            }
        );
    }

    #[test]
    fn positions_cover_all_six_corners_and_default_to_top_right() {
        assert_eq!(ToastOptions::default().position, ToastPosition::TopRight);
        let positions = [
            ToastPosition::TopLeft,
            ToastPosition::TopCenter,
            ToastPosition::TopRight,
            ToastPosition::BottomLeft,
            ToastPosition::BottomCenter,
            ToastPosition::BottomRight,
        ];
        for position in positions {
            let options = ToastOptions {
                position,
                ..ToastOptions::default()
            };
            assert_eq!(options.position, position);
        }
    }
}
