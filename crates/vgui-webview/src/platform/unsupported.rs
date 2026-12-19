//! Placeholder backend for platforms without a native WebView implementation.

use std::rc::Rc;

use gpui::{App, Bounds, Pixels, Window};

use crate::{Document, WebViewError, WebViewTheme};

pub(crate) struct Native;

pub(crate) fn attach(
    _document: Document,
    _shared: Rc<crate::runtime::Shared>,
    _window: &mut Window,
    _cx: &mut App,
) -> Result<(wry::WebView, Native), WebViewError> {
    Err(WebViewError::Unsupported(
        "no native WebView backend is available on this platform",
    ))
}

impl Native {
    pub(crate) fn stop(&self, _webview: &wry::WebView) -> Result<(), WebViewError> {
        Err(unsupported())
    }

    pub(crate) fn async_cx(&self) -> gpui::AsyncApp {
        unreachable!("unsupported WebView never constructs a native handle")
    }

    pub(crate) fn set_theme(
        &self,
        _webview: &wry::WebView,
        _theme: WebViewTheme,
    ) -> Result<(), WebViewError> {
        Err(unsupported())
    }

    pub(crate) fn set_bounds(
        &self,
        _webview: &wry::WebView,
        _bounds: Bounds<Pixels>,
        _scale: f32,
    ) -> Result<(), WebViewError> {
        Err(unsupported())
    }

    pub(crate) fn set_geometry(
        &self,
        _webview: &wry::WebView,
        _document: Bounds<Pixels>,
        _visible: Bounds<Pixels>,
        _scale: f32,
    ) -> Result<(), WebViewError> {
        Err(unsupported())
    }

    pub(crate) fn release_keyboard(&self, _webview: &wry::WebView) {}
}

fn unsupported() -> WebViewError {
    WebViewError::Unsupported("no native WebView backend is available on this platform")
}
