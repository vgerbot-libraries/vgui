use gpui::{
    px, relative, DefiniteLength, Display, FlexDirection, GridPlacement, Hsla, Length, Overflow,
    StyleRefinement, Styled,
};

use crate::{
    css, set_theme, theme, tw, tw_dynamic, twc, variants, ApplyStyle, IntoTwStyle, Theme, TwClass,
};

struct Probe(StyleRefinement);

impl Styled for Probe {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.0
    }
}

#[test]
fn css_flex_padding_background_width() {
    let probe = css! {
        display: flex;
        padding: 8px;
        background: #505050;
        width: 50%;
    }
    .apply(Probe(Default::default()));
    assert_eq!(probe.0.display, Some(Display::Flex));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(8.))));
    assert!(probe.0.background.is_some());
    assert_eq!(probe.0.size.width, Some(Length::from(relative(0.5))));
}

#[test]
fn css_margin_auto() {
    let probe = css! { margin: auto; }.apply(Probe(Default::default()));
    assert_eq!(probe.0.margin.top, Some(Length::Auto));
    assert_eq!(probe.0.margin.right, Some(Length::Auto));
    assert_eq!(probe.0.margin.bottom, Some(Length::Auto));
    assert_eq!(probe.0.margin.left, Some(Length::Auto));
}

#[test]
fn tw_flex_col_padding() {
    let style = tw!("flex flex-col p-4");
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.display, Some(Display::Flex));
    assert_eq!(probe.0.flex_direction, Some(FlexDirection::Column));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(16.))));
    assert_eq!(probe.0.padding.right, Some(DefiniteLength::from(px(16.))));
    assert_eq!(probe.0.padding.bottom, Some(DefiniteLength::from(px(16.))));
    assert_eq!(probe.0.padding.left, Some(DefiniteLength::from(px(16.))));
}

#[test]
fn tw_gap_and_justify() {
    let style = tw!("gap-3 justify-center items-center");
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.gap.width, Some(DefiniteLength::from(px(12.))));
    assert_eq!(probe.0.gap.height, Some(DefiniteLength::from(px(12.))));
    assert_eq!(probe.0.justify_content, Some(gpui::JustifyContent::Center));
    assert_eq!(probe.0.align_items, Some(gpui::AlignItems::Center));
}

#[test]
fn tw_bg_color() {
    let style = tw!("bg-blue-500");
    let probe = style.apply_to(Probe(Default::default()));
    assert!(probe.0.background.is_some());
}

#[test]
fn tw_text_color_and_size() {
    let style = tw!("text-white text-xl");
    let probe = style.apply_to(Probe(Default::default()));
    assert!(probe.0.text.color.is_some());
    assert_eq!(
        probe.0.text.font_size,
        Some(gpui::AbsoluteLength::from(px(20.)))
    );
}

#[test]
fn tw_arbitrary_values() {
    let style = tw!("w-[500px] h-[250px] bg-[#505050]");
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.size.width, Some(Length::from(px(500.))));
    assert_eq!(probe.0.size.height, Some(Length::from(px(250.))));
    assert!(probe.0.background.is_some());
}

#[test]
fn tw_hover_variant() {
    let style = tw!("bg-blue-500 hover:bg-blue-600");
    assert!(style.hover.is_some());
    assert!(style.focus.is_none());
    assert!(style.active.is_none());
}

#[test]
fn tw_rounded() {
    let style = tw!("rounded-lg");
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(
        probe.0.corner_radii.top_left,
        Some(gpui::AbsoluteLength::from(px(8.)))
    );
}

#[test]
fn tw_margin_auto() {
    let style = tw!("m-auto");
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.margin.top, Some(Length::Auto));
    assert_eq!(probe.0.margin.right, Some(Length::Auto));
    assert_eq!(probe.0.margin.bottom, Some(Length::Auto));
    assert_eq!(probe.0.margin.left, Some(Length::Auto));
}

#[test]
fn tw_width_height() {
    let style = tw!("w-full h-full");
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.size.width, Some(Length::from(relative(1.))));
    assert_eq!(probe.0.size.height, Some(Length::from(relative(1.))));
}

#[test]
fn tw_opacity_modifier() {
    let style = tw!("bg-red-500/50");
    let probe = style.apply_to(Probe(Default::default()));
    assert!(probe.0.background.is_some());
}

#[test]
fn tw_border() {
    let style = tw!("border border-2 border-red-500");
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(
        probe.0.border_widths.top,
        Some(gpui::AbsoluteLength::from(px(2.)))
    );
    assert!(probe.0.border_color.is_some());
}

#[test]
fn tw_empty() {
    let style = tw!("");
    assert!(style.hover.is_none());
    assert!(style.focus.is_none());
    assert!(style.active.is_none());
}

// ---------------------------------------------------------------------------
// CSS variable (custom property) tests
// ---------------------------------------------------------------------------

#[test]
fn css_var_local_color() {
    let probe = css! {
        --primary: #ff0000;
        color: var(--primary);
    }
    .apply(Probe(Default::default()));
    assert_eq!(probe.0.text.color, Some(Hsla::from(gpui::rgb(0xff0000))));
}

#[test]
fn css_var_local_length() {
    let probe = css! {
        --gap: 12px;
        gap: var(--gap);
    }
    .apply(Probe(Default::default()));
    assert_eq!(probe.0.gap.width, Some(DefiniteLength::from(px(12.))));
    assert_eq!(probe.0.gap.height, Some(DefiniteLength::from(px(12.))));
}

#[test]
fn css_var_fallback() {
    let probe = css! {
        color: var(--missing, #00ff00);
    }
    .apply(Probe(Default::default()));
    assert_eq!(probe.0.text.color, Some(Hsla::from(gpui::rgb(0x00ff00))));
}

#[test]
fn css_var_theme_override() {
    set_theme(theme! {
        --primary: #0000ff;
    });
    let probe = css! {
        --primary: #ff0000;
        color: var(--primary);
    }
    .apply(Probe(Default::default()));
    // Theme wins over local default.
    assert_eq!(probe.0.text.color, Some(Hsla::from(gpui::rgb(0x0000ff))));
    // Reset so other tests aren't affected.
    set_theme(Theme::default());
}

#[test]
fn css_var_keyword() {
    let probe = css! {
        --dir: column;
        flex-direction: var(--dir);
    }
    .apply(Probe(Default::default()));
    assert_eq!(probe.0.flex_direction, Some(FlexDirection::Column));
}

#[test]
fn css_var_number() {
    let probe = css! {
        --o: 0.5;
        opacity: var(--o);
    }
    .apply(Probe(Default::default()));
    assert_eq!(probe.0.opacity, Some(0.5));
}

#[test]
fn css_var_padding_shorthand() {
    let probe = css! {
        --p: 8px;
        padding: var(--p);
    }
    .apply(Probe(Default::default()));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(8.))));
    assert_eq!(probe.0.padding.right, Some(DefiniteLength::from(px(8.))));
    assert_eq!(probe.0.padding.bottom, Some(DefiniteLength::from(px(8.))));
    assert_eq!(probe.0.padding.left, Some(DefiniteLength::from(px(8.))));
}

#[test]
fn css_var_gradient() {
    let probe = css! {
        --a: #ff0000;
        --b: #0000ff;
        background: linear-gradient(90deg, var(--a), var(--b));
    }
    .apply(Probe(Default::default()));
    assert!(probe.0.background.is_some());
}

#[test]
#[should_panic(expected = "css var 'totally_unset' is not set")]
fn css_var_missing_panics() {
    let probe = css! {
        color: var(--totally_unset);
    }
    .apply(Probe(Default::default()));
    let _ = probe.0.text.color;
}

// ---------------------------------------------------------------------------
// Dynamic class composition tests (runtime interpreter)
// ---------------------------------------------------------------------------

#[test]
fn tw_dynamic_matches_tw_literal() {
    let classes = "flex flex-col gap-3 p-4";
    // Compile-time path
    let lit = tw!(classes);
    let lit_probe = lit.apply_to(Probe(Default::default()));
    // Runtime path
    let dyn_style = tw_dynamic(classes);
    let dyn_probe = dyn_style.apply_to(Probe(Default::default()));

    assert_eq!(lit_probe.0.display, dyn_probe.0.display);
    assert_eq!(lit_probe.0.flex_direction, dyn_probe.0.flex_direction);
    assert_eq!(lit_probe.0.gap.width, dyn_probe.0.gap.width);
    assert_eq!(lit_probe.0.gap.height, dyn_probe.0.gap.height);
    assert_eq!(lit_probe.0.padding.top, dyn_probe.0.padding.top);
    assert_eq!(lit_probe.0.padding.right, dyn_probe.0.padding.right);
    assert_eq!(lit_probe.0.padding.bottom, dyn_probe.0.padding.bottom);
    assert_eq!(lit_probe.0.padding.left, dyn_probe.0.padding.left);
}

#[test]
fn tw_dynamic_conflict_resolution() {
    // "p-4 p-2" → last wins → padding = 8px (p-2)
    let style = tw_dynamic("p-4 p-2");
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(8.))));

    // "bg-red-500 bg-blue-500" → last wins → background equals bg-blue-500 alone
    let style = tw_dynamic("bg-red-500 bg-blue-500");
    let probe = style.apply_to(Probe(Default::default()));
    assert!(probe.0.background.is_some());
    // Verify last-wins: "bg-red-500 bg-blue-500" should equal "bg-blue-500", not "bg-red-500"
    let blue_only = tw_dynamic("bg-blue-500").apply_to(Probe(Default::default()));
    let red_only = tw_dynamic("bg-red-500").apply_to(Probe(Default::default()));
    assert_eq!(probe.0.background, blue_only.0.background);
    assert_ne!(probe.0.background, red_only.0.background);
}

#[test]
fn tw_class_conditional() {
    // add_if(true, "p-2") applies after "p-4" → padding = 8px
    let style = TwClass::new()
        .add("p-4")
        .add_if(false, "p-8")
        .add_if(true, "p-2")
        .build();
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(8.))));

    // add_if(false, "p-8") skipped → padding stays at 16px (p-4)
    let style = TwClass::new().add("p-4").add_if(false, "p-8").build();
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(16.))));
}

#[test]
fn tw_class_composition() {
    let style = TwClass::new()
        .add("flex")
        .add("p-4")
        .add("text-white")
        .build();
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.display, Some(Display::Flex));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(16.))));
    assert!(probe.0.text.color.is_some());
}

#[test]
fn tw_class_option_source() {
    let style = TwClass::new()
        .add("flex")
        .add(Some("p-4"))
        .add(None::<&str>)
        .build();
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.display, Some(Display::Flex));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(16.))));
}

#[test]
fn twc_macro() {
    let class = twc!("flex", true.then_some("p-4"), false.then_some("p-8"));
    let style = class.build();
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.display, Some(Display::Flex));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(16.))));
}

#[test]
fn tw_dynamic_hover_variant() {
    let style = tw_dynamic("flex hover:bg-blue-500");
    assert!(style.hover.is_some());
    // Base has display = Flex
    let base_probe = style.apply_to(Probe(Default::default()));
    assert_eq!(base_probe.0.display, Some(Display::Flex));
    // Apply hover closure to a fresh StyleRefinement
    let style2 = tw_dynamic("flex hover:bg-blue-500");
    if let Some(hover) = style2.hover {
        let mut hover_style = StyleRefinement::default();
        hover(&mut hover_style);
        assert!(hover_style.background.is_some());
    } else {
        panic!("hover closure should be Some");
    }
}

#[test]
fn tw_dynamic_arbitrary() {
    let style = tw_dynamic("w-[500px] bg-[#0000ff]");
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.size.width, Some(Length::from(px(500.))));
    assert!(probe.0.background.is_some());
}

#[test]
fn into_tw_style_str() {
    let style = "flex p-4".into_tw_style();
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.display, Some(Display::Flex));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(16.))));
}

#[test]
fn into_tw_style_twclass() {
    let style = TwClass::new().add("flex").build().into_tw_style();
    let probe = style.apply_to(Probe(Default::default()));
    assert_eq!(probe.0.display, Some(Display::Flex));
}

// ---------------------------------------------------------------------------
// `variants!` macro tests
// ---------------------------------------------------------------------------

variants! {
    TestBtn {
        base => css! { border-radius: 4px; },
        color {
            red => css! { background: #ff0000; },
            green => css! { background: #00ff00; },
            blue => css! { background: #0000ff; },
        },
    }
}

variants! {
    TestBtn2 {
        base => css! { border-radius: 4px; },
        color {
            red => css! { background: #ff0000; },
            green => css! { background: #00ff00; },
            blue => css! { background: #0000ff; },
        },
        size {
            sm => css! { padding: 4px; },
            md => css! { padding: 8px; },
            lg => css! { padding: 12px; },
        },
    }
}

variants! {
    TestBtn3 {
        color {
            red => css! { background: #ff0000; },
            green => css! { background: #00ff00; },
        },
    }
}

#[test]
fn variants_base_and_dimension() {
    let probe = ApplyStyle::apply_to(
        TestBtnVariants::default(),
        Probe(StyleRefinement::default()),
    );
    // base style applied
    assert_eq!(
        probe.0.corner_radii.top_left,
        Some(gpui::AbsoluteLength::from(px(4.)))
    );
    // default selects the first option (red)
    assert_eq!(probe.0.background, Some(gpui::rgb(0xff0000).into()));

    let green = ApplyStyle::apply_to(
        TestBtnVariants::default().color(TestBtnColor::Green),
        Probe(StyleRefinement::default()),
    );
    assert_eq!(green.0.background, Some(gpui::rgb(0x00ff00).into()));

    let blue = ApplyStyle::apply_to(
        TestBtnVariants::default().color(TestBtnColor::Blue),
        Probe(StyleRefinement::default()),
    );
    assert_eq!(blue.0.background, Some(gpui::rgb(0x0000ff).into()));
}

#[test]
fn variants_composition() {
    let v = TestBtn2Variants::default()
        .color(TestBtn2Color::Green)
        .size(TestBtn2Size::Md);
    let probe = ApplyStyle::apply_to(v, Probe(StyleRefinement::default()));
    assert_eq!(probe.0.background, Some(gpui::rgb(0x00ff00).into()));
    assert_eq!(probe.0.padding.top, Some(DefiniteLength::from(px(8.))));
    // base still applies alongside dimensions
    assert_eq!(
        probe.0.corner_radii.top_left,
        Some(gpui::AbsoluteLength::from(px(4.)))
    );

    let large = ApplyStyle::apply_to(
        TestBtn2Variants::default().size(TestBtn2Size::Lg),
        Probe(StyleRefinement::default()),
    );
    assert_eq!(large.0.padding.top, Some(DefiniteLength::from(px(12.))));

    let blue = ApplyStyle::apply_to(
        TestBtn2Variants::default().color(TestBtn2Color::Blue),
        Probe(StyleRefinement::default()),
    );
    assert_eq!(blue.0.background, Some(gpui::rgb(0x0000ff).into()));
}

#[test]
fn variants_default() {
    assert_eq!(
        TestBtnVariants::default(),
        TestBtnVariants {
            color: TestBtnColor::Red
        }
    );
    assert_eq!(
        TestBtn2Variants::default(),
        TestBtn2Variants {
            color: TestBtn2Color::Red,
            size: TestBtn2Size::Sm,
        }
    );
}

#[test]
fn variants_no_base() {
    let probe = ApplyStyle::apply_to(
        TestBtn3Variants::default(),
        Probe(StyleRefinement::default()),
    );
    // dimension style applied
    assert_eq!(probe.0.background, Some(gpui::rgb(0xff0000).into()));
    // no base => padding untouched
    assert_eq!(probe.0.padding.top, None);

    let green = ApplyStyle::apply_to(
        TestBtn3Variants::default().color(TestBtn3Color::Green),
        Probe(StyleRefinement::default()),
    );
    assert_eq!(green.0.background, Some(gpui::rgb(0x00ff00).into()));
}

#[test]
fn css_flex_two_and_three_value() {
    let two = css! { flex: 2 0; }.apply(Probe(Default::default()));
    assert_eq!(two.0.flex_grow, Some(2.));
    assert_eq!(two.0.flex_shrink, Some(0.));
    assert_eq!(two.0.flex_basis, Some(Length::from(px(0.))));

    let three = css! { flex: 1 1 40px; }.apply(Probe(Default::default()));
    assert_eq!(three.0.flex_grow, Some(1.));
    assert_eq!(three.0.flex_shrink, Some(1.));
    assert_eq!(three.0.flex_basis, Some(Length::from(px(40.))));
}

#[test]
fn css_overflow_clip_and_auto() {
    let clip = css! { overflow: clip; }.apply(Probe(Default::default()));
    assert_eq!(clip.0.overflow.x, Some(Overflow::Clip));
    assert_eq!(clip.0.overflow.y, Some(Overflow::Clip));

    let auto = css! { overflow: auto; }.apply(Probe(Default::default()));
    assert_eq!(auto.0.overflow.x, Some(Overflow::Scroll));
    assert_eq!(auto.0.overflow.y, Some(Overflow::Scroll));
}

#[test]
fn css_border_top() {
    let probe = css! { border-top: 2px solid #ff0000; }.apply(Probe(Default::default()));
    assert!(probe.0.border_widths.top.is_some());
    assert_eq!(probe.0.border_widths.right, None);
    assert_eq!(probe.0.border_widths.bottom, None);
    assert_eq!(probe.0.border_widths.left, None);
}

#[test]
fn css_box_shadow_arbitrary() {
    let probe = css! { box-shadow: 2px 4px 6px #000000; }.apply(Probe(Default::default()));
    let shadows = probe.0.box_shadow.as_ref().expect("box_shadow");
    assert_eq!(shadows[0].offset.x, px(2.));
    assert_eq!(shadows[0].offset.y, px(4.));
    assert_eq!(shadows[0].blur_radius, px(6.));
}

#[test]
fn css_grid_template_areas() {
    let probe = css! {
        display: grid;
        grid-template-areas: "header header" "sidebar main" "footer footer";
    }
    .apply(Probe(Default::default()));
    assert_eq!(probe.0.display, Some(Display::Grid));
    // 3 rows, 2 cols inferred from areas
    assert_eq!(probe.0.grid_rows.as_ref().unwrap().repeat, 3);
    assert_eq!(probe.0.grid_cols.as_ref().unwrap().repeat, 2);
}

#[test]
fn css_grid_area_named() {
    // grid-template-areas pushes area map; grid-area resolves within same css! block
    let probe = css! {
        grid-template-areas: "header header" "sidebar main";
        grid-area: "sidebar";
    }
    .apply(Probe(Default::default()));
    let loc = probe.0.grid_location.as_ref().expect("grid_location");
    // sidebar is at row 2, col 1 → lines: col 1..2, row 2..3
    assert_eq!(loc.column.start, GridPlacement::Line(1));
    assert_eq!(loc.column.end, GridPlacement::Line(2));
    assert_eq!(loc.row.start, GridPlacement::Line(2));
    assert_eq!(loc.row.end, GridPlacement::Line(3));
}

#[test]
fn css_grid_area_spanning() {
    let probe = css! {
        grid-template-areas: "header header" "sidebar main";
        grid-area: "header";
    }
    .apply(Probe(Default::default()));
    let loc = probe.0.grid_location.as_ref().expect("grid_location");
    // header spans col 1..3, row 1..2
    assert_eq!(loc.column.start, GridPlacement::Line(1));
    assert_eq!(loc.column.end, GridPlacement::Line(3));
    assert_eq!(loc.row.start, GridPlacement::Line(1));
    assert_eq!(loc.row.end, GridPlacement::Line(2));
}

#[test]
fn css_grid_area_numeric() {
    let probe = css! {
        grid-area: 2 / 3 / 4 / 5;
    }
    .apply(Probe(Default::default()));
    let loc = probe.0.grid_location.as_ref().expect("grid_location");
    assert_eq!(loc.row.start, GridPlacement::Line(2));
    assert_eq!(loc.column.start, GridPlacement::Line(3));
    assert_eq!(loc.row.end, GridPlacement::Line(4));
    assert_eq!(loc.column.end, GridPlacement::Line(5));
}
