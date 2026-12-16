//! vgui-base — headless, style-free behavior components for vgui.
//!
//! Base components own interaction, focus, keyboard and accessibility
//! behavior but contain no presentation styles: no colors, backgrounds,
//! radii, shadows, font metrics, aesthetic spacing values, or `var(--*)`
//! token references. Styling is injected through [`vgui::Css`] slots by the
//! style layer (`vgui-shadcn`), which owns theme tokens, sizes and variants.
//!
//! Structural styles required for behavior — element ids, roles/aria, overlay
//! positioning and hit-test layout — are allowed.

pub mod components;
pub mod prelude;
pub mod state_style;
pub mod traits;

/// Native-only headless interaction helpers, available under `cfg(test)` or
/// the `test-support` feature.
#[cfg(all(not(target_family = "wasm"), any(test, feature = "test-support")))]
pub mod test_support;
