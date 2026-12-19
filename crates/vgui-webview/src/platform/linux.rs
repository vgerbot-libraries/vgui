use std::{cell::Cell, ffi::c_ulong, rc::Rc, time::Duration};

use gpui::{
    point, px, AnyWindowHandle, App, Bounds, Global, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, Pixels, PlatformInput, Point, Window,
};
use gtk::{glib::Propagation, prelude::*};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, XlibWindowHandle};
use wry::{
    dpi::{PhysicalPosition, PhysicalSize},
    WebViewBuilder, WebViewExtUnix,
};

use super::native_error;
use crate::{
    runtime::{checked_message, dispatch_on_window, Shared},
    Document, LoadEvent, LoadStatus, WebViewError, WebViewTheme,
};

const GTK_POLL_INTERVAL: Duration = Duration::from_millis(16);

struct GtkMainLoop;
impl Global for GtkMainLoop {}

pub(crate) struct Native {
    host: c_ulong,
    origin: Rc<Cell<Point<Pixels>>>,
    async_cx: gpui::AsyncApp,
    window: AnyWindowHandle,
    _focus_subscription: gpui::Subscription,
}

pub(crate) fn attach(
    document: Document,
    shared: Rc<Shared>,
    window: &mut Window,
    cx: &mut App,
) -> Result<(wry::WebView, Native), WebViewError> {
    let parent = X11Parent::new(window)?;
    ensure_gtk(cx)?;
    let host = parent.0.window;
    let async_cx = cx.to_async();
    let window_handle = window.window_handle();

    let event_shared = shared.clone();
    let event_cx = async_cx.clone();
    let event_window = window_handle;
    let builder = WebViewBuilder::new()
        .with_devtools(cfg!(feature = "inspector"))
        .with_visible(false)
        .with_focused(false)
        .with_ipc_handler(move |request| {
            let body = request.into_body();
            let origin = String::new();
            match checked_message(body, origin) {
                Ok(message) => {
                    let shared = event_shared.clone();
                    let cx = event_cx.clone();
                    dispatch_on_window(&cx, event_window, move |window, cx| {
                        shared.emit_message(message, window, cx);
                    });
                }
                Err(error) => {
                    let shared = event_shared.clone();
                    let cx = event_cx.clone();
                    dispatch_on_window(&cx, event_window, move |window, cx| {
                        if let Some(callback) = shared.listeners.borrow().load.clone() {
                            callback(Err(error), window, cx);
                        }
                    });
                }
            }
        })
        .with_on_page_load_handler({
            let shared = shared.clone();
            let cx = async_cx.clone();
            move |event, url| {
                let status = match event {
                    wry::PageLoadEvent::Started => LoadStatus::Started,
                    wry::PageLoadEvent::Finished => LoadStatus::Finished,
                };
                dispatch_on_window(&cx, event_window, move |window, cx| {
                    shared.emit_load(Ok(LoadEvent { url, status }), window, cx);
                });
            }
        });
    let builder = match document {
        Document::Url(url) => builder.with_url(url),
        Document::Html(html) => builder.with_html(html),
    };
    let webview = builder.build_as_child(&parent).map_err(native_error)?;

    connect_load_failed(&webview, shared.clone(), async_cx.clone(), window_handle);
    let origin = Rc::new(Cell::new(Point::default()));
    forward_mouse_down(&webview, origin.clone(), async_cx.clone(), window_handle);
    match_scale_factor(&webview, window.scale_factor());

    let page = keyboard::page(&webview);
    keyboard::register(&page, host);
    let focus_page = page.downgrade();
    let focus_cx = async_cx.clone();
    let focus_subscription = window.on_focus_out(&cx.focus_handle(), cx, move |_, _, _| {
        if let Some(page) = focus_page.upgrade() {
            keyboard::release(&page, host);
        }
    });
    let _ = focus_cx;

    Ok((
        webview,
        Native {
            host,
            origin,
            async_cx,
            window: window_handle,
            _focus_subscription: focus_subscription,
        },
    ))
}

fn connect_load_failed(
    webview: &wry::WebView,
    shared: Rc<Shared>,
    cx: gpui::AsyncApp,
    window: AnyWindowHandle,
) {
    use webkit2gtk::WebViewExt as _;
    webview
        .webview()
        .connect_load_failed(move |_, _, uri, error| {
            let event = LoadEvent {
                url: uri.to_string(),
                status: LoadStatus::Failed,
            };
            let error = WebViewError::Native(error.to_string());
            dispatch_on_window(&cx, window, move |window, cx| {
                shared.emit_load(Err(error), window, cx);
                let _ = event;
            });
            Propagation::Proceed
        });
}

impl Native {
    pub fn async_cx(&self) -> gpui::AsyncApp {
        self.async_cx.clone()
    }

    pub fn stop(&self, webview: &wry::WebView) -> Result<(), WebViewError> {
        use webkit2gtk::WebViewExt as _;
        webview.webview().stop_loading();
        Ok(())
    }

    pub fn set_theme(
        &self,
        _webview: &wry::WebView,
        theme: WebViewTheme,
    ) -> Result<(), WebViewError> {
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(matches!(theme, WebViewTheme::Dark));
        }
        Ok(())
    }

    pub fn set_bounds(
        &self,
        webview: &wry::WebView,
        bounds: Bounds<Pixels>,
        scale: f32,
    ) -> Result<(), WebViewError> {
        webview
            .set_bounds(device_bounds(bounds, scale))
            .map_err(native_error)
    }

    pub fn set_geometry(
        &self,
        webview: &wry::WebView,
        document: Bounds<Pixels>,
        _visible: Bounds<Pixels>,
        scale: f32,
    ) -> Result<(), WebViewError> {
        self.origin.set(document.origin);
        match_scale_factor(webview, scale);
        self.set_bounds(webview, document, scale)
    }

    pub fn release_keyboard(&self, webview: &wry::WebView) {
        keyboard::release(&keyboard::page(webview), self.host);
    }
}

fn ensure_gtk(cx: &mut App) -> Result<(), WebViewError> {
    if cx.has_global::<GtkMainLoop>() {
        return Ok(());
    }
    if !gtk::is_initialized_main_thread() {
        gtk::gdk::set_allowed_backends("x11");
        gtk::init().map_err(|error| WebViewError::Native(error.to_string()))?;
    }
    cx.set_global(GtkMainLoop);
    cx.spawn(async move |cx| loop {
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        cx.background_executor().timer(GTK_POLL_INTERVAL).await;
    })
    .detach();
    Ok(())
}

pub(crate) struct X11Parent(XlibWindowHandle);

impl X11Parent {
    fn new(window: &Window) -> Result<Self, WebViewError> {
        Self::from_raw(HasWindowHandle::window_handle(window)?.as_raw())
    }

    fn from_raw(handle: RawWindowHandle) -> Result<Self, WebViewError> {
        match handle {
            RawWindowHandle::Xcb(handle) => {
                let mut xlib = XlibWindowHandle::new(handle.window.get().into());
                xlib.visual_id = handle.visual_id.map_or(0, |id| id.get().into());
                Ok(Self(xlib))
            }
            RawWindowHandle::Xlib(handle) => Ok(Self(handle)),
            _ => Err(WebViewError::Unsupported(
                "WebView requires an X11 GPUI window; Wayland is not supported",
            )),
        }
    }
}

impl HasWindowHandle for X11Parent {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, HandleError> {
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(RawWindowHandle::Xlib(self.0)) })
    }
}

fn device_bounds(bounds: Bounds<Pixels>, scale: f32) -> wry::Rect {
    let device = |value: Pixels| f64::from(value) * f64::from(scale);
    wry::Rect {
        position: PhysicalPosition::new(
            device(bounds.origin.x) as i32,
            device(bounds.origin.y) as i32,
        )
        .into(),
        size: PhysicalSize::new(
            device(bounds.size.width) as i32,
            device(bounds.size.height) as i32,
        )
        .into(),
    }
}

fn match_scale_factor(webview: &wry::WebView, scale_factor: f32) {
    let gdk_scale = webview.webview().scale_factor().max(1);
    let _ = webview.zoom(f64::from(scale_factor) / f64::from(gdk_scale));
}

fn forward_mouse_down(
    webview: &wry::WebView,
    origin: Rc<Cell<Point<Pixels>>>,
    cx: gpui::AsyncApp,
    window: AnyWindowHandle,
) {
    webview
        .webview()
        .connect_button_press_event(move |widget, event| {
            let button = match event.button() {
                1 => MouseButton::Left,
                2 => MouseButton::Middle,
                3 => MouseButton::Right,
                _ => return Propagation::Proceed,
            };
            if event.event_type() != gtk::gdk::EventType::ButtonPress {
                return Propagation::Proceed;
            }
            keyboard::focus(widget.upcast_ref());
            let (x, y) = event.position();
            let gdk_scale = widget.scale_factor() as f32;
            let origin = origin.get();
            let cx = cx.clone();
            cx.spawn(async move |cx| {
                let _ = cx.update_window(window, |_, window, cx| {
                    let scale = gdk_scale / window.scale_factor();
                    let position = origin + point(px(x as f32 * scale), px(y as f32 * scale));
                    window.dispatch_event(
                        PlatformInput::MouseDown(MouseDownEvent {
                            button,
                            position,
                            modifiers: Modifiers::default(),
                            click_count: 1,
                            first_mouse: false,
                        }),
                        cx,
                    );
                    window.dispatch_event(
                        PlatformInput::MouseUp(MouseUpEvent {
                            button,
                            position,
                            modifiers: Modifiers::default(),
                            click_count: 1,
                        }),
                        cx,
                    );
                });
            })
            .detach();
            Propagation::Proceed
        });
}

mod keyboard {
    use std::ffi::c_ulong;

    use gdkx11::{X11Display, X11Window};
    use gtk::{
        gdk,
        glib::{translate::ToGlibPtr as _, Propagation},
        prelude::*,
    };
    use x11::xlib;

    pub fn page(webview: &wry::WebView) -> gtk::Widget {
        webview.webview().upcast()
    }

    pub fn register(page: &gtk::Widget, host: c_ulong) {
        let forward = move |widget: &gtk::Widget, key: &gdk::EventKey| {
            let Some(xid) = page_xid(widget) else {
                return Propagation::Proceed;
            };
            let Some((display, xdisplay)) = display() else {
                return Propagation::Proceed;
            };
            if input_focus(xdisplay) == xid {
                return Propagation::Proceed;
            }
            let press = key.event_type() == gdk::EventType::KeyPress;
            send_key(&display, xdisplay, host, key, press);
            Propagation::Stop
        };
        page.connect_key_press_event(forward);
    }

    pub fn focus(page: &gtk::Widget) {
        if let Some(xid) = page_xid(page) {
            if let Some((display, xdisplay)) = display() {
                set_input_focus(&display, xdisplay, xid);
            }
        }
    }

    pub fn release(page: &gtk::Widget, host: c_ulong) {
        if let Some((display, xdisplay)) = display() {
            if page_xid(page).is_some_and(|xid| input_focus(xdisplay) == xid) {
                set_input_focus(&display, xdisplay, host);
            }
        }
    }

    fn page_xid(page: &gtk::Widget) -> Option<c_ulong> {
        Some(xid(&page.window()?.toplevel()))
    }

    fn xid(window: &gdk::Window) -> c_ulong {
        window
            .downcast_ref::<X11Window>()
            .map(X11Window::xid)
            .unwrap_or(0)
    }

    fn display() -> Option<(X11Display, *mut xlib::Display)> {
        let display = gdk::Display::default()?.downcast::<X11Display>().ok()?;
        let xdisplay =
            unsafe { gdkx11::ffi::gdk_x11_display_get_xdisplay(display.to_glib_none().0) };
        Some((display, xdisplay))
    }

    fn input_focus(xdisplay: *mut xlib::Display) -> c_ulong {
        let (mut window, mut revert_to) = (0, 0);
        unsafe { xlib::XGetInputFocus(xdisplay, &mut window, &mut revert_to) };
        window
    }

    fn set_input_focus(display: &X11Display, xdisplay: *mut xlib::Display, xid: c_ulong) {
        display.error_trap_push();
        unsafe {
            xlib::XSetInputFocus(xdisplay, xid, xlib::RevertToParent, xlib::CurrentTime);
        }
        display.error_trap_pop_ignored();
    }

    fn send_key(
        display: &X11Display,
        xdisplay: *mut xlib::Display,
        host: c_ulong,
        key: &gdk::EventKey,
        press: bool,
    ) {
        let state = (key.state().bits() & 0x1fff) | (u32::from(key.group() & 3) << 13);
        let mut event = xlib::XEvent::from(xlib::XKeyEvent {
            type_: if press {
                xlib::KeyPress
            } else {
                xlib::KeyRelease
            },
            serial: 0,
            send_event: xlib::True,
            display: xdisplay,
            window: host,
            root: unsafe { xlib::XDefaultRootWindow(xdisplay) },
            subwindow: 0,
            time: xlib::Time::from(key.time()),
            x: 0,
            y: 0,
            x_root: 0,
            y_root: 0,
            state,
            keycode: u32::from(key.hardware_keycode()),
            same_screen: xlib::True,
        });
        display.error_trap_push();
        unsafe {
            xlib::XSendEvent(xdisplay, host, xlib::False, xlib::NoEventMask, &mut event);
            xlib::XFlush(xdisplay);
        }
        display.error_trap_pop_ignored();
    }
}

impl From<HandleError> for WebViewError {
    fn from(error: HandleError) -> Self {
        Self::Native(error.to_string())
    }
}
