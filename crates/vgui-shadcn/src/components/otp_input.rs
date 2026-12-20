//! Segmented one-time-code (OTP) entry.
//!
//! Renders one single-character box per digit. Typing into a box stores its
//! final character; once every box is filled the assembled code is published
//! through `on_complete`. Pasting a multi-character code into any box spreads
//! the characters across the remaining boxes.

use std::rc::Rc;

use gpui::AnyElement;
use vgui::css;
use vgui_base::components::otp::{
    otp_input as base_otp_input, OtpCompleteHandler, OtpProps, OtpStyles,
};

/// Controlled-ish OTP field of `length` single-character boxes.
///
/// `on_complete(code, cx)` fires whenever all boxes hold a digit/character,
/// with the concatenated code. Editing a box to empty clears completion until
/// the code is whole again.
pub fn otp_input(length: usize, on_complete: OtpCompleteHandler) -> AnyElement {
    base_otp_input(OtpProps {
        length,
        on_complete,
        styles: OtpStyles {
            row: css! {
                display: flex;
                flex-direction: row;
                gap: 8px;
            },
            cell: Rc::new(|_| {
                css! {
                    width: 40px;
                    height: 44px;
                    text-align: center;
                    font-size: 18px;
                    background: var(--background);
                    color: var(--foreground);
                    border-width: 1px;
                    border-style: solid;
                    border-color: var(--input);
                    border-radius: var(--radius);
                }
            }),
        },
    })
}
