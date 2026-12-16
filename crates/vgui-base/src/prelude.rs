//! Re-exports for base-component authors.
//!
//! Glob-imports the framework prelude and adds the base behavior traits and
//! state-style container.

pub use vgui::prelude::*;

pub use crate::state_style::{ResolvedStyles, StateStyles};
pub use crate::traits::{Collapsible, Disableable, FocusableExt, Selectable};
