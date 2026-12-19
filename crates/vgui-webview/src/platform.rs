#[cfg(all(feature = "native", target_os = "linux"))]
mod linux;
// macOS and Windows native backends are not part of this build.

#[cfg(all(feature = "native", not(target_os = "linux")))]
mod unsupported;

use std::{cell::Cell, rc::Rc};

use gpui::{App, Bounds, Pixels, Task, Window};

use crate::{Document, LoadEvent, WebViewError, WebViewTheme};

#[cfg(all(feature = "native", target_os = "linux"))]
use linux as imp;
#[cfg(all(feature = "native", not(target_os = "linux")))]
use unsupported as imp;

#[cfg(all(feature = "native", not(target_family = "wasm")))]
pub(crate) struct NativeWebView {
    inner: imp::Native,
    webview: Rc<wry::WebView>,
    scale: Cell<f32>,
}

#[cfg(all(feature = "native", not(target_family = "wasm")))]
impl NativeWebView {
    pub fn attach(
        document: Document,
        shared: Rc<crate::runtime::Shared>,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Self, WebViewError> {
        let (webview, inner) = imp::attach(document, shared, window, cx)?;
        Ok(Self {
            inner,
            webview: Rc::new(webview),
            scale: Cell::new(window.scale_factor()),
        })
    }

    pub fn load_url(&self, url: &str) -> Result<(), WebViewError> {
        self.webview.load_url(url).map_err(native_error)
    }

    pub fn load_html(&self, html: &str) -> Result<(), WebViewError> {
        self.webview.load_html(html).map_err(native_error)
    }

    pub fn back(&self) -> Result<(), WebViewError> {
        self.webview.go_back().map_err(native_error)
    }

    pub fn forward(&self) -> Result<(), WebViewError> {
        self.webview.go_forward().map_err(native_error)
    }

    pub fn reload(&self) -> Result<(), WebViewError> {
        self.webview.reload().map_err(native_error)
    }

    pub fn stop(&self) -> Result<(), WebViewError> {
        self.inner.stop(&self.webview)
    }

    pub fn url(&self) -> Result<String, WebViewError> {
        self.webview.url().map_err(native_error)
    }

    pub fn can_go_back(&self) -> Result<bool, WebViewError> {
        self.webview.can_go_back().map_err(native_error)
    }

    pub fn can_go_forward(&self) -> Result<bool, WebViewError> {
        self.webview.can_go_forward().map_err(native_error)
    }

    pub fn evaluate_script(&self, script: String) -> Task<Result<String, WebViewError>> {
        let (sender, receiver) = futures::channel::oneshot::channel();
        let submitted = self
            .webview
            .evaluate_script_with_callback(&script, move |result| {
                let _ = sender.send(result);
            });
        if let Err(error) = submitted {
            return Task::ready(Err(native_error(error)));
        }
        let cx = self.inner.async_cx();
        cx.spawn(async move |_| match receiver.await {
            Ok(result) => Ok(result),
            Err(_) => Err(WebViewError::ScriptFailed(
                "native callback did not return a result".into(),
            )),
        })
    }

    pub fn set_theme(&self, theme: WebViewTheme) -> Result<(), WebViewError> {
        self.inner.set_theme(&self.webview, theme)
    }

    pub fn set_visible(&self, visible: bool) -> Result<(), WebViewError> {
        self.release_keyboard();
        self.webview.set_visible(visible).map_err(native_error)
    }

    pub fn set_native_visible(&self, visible: bool) -> Result<(), WebViewError> {
        if !visible {
            self.release_keyboard();
        }
        self.webview.set_visible(visible).map_err(native_error)
    }

    pub fn set_bounds(&self, bounds: Bounds<Pixels>, scale: f32) -> Result<(), WebViewError> {
        self.inner.set_bounds(&self.webview, bounds, scale)
    }

    pub fn set_geometry(
        &self,
        document: Bounds<Pixels>,
        visible: Bounds<Pixels>,
        scale: f32,
    ) -> Result<(), WebViewError> {
        self.scale.set(scale);
        self.inner
            .set_geometry(&self.webview, document, visible, scale)
    }

    pub fn release_keyboard(&self) {
        self.inner.release_keyboard(&self.webview);
    }
}

#[cfg(all(feature = "native", not(target_family = "wasm")))]
pub(crate) fn native_error(error: wry::Error) -> WebViewError {
    WebViewError::Native(error.to_string())
}

#[cfg(not(all(feature = "native", not(target_family = "wasm"))))]
pub(crate) struct NativeWebView;

#[cfg(not(all(feature = "native", not(target_family = "wasm"))))]
impl NativeWebView {
    pub fn attach(
        _document: Document,
        _shared: Rc<crate::runtime::Shared>,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Result<Self, WebViewError> {
        Err(WebViewError::Unsupported(
            "vgui-webview was built without native support",
        ))
    }

    pub fn load_url(&self, _url: &str) -> Result<(), WebViewError> {
        Err(WebViewError::NotAttached)
    }
    pub fn load_html(&self, _html: &str) -> Result<(), WebViewError> {
        Err(WebViewError::NotAttached)
    }
    pub fn back(&self) -> Result<(), WebViewError> {
        Err(WebViewError::NotAttached)
    }
    pub fn forward(&self) -> Result<(), WebViewError> {
        Err(WebViewError::NotAttached)
    }
    pub fn reload(&self) -> Result<(), WebViewError> {
        Err(WebViewError::NotAttached)
    }
    pub fn stop(&self) -> Result<(), WebViewError> {
        Err(WebViewError::NotAttached)
    }
    pub fn url(&self) -> Result<String, WebViewError> {
        Err(WebViewError::NotAttached)
    }
    pub fn can_go_back(&self) -> Result<bool, WebViewError> {
        Err(WebViewError::NotAttached)
    }
    pub fn can_go_forward(&self) -> Result<bool, WebViewError> {
        Err(WebViewError::NotAttached)
    }
    pub fn evaluate_script(&self, _script: String) -> Task<Result<String, WebViewError>> {
        Task::ready(Err(WebViewError::NotAttached))
    }
    pub fn set_theme(&self, _theme: WebViewTheme) -> Result<(), WebViewError> {
        Ok(())
    }
    pub fn set_visible(&self, _visible: bool) -> Result<(), WebViewError> {
        Ok(())
    }
    pub fn set_native_visible(&self, _visible: bool) -> Result<(), WebViewError> {
        Ok(())
    }
    pub fn set_bounds(&self, _bounds: Bounds<Pixels>, _scale: f32) -> Result<(), WebViewError> {
        Ok(())
    }
    pub fn set_geometry(
        &self,
        _document: Bounds<Pixels>,
        _visible: Bounds<Pixels>,
        _scale: f32,
    ) -> Result<(), WebViewError> {
        Ok(())
    }
    pub fn release_keyboard(&self) {}
}

#[allow(dead_code)]
fn _load_event_shape(_: LoadEvent) {}
