//! Canvas 2D drawing context — a web-like `Context2D` backed by gpui paint
//! primitives.
//!
//! The [`canvas_element`] constructor produces a `gpui::Canvas` that can be
//! used inside `view!` via the `<canvas>` element.  Drawing is immediate-mode:
//! the `paint` closure runs every frame during gpui's paint phase.

use gpui::{
    canvas, point, px, App, Bounds, Canvas, FontStyle, FontWeight, Hsla, Pixels, Point,
    SharedString, TextAlign, Window,
};

// ── Transform2D ───────────────────────────────────────────────────────

/// 2-D affine transform stored as `| a c e | / | b d f | / | 0 0 1 |`.
#[derive(Clone, Copy, Debug)]
struct Transform2D {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
}

impl Transform2D {
    const fn identity() -> Self {
        Transform2D {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }

    fn translate(tx: f32, ty: f32) -> Self {
        Transform2D {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: tx,
            f: ty,
        }
    }

    fn rotate(angle: f32) -> Self {
        let (s, c) = angle.sin_cos();
        Transform2D {
            a: c,
            b: s,
            c: -s,
            d: c,
            e: 0.0,
            f: 0.0,
        }
    }

    fn scale(sx: f32, sy: f32) -> Self {
        Transform2D {
            a: sx,
            b: 0.0,
            c: 0.0,
            d: sy,
            e: 0.0,
            f: 0.0,
        }
    }

    /// Post-multiply: `self * other`.
    fn multiply(self, other: Transform2D) -> Transform2D {
        Transform2D {
            a: self.a * other.a + self.c * other.b,
            b: self.b * other.a + self.d * other.b,
            c: self.a * other.c + self.c * other.d,
            d: self.b * other.c + self.d * other.d,
            e: self.a * other.e + self.c * other.f + self.e,
            f: self.b * other.e + self.d * other.f + self.f,
        }
    }

    fn apply_point(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}

// ── Canvas state ──────────────────────────────────────────────────────

#[derive(Clone, Debug)]
struct CanvasState {
    fill_style: Hsla,
    stroke_style: Hsla,
    line_width: f32,
    font: String,
    text_align: CanvasTextAlign,
    global_alpha: f32,
    transform: Transform2D,
}

impl Default for CanvasState {
    fn default() -> Self {
        CanvasState {
            fill_style: gpui::black(),
            stroke_style: gpui::black(),
            line_width: 1.0,
            font: String::from("10px sans-serif"),
            text_align: CanvasTextAlign::Left,
            global_alpha: 1.0,
            transform: Transform2D::identity(),
        }
    }
}

// ── Path commands ─────────────────────────────────────────────────────

#[derive(Clone, Debug)]
enum PathCommand {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadraticCurveTo {
        cpx: f32,
        cpy: f32,
        x: f32,
        y: f32,
    },
    BezierCurveTo {
        cp1x: f32,
        cp1y: f32,
        cp2x: f32,
        cp2y: f32,
        x: f32,
        y: f32,
    },
    Arc {
        x: f32,
        y: f32,
        radius: f32,
        start: f32,
        end: f32,
        ccw: bool,
    },
    ClosePath,
}

// ── Public types ──────────────────────────────────────────────────────

/// Text alignment for [`Context2D::fill_text`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasTextAlign {
    Start,
    Left,
    Center,
    Right,
    End,
}

/// Metrics returned by [`Context2D::measure_text`].
pub struct TextMetrics {
    pub width: f32,
}

// ── Context2D ─────────────────────────────────────────────────────────

/// A web-like 2D drawing context backed by gpui paint primitives.
///
/// All coordinates are in canvas-local space; the current transform and the
/// element's bounds origin are applied automatically at paint time.
pub struct Context2D<'a> {
    bounds: Bounds<Pixels>,
    window: &'a mut Window,
    cx: &'a mut App,
    state: CanvasState,
    saved: Vec<CanvasState>,
    path: Vec<PathCommand>,
}

impl<'a> Context2D<'a> {
    fn new(bounds: Bounds<Pixels>, window: &'a mut Window, cx: &'a mut App) -> Self {
        let state = CanvasState {
            transform: Transform2D::translate(
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
            ),
            ..CanvasState::default()
        };
        Context2D {
            bounds,
            window,
            cx,
            state,
            saved: Vec::new(),
            path: Vec::new(),
        }
    }

    // ── State / styles ────────────────────────────────────────────────

    pub fn fill_style(&self) -> Hsla {
        self.state.fill_style
    }

    pub fn set_fill_style(&mut self, color: impl Into<Hsla>) {
        self.state.fill_style = color.into();
    }

    pub fn stroke_style(&self) -> Hsla {
        self.state.stroke_style
    }

    pub fn set_stroke_style(&mut self, color: impl Into<Hsla>) {
        self.state.stroke_style = color.into();
    }

    pub fn line_width(&self) -> f32 {
        self.state.line_width
    }

    pub fn set_line_width(&mut self, w: f32) {
        self.state.line_width = w;
    }

    pub fn font(&self) -> &str {
        &self.state.font
    }

    pub fn set_font(&mut self, font: impl Into<String>) {
        self.state.font = font.into();
    }

    pub fn text_align(&self) -> CanvasTextAlign {
        self.state.text_align
    }

    pub fn set_text_align(&mut self, align: CanvasTextAlign) {
        self.state.text_align = align;
    }

    pub fn global_alpha(&self) -> f32 {
        self.state.global_alpha
    }

    pub fn set_global_alpha(&mut self, a: f32) {
        self.state.global_alpha = a.clamp(0.0, 1.0);
    }

    // ── Transforms ────────────────────────────────────────────────────

    pub fn save(&mut self) {
        self.saved.push(self.state.clone());
    }

    pub fn restore(&mut self) {
        if let Some(state) = self.saved.pop() {
            self.state = state;
        }
    }

    pub fn translate(&mut self, x: f32, y: f32) {
        self.state.transform = self.state.transform.multiply(Transform2D::translate(x, y));
    }

    pub fn rotate(&mut self, angle_radians: f32) {
        self.state.transform = self
            .state
            .transform
            .multiply(Transform2D::rotate(angle_radians));
    }

    pub fn scale(&mut self, sx: f32, sy: f32) {
        self.state.transform = self.state.transform.multiply(Transform2D::scale(sx, sy));
    }

    pub fn set_transform(&mut self, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32) {
        let origin = Transform2D::translate(
            f32::from(self.bounds.origin.x),
            f32::from(self.bounds.origin.y),
        );
        self.state.transform = origin.multiply(Transform2D { a, b, c, d, e, f });
    }

    pub fn reset_transform(&mut self) {
        self.state.transform = Transform2D::translate(
            f32::from(self.bounds.origin.x),
            f32::from(self.bounds.origin.y),
        );
    }

    // ── Rectangles ────────────────────────────────────────────────────

    /// Fill a rectangle.  No-op if `w <= 0` or `h <= 0`.
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        let pts: Vec<Point<Pixels>> = corners
            .iter()
            .map(|&(cx, cy)| {
                let (tx, ty) = self.state.transform.apply_point(cx, cy);
                point(px(tx), px(ty))
            })
            .collect();
        let mut builder = gpui::PathBuilder::fill();
        builder.add_polygon(&pts, true);
        if let Ok(path) = builder.build() {
            let color = with_alpha(self.state.fill_style, self.state.global_alpha);
            self.window.paint_path(path, color);
        }
    }

    /// Stroke a rectangle outline.  No-op if `w <= 0` or `h <= 0`.
    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        let pts: Vec<Point<Pixels>> = corners
            .iter()
            .map(|&(cx, cy)| {
                let (tx, ty) = self.state.transform.apply_point(cx, cy);
                point(px(tx), px(ty))
            })
            .collect();
        let mut builder = gpui::PathBuilder::stroke(px(self.state.line_width));
        builder.add_polygon(&pts, true);
        if let Ok(path) = builder.build() {
            let color = with_alpha(self.state.stroke_style, self.state.global_alpha);
            self.window.paint_path(path, color);
        }
    }

    /// No-op in immediate mode.  gpui repaints from a blank canvas every
    /// frame, so there is nothing to clear.
    pub fn clear_rect(&mut self, _x: f32, _y: f32, _w: f32, _h: f32) {}

    // ── Path operations ───────────────────────────────────────────────

    pub fn begin_path(&mut self) {
        self.path.clear();
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.path.push(PathCommand::MoveTo(x, y));
    }

    pub fn line_to(&mut self, x: f32, y: f32) {
        self.path.push(PathCommand::LineTo(x, y));
    }

    pub fn quadratic_curve_to(&mut self, cpx: f32, cpy: f32, x: f32, y: f32) {
        self.path
            .push(PathCommand::QuadraticCurveTo { cpx, cpy, x, y });
    }

    pub fn bezier_curve_to(&mut self, cp1x: f32, cp1y: f32, cp2x: f32, cp2y: f32, x: f32, y: f32) {
        self.path.push(PathCommand::BezierCurveTo {
            cp1x,
            cp1y,
            cp2x,
            cp2y,
            x,
            y,
        });
    }

    /// Add an arc.  `anticlockwise` = `false` draws clockwise (the web default).
    pub fn arc(
        &mut self,
        x: f32,
        y: f32,
        radius: f32,
        start_angle: f32,
        end_angle: f32,
        anticlockwise: bool,
    ) {
        self.path.push(PathCommand::Arc {
            x,
            y,
            radius,
            start: start_angle,
            end: end_angle,
            ccw: anticlockwise,
        });
    }

    pub fn close_path(&mut self) {
        self.path.push(PathCommand::ClosePath);
    }

    /// Fill the current path.
    pub fn fill(&mut self) {
        let color = with_alpha(self.state.fill_style, self.state.global_alpha);
        if let Some(path) = self.build_path(gpui::PathBuilder::fill()) {
            self.window.paint_path(path, color);
        }
    }

    /// Stroke the current path.
    pub fn stroke(&mut self) {
        let color = with_alpha(self.state.stroke_style, self.state.global_alpha);
        let builder = gpui::PathBuilder::stroke(px(self.state.line_width));
        if let Some(path) = self.build_path(builder) {
            self.window.paint_path(path, color);
        }
    }

    /// Replay `self.path` into a `PathBuilder`, applying the current transform
    /// to every point and flattening arcs into line segments.
    fn build_path(&self, mut builder: gpui::PathBuilder) -> Option<gpui::Path<Pixels>> {
        let t = self.state.transform;
        let mut started = false;

        for cmd in &self.path {
            match *cmd {
                PathCommand::MoveTo(x, y) => {
                    let (tx, ty) = t.apply_point(x, y);
                    builder.move_to(point(px(tx), px(ty)));
                    started = true;
                }
                PathCommand::LineTo(x, y) => {
                    let (tx, ty) = t.apply_point(x, y);
                    if !started {
                        builder.move_to(point(px(tx), px(ty)));
                        started = true;
                    } else {
                        builder.line_to(point(px(tx), px(ty)));
                    }
                }
                PathCommand::QuadraticCurveTo { cpx, cpy, x, y } => {
                    let (tcx, tcy) = t.apply_point(cpx, cpy);
                    let (tx, ty) = t.apply_point(x, y);
                    if !started {
                        builder.move_to(point(px(tcx), px(tcy)));
                        started = true;
                    }
                    builder.curve_to(point(px(tx), px(ty)), point(px(tcx), px(tcy)));
                }
                PathCommand::BezierCurveTo {
                    cp1x,
                    cp1y,
                    cp2x,
                    cp2y,
                    x,
                    y,
                } => {
                    let (tc1x, tc1y) = t.apply_point(cp1x, cp1y);
                    let (tc2x, tc2y) = t.apply_point(cp2x, cp2y);
                    let (tx, ty) = t.apply_point(x, y);
                    if !started {
                        builder.move_to(point(px(tc1x), px(tc1y)));
                        started = true;
                    }
                    builder.cubic_bezier_to(
                        point(px(tx), px(ty)),
                        point(px(tc1x), px(tc1y)),
                        point(px(tc2x), px(tc2y)),
                    );
                }
                PathCommand::Arc {
                    x,
                    y,
                    radius,
                    start,
                    end,
                    ccw,
                } => {
                    let (mut start, mut end) = (start, end);
                    if !ccw && end < start {
                        std::mem::swap(&mut start, &mut end);
                    }
                    let sweep = (end - start).abs();
                    let segments = ((sweep / (std::f32::consts::PI / 16.0)).ceil() as usize).max(2);
                    for i in 0..=segments {
                        let angle = start + (end - start) * (i as f32 / segments as f32);
                        let px_ = x + radius * angle.cos();
                        let py_ = y + radius * angle.sin();
                        let (tx, ty) = t.apply_point(px_, py_);
                        if i == 0 && !started {
                            builder.move_to(point(px(tx), px(ty)));
                            started = true;
                        } else {
                            builder.line_to(point(px(tx), px(ty)));
                        }
                    }
                }
                PathCommand::ClosePath => {
                    builder.close();
                }
            }
        }

        builder.build().ok()
    }

    // ── Text ──────────────────────────────────────────────────────────

    /// Draw text.  `y` is the text baseline, matching the web canvas spec.
    pub fn fill_text(&mut self, text: &str, x: f32, y: f32) {
        let (size, family, weight, style) = parse_font(&self.state.font);
        let color = with_alpha(self.state.fill_style, self.state.global_alpha);
        let run = gpui::TextRun {
            len: text.len(),
            font: gpui::Font {
                family: SharedString::from(family),
                features: Default::default(),
                fallbacks: None,
                weight,
                style,
            },
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line =
            self.window
                .text_system()
                .shape_line(SharedString::from(text), px(size), &[run], None);
        let width = f32::from(line.width());
        let ascent = f32::from(line.ascent);
        let descent = f32::from(line.descent);
        let line_height = ascent + descent;

        let origin_x = match self.state.text_align {
            CanvasTextAlign::Left | CanvasTextAlign::Start => x,
            CanvasTextAlign::Center => x - width / 2.0,
            CanvasTextAlign::Right | CanvasTextAlign::End => x - width,
        };
        // y is the baseline; origin.y is the top of the line.
        let (tx, ty) = self.state.transform.apply_point(origin_x, y - ascent);
        let origin = point(px(tx), px(ty));
        let _ = line.paint(
            origin,
            px(line_height),
            TextAlign::Left,
            None,
            self.window,
            self.cx,
        );
    }

    /// Not supported — gpui has no text-outline API.  Method exists for API
    /// compatibility but is a no-op.
    pub fn stroke_text(&mut self, _text: &str, _x: f32, _y: f32) {}

    /// Measure text using the current font.
    pub fn measure_text(&self, text: &str) -> TextMetrics {
        let (size, family, weight, style) = parse_font(&self.state.font);
        let run = gpui::TextRun {
            len: text.len(),
            font: gpui::Font {
                family: SharedString::from(family),
                features: Default::default(),
                fallbacks: None,
                weight,
                style,
            },
            color: self.state.fill_style,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line =
            self.window
                .text_system()
                .shape_line(SharedString::from(text), px(size), &[run], None);
        TextMetrics {
            width: f32::from(line.width()),
        }
    }
}

// ── Helpers ───────────────────────────────────────────────────────────

fn with_alpha(color: Hsla, alpha: f32) -> Hsla {
    Hsla {
        a: color.a * alpha,
        ..color
    }
}

/// Parse a CSS font shorthand string into `(size_px, family, weight, style)`.
fn parse_font(font: &str) -> (f32, String, FontWeight, FontStyle) {
    let tokens: Vec<&str> = font.split_whitespace().collect();
    let mut size = 10.0_f32;
    let mut weight = FontWeight::NORMAL;
    let mut style = FontStyle::Normal;
    let mut family_parts: Vec<&str> = Vec::new();

    for tok in &tokens {
        if tok.eq_ignore_ascii_case("italic") {
            style = FontStyle::Italic;
        } else if tok.eq_ignore_ascii_case("oblique") {
            style = FontStyle::Oblique;
        } else if tok.eq_ignore_ascii_case("bold") {
            weight = FontWeight::BOLD;
        } else if let Some(px_str) = tok.strip_suffix("px").or_else(|| tok.strip_suffix("PX")) {
            if let Ok(v) = px_str.parse::<f32>() {
                size = v;
            }
        } else if let Some(pt_str) = tok.strip_suffix("pt").or_else(|| tok.strip_suffix("PT")) {
            if let Ok(v) = pt_str.parse::<f32>() {
                size = v * 1.333;
            }
        } else {
            family_parts.push(tok);
        }
    }

    let family = if family_parts.is_empty() {
        String::from("sans-serif")
    } else {
        family_parts.join(" ")
    };

    (size, family, weight, style)
}

// ── canvas_element ────────────────────────────────────────────────────

/// Create a `<canvas>` element with a `paint` closure that receives a
/// [`Context2D`].
///
/// The closure is called every frame during gpui's paint phase (immediate
/// mode).  The returned `Canvas` implements `Styled` and `IntoElement`.
pub fn canvas_element(paint: impl 'static + FnOnce(&mut Context2D)) -> Canvas<Bounds<Pixels>> {
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, cx| {
            let mut ctx = Context2D::new(bounds, window, cx);
            paint(&mut ctx);
        },
    )
}

// ── Runtime CSS color parser ──────────────────────────────────────────

/// An error returned when a runtime CSS color cannot be parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorParseError(String);

impl ColorParseError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl std::fmt::Display for ColorParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ColorParseError {}

/// Parse a CSS color string strictly into an [`Hsla`].
///
/// Supports `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`,
/// `hsl()`, `hsla()`, `oklch()`, named CSS colors, and `"transparent"`.
/// Unlike [`color`], malformed values and unknown color names return an error.
pub fn parse_color(s: &str) -> Result<Hsla, ColorParseError> {
    let original = s.trim();
    if original.is_empty() {
        return Err(ColorParseError::new("empty color value"));
    }
    if let Some(hex) = original.strip_prefix('#') {
        return parse_hex(hex).ok_or_else(|| {
            ColorParseError::new(format!("invalid hexadecimal color '{original}'"))
        });
    }

    let lower = original.to_ascii_lowercase();
    let parse_function = |name: &str| -> Option<Result<&str, ColorParseError>> {
        if !lower.starts_with(name) {
            return None;
        }
        let rest = &original[name.len()..];
        let Some(rest) = rest.strip_prefix('(') else {
            return Some(Err(ColorParseError::new(format!(
                "malformed {name}() color '{original}'"
            ))));
        };
        let Some(rest) = rest.strip_suffix(')') else {
            return Some(Err(ColorParseError::new(format!(
                "unterminated {name}() color '{original}'"
            ))));
        };
        Some(Ok(rest))
    };

    if let Some(rest) = parse_function("rgba") {
        return parse_rgba(rest?);
    }
    if let Some(rest) = parse_function("rgb") {
        return parse_rgb(rest?);
    }
    if let Some(rest) = parse_function("hsla") {
        return parse_hsla(rest?);
    }
    if let Some(rest) = parse_function("hsl") {
        return parse_hsl(rest?);
    }
    if let Some(rest) = parse_function("oklch") {
        return parse_oklch(rest?);
    }
    if lower.contains('(') {
        return Err(ColorParseError::new(format!(
            "unsupported color function '{original}'"
        )));
    }

    named_color(&lower)
        .ok_or_else(|| ColorParseError::new(format!("unknown color name '{original}'")))
}

/// Parse a CSS color string at runtime into an [`Hsla`].
///
/// This is the permissive canvas entry point. Empty values are transparent;
/// malformed or unrecognized colors fall back to black.
pub fn color(s: &str) -> Hsla {
    if s.trim().is_empty() {
        return Hsla::default();
    }
    parse_color(s).unwrap_or_else(|_| gpui::black())
}

fn parse_hex(hex: &str) -> Option<Hsla> {
    let (expanded, has_alpha) = match hex.len() {
        3 | 4 => {
            let expanded: String = hex.chars().flat_map(|c| [c, c]).collect();
            (expanded, hex.len() == 4)
        }
        6 => (hex.to_owned(), false),
        8 => (hex.to_owned(), true),
        _ => return None,
    };
    if !expanded.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let val = u32::from_str_radix(&expanded, 16).ok()?;
    Some(if has_alpha {
        Hsla::from(gpui::rgba(val))
    } else {
        Hsla::from(gpui::rgb(val))
    })
}

fn color_components(s: &str) -> Vec<&str> {
    s.split([',', ' ', '/', '\t', '\n', '\r'])
        .filter(|part| !part.is_empty())
        .collect()
}

fn finite_number(token: &str) -> Result<f32, ColorParseError> {
    let value = token
        .parse::<f32>()
        .map_err(|_| ColorParseError::new(format!("invalid number '{token}' in color function")))?;
    if !value.is_finite() {
        return Err(ColorParseError::new(format!(
            "non-finite number '{token}' in color function"
        )));
    }
    Ok(value)
}

fn alpha_component(token: &str) -> Result<f32, ColorParseError> {
    if let Some(percent) = token.strip_suffix('%') {
        Ok(finite_number(percent)? / 100.0)
    } else {
        finite_number(token)
    }
}

fn hue_component(token: &str) -> Result<f32, ColorParseError> {
    if let Some(degrees) = token.strip_suffix("deg") {
        finite_number(degrees)
    } else if let Some(radians) = token.strip_suffix("rad") {
        Ok(finite_number(radians)?.to_degrees())
    } else if let Some(turns) = token.strip_suffix("turn") {
        Ok(finite_number(turns)? * 360.0)
    } else {
        finite_number(token)
    }
}

fn rgb_component(token: &str) -> Result<f32, ColorParseError> {
    if let Some(percent) = token.strip_suffix('%') {
        Ok(finite_number(percent)? * 2.55)
    } else {
        finite_number(token)
    }
}

fn parse_rgb(s: &str) -> Result<Hsla, ColorParseError> {
    let parts = color_components(s);
    if !(3..=4).contains(&parts.len()) {
        return Err(ColorParseError::new(
            "rgb() expects three channels and an optional alpha",
        ));
    }
    let rgb = [
        rgb_component(parts[0])?,
        rgb_component(parts[1])?,
        rgb_component(parts[2])?,
    ];
    let alpha = if parts.len() == 4 {
        alpha_component(parts[3])?
    } else {
        1.0
    };
    Ok(rgba_from_components(rgb[0], rgb[1], rgb[2], alpha))
}

fn parse_rgba(s: &str) -> Result<Hsla, ColorParseError> {
    parse_rgb(s)
}

fn rgba_from_components(r: f32, g: f32, b: f32, a: f32) -> Hsla {
    let channel = |value: f32| value.round().clamp(0.0, 255.0) as u32;
    let alpha = (a.clamp(0.0, 1.0) * 255.0).round() as u32;
    let hex = (channel(r) << 24) | (channel(g) << 16) | (channel(b) << 8) | alpha;
    Hsla::from(gpui::rgba(hex))
}

fn percentage_or_number(token: &str) -> Result<f32, ColorParseError> {
    if let Some(percent) = token.strip_suffix('%') {
        finite_number(percent)
    } else {
        finite_number(token)
    }
}

fn parse_hsl(s: &str) -> Result<Hsla, ColorParseError> {
    let parts = color_components(s);
    if !(3..=4).contains(&parts.len()) {
        return Err(ColorParseError::new(
            "hsl() expects hue, saturation, lightness, and optional alpha",
        ));
    }
    let hue = hue_component(parts[0])?;
    let saturation = percentage_or_number(parts[1])?;
    let lightness = percentage_or_number(parts[2])?;
    let alpha = if parts.len() == 4 {
        alpha_component(parts[3])?
    } else {
        1.0
    };
    Ok(hsla_from_components(hue, saturation, lightness, alpha))
}

fn parse_hsla(s: &str) -> Result<Hsla, ColorParseError> {
    parse_hsl(s)
}

fn hsla_from_components(h: f32, s: f32, l: f32, a: f32) -> Hsla {
    Hsla {
        h: (h.rem_euclid(360.0)) / 360.0,
        s: (s / 100.0).clamp(0.0, 1.0),
        l: (l / 100.0).clamp(0.0, 1.0),
        a: a.clamp(0.0, 1.0),
    }
}

fn parse_oklch(s: &str) -> Result<Hsla, ColorParseError> {
    let parts = color_components(s);
    if !(3..=4).contains(&parts.len()) {
        return Err(ColorParseError::new(
            "oklch() expects lightness, chroma, hue, and optional alpha",
        ));
    }
    let lightness = if let Some(percent) = parts[0].strip_suffix('%') {
        finite_number(percent)? / 100.0
    } else {
        finite_number(parts[0])?
    };
    let chroma = finite_number(parts[1])?;
    let hue = hue_component(parts[2])?;
    let alpha = if parts.len() == 4 {
        alpha_component(parts[3])?
    } else {
        1.0
    };
    if !lightness.is_finite() || !chroma.is_finite() {
        return Err(ColorParseError::new("non-finite oklch() component"));
    }
    Ok(oklch_to_hsla(lightness, chroma, hue, alpha))
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn oklch_to_hsla(l: f32, c: f32, h_deg: f32, a: f32) -> Hsla {
    let h_rad = h_deg * std::f32::consts::PI / 180.0;
    let a_ok = c * h_rad.cos();
    let b_ok = c * h_rad.sin();
    let l_ = l + 0.396_337_78 * a_ok + 0.215_803_76 * b_ok;
    let m_ = l - 0.105_561_346 * a_ok - 0.063_854_17 * b_ok;
    let s_ = l - 0.089_484_18 * a_ok - 1.291_485_5 * b_ok;
    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;
    let r_lin = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let g_lin = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3;
    let b_lin = -0.0041960863 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;
    let r = linear_to_srgb(r_lin).clamp(0.0, 1.0);
    let g = linear_to_srgb(g_lin).clamp(0.0, 1.0);
    let b = linear_to_srgb(b_lin).clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let light = (max + min) / 2.0;
    if (max - min).abs() < 1e-6 {
        return Hsla {
            h: 0.0,
            s: 0.0,
            l: light,
            a: a.clamp(0.0, 1.0),
        };
    }
    let d = max - min;
    let sat = if light > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let hue = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    Hsla {
        h: hue,
        s: sat,
        l: light,
        a: a.clamp(0.0, 1.0),
    }
}

/// Look up a CSS named color.  Returns `None` for unknown names.
fn named_color(name: &str) -> Option<Hsla> {
    // `transparent` — fully transparent black.
    if name == "transparent" {
        return Some(gpui::transparent_black());
    }
    // Returns `(hex, has_alpha)` for the named color.
    let (hex, has_alpha) = named_hex(name)?;
    if has_alpha {
        Some(Hsla::from(gpui::rgba(hex)))
    } else {
        Some(Hsla::from(gpui::rgb(hex)))
    }
}

/// CSS3 named color → `(hex, has_alpha)`.
#[rustfmt::skip]
fn named_hex(name: &str) -> Option<(u32, bool)> {
    let hex = match name {
        "aliceblue" => 0xf0f8ff, "antiquewhite" => 0xfaebd7, "aqua" => 0x00ffff,
        "aquamarine" => 0x7fffd4, "azure" => 0xf0ffff, "beige" => 0xf5f5dc,
        "bisque" => 0xffe4c4, "black" => 0x000000, "blanchedalmond" => 0xffebcd,
        "blue" => 0x0000ff, "blueviolet" => 0x8a2be2, "brown" => 0xa52a2a,
        "burlywood" => 0xdeb887, "cadetblue" => 0x5f9ea0, "chartreuse" => 0x7fff00,
        "chocolate" => 0xd2691e, "coral" => 0xff7f50, "cornflowerblue" => 0x6495ed,
        "cornsilk" => 0xfff8dc, "crimson" => 0xdc143c, "cyan" => 0x00ffff,
        "darkblue" => 0x00008b, "darkcyan" => 0x008b8b, "darkgoldenrod" => 0xb8860b,
        "darkgray" => 0xa9a9a9, "darkgrey" => 0xa9a9a9, "darkgreen" => 0x006400,
        "darkkhaki" => 0xbdb76b, "darkmagenta" => 0x8b008b, "darkolivegreen" => 0x556b2f,
        "darkorange" => 0xff8c00, "darkorchid" => 0x9932cc, "darkred" => 0x8b0000,
        "darksalmon" => 0xe9967a, "darkseagreen" => 0x8fbc8f, "darkslateblue" => 0x483d8b,
        "darkslategray" => 0x2f4f4f, "darkslategrey" => 0x2f4f4f, "darkturquoise" => 0x00ced1,
        "darkviolet" => 0x9400d3, "deeppink" => 0xff1493, "deepskyblue" => 0x00bfff,
        "dimgray" => 0x696969, "dimgrey" => 0x696969, "dodgerblue" => 0x1e90ff,
        "firebrick" => 0xb22222, "floralwhite" => 0xfffaf0, "forestgreen" => 0x228b22,
        "fuchsia" => 0xff00ff, "gainsboro" => 0xdcdcdc, "ghostwhite" => 0xf8f8ff,
        "gold" => 0xffd700, "goldenrod" => 0xdaa520, "gray" => 0x808080,
        "grey" => 0x808080, "green" => 0x008000, "greenyellow" => 0xadff2f,
        "honeydew" => 0xf0fff0, "hotpink" => 0xff69b4, "indianred" => 0xcd5c5c,
        "indigo" => 0x4b0082, "ivory" => 0xfffff0, "khaki" => 0xf0e68c,
        "lavender" => 0xe6e6fa, "lavenderblush" => 0xfff0f5, "lawngreen" => 0x7cfc00,
        "lemonchiffon" => 0xfffacd, "lightblue" => 0xadd8e6, "lightcoral" => 0xf08080,
        "lightcyan" => 0xe0ffff, "lightgoldenrodyellow" => 0xfafad2, "lightgray" => 0xd3d3d3,
        "lightgrey" => 0xd3d3d3, "lightgreen" => 0x90ee90, "lightpink" => 0xffb6c1,
        "lightsalmon" => 0xffa07a, "lightseagreen" => 0x20b2aa, "lightskyblue" => 0x87cefa,
        "lightslategray" => 0x778899, "lightslategrey" => 0x778899, "lightsteelblue" => 0xb0c4de,
        "lightyellow" => 0xffffe0, "lime" => 0x00ff00, "limegreen" => 0x32cd32,
        "linen" => 0xfaf0e6, "magenta" => 0xff00ff, "maroon" => 0x800000,
        "mediumaquamarine" => 0x66cdaa, "mediumblue" => 0x0000cd, "mediumorchid" => 0xba55d3,
        "mediumpurple" => 0x9370db, "mediumseagreen" => 0x3cb371, "mediumslateblue" => 0x7b68ee,
        "mediumspringgreen" => 0x00fa9a, "mediumturquoise" => 0x48d1cc, "mediumvioletred" => 0xc71585,
        "midnightblue" => 0x191970, "mintcream" => 0xf5fffa, "mistyrose" => 0xffe4e1,
        "moccasin" => 0xffe4b5, "navajowhite" => 0xffdead, "navy" => 0x000080,
        "oldlace" => 0xfdf5e6, "olive" => 0x808000, "olivedrab" => 0x6b8e23,
        "orange" => 0xffa500, "orangered" => 0xff4500, "orchid" => 0xda70d6,
        "palegoldenrod" => 0xeee8aa, "palegreen" => 0x98fb98, "paleturquoise" => 0xafeeee,
        "palevioletred" => 0xdb7093, "papayawhip" => 0xffefd5, "peachpuff" => 0xffdab9,
        "peru" => 0xcd853f, "pink" => 0xffc0cb, "plum" => 0xdda0dd,
        "powderblue" => 0xb0e0e6, "purple" => 0x800080, "rebeccapurple" => 0x663399,
        "red" => 0xff0000, "rosybrown" => 0xbc8f8f, "royalblue" => 0x4169e1,
        "saddlebrown" => 0x8b4513, "salmon" => 0xfa8072, "sandybrown" => 0xf4a460,
        "seagreen" => 0x2e8b57, "seashell" => 0xfff5ee, "sienna" => 0xa0522d,
        "silver" => 0xc0c0c0, "skyblue" => 0x87ceeb, "slateblue" => 0x6a5acd,
        "slategray" => 0x708090, "slategrey" => 0x708090, "snow" => 0xfffafa,
        "springgreen" => 0x00ff7f, "steelblue" => 0x4682b4, "tan" => 0xd2b48c,
        "teal" => 0x008080, "thistle" => 0xd8bfd8, "tomato" => 0xff6347,
        "turquoise" => 0x40e0d0, "violet" => 0xee82ee, "wheat" => 0xf5deb3,
        "white" => 0xffffff, "whitesmoke" => 0xf5f5f5, "yellow" => 0xffff00,
        "yellowgreen" => 0x9acd32,
        _ => return None,
    };
    Some((hex, false))
}

#[cfg(test)]
mod color_parser_tests {
    use super::*;

    #[test]
    fn parses_supported_colors_and_rejects_malformed_values() {
        for value in [
            "#abc",
            "#abcd",
            "#aabbcc",
            "#aabbccdd",
            "rgb(1 2 3)",
            "rgba(1, 2, 3, 50%)",
            "hsl(120 50% 50%)",
            "hsla(120deg, 50%, 50%, .5)",
            "oklch(0.7 0.1 200 / 40%)",
            "transparent",
            "rebeccapurple",
        ] {
            assert!(parse_color(value).is_ok(), "should parse {value}");
        }
        for value in [
            "",
            "#abcd5",
            "#xyzxyz",
            "rgb(1 2)",
            "rgb(1 2 3 4 5)",
            "hsl(no 50% 50%)",
            "oklch(0.1 0.2)",
            "lab(50% 0 0)",
            "not-a-color",
        ] {
            assert!(parse_color(value).is_err(), "should reject {value}");
        }
    }

    #[test]
    fn canvas_color_keeps_its_black_fallback() {
        assert_eq!(color("not-a-color").a, 1.0);
        assert_eq!(color("not-a-color").l, 0.0);
        assert_eq!(color("").a, 0.0);
    }
}
