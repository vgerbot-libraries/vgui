use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use gpui::{App, AsyncApp, Bounds, Pixels, Task, Window};

use crate::{
    model::{LoadEvent, NavigationHistory, WebViewError, WebViewMessage, WebViewTheme},
    WebViewState,
};

pub(crate) type MessageCallback = Rc<dyn Fn(WebViewMessage, &mut Window, &mut App)>;
pub(crate) type LoadCallback = Rc<dyn Fn(Result<LoadEvent, WebViewError>, &mut Window, &mut App)>;

pub(crate) struct Listeners {
    pub message: Option<MessageCallback>,
    pub load: Option<LoadCallback>,
}

impl Default for Listeners {
    fn default() -> Self {
        Self {
            message: None,
            load: None,
        }
    }
}

pub(crate) struct Shared {
    pub listeners: RefCell<Listeners>,
    pub history: RefCell<NavigationHistory>,
    pub url: RefCell<String>,
    pub can_back: Cell<bool>,
    pub can_forward: Cell<bool>,
    pub visible: Cell<bool>,
    pub theme: Cell<WebViewTheme>,
    pub bounds: Cell<Option<Bounds<Pixels>>>,
    pub dirty: Cell<bool>,
    pub detached: Cell<bool>,
}

impl Shared {
    pub fn new(url: String) -> Rc<Self> {
        Rc::new(Self {
            listeners: RefCell::new(Listeners::default()),
            history: RefCell::new(NavigationHistory::with_initial(url.clone())),
            url: RefCell::new(url),
            can_back: Cell::new(false),
            can_forward: Cell::new(false),
            visible: Cell::new(true),
            theme: Cell::new(WebViewTheme::Auto),
            bounds: Cell::new(None),
            dirty: Cell::new(true),
            detached: Cell::new(false),
        })
    }

    pub fn notify(&self) {
        self.dirty.set(true);
    }

    pub fn emit_message(&self, message: WebViewMessage, window: &mut Window, cx: &mut App) {
        let callback = self.listeners.borrow().message.clone();
        if let Some(callback) = callback {
            callback(message, window, cx);
        }
    }

    pub fn emit_load(
        &self,
        event: Result<LoadEvent, WebViewError>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Ok(event) = &event {
            *self.url.borrow_mut() = event.url.clone();
            if event.status == crate::LoadStatus::Started {
                let mut history = self.history.borrow_mut();
                if history.current() != Some(event.url.as_str()) {
                    history.navigate(event.url.clone());
                }
            }
        }
        let callback = self.listeners.borrow().load.clone();
        if let Some(callback) = callback {
            callback(event, window, cx);
        }
    }
}

use gpui::AppContext;

pub(crate) fn dispatch_on_window(
    cx: &AsyncApp,
    window: gpui::AnyWindowHandle,
    f: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    let mut cx = cx.clone();
    cx.spawn(async move |cx| {
        let _ = cx.update_window(window, |_, window, cx| f(window, cx));
    })
    .detach();
}

pub(crate) fn weak_shared(state: &WebViewState) -> Weak<Shared> {
    Rc::downgrade(&state.shared)
}

pub(crate) fn ready_script(
    result: Result<String, WebViewError>,
) -> Task<Result<String, WebViewError>> {
    Task::ready(result)
}
