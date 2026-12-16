//! Strict single-select with shadcn styling.
//!
//! The controlled value and every builder option live here; behavior (filter,
//! cursor, keyboard, popup interaction) and the structural render live in
//! `vgui_base::components::select`. This module owns only `SelectSize` and
//! the shadcn color/typography/geometry slots.

use std::rc::Rc;

use gpui::{
    px, AnyElement, App, ElementId, IntoElement, ParentElement, Pixels, Refineable, SharedString,
    Styled,
};
use vgui::{css, Css};
use vgui_base::components::select::{
    select as base_select, ChangeHandler, DismissHandler, SelectItem as BaseSelectItem,
    SelectProps as BaseSelectProps, SelectStyles as BaseSelectStyles,
};
use vgui_base::state_style::{chain, StateStyles};

use crate::components::icon::icon;

pub use vgui_base::components::select::{
    EmptyRenderer, Matcher, RowRenderer, SelectGroup, SelectItem, SelectItems,
};

/// Trigger and option heights, matching gpui-kit's four select sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectSize {
    Xs,
    Sm,
    #[default]
    Md,
    Lg,
}

impl SelectSize {
    fn height(self) -> Pixels {
        match self {
            Self::Xs => px(20.),
            Self::Sm => px(24.),
            Self::Md => px(32.),
            Self::Lg => px(44.),
        }
    }

    fn font_size(self) -> Pixels {
        match self {
            Self::Xs | Self::Sm => px(12.),
            Self::Md | Self::Lg => px(14.),
        }
    }

    fn horizontal_padding(self) -> Pixels {
        match self {
            Self::Xs => px(6.),
            Self::Sm => px(8.),
            Self::Md | Self::Lg => px(12.),
        }
    }
}

/// Props for [`select`]. Construct with [`ShadcnSelectProps::new`] and chain
/// optional configuration; fields are private so new options remain compatible.
pub struct ShadcnSelectProps<V> {
    items: SelectItems<V>,
    value: Option<V>,
    on_change: ChangeHandler<V>,
    on_dismiss: Option<DismissHandler>,
    id: Option<ElementId>,
    searchable: bool,
    search_placeholder: SharedString,
    placeholder: SharedString,
    accessibility_label: Option<SharedString>,
    menu_width: Option<Pixels>,
    menu_max_h: Pixels,
    icon: Option<AnyElement>,
    title_prefix: Option<String>,
    clearable: bool,
    disabled: bool,
    empty: Option<EmptyRenderer>,
    appearance: bool,
    focus_ring: bool,
    size: SelectSize,
    matcher: Option<Matcher<V>>,
    render_item: Option<RowRenderer<V>>,
}

impl<V> ShadcnSelectProps<V> {
    pub fn new(
        items: impl Into<SelectItems<V>>,
        value: Option<V>,
        on_change: ChangeHandler<V>,
    ) -> Self {
        Self {
            items: items.into(),
            value,
            on_change,
            on_dismiss: None,
            id: None,
            searchable: false,
            search_placeholder: "Search…".into(),
            placeholder: "Select an option".into(),
            accessibility_label: None,
            menu_width: None,
            menu_max_h: px(320.),
            icon: None,
            title_prefix: None,
            clearable: false,
            disabled: false,
            empty: None,
            appearance: true,
            focus_ring: true,
            size: SelectSize::Md,
            matcher: None,
            render_item: None,
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    pub fn search_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.search_placeholder = placeholder.into();
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn on_dismiss(mut self, on_dismiss: Rc<dyn Fn(&mut App)>) -> Self {
        self.on_dismiss = Some(on_dismiss);
        self
    }

    /// Set an explicit popup width. The default follows the trigger width.
    pub fn menu_width(mut self, width: Pixels) -> Self {
        self.menu_width = Some(width);
        self
    }

    pub fn menu_max_h(mut self, height: Pixels) -> Self {
        self.menu_max_h = height;
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    pub fn title_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.title_prefix = Some(prefix.into());
        self
    }

    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn appearance(mut self, appearance: bool) -> Self {
        self.appearance = appearance;
        self
    }

    pub fn focus_ring(mut self, enabled: bool) -> Self {
        self.focus_ring = enabled;
        self
    }

    pub fn size(mut self, size: SelectSize) -> Self {
        self.size = size;
        self
    }

    /// Override case-insensitive title substring matching.
    pub fn matcher(mut self, matcher: impl Fn(&SelectItem<V>, &str) -> bool + 'static) -> Self {
        self.matcher = Some(Rc::new(matcher));
        self
    }

    /// Customize an option row. Arguments are `(item, selected, highlighted)`.
    /// The outer row still owns sizing, events and accessibility.
    pub fn render_item<E>(
        mut self,
        renderer: impl Fn(&SelectItem<V>, bool, bool) -> E + 'static,
    ) -> Self
    where
        E: IntoElement + 'static,
    {
        self.render_item = Some(Rc::new(move |item, selected, highlighted| {
            renderer(item, selected, highlighted).into_any_element()
        }));
        self
    }

    pub fn empty<E>(mut self, renderer: impl Fn() -> E + 'static) -> Self
    where
        E: IntoElement + 'static,
    {
        self.empty = Some(Rc::new(move || renderer().into_any_element()));
        self
    }
}

/// Render a controlled, shadcn-styled single select.
pub fn select<V>(props: ShadcnSelectProps<V>) -> AnyElement
where
    V: Clone + PartialEq + 'static,
{
    let ShadcnSelectProps {
        items,
        value,
        on_change,
        on_dismiss,
        id,
        searchable,
        search_placeholder,
        placeholder,
        accessibility_label,
        menu_width,
        menu_max_h,
        icon: custom_icon,
        title_prefix,
        clearable,
        disabled,
        empty,
        appearance,
        focus_ring,
        size,
        matcher,
        render_item,
    } = props;

    let height = size.height();
    let font_size = size.font_size();
    let padding_x = size.horizontal_padding();

    let trigger_base = dynamic(move || {
        gpui::StyleRefinement::default()
            .h(height)
            .px(padding_x)
            .text_size(font_size)
            .gap_2()
            .cursor_pointer()
    });
    let appearance_css = if appearance {
        css! {
            background: var(--background);
            border-width: 1px;
            border-style: solid;
            border-color: var(--input);
            border-radius: var(--radius);
        }
    } else {
        css! {
            background: rgba(0, 0, 0, 0);
            border-width: 0px;
            border-radius: var(--radius);
        }
    };
    let trigger_base = chain([trigger_base, appearance_css]);
    fn ring() -> gpui::Hsla {
        vgui::__var_color("--ring", Some(gpui::hsla(0., 0., 0., 1.)))
    }
    let trigger_selected = if appearance {
        Some(dynamic(move || {
            gpui::StyleRefinement::default().border_color(ring())
        }))
    } else {
        None
    };
    let trigger_focus = if focus_ring && appearance && !disabled {
        Some(dynamic(move || {
            gpui::StyleRefinement::default().border_color(ring())
        }))
    } else {
        None
    };
    let trigger_disabled = Some(css! {
        opacity: 0.5;
        cursor: default;
    });

    let trigger = StateStyles {
        base: trigger_base,
        selected: trigger_selected,
        focus: trigger_focus,
        disabled: trigger_disabled,
        ..StateStyles::default()
    };

    let title = css! { color: var(--foreground); };
    let title_muted = css! { color: var(--muted-foreground); };

    let menu = chain([
        css! {
            background: var(--popover);
            color: var(--popover-foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
            padding: 4px;
        },
        dynamic(|| gpui::StyleRefinement::default().shadow_md()),
    ]);

    let search_box = css! {
        position: relative;
        width: 100%;
        border-width: 0px;
        border-bottom-width: 1px;
        border-color: var(--border);
    };
    let search_input = css! {
        width: 100%;
        height: 34px;
        padding: 4px 8px 4px 30px;
        background: rgba(0, 0, 0, 0);
        color: var(--popover-foreground);
        border-width: 0px;
        font-size: 13px;
    };

    let header = Rc::new(move || {
        let geometry = dynamic(move || {
            gpui::StyleRefinement::default()
                .flex()
                .items_center()
                .px(px(12.))
                .h(height)
        });
        chain([
            geometry,
            css! {
                color: var(--muted-foreground);
                font-size: 12px;
                font-weight: 500;
            },
        ])
    });

    let item = Rc::new(
        move |item: &BaseSelectItem<V>, _selected: bool, highlighted: bool| {
            let geometry = dynamic(move || {
                gpui::StyleRefinement::default()
                    .h(height)
                    .px(px(12.))
                    .gap_2()
                    .text_size(font_size)
            });
            let colors = if highlighted {
                css! {
                    background: var(--accent);
                    color: var(--accent-foreground);
                }
            } else {
                css! {
                    background: var(--popover);
                    color: var(--popover-foreground);
                }
            };
            let state = if item.is_disabled() {
                css! { opacity: 0.5; cursor: default; }
            } else {
                css! { cursor: pointer; }
            };
            chain([geometry, colors, state])
        },
    );

    let empty_style = css! {
        padding: 24px 12px;
        text-align: center;
        font-size: 13px;
        color: var(--muted-foreground);
    };
    let clear = css! {
        display: flex;
        align-items: center;
        justify-content: center;
    };

    let muted_icon = || vgui::__var_color("--muted-foreground", Some(gpui::hsla(0., 0., 0.45, 1.)));
    let search_icon = Some(
        gpui::div()
            .absolute()
            .left(px(10.))
            .top(px(9.))
            .child(icon("search").size_px(14.).color(muted_icon()))
            .into_any_element(),
    );
    let chevron = Some(custom_icon.unwrap_or_else(|| {
        icon("chevron_down")
            .size_px(16.)
            .color(muted_icon())
            .into_any_element()
    }));
    let clear_icon = Some(
        icon("close")
            .size_px(14.)
            .color(muted_icon())
            .into_any_element(),
    );
    let indicator = Rc::new(move |selected: bool| {
        if selected {
            icon("check")
                .size_px(14.)
                .color(vgui::__var_color(
                    "--accent-foreground",
                    Some(gpui::hsla(0., 0., 0.1, 1.)),
                ))
                .into_any_element()
        } else {
            gpui::div().w(px(14.)).into_any_element()
        }
    });

    let styles = BaseSelectStyles {
        trigger,
        title,
        title_muted,
        menu,
        search_box,
        search_input,
        header,
        item,
        empty: empty_style,
        clear,
        search_icon,
        chevron,
        clear_icon,
        indicator,
    };

    base_select(BaseSelectProps {
        items,
        value,
        on_change,
        on_dismiss,
        id,
        searchable,
        search_placeholder,
        placeholder,
        accessibility_label,
        menu_width,
        menu_max_h,
        fallback_menu_width: px(240.),
        popup_offset: px(6.),
        search_row_height: px(35.),
        title_prefix,
        clearable,
        disabled,
        matcher,
        render_item,
        empty,
        styles,
    })
}

/// Build a `Css` layer from a dynamic `StyleRefinement` produced by gpui's
/// `Styled` builder methods.
fn dynamic(build: impl FnOnce() -> gpui::StyleRefinement + 'static) -> Css {
    Css::new(move |target| {
        let refinement = build();
        target.refine(&refinement);
    })
}
