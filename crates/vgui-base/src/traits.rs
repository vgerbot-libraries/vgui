//! Pure behavior traits.
//!
//! These describe control state only; no method here reads or writes styles.
//! Style-layer props structs implement them so interaction code can stay
//! generic over how a control is configured.

/// Controls with a selectable/open value state.
///
/// `open`/`is_open` default to the selected state, matching controls whose
/// popup visibility *is* the selected state.
pub trait Selectable: Sized {
    fn selected(self, selected: bool) -> Self;
    fn is_selected(&self) -> bool;

    fn open(self, open: bool) -> Self {
        self.selected(open)
    }

    fn is_open(&self) -> bool {
        self.is_selected()
    }
}

/// Controls that can be blocked from interaction.
pub trait Disableable: Sized {
    fn disabled(self, disabled: bool) -> Self;
    fn is_disabled(&self) -> bool;
}

/// Controls whose focus ring can be suppressed independently of focusability.
pub trait FocusableExt: Sized {
    fn focus_ring(self, enabled: bool) -> Self;
    fn is_focus_ring_enabled(&self) -> bool;
}

/// Controls with a collapsed/expanded content region.
pub trait Collapsible: Sized {
    fn collapsed(self, collapsed: bool) -> Self;
    fn is_collapsed(&self) -> bool;
}
