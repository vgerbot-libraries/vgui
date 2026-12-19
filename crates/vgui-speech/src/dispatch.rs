use async_channel::{unbounded, Receiver, Sender};
use gpui::{App, Task};
use vgui::speech::{RecognitionEvent, RecognitionEventHandler};

/// A sender safe to move into platform callback threads.
#[derive(Clone)]
pub(super) struct EventSender {
    sender: Sender<RecognitionEvent>,
}

impl EventSender {
    pub(super) fn send(&self, event: RecognitionEvent) {
        let _ = self.sender.try_send(event);
    }
}

/// Owns the foreground task that delivers events to vgui.
pub(super) struct EventBridge {
    sender: EventSender,
    receiver: Receiver<RecognitionEvent>,
    task: Option<Task<()>>,
}

impl EventBridge {
    pub(super) fn new() -> Self {
        let (sender, receiver) = unbounded();
        Self {
            sender: EventSender { sender },
            receiver,
            task: None,
        }
    }

    pub(super) fn sender(&self) -> EventSender {
        self.sender.clone()
    }

    /// Start local delivery. Replacing an existing task cancels its receiver.
    pub(super) fn run(&mut self, cx: &mut App, on_event: RecognitionEventHandler) {
        let receiver = self.receiver.clone();
        self.task = Some(cx.spawn(async move |cx| {
            while let Ok(event) = receiver.recv().await {
                cx.update(|cx| on_event(event, cx));
            }
        }));
    }

    pub(super) fn stop(&mut self) {
        self.task = None;
    }
}
