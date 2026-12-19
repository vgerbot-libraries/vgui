use vgui::speech::{
    RecognitionAvailability, RecognitionConfig, RecognitionError, RecognitionEventHandler,
    SpeechRecognizer,
};

pub(super) struct PlatformRecognizer;

impl PlatformRecognizer {
    pub(super) fn new() -> Self {
        Self
    }
}

impl SpeechRecognizer for PlatformRecognizer {
    fn availability(&self) -> RecognitionAvailability {
        RecognitionAvailability::Unsupported
    }

    fn start(
        &mut self,
        _config: RecognitionConfig,
        _on_event: RecognitionEventHandler,
        _cx: &mut gpui::App,
    ) -> Result<(), RecognitionError> {
        Err(RecognitionError::Unsupported(
            "system speech recognition is not supported on this platform".into(),
        ))
    }

    fn stop(&mut self, _cx: &mut gpui::App) {}

    fn cancel(&mut self, _cx: &mut gpui::App) {}
}
