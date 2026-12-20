//! Animation & transition infrastructure for vgui.
//!
//! Built on top of gpui's imperative animation API (`AnimationExt::with_animation`).
//! Provides built-in keyframe animations, hover transitions, target-driven value
//! transitions, staggered sequences, and presence state for enter/exit trees.
//!
//! See `book/src/styling/animations.md` for user-facing docs.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    px, Animation, AnimationElement, AnimationExt, Fill, Hsla, Interpolate, IntoElement, Length,
    Pixels, Refineable, Rems, Rgba, StyleRefinement, Styled,
};

use crate::reactive::{try_get_or_create_slot, ReadSignal};

// ---------------------------------------------------------------------------
// Easing
// ---------------------------------------------------------------------------

/// Tailwind-compatible easing curves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    /// `ease-linear` — constant speed.
    Linear,
    /// `ease-in` — cubic-bezier(0.4, 0, 1, 1).
    EaseIn,
    /// `ease-out` — cubic-bezier(0, 0, 0.2, 1).
    EaseOut,
    /// `ease-in-out` — cubic-bezier(0.4, 0, 0.2, 1).
    EaseInOut,
}

impl Easing {
    /// Convert to a gpui-compatible easing function `f32 -> f32` (0..1 -> 0..1).
    pub fn to_fn(self) -> Rc<dyn Fn(f32) -> f32> {
        match self {
            Easing::Linear => Rc::new(gpui::linear),
            Easing::EaseIn => Rc::new(cubic_bezier(0.4, 0.0, 1.0, 1.0)),
            Easing::EaseOut => Rc::new(cubic_bezier(0.0, 0.0, 0.2, 1.0)),
            Easing::EaseInOut => Rc::new(cubic_bezier(0.4, 0.0, 0.2, 1.0)),
        }
    }
}

/// Semantic easing curves used by [`MotionTokens`] and [`Motion`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionEasing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    /// Decelerating entrance curve.
    #[default]
    Enter,
    /// Accelerating exit curve.
    Exit,
    /// Curve intended for movement and retargeting.
    Move,
}

impl MotionEasing {
    pub fn to_fn(self) -> Rc<dyn Fn(f32) -> f32> {
        match self {
            MotionEasing::Linear => Rc::new(gpui::linear),
            MotionEasing::EaseIn => Easing::EaseIn.to_fn(),
            MotionEasing::EaseOut => Easing::EaseOut.to_fn(),
            MotionEasing::EaseInOut => Easing::EaseInOut.to_fn(),
            MotionEasing::Enter => Rc::new(cubic_bezier(0.16, 1.0, 0.3, 1.0)),
            MotionEasing::Exit => Rc::new(cubic_bezier(0.4, 0.0, 1.0, 1.0)),
            MotionEasing::Move => Rc::new(cubic_bezier(0.2, 0.0, 0.0, 1.0)),
        }
    }

    pub fn sample(self, progress: f32) -> f32 {
        (self.to_fn())(progress)
    }
}

/// Solve a cubic-bezier easing curve with control points P1=(x1,y1), P2=(x2,y2)
/// (P0=(0,0), P3=(1,1)). Uses Newton-Raphson (8 iterations) with a bisection
/// fallback, mirroring WebKit's `UnitBezier`.
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> impl Fn(f32) -> f32 {
    move |t| {
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        let mut lo = 0.0f32;
        let mut hi = 1.0f32;
        let mut s = t;
        for _ in 0..8 {
            let x = bezier_coord(s, x1, x2) - t;
            if x.abs() < 1e-6 {
                break;
            }
            let dx = bezier_deriv(s, x1, x2);
            if dx.abs() > 1e-6 {
                let next = s - x / dx;
                if (0.0..=1.0).contains(&next) {
                    s = next;
                    continue;
                }
            }
            if x > 0.0 {
                hi = s;
            } else {
                lo = s;
            }
            s = (lo + hi) / 2.0;
        }
        bezier_coord(s, y1, y2)
    }
}

#[inline]
fn bezier_coord(t: f32, p1: f32, p2: f32) -> f32 {
    let c = 3.0 * p1;
    let b = 3.0 * (p2 - p1) - c;
    let a = 1.0 - c - b;
    ((a * t + b) * t + c) * t
}

#[inline]
fn bezier_deriv(t: f32, p1: f32, p2: f32) -> f32 {
    let c = 3.0 * p1;
    let b = 3.0 * (p2 - p1) - c;
    let a = 1.0 - c - b;
    (3.0 * a * t + 2.0 * b) * t + c
}

// ---------------------------------------------------------------------------
// Motion tokens
// ---------------------------------------------------------------------------

/// Semantic motion duration presets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionDuration {
    /// 120 ms.
    Fast,
    /// 180 ms.
    #[default]
    Normal,
    /// 280 ms.
    Slow,
}

impl MotionDuration {
    pub const fn as_duration(self) -> Duration {
        match self {
            MotionDuration::Fast => Duration::from_millis(120),
            MotionDuration::Normal => Duration::from_millis(180),
            MotionDuration::Slow => Duration::from_millis(280),
        }
    }

    pub const fn millis(self) -> u64 {
        match self {
            MotionDuration::Fast => 120,
            MotionDuration::Normal => 180,
            MotionDuration::Slow => 280,
        }
    }
}

impl From<MotionDuration> for Duration {
    fn from(value: MotionDuration) -> Self {
        value.as_duration()
    }
}

/// Default semantic motion timing used by components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionTokens {
    pub duration_fast: Duration,
    pub duration_normal: Duration,
    pub duration_slow: Duration,
    pub easing_enter: MotionEasing,
    pub easing_exit: MotionEasing,
    pub easing_move: MotionEasing,
}

impl Default for MotionTokens {
    fn default() -> Self {
        Self {
            duration_fast: MotionDuration::Fast.as_duration(),
            duration_normal: MotionDuration::Normal.as_duration(),
            duration_slow: MotionDuration::Slow.as_duration(),
            easing_enter: MotionEasing::Enter,
            easing_exit: MotionEasing::Exit,
            easing_move: MotionEasing::Move,
        }
    }
}

impl MotionTokens {
    pub const fn duration(&self, duration: MotionDuration) -> Duration {
        match duration {
            MotionDuration::Fast => self.duration_fast,
            MotionDuration::Normal => self.duration_normal,
            MotionDuration::Slow => self.duration_slow,
        }
    }
}

// ---------------------------------------------------------------------------
// Config structs
// ---------------------------------------------------------------------------

/// Configuration for a built-in `animate-*` keyframe animation.
#[derive(Clone, Debug)]
pub struct TwAnimation {
    /// Keyframe name: `"pulse"`, `"bounce"`, `"ping"`, or `"spin"` (no-op).
    pub name: String,
    /// Cycle duration.
    pub duration: Duration,
    pub easing: Easing,
    /// Delay before the first cycle.
    pub delay: Duration,
    /// Whether the animation loops forever (`true` for `animate-*`).
    pub repeat: bool,
}

/// Configuration for a CSS-style transition between state styles.
#[derive(Clone, Debug)]
pub struct TwTransition {
    /// Which properties animate.
    pub properties: TransitionProperties,
    /// Transition duration.
    pub duration: Duration,
    /// Easing curve.
    pub easing: Easing,
    /// Delay before the transition starts.
    pub delay: Duration,
}

/// Bitflags selecting which style properties a transition animates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransitionProperties(u8);

impl TransitionProperties {
    pub const NONE: Self = Self(0);
    pub const OPACITY: Self = Self(1);
    pub const COLORS: Self = Self(2);
    pub const ALL: Self = Self(Self::OPACITY.0 | Self::COLORS.0);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

// ---------------------------------------------------------------------------
// Reduced motion
// ---------------------------------------------------------------------------

thread_local! {
    static REDUCE_MOTION_OVERRIDE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Resolve reduced-motion policy for the current thread.
///
/// Inside a vgui render scope this reads [`gpui::App::reduce_motion`]. A local
/// setting made before the root exists is transferred to that app once.
/// Without a scope it returns the local setting, or `false` by default, so pure
/// model tests never require a root or an `App`.
pub fn reduce_motion() -> bool {
    if crate::reactive::__try_current() {
        let pending = REDUCE_MOTION_OVERRIDE.with(Cell::take);
        crate::reactive::with_root_cx(|cx| {
            if let Some(reduce) = pending {
                cx.set_reduce_motion(reduce);
            }
            cx.reduce_motion()
        })
    } else {
        REDUCE_MOTION_OVERRIDE.with(Cell::get).unwrap_or(false)
    }
}

/// Set reduced motion for the active root app, or retain the setting until a
/// root becomes available when called before mounting.
pub fn set_reduce_motion(reduce: bool) {
    if crate::reactive::__try_current() {
        REDUCE_MOTION_OVERRIDE.with(|value| value.set(None));
        crate::reactive::with_root_cx(|cx| cx.set_reduce_motion(reduce));
    } else {
        REDUCE_MOTION_OVERRIDE.with(|value| value.set(Some(reduce)));
    }
}

/// Set reduced motion directly on a GPUI app and clear any pending pre-mount
/// local setting.
pub fn set_reduce_motion_in_app(cx: &mut gpui::App, reduce: bool) {
    REDUCE_MOTION_OVERRIDE.with(|value| value.set(None));
    cx.set_reduce_motion(reduce);
}

/// Remove the thread-local override installed by [`set_reduce_motion`].
pub fn clear_reduce_motion_override() {
    REDUCE_MOTION_OVERRIDE.with(|value| value.set(None));
}

/// Read the browser's `(prefers-reduced-motion: reduce)` media query and apply
/// it through [`set_reduce_motion`].
///
/// Call this from the WASM entry point. Native targets keep using explicit
/// configuration and this function is a no-op.
pub fn init_reduced_motion() {
    #[cfg(target_family = "wasm")]
    if let Some(reduced) = browser_prefers_reduced_motion() {
        set_reduce_motion(reduced);
    }
}

#[cfg(target_family = "wasm")]
fn browser_prefers_reduced_motion() -> Option<bool> {
    use wasm_bindgen::JsCast;

    let window = web_sys::window()?;
    let match_media = js_sys::Reflect::get(window.as_ref(), &"matchMedia".into()).ok()?;
    let match_media = match_media.dyn_into::<js_sys::Function>().ok()?;
    let query = wasm_bindgen::JsValue::from_str("(prefers-reduced-motion: reduce)");
    let media = match_media.call1(window.as_ref(), &query).ok()?;
    let matches = js_sys::Reflect::get(&media, &"matches".into()).ok()?;
    matches.as_bool()
}

// ---------------------------------------------------------------------------
// apply_animation — built-in keyframe classes
// ---------------------------------------------------------------------------

/// Wrap an element with a built-in `animate-*` keyframe animation.
///
/// `animate-spin` is a no-op because gpui has no rotation support for div elements.
/// A delay is played once before the first cycle. Reduced motion returns the
/// original element: pulse and ping keep opacity 1 and bounce has no offset.
pub fn apply_animation<E: gpui::IntoElement + Styled + 'static>(
    el: E,
    anim: &TwAnimation,
) -> gpui::AnyElement {
    if reduce_motion() || anim.duration.is_zero() {
        let mut el = el;
        if matches!(anim.name.as_str(), "pulse" | "ping") {
            el.style().opacity = Some(1.0);
        }
        return el.into_any_element();
    }

    let easing = anim.easing.to_fn();
    let mut animation = Animation::new(anim.duration).with_easing(move |t| easing(t));
    if anim.repeat {
        animation = animation.repeat();
    }

    let has_delay = !anim.delay.is_zero();
    let actual_ix = usize::from(has_delay);
    let mut animations = Vec::with_capacity(actual_ix + 1);
    if has_delay {
        animations.push(Animation::new(anim.delay));
    }
    animations.push(animation);

    let name = anim.name.clone();
    el.with_animations(
        format!("vgui-animate-{}", name),
        animations,
        move |mut el, animation_ix, delta| {
            if animation_ix != actual_ix {
                return el;
            }
            match name.as_str() {
                // opacity 1 -> 0.5 -> 1 over one cycle
                "pulse" => {
                    let opacity = 1.0 - 0.5 * (delta * std::f32::consts::PI).sin();
                    el.opacity(opacity)
                }
                // vertical bounce via margin_top: 0 -> -10px -> 0
                "bounce" => {
                    let offset = if delta < 0.5 {
                        -10.0 * (delta * 2.0) * (delta * 2.0)
                    } else {
                        let d = (delta - 0.5) * 2.0;
                        -10.0 * (1.0 - d * d)
                    };
                    el.style().margin.top = Some(Length::from(px(offset)));
                    el
                }
                // opacity 1 -> 0 over the first 75% of the cycle, then 0
                "ping" => {
                    let opacity = (1.0 - delta / 0.75).max(0.0);
                    el.opacity(opacity)
                }
                // no rotation support in gpui — render statically
                "spin" => el,
                _ => el,
            }
        },
    )
    .into_any_element()
}

/// Apply a user-supplied animation expression (the `animate={...}` attribute).
///
/// Under reduced motion the expression is not installed and the original
/// element is returned.
pub fn apply_animation_expr<E: gpui::IntoElement + 'static>(
    el: E,
    f: impl FnOnce(E) -> AnimationElement<E>,
) -> gpui::AnyElement {
    if reduce_motion() {
        el.into_any_element()
    } else {
        f(el).into_any_element()
    }
}

// ---------------------------------------------------------------------------
// apply_transition — CSS-style transitions on hover
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct HoverTransitionState {
    hovered: bool,
    generation: u64,
    from: StyleRefinement,
    current: StyleRefinement,
}

impl HoverTransitionState {
    fn new(hovered: bool, target: StyleRefinement) -> Self {
        Self {
            hovered,
            generation: 0,
            from: target.clone(),
            current: target,
        }
    }

    fn prepare(&mut self, hovered: bool) {
        if self.hovered != hovered {
            self.from = self.current.clone();
            self.generation = self.generation.wrapping_add(1);
            self.hovered = hovered;
        }
    }

    fn settle(&mut self, target: StyleRefinement) {
        self.from = target.clone();
        self.current = target;
    }
}

fn transition_target(
    hovered: bool,
    base_snap: &StyleRefinement,
    hover_snap: &StyleRefinement,
) -> StyleRefinement {
    if hovered {
        hover_snap.clone()
    } else {
        base_snap.clone()
    }
}

fn apply_reduced_transition<E: Styled>(
    mut el: E,
    state: &mut HoverTransitionState,
    target: StyleRefinement,
) -> E {
    el.style().refine(&target);
    state.settle(target);
    el
}

/// Wrap an element with a hover transition. The element must already have an
/// ID and `on_hover` registered by the caller (the `view!` macro does both).
///
/// `base_snap` is the resting style; `hover_snap` is the hovered style
/// (base + hover refinements). `hovered` tracks the current hover state.
/// Reversing direction retargets from the last displayed style. Under reduced
/// motion the selected target snapshot is applied immediately.
pub fn apply_transition<E: gpui::IntoElement + Styled + 'static>(
    el: E,
    trans: TwTransition,
    base_snap: gpui::StyleRefinement,
    hover_snap: gpui::StyleRefinement,
    hovered: ReadSignal<bool>,
) -> gpui::AnyElement {
    let hovered_now = hovered.get();
    let target = transition_target(hovered_now, &base_snap, &hover_snap);
    let state = match try_get_or_create_slot(|_| {
        Rc::new(RefCell::new(HoverTransitionState::new(
            hovered_now,
            target.clone(),
        )))
    }) {
        Some(state) => state,
        None => Rc::new(RefCell::new(HoverTransitionState::new(
            hovered_now,
            target.clone(),
        ))),
    };
    state.borrow_mut().prepare(hovered_now);

    if reduce_motion() || trans.duration.is_zero() {
        let mut state = state.borrow_mut();
        return apply_reduced_transition(el, &mut state, target).into_any_element();
    }
    let duration = trans.duration;
    let delay = trans.delay;
    let total = delay.saturating_add(duration);
    let easing_fn = trans.easing.to_fn();
    let props = trans.properties;
    let generation = state.borrow().generation;
    let from = state.borrow().from.clone();
    let anim_id = format!("vgui-transition-{generation}");
    let anim_state = state.clone();

    // Use a linear GPUI clock and apply `easing_fn` after the delay. GPUI
    // applies its own easing before the animator callback, so supplying the
    // easing here would otherwise also ease the delay interval.
    el.with_animation(anim_id, Animation::new(total), move |mut el, delta| {
        let elapsed = total.mul_f32(delta);
        let active_elapsed = elapsed.saturating_sub(delay);
        let active = if duration.is_zero() {
            1.0
        } else {
            (active_elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0)
        };
        let eased = if active <= 0.0 {
            0.0
        } else if active >= 1.0 {
            1.0
        } else {
            easing_fn(active)
        };
        let interpolated = interpolate_refinement(&from, &target, eased, props);
        anim_state.borrow_mut().current = interpolated.clone();
        el.style().refine(&interpolated);
        el
    })
    .into_any_element()
}

/// Interpolate between two style snapshots for the properties in `props`.
///
/// Non-selected properties are taken from `to` (instant change, matching CSS
/// behavior for non-transitioned properties). Selected properties are blended
/// via [`gpui::Interpolate`] when both sides are set; otherwise `to` wins.
pub fn interpolate_refinement(
    from: &gpui::StyleRefinement,
    to: &gpui::StyleRefinement,
    phase: f32,
    props: TransitionProperties,
) -> gpui::StyleRefinement {
    let mut out = to.clone();

    if props.contains(TransitionProperties::OPACITY) {
        if let (Some(a), Some(b)) = (from.opacity, to.opacity) {
            out.opacity = Some(Interpolate::interpolate(a, b, phase));
        }
    }

    if props.contains(TransitionProperties::COLORS) {
        // background (solid fills only)
        if let (Some(fa), Some(tb)) = (&from.background, &to.background) {
            if let (Some(fc), Some(tc)) = (
                fa.color().and_then(|c| c.as_solid()),
                tb.color().and_then(|c| c.as_solid()),
            ) {
                out.background = Some(Fill::from(Interpolate::interpolate(fc, tc, phase)));
            }
        }
        // border color
        if let (Some(fc), Some(tc)) = (from.border_color, to.border_color) {
            out.border_color = Some(Interpolate::interpolate(fc, tc, phase));
        }
        // text color
        if let (Some(fc), Some(tc)) = (from.text.color, to.text.color) {
            out.text.color = Some(Interpolate::interpolate(fc, tc, phase));
        }
    }

    out
}

// ---------------------------------------------------------------------------
// Motion — fade, slide, scale configuration
// ---------------------------------------------------------------------------

/// Direction used by [`Motion::slide`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionDirection {
    /// Enter from below and move upward.
    #[default]
    Up,
    /// Enter from above and move downward.
    Down,
    /// Enter from the right and move leftward.
    Left,
    /// Enter from the left and move rightward.
    Right,
}

/// Alias matching the direction name used by other vgui APIs.
pub type SlideDirection = MotionDirection;

/// Visual effect configured by a [`Motion`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionKind {
    Fade,
    Slide(MotionDirection),
    Scale,
}

/// Pure configuration and sampling for a one-shot entrance/exit motion.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub kind: MotionKind,
    pub duration: Duration,
    pub delay: Duration,
    pub easing: MotionEasing,
    /// Initial fade opacity or scale.
    pub from: f32,
    /// Final fade opacity or scale.
    pub to: f32,
    /// Initial slide displacement in pixels.
    pub distance: f32,
}

impl Motion {
    pub fn fade() -> Self {
        Self {
            kind: MotionKind::Fade,
            duration: MotionDuration::Normal.as_duration(),
            delay: Duration::ZERO,
            easing: MotionEasing::Enter,
            from: 0.0,
            to: 1.0,
            distance: 0.0,
        }
    }

    pub fn slide(direction: MotionDirection) -> Self {
        Self {
            kind: MotionKind::Slide(direction),
            duration: MotionDuration::Normal.as_duration(),
            delay: Duration::ZERO,
            easing: MotionEasing::Move,
            from: 0.0,
            to: 1.0,
            distance: 8.0,
        }
    }

    pub fn scale() -> Self {
        Self {
            kind: MotionKind::Scale,
            duration: MotionDuration::Normal.as_duration(),
            delay: Duration::ZERO,
            easing: MotionEasing::Enter,
            from: 0.95,
            to: 1.0,
            distance: 0.0,
        }
    }

    pub const fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    pub const fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub const fn easing(mut self, easing: MotionEasing) -> Self {
        self.easing = easing;
        self
    }

    pub const fn from(mut self, from: f32) -> Self {
        self.from = from;
        self
    }

    pub const fn to(mut self, to: f32) -> Self {
        self.to = to;
        self
    }

    pub const fn distance(mut self, distance: f32) -> Self {
        self.distance = distance;
        self
    }

    pub fn total_duration(&self) -> Duration {
        self.delay.saturating_add(self.duration)
    }

    /// Sample the motion at `elapsed` since it was started, including its
    /// initial delay.
    pub fn sample(&self, elapsed: Duration) -> MotionSample {
        let (active, status) = active_progress(elapsed, self.delay, self.duration);
        let eased = if active <= 0.0 {
            0.0
        } else if active >= 1.0 {
            1.0
        } else {
            self.easing.sample(active)
        };
        let value = self.from + (self.to - self.from) * eased;
        let mut sample = MotionSample {
            progress: eased,
            status,
            opacity: 1.0,
            scale: 1.0,
            translation_x: 0.0,
            translation_y: 0.0,
        };
        match self.kind {
            MotionKind::Fade => sample.opacity = value,
            MotionKind::Scale => sample.scale = value,
            MotionKind::Slide(direction) => {
                let remaining = self.distance * (1.0 - eased);
                match direction {
                    MotionDirection::Up => sample.translation_y = remaining,
                    MotionDirection::Down => sample.translation_y = -remaining,
                    MotionDirection::Left => sample.translation_x = remaining,
                    MotionDirection::Right => sample.translation_x = -remaining,
                }
            }
        }
        sample
    }
}

/// Interpolated motion values at one point in time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionSample {
    pub progress: f32,
    pub status: MotionStatus,
    pub opacity: f32,
    pub scale: f32,
    pub translation_x: f32,
    pub translation_y: f32,
}

fn active_progress(elapsed: Duration, delay: Duration, duration: Duration) -> (f32, MotionStatus) {
    let active_elapsed = elapsed.saturating_sub(delay);
    if elapsed < delay {
        return (0.0, MotionStatus::Delayed);
    }
    if duration.is_zero() || active_elapsed >= duration {
        return (1.0, MotionStatus::Finished);
    }
    (
        (active_elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0),
        MotionStatus::Running,
    )
}

/// Apply a one-shot [`Motion`] to a styled element.
///
/// Fade animates opacity and slide animates relative insets. Scale multiplies
/// explicit width/height lengths (pixels, rems, or fractions); GPUI's
/// `StyleRefinement` has no arbitrary child transform for auto-sized layouts.
/// Reduced motion applies the final sample immediately.
pub fn animate_motion<E: gpui::IntoElement + Styled + 'static>(
    el: E,
    motion: impl Into<Motion>,
) -> gpui::AnyElement {
    let motion = motion.into();
    let final_sample = motion.sample(motion.total_duration());
    if reduce_motion() || motion.duration.is_zero() {
        return apply_motion_sample(el, &motion, final_sample).into_any_element();
    }

    let total = motion.total_duration();
    el.with_animation(
        format!("vgui-motion-{:?}", motion.kind),
        Animation::new(total),
        move |el, delta| {
            let sample = motion.sample(total.mul_f32(delta));
            apply_motion_sample(el, &motion, sample)
        },
    )
    .into_any_element()
}

fn apply_motion_sample<E: Styled>(mut el: E, motion: &Motion, sample: MotionSample) -> E {
    match motion.kind {
        MotionKind::Fade => {
            el.style().opacity = Some(sample.opacity);
        }
        MotionKind::Slide(_) => {
            el.style().position = Some(gpui::Position::Relative);
            el.style().inset.top = Some(Length::from(px(sample.translation_y)));
            el.style().inset.left = Some(Length::from(px(sample.translation_x)));
        }
        MotionKind::Scale => {
            let style = el.style();
            if let Some(width) = style.size.width.as_mut() {
                scale_length(width, sample.scale);
            }
            if let Some(height) = style.size.height.as_mut() {
                scale_length(height, sample.scale);
            }
        }
    }
    el
}

fn scale_length(length: &mut Length, scale: f32) {
    match length {
        Length::Definite(gpui::DefiniteLength::Fraction(fraction)) => *fraction *= scale,
        Length::Definite(gpui::DefiniteLength::Absolute(absolute)) => match absolute {
            gpui::AbsoluteLength::Pixels(pixels) => {
                *pixels = px(pixels.as_f32() * scale);
            }
            gpui::AbsoluteLength::Rems(rems) => {
                *rems = Rems(rems.0 * scale);
            }
        },
        Length::Auto => {}
    }
}

impl From<&Motion> for Motion {
    fn from(value: &Motion) -> Self {
        value.clone()
    }
}

// ---------------------------------------------------------------------------
// Target-driven value transition
// ---------------------------------------------------------------------------

/// Status of a timed transition or sequence segment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionStatus {
    #[default]
    Idle,
    Delayed,
    Running,
    Finished,
}

/// Values accepted by [`Transition`].
///
/// Implementations are provided for common numeric values and GPUI colors and
/// lengths. Integer interpolation rounds to the nearest representable value.
pub trait MotionInterpolate: Clone + PartialEq + 'static {
    fn interpolate(from: &Self, to: &Self, progress: f32) -> Self;
}

macro_rules! impl_motion_float {
    ($($ty:ty),*) => {$(
        impl MotionInterpolate for $ty {
            fn interpolate(from: &Self, to: &Self, progress: f32) -> Self {
                *from + (*to - *from) * progress as $ty
            }
        }
    )*};
}

impl_motion_float!(f32, f64);

macro_rules! impl_motion_int {
    ($($ty:ty),*) => {$(
        impl MotionInterpolate for $ty {
            fn interpolate(from: &Self, to: &Self, progress: f32) -> Self {
                let from = *from as f64;
                let to = *to as f64;
                (from + (to - from) * f64::from(progress)).round() as $ty
            }
        }
    )*};
}

impl_motion_int!(i32, i64, u32, u64);

macro_rules! impl_motion_gpui_interpolate {
    ($($ty:ty),*) => {$(
        impl MotionInterpolate for $ty {
            fn interpolate(from: &Self, to: &Self, progress: f32) -> Self {
                <$ty as Interpolate>::interpolate(*from, *to, progress)
            }
        }
    )*};
}

impl_motion_gpui_interpolate!(Pixels, Rems, Hsla, Rgba);

/// A target-driven transition whose clock is an explicit `Duration`.
///
/// `now` is relative to any application-owned epoch. When the target changes,
/// the transition samples its currently displayed value at that instant and
/// starts from there, so reversing mid-flight does not jump to an old endpoint.
#[derive(Clone, Debug, PartialEq)]
pub struct Transition<T> {
    from: T,
    to: T,
    started_at: Duration,
    duration: Duration,
    delay: Duration,
    easing: MotionEasing,
}

impl<T: MotionInterpolate> Transition<T> {
    /// Create a settled transition at `initial`.
    pub fn new(initial: T) -> Self {
        Self {
            from: initial.clone(),
            to: initial,
            started_at: Duration::ZERO,
            duration: MotionDuration::Normal.as_duration(),
            delay: Duration::ZERO,
            easing: MotionEasing::Move,
        }
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn easing(mut self, easing: MotionEasing) -> Self {
        self.easing = easing;
        self
    }

    pub fn target(&self) -> &T {
        &self.to
    }

    pub fn from(&self) -> &T {
        &self.from
    }

    pub fn started_at(&self) -> Duration {
        self.started_at
    }

    pub fn total_duration(&self) -> Duration {
        self.delay.saturating_add(self.duration)
    }

    /// Retarget at `now`, preserving the currently displayed value as the new
    /// start. Repeated calls with the current target are no-ops.
    pub fn set_target(&mut self, target: T, now: Duration) {
        if target == self.to {
            return;
        }
        self.from = self.value_at(now);
        self.to = target;
        self.started_at = now;
    }

    /// Alias for [`Transition::set_target`].
    pub fn retarget(&mut self, target: T, now: Duration) {
        self.set_target(target, now);
    }

    pub fn is_finished(&self, now: Duration) -> bool {
        self.from == self.to || now.saturating_sub(self.started_at) >= self.total_duration()
    }

    pub fn value_at(&self, now: Duration) -> T {
        self.sample(now).value
    }

    pub fn sample(&self, now: Duration) -> TransitionSample<T> {
        let elapsed = now.saturating_sub(self.started_at);
        let (active, mut status) = active_progress(elapsed, self.delay, self.duration);
        if self.from == self.to {
            status = MotionStatus::Finished;
        }
        let progress = if active <= 0.0 {
            0.0
        } else if active >= 1.0 {
            1.0
        } else {
            self.easing.sample(active)
        };
        TransitionSample {
            value: T::interpolate(&self.from, &self.to, progress),
            progress,
            status,
        }
    }
}

/// Sampled value and timing status for a [`Transition`].
#[derive(Clone, Debug, PartialEq)]
pub struct TransitionSample<T> {
    pub value: T,
    pub progress: f32,
    pub status: MotionStatus,
}

// ---------------------------------------------------------------------------
// Stagger and Sequence
// ---------------------------------------------------------------------------

/// Per-item delays for a fixed-size staggered reveal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stagger {
    item_count: usize,
    step: Duration,
}

impl Stagger {
    pub const fn new(item_count: usize, step: Duration) -> Self {
        Self { item_count, step }
    }

    pub const fn item_count(&self) -> usize {
        self.item_count
    }

    pub const fn step(&self) -> Duration {
        self.step
    }

    /// Delay for `index`. Indexes beyond the configured item count are clamped
    /// to the final item.
    pub fn delay(&self, index: usize) -> Duration {
        if self.item_count == 0 {
            return Duration::ZERO;
        }
        let index = index.min(self.item_count - 1);
        self.step
            .saturating_mul(index.min(u32::MAX as usize) as u32)
    }

    /// Alias for [`Stagger::delay`].
    pub fn delay_for(&self, index: usize) -> Duration {
        self.delay(index)
    }

    /// Delay from the start of the first item through the start of the last.
    pub fn total_delay(&self) -> Duration {
        self.delay(self.item_count.saturating_sub(1))
    }
}

/// One timed segment in a [`Sequence`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SequenceStep {
    pub duration: Duration,
    pub easing: MotionEasing,
}

impl SequenceStep {
    pub const fn new(duration: Duration) -> Self {
        Self {
            duration,
            easing: MotionEasing::Linear,
        }
    }

    pub const fn easing(mut self, easing: MotionEasing) -> Self {
        self.easing = easing;
        self
    }
}

impl From<Duration> for SequenceStep {
    fn from(duration: Duration) -> Self {
        Self::new(duration)
    }
}

/// A chain of timed segments. Each segment starts when the previous one ends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sequence {
    steps: Vec<SequenceStep>,
}

impl Sequence {
    pub fn new() -> Self {
        Self { steps: Vec::new() }
    }

    pub fn from_durations(durations: impl IntoIterator<Item = Duration>) -> Self {
        Self {
            steps: durations.into_iter().map(SequenceStep::new).collect(),
        }
    }

    pub fn step(mut self, step: impl Into<SequenceStep>) -> Self {
        self.steps.push(step.into());
        self
    }

    pub fn with_step(self, step: impl Into<SequenceStep>) -> Self {
        self.step(step)
    }

    pub fn push(&mut self, step: impl Into<SequenceStep>) {
        self.steps.push(step.into());
    }

    pub fn steps(&self) -> &[SequenceStep] {
        &self.steps
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn total_duration(&self) -> Duration {
        self.steps.iter().fold(Duration::ZERO, |total, step| {
            total.saturating_add(step.duration)
        })
    }

    pub fn sample(&self, elapsed: Duration) -> SequenceSample {
        if self.steps.is_empty() {
            return SequenceSample {
                index: 0,
                progress: 1.0,
                finished: true,
            };
        }

        let mut boundary = Duration::ZERO;
        for (index, step) in self.steps.iter().enumerate() {
            let end = boundary.saturating_add(step.duration);
            if elapsed < end || index + 1 == self.steps.len() {
                let local = elapsed.saturating_sub(boundary);
                let raw = if step.duration.is_zero() {
                    1.0
                } else {
                    (local.as_secs_f32() / step.duration.as_secs_f32()).clamp(0.0, 1.0)
                };
                let finished = index + 1 == self.steps.len() && raw >= 1.0;
                let progress = if raw <= 0.0 {
                    0.0
                } else if raw >= 1.0 {
                    1.0
                } else {
                    step.easing.sample(raw)
                };
                return SequenceSample {
                    index,
                    progress,
                    finished,
                };
            }
            boundary = end;
        }

        let last = self.steps.len() - 1;
        SequenceSample {
            index: last,
            progress: 1.0,
            finished: true,
        }
    }
}

/// Active sequence segment and its progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SequenceSample {
    /// Zero-based segment index. At completion this is the last segment.
    pub index: usize,
    /// Eased progress within `index`.
    pub progress: f32,
    /// True only after the final segment reaches its end.
    pub finished: bool,
}

// ---------------------------------------------------------------------------
// Presence
// ---------------------------------------------------------------------------

/// Mount phase for an element controlled by [`Presence`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresencePhase {
    Entering,
    Present,
    Exiting,
    #[default]
    Absent,
}

/// Retains an element through its exit animation.
///
/// The caller must keep rendering its child while [`Presence::should_render`]
/// is true. Once a closed presence reaches `Absent`, the child can be removed.
#[derive(Clone, Debug, PartialEq)]
pub struct Presence {
    target_open: bool,
    phase: PresencePhase,
    from: f32,
    to: f32,
    started_at: Duration,
    duration: Duration,
    enter_duration: Duration,
    exit_duration: Duration,
    easing: MotionEasing,
    enter_easing: MotionEasing,
    exit_easing: MotionEasing,
}

impl Presence {
    /// Create a presence state. An initially open presence starts entering;
    /// an initially closed one is absent.
    pub fn new(open: bool) -> Self {
        let duration = MotionDuration::Normal.as_duration();
        Self {
            target_open: open,
            phase: if open {
                PresencePhase::Entering
            } else {
                PresencePhase::Absent
            },
            from: 0.0,
            to: if open { 1.0 } else { 0.0 },
            started_at: Duration::ZERO,
            duration,
            enter_duration: duration,
            exit_duration: duration,
            easing: MotionEasing::Enter,
            enter_easing: MotionEasing::Enter,
            exit_easing: MotionEasing::Exit,
        }
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self.enter_duration = duration;
        self.exit_duration = duration;
        self
    }

    pub fn enter_duration(mut self, duration: Duration) -> Self {
        self.enter_duration = duration;
        if self.phase == PresencePhase::Entering {
            self.duration = duration;
        }
        self
    }

    pub fn exit_duration(mut self, duration: Duration) -> Self {
        self.exit_duration = duration;
        if self.phase == PresencePhase::Exiting {
            self.duration = duration;
        }
        self
    }

    pub fn easing(mut self, easing: MotionEasing) -> Self {
        self.enter_easing = easing;
        self.easing = easing;
        self.exit_easing = easing;
        self
    }

    pub fn phase(&self) -> PresencePhase {
        self.phase
    }

    pub fn is_open(&self) -> bool {
        self.target_open
    }

    /// Whether the caller should retain the child subtree.
    pub fn should_render(&self) -> bool {
        self.phase != PresencePhase::Absent
    }

    /// Change the open target at `now`, preserving the currently displayed
    /// progress when reversing.
    pub fn set_open(&mut self, open: bool, now: Duration) {
        if open == self.target_open {
            return;
        }
        let current = self.progress_at(now);
        self.target_open = open;
        self.from = current;
        self.to = if open { 1.0 } else { 0.0 };
        self.started_at = now;
        self.duration = if open {
            self.enter_duration
        } else {
            self.exit_duration
        };
        self.easing = if open {
            self.enter_easing
        } else {
            self.exit_easing
        };
        self.phase = if open {
            PresencePhase::Entering
        } else {
            PresencePhase::Exiting
        };

        if reduce_motion() || self.duration.is_zero() {
            self.finish(open);
        }
    }

    /// Update the target and sample at `now`.
    pub fn update(&mut self, open: bool, now: Duration) -> PresenceSample {
        self.set_open(open, now);
        self.sample(now)
    }

    /// Sample and advance the state at `now`.
    pub fn sample(&mut self, now: Duration) -> PresenceSample {
        self.sample_with_reduced(now, reduce_motion())
    }

    fn sample_with_reduced(&mut self, now: Duration, reduced: bool) -> PresenceSample {
        if reduced {
            self.finish(self.target_open);
        } else if matches!(self.phase, PresencePhase::Entering | PresencePhase::Exiting) {
            let elapsed = now.saturating_sub(self.started_at);
            if self.duration.is_zero() || elapsed >= self.duration {
                self.finish(self.target_open);
            }
        }

        let progress = self.progress_at(now);
        PresenceSample {
            phase: self.phase,
            progress,
            should_render: self.should_render(),
            finished: matches!(self.phase, PresencePhase::Present | PresencePhase::Absent),
        }
    }

    fn finish(&mut self, open: bool) {
        self.phase = if open {
            PresencePhase::Present
        } else {
            PresencePhase::Absent
        };
        self.from = if open { 1.0 } else { 0.0 };
        self.to = self.from;
    }

    fn progress_at(&self, now: Duration) -> f32 {
        match self.phase {
            PresencePhase::Present => 1.0,
            PresencePhase::Absent => 0.0,
            PresencePhase::Entering | PresencePhase::Exiting => {
                if self.duration.is_zero() {
                    return self.to;
                }
                let elapsed = now.saturating_sub(self.started_at);
                let raw = (elapsed.as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0);
                let eased = if raw >= 1.0 {
                    1.0
                } else {
                    self.easing.sample(raw)
                };
                self.from + (self.to - self.from) * eased
            }
        }
    }
}

/// Snapshot of a [`Presence`] at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresenceSample {
    pub phase: PresencePhase,
    /// 0 when absent and 1 when present, including partial exit/enter values.
    pub progress: f32,
    pub should_render: bool,
    pub finished: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transition_retargets_from_displayed_value() {
        let mut transition = Transition::new(0.0f32)
            .duration(Duration::from_millis(100))
            .easing(MotionEasing::Linear);

        transition.set_target(100.0, Duration::ZERO);
        assert_eq!(transition.value_at(Duration::from_millis(50)), 50.0);

        transition.set_target(0.0, Duration::from_millis(50));
        assert_eq!(transition.from(), &50.0);
        assert_eq!(transition.value_at(Duration::from_millis(75)), 37.5);
        assert_eq!(transition.value_at(Duration::from_millis(150)), 0.0);
        assert!(transition.is_finished(Duration::from_millis(150)));
    }

    #[test]
    fn transition_respects_delay_and_zero_duration() {
        let mut delayed = Transition::new(1.0f32)
            .duration(Duration::from_millis(100))
            .delay(Duration::from_millis(40))
            .easing(MotionEasing::Linear);
        delayed.set_target(2.0, Duration::ZERO);
        assert_eq!(
            delayed.sample(Duration::from_millis(20)).status,
            MotionStatus::Delayed
        );
        assert_eq!(delayed.value_at(Duration::from_millis(20)), 1.0);
        assert_eq!(delayed.value_at(Duration::from_millis(90)), 1.5);
        assert_eq!(delayed.value_at(Duration::from_millis(140)), 2.0);

        let mut immediate = Transition::new(1).duration(Duration::ZERO);
        immediate.set_target(2, Duration::ZERO);
        assert_eq!(immediate.value_at(Duration::ZERO), 2);
    }

    #[test]
    fn stagger_uses_item_count_and_step() {
        let stagger = Stagger::new(3, Duration::from_millis(20));
        assert_eq!(stagger.delay(0), Duration::ZERO);
        assert_eq!(stagger.delay(1), Duration::from_millis(20));
        assert_eq!(stagger.delay(2), Duration::from_millis(40));
        assert_eq!(stagger.delay(99), Duration::from_millis(40));
        assert_eq!(stagger.total_delay(), Duration::from_millis(40));
        assert_eq!(
            Stagger::new(0, Duration::from_millis(20)).delay(0),
            Duration::ZERO
        );
    }

    #[test]
    fn sequence_advances_by_segment_durations() {
        let sequence =
            Sequence::from_durations([Duration::from_millis(100), Duration::from_millis(200)]);
        let start = sequence.sample(Duration::ZERO);
        assert_eq!(
            (start.index, start.progress, start.finished),
            (0, 0.0, false)
        );
        let half = sequence.sample(Duration::from_millis(50));
        assert_eq!((half.index, half.progress), (0, 0.5));
        let second = sequence.sample(Duration::from_millis(100));
        assert_eq!(
            (second.index, second.progress, second.finished),
            (1, 0.0, false)
        );
        let second_half = sequence.sample(Duration::from_millis(200));
        assert_eq!((second_half.index, second_half.progress), (1, 0.5));
        let end = sequence.sample(Duration::from_millis(300));
        assert_eq!((end.index, end.progress, end.finished), (1, 1.0, true));
        assert!(Sequence::new().sample(Duration::ZERO).finished);
    }

    #[test]
    fn presence_retains_exiting_subtree_until_complete() {
        let mut presence = Presence::new(true)
            .enter_duration(Duration::from_millis(100))
            .exit_duration(Duration::from_millis(80))
            .easing(MotionEasing::Linear);
        let _ = presence.sample(Duration::from_millis(100));
        assert_eq!(presence.phase(), PresencePhase::Present);

        let exiting = presence.update(false, Duration::from_millis(100));
        assert_eq!(exiting.phase, PresencePhase::Exiting);
        assert!(exiting.should_render);
        assert_eq!(exiting.progress, 1.0);

        let halfway = presence.sample(Duration::from_millis(140));
        assert_eq!(halfway.phase, PresencePhase::Exiting);
        assert!((halfway.progress - 0.5).abs() < 1e-5);
        assert!(halfway.should_render);

        let removed = presence.sample(Duration::from_millis(180));
        assert_eq!(removed.phase, PresencePhase::Absent);
        assert!(!removed.should_render);
        assert!(removed.finished);
    }

    #[test]
    fn presence_retargets_exit_from_current_enter_value() {
        let mut presence = Presence::new(true)
            .duration(Duration::from_millis(100))
            .easing(MotionEasing::Linear);
        let entering = presence.sample(Duration::from_millis(50));
        assert!((entering.progress - 0.5).abs() < 1e-5);

        presence.set_open(false, Duration::from_millis(50));
        assert_eq!(presence.phase(), PresencePhase::Exiting);
        let exit = presence.sample(Duration::from_millis(75));
        assert!((exit.progress - 0.375).abs() < 1e-5);
    }

    #[test]
    fn reduced_transition_applies_hover_target_immediately() {
        let _ = REDUCE_MOTION_OVERRIDE.with(Cell::take);
        let base = StyleRefinement {
            opacity: Some(0.25),
            ..StyleRefinement::default()
        };
        let mut hover = base.clone();
        hover.opacity = Some(1.0);

        let mut state = HoverTransitionState::new(false, base.clone());
        let target = transition_target(true, &base, &hover);
        let mut element = apply_reduced_transition(gpui::div(), &mut state, target);
        assert_eq!(element.style().opacity, Some(1.0));
        assert_eq!(state.current.opacity, Some(1.0));

        let target = transition_target(false, &base, &hover);
        let mut element = apply_reduced_transition(element, &mut state, target);
        assert_eq!(element.style().opacity, Some(0.25));
        assert_eq!(state.current.opacity, Some(0.25));

        REDUCE_MOTION_OVERRIDE.with(|value| value.set(None));
    }

    #[test]
    fn reduced_presence_sets_terminal_phase_immediately() {
        let _ = REDUCE_MOTION_OVERRIDE.with(Cell::take);
        let mut presence = Presence::new(true).duration(Duration::from_secs(10));
        presence.set_open(false, Duration::ZERO);
        let removed = presence.sample_with_reduced(Duration::from_millis(1), true);
        assert_eq!(removed.phase, PresencePhase::Absent);
        assert!(!removed.should_render);
        REDUCE_MOTION_OVERRIDE.with(|value| value.set(None));
    }

    #[test]
    fn motion_samples_fade_slide_and_scale() {
        let fade = Motion::fade()
            .duration(Duration::from_millis(100))
            .easing(MotionEasing::Linear);
        assert_eq!(fade.sample(Duration::from_millis(50)).opacity, 0.5);
        assert_eq!(fade.sample(Duration::from_millis(100)).opacity, 1.0);

        let slide = Motion::slide(MotionDirection::Up)
            .distance(12.0)
            .duration(Duration::from_millis(100))
            .easing(MotionEasing::Linear);
        assert_eq!(slide.sample(Duration::ZERO).translation_y, 12.0);
        assert_eq!(slide.sample(Duration::from_millis(100)).translation_y, 0.0);

        let scale = Motion::scale()
            .duration(Duration::from_millis(100))
            .easing(MotionEasing::Linear);
        assert_eq!(scale.sample(Duration::from_millis(50)).scale, 0.975);
    }
}
