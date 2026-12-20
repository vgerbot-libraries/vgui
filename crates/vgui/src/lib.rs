//! vgui — a declarative, reactive GUI framework for Rust, built on gpui.
//!
//! Provides the `view!` macro for JSX-like views, `css!`/`tw!` for styling,
//! SolidJS-style reactivity (`create_signal`, `create_memo`, `create_effect`),
//! and built-in control-flow and input components.
#![allow(clippy::type_complexity)]

extern crate self as vgui;

pub use vgui_css::css;
pub use vgui_css::theme;
pub use vgui_css::variants;
pub use vgui_tailwind::tw;
pub use vgui_view::vgui_component;
pub use vgui_view::view;

pub mod a11y;
mod animation;
mod aria;
pub mod breakpoint;
mod canvas;
mod child;
mod clipboard;
mod context;
mod control;
mod direction;
mod event;
mod focus_trap;
mod form;
mod grid_areas;
mod history;
mod i18n;
mod img;
mod input_text;
mod input_widgets;
mod label;
mod overlay;
pub mod prelude;
mod reactive;
mod ref_handle;
mod root;
pub mod router;
mod shortcuts;
pub mod speech;
mod spread;
mod style;
pub mod theme;
mod tw_dynamic;
mod virtual_list;
mod web;
mod window;

/// In-memory headless window and input simulation for interaction tests.
#[cfg(all(not(target_family = "wasm"), any(test, feature = "test-support")))]
pub mod headless;
pub use crate::a11y::{with_a11y_extensions, A11yElement, A11yExtensions, LiveRegionPriority};

pub use crate::breakpoint::__apply_breakpoint_styles;
pub use crate::breakpoint::Breakpoint;
pub use crate::canvas::{
    canvas_element, color, parse_color, CanvasTextAlign, ColorParseError, Context2D, TextMetrics,
};
pub use crate::child::{click, into_child, IntoViewChild};
pub use crate::clipboard::{read_text, write_text};
pub use crate::context::{__provider_scope_enter, __provider_scope_exit};
pub use crate::context::{provide_context, use_context, use_context_or, Context, ProviderGuard};
pub use crate::control::{details, for_each, for_each_or, meter, progress, show, show_when};
#[doc(hidden)]
pub use crate::direction::{
    __resolve_logical_text_align, __set_logical_margin, __set_logical_padding, __tw_margin_end,
    __tw_margin_start, __tw_padding_end, __tw_padding_start,
};
pub use crate::direction::{
    direction, global_direction, provide_direction, resolve_edge, row_direction, set_direction,
    set_global_direction, set_logical_margin, set_logical_padding, set_tree_indent, use_direction,
    with_direction, Direction, DirectionContext, DirectionProvider, LogicalDirectionExt,
    LogicalEdge, LogicalTextAlign, PhysicalEdge, DIRECTION_CONTEXT,
};
pub use crate::event::{
    has_active_drag, KeyboardEvent, PointerEvent, PointerType, ResizeEvent, WheelEvent,
};
pub use crate::form::{__form_reset, __form_submit, form_scope};
pub use crate::history::UndoHistory;
#[doc(hidden)]
pub use crate::i18n::__translate_args;
pub use crate::i18n::{
    load_builtin_catalog_json, load_catalog_json, locale, notify_i18n, plural_category,
    register_builtin_messages, register_messages, set_fallback_locales, set_locale, translate,
    translate_checked, translate_count, translate_with, use_i18n, Catalog, I18nCore, I18nError,
    PluralCategory, PluralOperands, DEFAULT_LOCALE,
};
pub use crate::input_text::{
    input_cb, normalize_highlights, str_change_cb, text_area, text_input, TextAreaProps, TextInput,
    TextInputProps, TextKind,
};
pub use crate::input_widgets::{__radiogroup_scope_enter, __radiogroup_scope_exit};
pub use crate::input_widgets::{
    bool_change_cb, checkbox, datalist, f64_change_cb, file_input, files_cb, radio, radiogroup,
    range_input, register_datalist, select, select_with_options, str_select_change_cb,
    CheckboxProps, FileProps, RadioProps, RangeProps, SelectProps,
};
pub use crate::label::{__label_scope_enter, focus_label_target, label_scope_exit, LabelTarget};
pub use crate::overlay::{
    dialog, dialog_with_options, floating, floating_at, floating_at_with_options,
    floating_with_options, portal, DialogAlignment, DialogOptions, FloatingOptions, Placement,
};
pub use crate::reactive::{
    create_effect, create_memo, create_signal, create_store, enter_child_scope, exit_child_scope,
    get_viewport_height, get_viewport_width, index_list, index_list_or, next_auto_id, on_cleanup,
    set_interval, set_timeout, use_interval, use_key_down, use_key_up, IntervalHandle, ReadSignal,
    SetStore, Store, TimeoutHandle, WriteSignal,
};
pub use crate::ref_handle::NodeRef;
pub use crate::root::{mount, VguiRoot};
pub use crate::router::{build_path, create_router, match_pattern, RouteMatch, Router};
pub use crate::shortcuts::{
    use_shortcuts, CommandOptions, ContextOptions, Interceptor, KeyEventType, Keyboard,
    KeymapOptions, Shortcut, ShortcutContext, ShortcutEvent, Shortcuts,
};
pub use crate::virtual_list::{
    use_scroll_handle, ScrollStrategy, UniformListScrollHandle, VirtualListController,
    VirtualListState,
};
pub use gpui::{CursorStyle, DragMoveEvent, ExternalPaths};
// Hidden macro-facing converters wrapping user closures into gpui listeners.
pub use crate::animation::{
    animate_motion, apply_animation, apply_animation_expr, apply_transition,
    clear_reduce_motion_override, init_reduced_motion, interpolate_refinement, reduce_motion,
    set_reduce_motion, set_reduce_motion_in_app, Easing, Motion, MotionDirection, MotionDuration,
    MotionEasing, MotionInterpolate, MotionKind, MotionSample, MotionStatus, MotionTokens,
    Presence, PresencePhase, PresenceSample, Sequence, SequenceSample, SequenceStep,
    SlideDirection, Stagger, Transition, TransitionProperties, TransitionSample, TwAnimation,
    TwTransition,
};
pub use crate::event::{
    __dom_contextmenu, __dom_dblclick, __dom_hover, __dom_key_down, __dom_key_up,
    __dom_pointer_down, __dom_pointer_move, __dom_pointer_up, __dom_wheel,
};
pub use crate::focus_trap::FocusTrapRegistration;
pub use crate::img::__img_with_events;
pub use crate::reactive::__register_resize_handler;
pub use crate::reactive::{__register_key_down_handler, __register_key_up_handler};
pub use crate::spread::Spread;
pub use crate::style::{ApplyStyle, Css, TwStyle};
pub use crate::style::{IntoTwStyle, TwClass, TwClassSource};
pub use crate::theme::{set_theme, with_theme, CssValue, Theme};
pub use crate::tw_dynamic::tw_dynamic;
// Hidden helpers called by macro-emitted `var()` code.
pub use crate::theme::{
    __apply_text_decoration, __apply_text_decoration_style, __resolve_align_content,
    __resolve_align_items, __resolve_border_style, __resolve_box_shadow, __resolve_cursor,
    __resolve_display, __resolve_flex_direction, __resolve_flex_wrap, __resolve_font_style,
    __resolve_justify, __resolve_overflow, __resolve_position, __resolve_scrollbar_width,
    __resolve_text_align, __resolve_text_overflow, __resolve_visibility, __resolve_white_space,
    __var_absolute, __var_color, __var_definite, __var_font_family, __var_font_weight,
    __var_keyword, __var_length, __var_line_height, __var_number, __weight_from_name,
    __weight_from_number,
};

pub use crate::window::{
    on_window_closed, open_window, set_app_menus, use_window_should_close, with_window,
    AnyWindowHandle, Menu, MenuItem, ResizeEdge, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowHandle, WindowKind, WindowOptions,
};

/// Web (WASM) platform helper. Call from the `#[wasm_bindgen(start)]`
/// entry point to prevent browser keyboard defaults (Tab focus escape,
/// Space scroll, etc.) when running in a browser canvas.
///
/// On non-WASM targets this is a no-op.
pub use crate::web::intercept_keyboard_events;

// Hidden helper called by macro-emitted `ref=` code.
pub use crate::reactive::__bind_ref;
#[doc(hidden)]
pub use crate::reactive::get_or_create_view as __get_or_create_view;
#[doc(hidden)]
pub use crate::reactive::with_root_cx as __with_root_cx;

// Hidden helpers called by macro-emitted <Switch>/<Index> code.
pub use crate::reactive::__try_current;
pub use crate::reactive::{
    __index_dispose_excess, __switch_dispose_inactive, __switch_enter_branch, __switch_exit_branch,
};

// Hidden helpers for grid-template-areas / grid-area resolution.
pub use crate::grid_areas::{__push_grid_areas, __resolve_grid_area, GridAreasGuard};

// Hidden helpers for ARIA role/attribute resolution.
pub use crate::aria::{__resolve_aria_role, __resolve_toggled};

// Internal test helpers — not part of the public API. Exposed so integration
// tests can simulate a render scope without spinning up a full gpui App.
pub use crate::reactive::{__test_enter_render_scope, __test_exit_render_scope};

#[cfg(test)]
mod style_tests;
