//! Native WebView surfaces for vgui.
//!
//! `WebViewState` is created without a window and attaches its native view when
//! [`webview`] is painted. Native objects stay on the UI thread. The default
//! build and WASM targets return [`WebViewError::Unsupported`] from
//! [`WebViewState::new`].

#![allow(clippy::type_complexity)]

use std::{cell::RefCell, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, IntoElement, LayoutId, Pixels, Point, Size, Style, Task, Window,
};

mod model;
mod runtime;

mod platform;

pub use model::{
    validate_url, LoadEvent, LoadStatus, NavigationHistory, WebViewError, WebViewMessage,
    WebViewTheme, MAX_MESSAGE_BYTES,
};
use runtime::{LoadCallback, MessageCallback, Shared};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Document {
    Url(String),
    Html(String),
}

/// A cloneable, UI-thread-local webview handle.
#[derive(Clone)]
pub struct WebViewState {
    shared: Rc<Shared>,
    document: Rc<RefCell<Document>>,
    native: Rc<RefCell<Option<platform::NativeWebView>>>,
}

impl WebViewState {
    /// Validate `url` and create a state. The native view is attached when the
    /// corresponding element is first painted.
    pub fn new(url: impl AsRef<str>) -> Result<Self, WebViewError> {
        let url = validate_url(url.as_ref())?;
        Self::new_validated(Document::Url(url))
    }

    /// Create a state that initially displays `html`.
    pub fn from_html(html: impl Into<String>) -> Result<Self, WebViewError> {
        Self::new_validated(Document::Html(html.into()))
    }

    fn new_validated(document: Document) -> Result<Self, WebViewError> {
        #[cfg(not(all(feature = "native", not(target_family = "wasm"))))]
        {
            let _ = document;
            return Err(WebViewError::Unsupported(
                "vgui-webview was built without the native feature",
            ));
        }
        #[cfg(all(feature = "native", not(target_family = "wasm")))]
        {
            let initial_url = match &document {
                Document::Url(url) => url.clone(),
                Document::Html(_) => "about:blank".to_string(),
            };
            Ok(Self {
                shared: Shared::new(initial_url),
                document: Rc::new(RefCell::new(document)),
                native: Rc::new(RefCell::new(None)),
            })
        }
    }

    /// Replace the page with a validated URL. Before attachment the request is
    /// retained and used when the native view is created.
    pub fn load_url(&self, url: impl AsRef<str>) -> Result<(), WebViewError> {
        let url = validate_url(url.as_ref())?;
        *self.document.borrow_mut() = Document::Url(url.clone());
        self.shared.url.replace(url.clone());
        self.shared.notify();
        if let Some(native) = self.native.borrow().as_ref() {
            native.load_url(&url)?;
        }
        Ok(())
    }

    /// Replace the page with HTML. Before attachment the HTML is retained.
    pub fn load_html(&self, html: impl Into<String>) -> Result<(), WebViewError> {
        let html = html.into();
        *self.document.borrow_mut() = Document::Html(html.clone());
        self.shared.notify();
        if let Some(native) = self.native.borrow().as_ref() {
            native.load_html(&html)?;
        }
        Ok(())
    }

    pub fn back(&self) -> Result<(), WebViewError> {
        self.with_native(|native| native.back())
    }

    pub fn forward(&self) -> Result<(), WebViewError> {
        self.with_native(|native| native.forward())
    }

    pub fn reload(&self) -> Result<(), WebViewError> {
        self.with_native(|native| native.reload())
    }

    pub fn stop(&self) -> Result<(), WebViewError> {
        self.with_native(|native| native.stop())
    }

    /// Evaluate JavaScript and resolve with Wry's JSON-serialized result.
    pub fn evaluate_script(&self, script: impl Into<String>) -> Task<Result<String, WebViewError>> {
        let script = script.into();
        match self.native.borrow().as_ref() {
            Some(native) => native.evaluate_script(script),
            None => Task::ready(Err(WebViewError::NotAttached)),
        }
    }

    pub fn url(&self) -> String {
        if let Some(native) = self.native.borrow().as_ref() {
            if let Ok(url) = native.url() {
                self.shared.url.replace(url.clone());
                return url;
            }
        }
        self.shared.url.borrow().clone()
    }

    pub fn can_go_back(&self) -> bool {
        if let Some(native) = self.native.borrow().as_ref() {
            if let Ok(value) = native.can_go_back() {
                self.shared.can_back.set(value);
                return value;
            }
        }
        self.shared.can_back.get() || self.shared.history.borrow().can_back()
    }

    pub fn can_go_forward(&self) -> bool {
        if let Some(native) = self.native.borrow().as_ref() {
            if let Ok(value) = native.can_go_forward() {
                self.shared.can_forward.set(value);
                return value;
            }
        }
        self.shared.can_forward.get() || self.shared.history.borrow().can_forward()
    }

    pub fn set_theme(&self, theme: WebViewTheme) -> Result<(), WebViewError> {
        self.shared.theme.set(theme);
        if let Some(native) = self.native.borrow().as_ref() {
            native.set_theme(theme)?;
        }
        Ok(())
    }

    pub fn theme(&self) -> WebViewTheme {
        self.shared.theme.get()
    }

    /// Show or hide the native surface. The last value set is retained across
    /// attachment and temporary clipping by a parent scroll container.
    pub fn set_visible(&self, visible: bool) -> Result<(), WebViewError> {
        self.shared.visible.set(visible);
        self.shared.notify();
        if let Some(native) = self.native.borrow().as_ref() {
            native.set_visible(visible)?;
        }
        Ok(())
    }

    pub fn is_visible(&self) -> bool {
        self.shared.visible.get()
    }

    /// Set native bounds in GPUI window logical coordinates. The next element
    /// layout frame synchronizes the surface with its allocated layout bounds.
    pub fn set_bounds(&self, bounds: Bounds<Pixels>) -> Result<(), WebViewError> {
        self.shared.bounds.set(Some(bounds));
        if let Some(native) = self.native.borrow().as_ref() {
            native.set_bounds(bounds, 1.0)?;
        }
        Ok(())
    }

    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.shared.bounds.get()
    }

    pub fn set_on_message(
        &self,
        handler: impl Fn(WebViewMessage, &mut Window, &mut App) + 'static,
    ) {
        self.shared.listeners.borrow_mut().message = Some(Rc::new(handler));
    }

    pub fn set_on_message_simple(&self, handler: impl Fn(WebViewMessage) + 'static) {
        self.set_on_message(move |message, _, _| handler(message));
    }

    /// Builder-style message handler.
    pub fn on_message(
        self,
        handler: impl Fn(WebViewMessage, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.set_on_message(handler);
        self
    }

    pub fn set_on_load(
        &self,
        handler: impl Fn(Result<LoadEvent, WebViewError>, &mut Window, &mut App) + 'static,
    ) {
        self.shared.listeners.borrow_mut().load = Some(Rc::new(handler));
    }

    pub fn set_on_load_simple(&self, handler: impl Fn(Result<LoadEvent, WebViewError>) + 'static) {
        self.set_on_load(move |event, _, _| handler(event));
    }

    /// Builder-style load handler.
    pub fn on_load(
        self,
        handler: impl Fn(Result<LoadEvent, WebViewError>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.set_on_load(handler);
        self
    }

    /// Remove the native view while preserving URL, theme, visibility and
    /// listeners. Painting the element attaches a fresh native view.
    pub fn detach(&self) {
        self.shared.detached.set(true);
        self.native.borrow_mut().take();
    }

    fn with_native<R>(
        &self,
        f: impl FnOnce(&platform::NativeWebView) -> Result<R, WebViewError>,
    ) -> Result<R, WebViewError> {
        let native = self.native.borrow();
        native.as_ref().ok_or(WebViewError::NotAttached).and_then(f)
    }

    #[cfg(all(feature = "native", not(target_family = "wasm")))]
    fn ensure_attached(&self, window: &mut Window, cx: &mut App) -> Result<(), WebViewError> {
        if self.native.borrow().is_some() {
            return Ok(());
        }
        self.shared.detached.set(false);
        let document = self.document.borrow().clone();
        let native = platform::NativeWebView::attach(document, self.shared.clone(), window, cx)?;
        native.set_theme(self.shared.theme.get())?;
        native.set_visible(self.shared.visible.get())?;
        *self.native.borrow_mut() = Some(native);
        Ok(())
    }
}

/// Construct a webview element that fills its allocated layout box.
pub fn webview(state: WebViewState) -> WebViewElement {
    WebViewElement { state }
}

impl IntoElement for WebViewState {
    type Element = WebViewElement;

    fn into_element(self) -> Self::Element {
        webview(self)
    }
}

/// GPUI element that keeps the native surface aligned with its layout and clip.
pub struct WebViewElement {
    state: WebViewState,
}

impl IntoElement for WebViewElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for WebViewElement {
    type RequestLayoutState = ();
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let style = Style {
            size: Size::full(),
            flex_shrink: 1.0,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        #[cfg(not(all(feature = "native", not(target_family = "wasm"))))]
        {
            let _ = (bounds, window, cx);
            None
        }
        #[cfg(all(feature = "native", not(target_family = "wasm")))]
        {
            if self.shared_unsupported() || self.state.shared.detached.get() {
                return None;
            }
            if let Err(error) = self.state.ensure_attached(window, cx) {
                self.report_error(error, window, cx);
                return None;
            }
            let clip = window.content_mask().bounds;
            let visible = bounds.intersect(&clip);
            self.state.shared.bounds.set(Some(bounds));
            self.state.shared.dirty.set(false);
            let native = self.state.native.borrow();
            let Some(native) = native.as_ref() else {
                return None;
            };
            if !self.state.shared.visible.get() || visible.is_empty() {
                if let Err(error) = native.set_native_visible(false) {
                    self.report_error(error, window, cx);
                }
                return None;
            }
            let scale = window.scale_factor();
            if let Err(error) = native.set_geometry(bounds, visible, scale) {
                let _ = native.set_native_visible(false);
                self.report_error(error, window, cx);
                return None;
            }
            if let Err(error) = native.set_native_visible(true) {
                self.report_error(error, window, cx);
                return None;
            }
            Some(window.insert_hitbox(visible, HitboxBehavior::BlockMouse))
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        _cx: &mut App,
    ) {
        let Some(hitbox) = hitbox.take() else {
            return;
        };
        let host = self.state.clone();
        window.on_mouse_event(move |event: &gpui::MouseDownEvent, _, _, _| {
            if !hitbox.bounds.contains(&event.position) {
                if let Some(native) = host.native.borrow().as_ref() {
                    native.release_keyboard();
                }
            }
        });
    }
}

impl WebViewElement {
    #[cfg(all(feature = "native", not(target_family = "wasm")))]
    fn report_error(&self, error: WebViewError, window: &mut Window, cx: &mut App) {
        if let Some(callback) = self.state.shared.listeners.borrow().load.clone() {
            callback(Err(error), window, cx);
        }
    }

    #[cfg(all(feature = "native", not(target_family = "wasm")))]
    fn shared_unsupported(&self) -> bool {
        false
    }
}

#[allow(dead_code)]
fn point(x: f32, y: f32) -> Point<Pixels> {
    Point {
        x: gpui::px(x),
        y: gpui::px(y),
    }
}
