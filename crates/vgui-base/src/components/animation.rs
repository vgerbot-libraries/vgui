//! Reactive phase hooks for canvas-painted indicators.
//!
//! The hooks own interval scheduling and phase advancement; rendering and
//! painting remain in the style layer.

use std::f32::consts::PI;

use vgui::{create_signal, use_interval, ReadSignal};

/// Advance a spinner angle by 30° per frame, wrapping at one full turn.
///
/// `speed_ms` is the frame period; values below 1ms are clamped to 1ms.
pub fn spinner_angle(speed_ms: u64) -> ReadSignal<f32> {
    let (angle, set_angle) = create_signal(0f32);
    let (delay, _set_delay) = create_signal(speed_ms.max(1));
    let tick_angle = angle.clone();
    use_interval(
        move |cx| {
            let next = (tick_angle.get() + PI / 6.0) % (2.0 * PI);
            set_angle.set(cx, next);
        },
        delay,
    );
    angle
}

/// Advance a shimmer highlight phase from zero to one, wrapping after each
/// period.
///
/// The phase advances in 16ms frames. `period_ms` is clamped to at least 1ms.
pub fn shimmer_phase(period_ms: u64) -> ReadSignal<f32> {
    let (phase, set_phase) = create_signal(0f32);
    let (delay, _set_delay) = create_signal(16u64);
    let tick = phase.clone();
    use_interval(
        move |cx| {
            let step = 16.0 / (period_ms.max(1) as f32);
            set_phase.set(cx, (tick.get() + step) % 1.0);
        },
        delay,
    );
    phase
}
