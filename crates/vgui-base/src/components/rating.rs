//! Controlled star-rating selection semantics without star visuals.

use std::rc::Rc;

use gpui::{AnyElement, App, IntoElement, ParentElement};
use vgui::{for_each, Css};

use super::button::{button as base_button, ButtonProps, ButtonStyles};

/// Produces the style for an interactive star button.
pub type RatingControlCss = Rc<dyn Fn() -> Css>;
/// Produces the style for a read-only star wrapper.
pub type RatingReadOnlyCss = Rc<dyn Fn() -> Css>;
/// Produces a glyph color style from its filled state.
pub type RatingGlyphCss = Rc<dyn Fn(bool) -> Css>;

/// Receives the selected one-based star value.
pub type RatingChangeHandler = Box<dyn Fn(usize, &mut App) + 'static>;

/// Visual slots for the rating row and each star state.
pub struct RatingStyles {
    pub root: Css,
    pub button: RatingControlCss,
    pub button_hover: RatingControlCss,
    pub read_only: RatingReadOnlyCss,
    pub glyph: RatingGlyphCss,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for RatingStyles {
    fn default() -> Self {
        Self {
            root: empty_css(),
            button: Rc::new(empty_css),
            button_hover: Rc::new(empty_css),
            read_only: Rc::new(empty_css),
            glyph: Rc::new(|_| empty_css()),
        }
    }
}

/// Props for [`rating`].
pub struct RatingProps {
    pub value: f32,
    pub count: usize,
    pub on_change: Option<RatingChangeHandler>,
    pub styles: RatingStyles,
}

/// Round `value` to whole filled stars, clamped to a non-empty star count.
pub fn filled_stars(value: f32, count: usize) -> usize {
    let count = count.max(1);
    (value.round().max(0.0) as usize).min(count)
}

/// Render a controlled rating. Supplying `on_change` makes every star a button.
pub fn rating(props: RatingProps) -> AnyElement {
    let RatingProps {
        value,
        count,
        on_change,
        styles,
    } = props;
    let count = count.max(1);
    let rounded = filled_stars(value, count);
    let interactive = on_change.is_some();
    let on_change = on_change.map(Rc::new);
    let RatingStyles {
        root,
        button,
        button_hover,
        read_only,
        glyph,
    } = styles;

    vgui::view! {
        <div style={root}>
            {for_each(0..count, move |i: usize, _| {
                let filled = i < rounded;
                let glyph_text = if filled { "\u{2605}" } else { "\u{2606}" };
                let glyph_style = glyph(filled);
                let on_change = on_change.clone();
                if interactive {
                    let target = i + 1;
                    let button_style = button();
                    let hover_style = button_hover();
                    let glyph = vgui::view! {
                        <span style={glyph_style}>{glyph_text}</span>
                    }
                    .into_any_element();
                    base_button(ButtonProps {
                        disabled: false,
                        accessibility_label: None,
                        selected: filled,
                        styles: ButtonStyles {
                            base: button_style,
                            hover: Some(hover_style),
                            ..ButtonStyles::default()
                        },
                        on_click: Some(Box::new(move |cx| {
                            if let Some(cb) = on_change.as_ref() {
                                cb(target, cx);
                            }
                        })),
                        children: vec![glyph],
                    })
                } else {
                    let read_only_style = read_only();
                    vgui::view! {
                        <span style={read_only_style}>
                            <span style={glyph_style}>{glyph_text}</span>
                        </span>
                    }.into_any_element()
                }
            })}
        </div>
    }
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::filled_stars;

    #[test]
    fn rounds_and_clamps_to_the_star_count() {
        assert_eq!(filled_stars(2.4, 5), 2);
        assert_eq!(filled_stars(2.5, 5), 3);
        assert_eq!(filled_stars(-1.0, 5), 0);
        assert_eq!(filled_stars(9.0, 5), 5);
    }

    #[test]
    fn zero_count_still_has_one_structural_star() {
        assert_eq!(filled_stars(0.0, 0), 0);
        assert_eq!(filled_stars(1.0, 0), 1);
    }
}
