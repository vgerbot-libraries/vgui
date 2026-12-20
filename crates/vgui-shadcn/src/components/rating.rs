use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::rating::{
    rating as base_rating, RatingChangeHandler, RatingProps, RatingStyles,
};

/// Star rating. Controlled by `value` (rounded to the nearest whole star).
/// When `on_change` is supplied the stars are interactive buttons, otherwise
/// the rating is read-only.
#[vgui_component]
pub fn rating(
    value: f32,
    count: usize,
    on_change: Option<RatingChangeHandler>,
) -> impl gpui::IntoElement {
    base_rating(RatingProps {
        value,
        count,
        on_change,
        styles: RatingStyles {
            root: css! {
                display: flex;
                flex-direction: row;
                align-items: center;
                gap: 2px;
            },
            button: Rc::new(|| {
                css! {
                    border-width: 0px;
                    padding: 0px;
                    cursor: pointer;
                    text-align: center;
                    font-size: 18px;
                    line-height: 1;
                }
            }),
            button_hover: Rc::new(|| css! { opacity: 0.8; }),
            read_only: Rc::new(|| css! { font-size: 18px; line-height: 1; }),
            glyph: Rc::new(|filled| {
                if filled {
                    css! { color: #f59e0b; }
                } else {
                    css! { color: var(--muted-foreground); }
                }
            }),
        },
    })
}
