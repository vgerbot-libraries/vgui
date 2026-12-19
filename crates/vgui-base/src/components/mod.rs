//! Headless behavior components.
//!
//! Each module exposes a plain function plus an explicit props struct — no
//! `#[vgui_component]` macro, so PascalCase JSX names remain exclusive to the
//! style layer. Components contain structural styling only; all presentation
//! arrives through `vgui::Css` slots on their props.

pub mod accordion;
pub mod alert_dialog;
pub mod animation;
pub mod attachment;
pub mod breadcrumb;
pub mod bubble;
pub mod button;
pub mod button_group;
pub mod calendar;
pub mod carousel;
pub mod chart;
pub mod checkbox;
pub mod clipboard;
pub mod code_editor;
pub mod combobox;
pub mod command_palette;
pub mod content;
pub mod date_picker;
pub mod description_list;
pub mod dialog;
pub mod diff;
pub mod dock;
pub mod drawer;
pub mod form;
pub mod grid_layout;
pub mod group_box;
pub mod hover_card;
pub mod input;
pub mod input_group;
pub mod inspector;
pub mod link;
pub mod list;
pub mod markdown;
pub mod marker;
pub mod menu;
pub mod message;
pub mod native_menu;
pub mod nav_stack;
pub mod navigation;
pub mod number_input;
pub mod otp;
pub mod overlay;
pub mod pagination;
pub mod picker;
pub mod plot;
pub mod progress;
pub mod questionnaire;
pub mod radio;
pub mod rating;
pub mod resizable;
pub mod scrollbar;
pub mod select;
pub mod setting;
pub mod slider;
pub mod stepper;
pub mod steps;
pub mod surface;
pub mod switch;
pub mod table;
pub mod tag;
pub mod text_view;
pub mod time_field;
pub mod toast;
pub mod toggle;
pub mod toggle_group;
pub mod toolbar;
pub mod touch_selection;
pub mod tree;
pub mod virtual_list;
pub mod window_chrome;
