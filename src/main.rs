//! Design-language visualiser in iced.
//!
//! Started as a Liquid Glass prototype (six presets, same alpha numbers as
//! the old Slint and Tauri versions) and now also covers other surface
//! styles: neumorphic, brutalist, flat, material, clay and terminal. Every
//! style is one `GlassStyle` value, so a preset is just data and the sliders
//! edit that data live.
//!
//! iced has no backdrop-filter or OS-vibrancy hook, so "glass" here is
//! alpha-blended translucency with a specular border and drop shadow, not a
//! blur. Neumorphism needs two shadows per surface, which iced does not
//! offer, so it is drawn as two nested containers.

mod styles;

use iced::widget::{
    button, canvas, column, container, row, scrollable, slider, stack, text, text_input,
};
use iced::{
    border, mouse, time, Background, Border, Color, Element, Fill, Length, Point, Rectangle,
    Renderer, Shadow, Size, Subscription, Theme, Vector,
};
use iced::{clipboard, Task};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use styles::{Edits, Library, SavedStyle};

fn main() -> iced::Result {
    iced::application(App::open, App::update, App::view)
        .title("Design Language Visualiser (iced)")
        .subscription(App::subscription)
        .theme(|app: &App| Some(if app.dark { Theme::Dark } else { Theme::Light }))
        .window_size((1180.0, 900.0))
        .run()
}

/// The names are also the ones in the saved styles file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Material {
    // Glass family
    UltraThin,
    Thin,
    Regular,
    Thick,
    Dark,
    Light,
    Clear,
    Frosted,
    Tinted,
    Neon,
    // Other design languages
    Soft,
    Brutal,
    Pop,
    Flat,
    Elevated,
    Clay,
    Terminal,
    // Native desktop
    MacOs,
    MacSidebar,
    Win11,
    Acrylic,
}

const MATERIALS: [(Material, &str); 21] = [
    (Material::UltraThin, "Ultra Thin"),
    (Material::Thin, "Thin"),
    (Material::Regular, "Regular"),
    (Material::Thick, "Thick"),
    (Material::Dark, "Dark"),
    (Material::Light, "Light"),
    (Material::Clear, "Clear"),
    (Material::Frosted, "Frosted"),
    (Material::Tinted, "Tinted"),
    (Material::Neon, "Neon"),
    (Material::Soft, "Neumorphic"),
    (Material::Brutal, "Brutalist"),
    (Material::Pop, "Brutal Pop"),
    (Material::Flat, "Flat"),
    (Material::Elevated, "Material"),
    (Material::Clay, "Clay"),
    (Material::Terminal, "Terminal"),
    (Material::MacOs, "macOS Window"),
    (Material::MacSidebar, "macOS Sidebar"),
    (Material::Win11, "Windows 11"),
    (Material::Acrylic, "Win Acrylic"),
];

/// Everything a surface needs to paint itself.
#[derive(Debug, Clone, Copy)]
struct GlassStyle {
    fill: Color,
    border: Color,
    border_w: f32,
    /// Fraction by which the fill is lightened for a specular sheen.
    highlight: f32,
    shadow: Color,
    shadow_blur: f32,
    shadow_x: f32,
    shadow_y: f32,
    radius: f32,
    /// Hue (degrees) the fill is pushed towards, and how far (0..1).
    tint_hue: f32,
    tint_amt: f32,
    /// Alpha of a white shadow cast the opposite way to the main one
    /// (neumorphism). 0 disables it.
    emboss: f32,
    /// Solid scene colour this style is designed for.
    scene: Option<Color>,
    /// Text colour inside panels of this style.
    fg: Option<Color>,
    /// Colour of primary buttons; falls back to a generic blue.
    accent: Option<Color>,
}

fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

fn color_literal(c: Color) -> String {
    format!(
        "Color::from_rgba({:.3}, {:.3}, {:.3}, {:.2})",
        c.r, c.g, c.b, c.a
    )
}

fn opt_color_literal(c: Option<Color>) -> String {
    c.map_or("None".into(), |c| format!("Some({})", color_literal(c)))
}

impl GlassStyle {
    /// The style as a Rust struct literal, ready to paste into code.
    fn to_rust(self) -> String {
        format!(
            "GlassStyle {{\n    fill: {},\n    border: {},\n    border_w: {:.1},\n    highlight: {:.2},\n    shadow: {},\n    shadow_blur: {:.1},\n    shadow_x: {:.1},\n    shadow_y: {:.1},\n    radius: {:.1},\n    tint_hue: {:.1},\n    tint_amt: {:.2},\n    emboss: {:.2},\n    scene: {},\n    fg: {},\n    accent: {},\n}}",
            color_literal(self.fill),
            color_literal(self.border),
            self.border_w,
            self.highlight,
            color_literal(self.shadow),
            self.shadow_blur,
            self.shadow_x,
            self.shadow_y,
            self.radius,
            self.tint_hue,
            self.tint_amt,
            self.emboss,
            opt_color_literal(self.scene),
            opt_color_literal(self.fg),
            opt_color_literal(self.accent),
        )
    }

    /// The painted result as a plain iced container style, with fully
    /// qualified paths so it compiles in any iced 0.14 app.
    fn to_container(self, text: Color) -> String {
        let color = |c| format!("iced::{}", color_literal(c));
        let note = if self.emboss > 0.0 {
            format!(
                "// The emboss ({:.2}) is left out: an iced container has only one shadow.\n",
                self.emboss
            )
        } else {
            String::new()
        };
        format!(
            "{note}iced::widget::container::Style {{\n    text_color: Some({}),\n    background: Some(iced::Background::Color({})),\n    border: iced::Border {{\n        color: {},\n        width: {:.1},\n        radius: iced::border::radius({:.1}),\n    }},\n    shadow: iced::Shadow {{\n        color: {},\n        offset: iced::Vector::new({:.1}, {:.1}),\n        blur_radius: {:.1},\n    }},\n    ..iced::widget::container::Style::default()\n}}",
            color(text),
            color(tinted_fill(self)),
            color(self.border),
            self.border_w,
            self.radius,
            color(self.shadow),
            self.shadow_x,
            self.shadow_y,
            self.shadow_blur,
        )
    }

    /// The painted result as CSS declarations.
    fn to_css(self, text: Color) -> String {
        let mut shadow = format!(
            "{:.1}px {:.1}px {:.1}px {}",
            self.shadow_x,
            self.shadow_y,
            self.shadow_blur,
            css_color(self.shadow)
        );
        if self.emboss > 0.0 {
            shadow += &format!(
                ", {:.1}px {:.1}px {:.1}px {}",
                -self.shadow_x,
                -self.shadow_y,
                self.shadow_blur,
                css_color(alpha(Color::WHITE, self.emboss))
            );
        }
        // iced paints the border instead of the fill, not on top of it.
        format!(
            "color: {};\nbackground: {};\nbackground-clip: padding-box;\nborder: {:.1}px solid {};\nborder-radius: {:.1}px;\nbox-shadow: {shadow};\n",
            css_color(text),
            css_color(tinted_fill(self)),
            self.border_w,
            css_color(self.border),
            self.radius,
        )
    }

    /// Every slider value, plus the two colours worked out from them:
    /// `background` (the fill with tint and highlight) and `text`.
    fn to_json(self, text: Color) -> String {
        let color = |c: Color| {
            let [r, g, b, a] = c.into_rgba8();
            format!("\"#{r:02x}{g:02x}{b:02x}{a:02x}\"")
        };
        let opt = |c: Option<Color>| c.map_or("null".into(), color);
        format!(
            "{{\n  \"background\": {},\n  \"text\": {},\n  \"fill\": {},\n  \"border\": {},\n  \"border_w\": {:.1},\n  \"highlight\": {:.2},\n  \"shadow\": {},\n  \"shadow_blur\": {:.1},\n  \"shadow_x\": {:.1},\n  \"shadow_y\": {:.1},\n  \"radius\": {:.1},\n  \"tint_hue\": {:.0},\n  \"tint_amt\": {:.2},\n  \"emboss\": {:.2},\n  \"scene\": {},\n  \"fg\": {},\n  \"accent\": {}\n}}\n",
            color(tinted_fill(self)),
            color(text),
            color(self.fill),
            color(self.border),
            self.border_w,
            self.highlight,
            color(self.shadow),
            self.shadow_blur,
            self.shadow_x,
            self.shadow_y,
            self.radius,
            self.tint_hue,
            self.tint_amt,
            self.emboss,
            opt(self.scene),
            opt(self.fg),
            opt(self.accent),
        )
    }
}

fn css_color(c: Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    format!("rgba({r}, {g}, {b}, {:.2})", c.a)
}

fn base_style() -> GlassStyle {
    GlassStyle {
        fill: Color::TRANSPARENT,
        border: Color::TRANSPARENT,
        border_w: 1.0,
        highlight: 0.0,
        shadow: Color::TRANSPARENT,
        shadow_blur: 0.0,
        shadow_x: 0.0,
        shadow_y: 0.0,
        radius: 12.0,
        tint_hue: 0.0,
        tint_amt: 0.0,
        emboss: 0.0,
        scene: None,
        fg: None,
        accent: None,
    }
}

impl Material {
    #[cfg(test)]
    fn is_glass(self) -> bool {
        MATERIALS[..10].iter().any(|&(m, _)| m == self)
    }

    // Kept by hand: the presets read as a table.
    #[rustfmt::skip]
    fn style(self, dark: bool) -> GlassStyle {
        let base = if dark { rgb(0x14151a) } else { rgb(0xfafafc) };
        let white = Color::WHITE;
        let pick = |d: f32, l: f32| if dark { d } else { l };
        let pickc = |d: u32, l: u32| if dark { rgb(d) } else { rgb(l) };
        let shade = |a: f32| Color::from_rgba(0.0, 0.0, 0.0, a);
        let glass = |fill_a, border_a, highlight, shadow_a, blur, y, radius| GlassStyle {
            fill: alpha(base, fill_a),
            border: alpha(white, border_a),
            highlight,
            shadow: shade(shadow_a),
            shadow_blur: blur,
            shadow_y: y,
            radius,
            ..base_style()
        };
        match self {
            Material::UltraThin => glass(pick(0.12, 0.35), pick(0.10, 0.55), 0.14, 0.19, 10.0, 2.0, 16.0),
            Material::Thin => glass(pick(0.22, 0.48), pick(0.14, 0.65), 0.18, 0.25, 14.0, 3.0, 18.0),
            Material::Regular => glass(pick(0.36, 0.62), pick(0.18, 0.72), 0.22, 0.31, 18.0, 5.0, 20.0),
            Material::Thick => glass(pick(0.58, 0.80), pick(0.22, 0.78), 0.26, 0.38, 22.0, 6.0, 20.0),
            Material::Dark => GlassStyle {
                fill: alpha(rgb(0x14151a), 0.58),
                fg: Some(Color::WHITE),
                ..glass(0.58, 0.16, 0.20, 0.38, 20.0, 6.0, 20.0)
            },
            Material::Light => GlassStyle {
                fill: alpha(rgb(0xfafafc), 0.72),
                fg: Some(rgb(0x14151a)),
                ..glass(0.72, 0.85, 0.30, 0.19, 20.0, 6.0, 20.0)
            },
            Material::Clear => glass(pick(0.04, 0.12), pick(0.30, 0.90), 0.10, 0.10, 8.0, 1.0, 24.0),
            Material::Frosted => glass(pick(0.72, 0.88), pick(0.10, 0.50), 0.35, 0.30, 28.0, 10.0, 14.0),
            Material::Tinted => GlassStyle {
                tint_hue: 270.0,
                tint_amt: 0.45,
                ..glass(pick(0.45, 0.55), pick(0.25, 0.70), 0.22, 0.30, 18.0, 5.0, 22.0)
            },
            Material::Neon => GlassStyle {
                fill: alpha(rgb(0x05060a), 0.62),
                border: alpha(hsl(180.0, 1.0, 0.6), 0.85),
                shadow: alpha(hsl(180.0, 1.0, 0.5), 0.55),
                tint_hue: 180.0,
                tint_amt: 0.10,
                ..glass(0.62, 0.85, 0.08, 0.55, 26.0, 0.0, 10.0)
            },

            // Soft UI: opaque surface the same colour as the scene, lit from
            // the top-left by a pair of opposed shadows.
            Material::Soft => {
                let c = pickc(0x2b2e33, 0xe0e5ec);
                GlassStyle {
                    fill: c,
                    border_w: 0.0,
                    shadow: if dark { shade(0.60) } else { alpha(rgb(0xa3b1c6), 0.90) },
                    shadow_blur: 16.0,
                    shadow_x: 8.0,
                    shadow_y: 8.0,
                    radius: 22.0,
                    emboss: pick(0.07, 0.95),
                    scene: Some(c),
                    ..base_style()
                }
            }
            // Brutalism: flat saturated fill, thick border, hard shadow.
            Material::Brutal | Material::Pop => {
                let ink = pickc(0xf4efe4, 0x111111);
                GlassStyle {
                    fill: if self == Material::Brutal { rgb(0xffe14d) } else { rgb(0xff6bb5) },
                    border: ink,
                    border_w: 3.0,
                    shadow: ink,
                    shadow_x: 7.0,
                    shadow_y: 7.0,
                    radius: 0.0,
                    scene: Some(pickc(0x161616, 0xf4efe4)),
                    fg: Some(rgb(0x111111)),
                    ..base_style()
                }
            }
            // Flat: solid fill, hairline border, no shadow.
            Material::Flat => GlassStyle {
                fill: pickc(0x23252d, 0xffffff),
                border: if dark { alpha(white, 0.10) } else { shade(0.10) },
                radius: 10.0,
                scene: Some(pickc(0x16171c, 0xf3f4f7)),
                ..base_style()
            },
            // Material-style elevation: opaque card, soft ambient shadow.
            Material::Elevated => GlassStyle {
                fill: pickc(0x2d3038, 0xffffff),
                border_w: 0.0,
                shadow: shade(pick(0.55, 0.28)),
                shadow_blur: 16.0,
                shadow_y: 6.0,
                radius: 6.0,
                scene: Some(pickc(0x121317, 0xeceff1)),
                ..base_style()
            },
            // Clay: pastel, very round, puffy highlight plus coloured shadow.
            Material::Clay => GlassStyle {
                fill: pickc(0x6c5b9e, 0xffd6e8),
                border: alpha(white, 0.55),
                border_w: 2.0,
                shadow: if dark { shade(0.50) } else { alpha(rgb(0xb05a8a), 0.45) },
                shadow_blur: 22.0,
                shadow_x: 6.0,
                shadow_y: 6.0,
                radius: 36.0,
                emboss: pick(0.10, 0.70),
                scene: Some(pickc(0x2a2440, 0xf6e9f2)),
                ..base_style()
            },
            // macOS window: near-opaque system grey, hairline edge, large soft
            // window shadow, 10px corners.
            Material::MacOs => GlassStyle {
                fill: alpha(pickc(0x28282b, 0xececee), 0.94),
                border: if dark { alpha(white, 0.14) } else { shade(0.14) },
                highlight: 0.03,
                shadow: shade(pick(0.60, 0.32)),
                shadow_blur: 44.0,
                shadow_y: 22.0,
                radius: 10.0,
                accent: Some(rgb(0x0a84ff)),
                ..base_style()
            },
            // macOS sidebar: the same window but with vibrancy, so the
            // wallpaper shows through (translucent, not blurred, in iced).
            Material::MacSidebar => GlassStyle {
                fill: alpha(pickc(0x1e1e21, 0xe4e4e8), 0.62),
                border: if dark { alpha(white, 0.10) } else { shade(0.10) },
                highlight: 0.05,
                shadow: shade(pick(0.55, 0.28)),
                shadow_blur: 40.0,
                shadow_y: 18.0,
                radius: 10.0,
                accent: Some(rgb(0x0a84ff)),
                ..base_style()
            },
            // Windows 11 Mica: dark grey surface, hairline edge, 8px corners,
            // teal-blue accent.
            Material::Win11 => GlassStyle {
                fill: alpha(pickc(0x202020, 0xf3f3f3), 0.97),
                border: if dark { alpha(white, 0.09) } else { shade(0.10) },
                highlight: 0.02,
                shadow: shade(pick(0.55, 0.30)),
                shadow_blur: 32.0,
                shadow_y: 12.0,
                radius: 8.0,
                accent: Some(rgb(0x1b6a82)),
                ..base_style()
            },
            // Windows 11 Acrylic: translucent flyout / menu material.
            Material::Acrylic => GlassStyle {
                fill: alpha(pickc(0x2c2c2c, 0xf3f3f3), 0.70),
                border: if dark { alpha(white, 0.12) } else { shade(0.10) },
                highlight: 0.04,
                shadow: shade(pick(0.50, 0.26)),
                shadow_blur: 24.0,
                shadow_y: 8.0,
                radius: 8.0,
                accent: Some(rgb(0x1b6a82)),
                ..base_style()
            },
            // Terminal: near-black, phosphor-green border, glow, square.
            Material::Terminal => {
                let green = rgb(0x33ff66);
                GlassStyle {
                    fill: alpha(rgb(0x03100a), 0.94),
                    border: green,
                    border_w: 2.0,
                    shadow: alpha(green, 0.5),
                    shadow_blur: 14.0,
                    radius: 0.0,
                    scene: Some(Color::BLACK),
                    fg: Some(green),
                    ..base_style()
                }
            }
        }
    }
}

/// Black or white, whichever reads better on `bg`.
fn contrast_text(bg: Color) -> Color {
    let luma = 0.299 * bg.r + 0.587 * bg.g + 0.114 * bg.b;
    if luma > 0.6 {
        rgb(0x111111)
    } else {
        Color::WHITE
    }
}

/// Text colour on light surfaces when the style has none of its own.
const INK: Color = Color {
    r: 20.0 / 255.0,
    g: 21.0 / 255.0,
    b: 26.0 / 255.0,
    a: 1.0,
};

/// WCAG AA for body text.
const AA: f32 = 4.5;

/// `top` painted over an opaque `under`. iced blends sRGB values directly.
fn over(top: Color, under: Color) -> Color {
    let mix = |t: f32, u: f32| t * top.a + u * (1.0 - top.a);
    Color::from_rgb(
        mix(top.r, under.r),
        mix(top.g, under.g),
        mix(top.b, under.b),
    )
}

/// The lowest WCAG contrast ratio of `text` on `fill` over any `scene` colour.
fn worst_contrast(text: Color, fill: Color, scene: &[Color]) -> f32 {
    scene
        .iter()
        .map(|&under| text.relative_contrast(over(fill, under)))
        .fold(21.0, f32::min)
}

/// The text colour for `fill` over `scene`, and its worst contrast ratio.
/// A style's own colour is kept while it meets AA; otherwise the most
/// readable of it, white and dark ink wins.
fn readable_text(own: Option<Color>, fill: Color, scene: &[Color]) -> (Color, f32) {
    let rate = |c: Color| (c, worst_contrast(c, fill, scene));
    if let Some(kept) = own.map(rate).filter(|&(_, ratio)| ratio >= AA) {
        return kept;
    }
    let best = if rate(INK).1 > rate(Color::WHITE).1 {
        rate(INK)
    } else {
        rate(Color::WHITE)
    };
    own.map(rate)
        .filter(|kept| kept.1 >= best.1)
        .unwrap_or(best)
}

/// A contrast ratio with the WCAG level it reaches. Rounded down, so it
/// never shows a limit that was missed.
fn contrast_label(ratio: f32) -> String {
    let level = if ratio >= 7.0 {
        "AAA"
    } else if ratio >= AA {
        "AA"
    } else if ratio >= 3.0 {
        "AA for large text only"
    } else {
        "below AA"
    };
    format!("{:.2}:1 ({level})", (ratio * 100.0).floor() / 100.0)
}

const DEFAULT_ACCENT: Color = Color {
    r: 0.38,
    g: 0.45,
    b: 0.98,
    a: 1.0,
};

/// Lighten a colour towards white, keeping its alpha.
fn brighter(c: Color, amount: f32) -> Color {
    Color {
        r: c.r + (1.0 - c.r) * amount,
        g: c.g + (1.0 - c.g) * amount,
        b: c.b + (1.0 - c.b) * amount,
        a: c.a,
    }
}

fn tinted_fill(style: GlassStyle) -> Color {
    let t = hsl(style.tint_hue, 0.8, 0.55);
    let a = style.tint_amt.clamp(0.0, 1.0);
    let mixed = Color {
        r: style.fill.r + (t.r - style.fill.r) * a,
        g: style.fill.g + (t.g - style.fill.g) * a,
        b: style.fill.b + (t.b - style.fill.b) * a,
        a: style.fill.a,
    };
    brighter(mixed, style.highlight * 0.25)
}

fn surface(style: GlassStyle) -> container::Style {
    container::Style {
        background: Some(Background::Color(tinted_fill(style))),
        border: Border {
            color: style.border,
            width: style.border_w,
            radius: border::radius(style.radius),
        },
        shadow: Shadow {
            color: style.shadow,
            offset: Vector::new(style.shadow_x, style.shadow_y),
            blur_radius: style.shadow_blur,
        },
        ..container::Style::default()
    }
}

/// The light half of a neumorphic pair: only the shadow cast the other way.
/// The fill is left to [`surface`], or a translucent one would show twice.
fn emboss_surface(style: GlassStyle) -> container::Style {
    container::Style {
        border: Border {
            radius: border::radius(style.radius),
            ..Border::default()
        },
        shadow: Shadow {
            color: alpha(Color::WHITE, style.emboss),
            offset: Vector::new(-style.shadow_x, -style.shadow_y),
            blur_radius: style.shadow_blur,
        },
        ..container::Style::default()
    }
}

/// A styled panel. With `emboss` set it is two nested containers because iced
/// containers carry only one shadow.
fn panel<'a>(
    content: impl Into<Element<'a, Message>>,
    s: GlassStyle,
    width: Length,
    height: Length,
    pad: f32,
) -> Element<'a, Message> {
    if s.emboss > 0.0 {
        let inner_h = if matches!(height, Length::Fixed(_)) {
            Fill
        } else {
            Length::Shrink
        };
        let inner = container(content)
            .padding(pad)
            .width(Fill)
            .height(inner_h)
            .style(move |_| surface(s));
        container(inner)
            .width(width)
            .height(height)
            .style(move |_| emboss_surface(s))
            .into()
    } else {
        container(content)
            .padding(pad)
            .width(width)
            .height(height)
            .style(move |_| surface(s))
            .into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backdrop {
    Cards,
    Orbs,
    Stripes,
    Solid,
}

const BACKDROPS: [(Backdrop, &str); 4] = [
    (Backdrop::Cards, "Cards"),
    (Backdrop::Orbs, "Orbs"),
    (Backdrop::Stripes, "Stripes"),
    (Backdrop::Solid, "Solid"),
];

/// The names are also the ones in the saved styles file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Param {
    Opacity,
    Border,
    BorderW,
    Highlight,
    ShadowAlpha,
    ShadowBlur,
    ShadowX,
    ShadowY,
    Radius,
    Emboss,
    TintHue,
    TintAmt,
}

/// Every slider in panel order, with its label and step.
const SLIDERS: [(Param, &str, f32); 12] = [
    (Param::Opacity, "Opacity", 0.01),
    (Param::Border, "Border", 0.01),
    (Param::BorderW, "Border px", 0.5),
    (Param::Highlight, "Highlight", 0.01),
    (Param::Radius, "Radius", 1.0),
    (Param::ShadowAlpha, "Shadow", 0.01),
    (Param::ShadowBlur, "Blur", 1.0),
    (Param::ShadowX, "Offset X", 1.0),
    (Param::ShadowY, "Offset Y", 1.0),
    (Param::Emboss, "Emboss", 0.01),
    (Param::TintHue, "Tint hue", 1.0),
    (Param::TintAmt, "Tint amt", 0.01),
];

impl Param {
    fn range(self) -> std::ops::RangeInclusive<f32> {
        match self {
            Param::Opacity
            | Param::Border
            | Param::Highlight
            | Param::ShadowAlpha
            | Param::Emboss
            | Param::TintAmt => 0.0..=1.0,
            Param::BorderW => 0.0..=8.0,
            Param::Radius => 0.0..=48.0,
            Param::ShadowBlur => 0.0..=60.0,
            Param::ShadowX | Param::ShadowY => 0.0..=30.0,
            Param::TintHue => 0.0..=359.0,
        }
    }
}

impl GlassStyle {
    fn param(&mut self, param: Param) -> &mut f32 {
        match param {
            Param::Opacity => &mut self.fill.a,
            Param::Border => &mut self.border.a,
            Param::BorderW => &mut self.border_w,
            Param::Highlight => &mut self.highlight,
            Param::ShadowAlpha => &mut self.shadow.a,
            Param::ShadowBlur => &mut self.shadow_blur,
            Param::ShadowX => &mut self.shadow_x,
            Param::ShadowY => &mut self.shadow_y,
            Param::Radius => &mut self.radius,
            Param::Emboss => &mut self.emboss,
            Param::TintHue => &mut self.tint_hue,
            Param::TintAmt => &mut self.tint_amt,
        }
    }

    /// The sliders on which this style differs from `preset`.
    fn edits_from(mut self, mut preset: GlassStyle) -> Edits {
        SLIDERS
            .iter()
            .map(|&(param, ..)| (param, *self.param(param)))
            .filter(|&(param, value)| value != *preset.param(param))
            .collect()
    }

    fn with_edits(mut self, edits: &Edits) -> Self {
        for (&param, &value) in edits {
            *self.param(param) = value;
        }
        self
    }
}

/// The longest name a saved style can have, in characters.
const MAX_STYLE_NAME: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Export {
    /// A `GlassStyle` literal, for this app.
    Rust,
    /// An `iced::widget::container::Style` literal, for any iced app.
    Container,
    Css,
    Json,
}

#[derive(Debug, Clone)]
enum Message {
    ToggleTheme,
    Select(Material),
    Backdrop(Backdrop),
    Set(Param, f32),
    Reset,
    Copy(Export),
    StyleName(String),
    SaveStyle,
    LoadStyle(usize),
    DeleteStyle(usize),
    Tick(Instant),
}

struct App {
    dark: bool,
    selected: Material,
    /// The live, slider-editable style. Picking a preset overwrites it.
    custom: GlassStyle,
    backdrop: Backdrop,
    started: Instant,
    now: Instant,
    /// The last export is on the clipboard and the style has not moved since.
    copied: Option<Export>,
    library: Library,
    style_name: String,
}

impl App {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            dark: true,
            selected: Material::Regular,
            custom: Material::Regular.style(true),
            backdrop: Backdrop::Cards,
            started: now,
            now,
            copied: None,
            library: Library::default(),
            style_name: String::new(),
        }
    }

    /// The app with the user's saved styles.
    fn open() -> Self {
        Self {
            library: Library::open(styles::default_path()),
            ..Self::new()
        }
    }

    /// The slider edits on top of the selected preset.
    fn edits(&self) -> Edits {
        self.custom.edits_from(self.selected.style(self.dark))
    }

    /// Load a preset, and move the backdrop to something it looks right on:
    /// non-glass styles want a solid scene, glass wants something behind it.
    fn load(&mut self, m: Material) {
        self.selected = m;
        self.custom = m.style(self.dark);
        if self.custom.scene.is_some() {
            self.backdrop = Backdrop::Solid;
        } else if self.backdrop == Backdrop::Solid {
            self.backdrop = Backdrop::Cards;
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        // Any edit makes the copied export stale.
        if !matches!(
            message,
            Message::Copy(_)
                | Message::Tick(_)
                | Message::StyleName(_)
                | Message::SaveStyle
                | Message::DeleteStyle(_)
        ) {
            self.copied = None;
        }
        match message {
            Message::ToggleTheme => {
                let edits = self.edits();
                self.dark = !self.dark;
                self.custom = self.selected.style(self.dark).with_edits(&edits);
            }
            Message::Select(m) => self.load(m),
            Message::Reset => self.custom = self.selected.style(self.dark),
            Message::Backdrop(b) => self.backdrop = b,
            Message::Set(p, v) => {
                *self.custom.param(p) = v;
            }
            Message::Copy(format) => {
                self.copied = Some(format);
                return clipboard::write(self.export(format));
            }
            Message::Tick(t) => self.now = t,
            Message::StyleName(name) => {
                self.style_name = name.chars().take(MAX_STYLE_NAME).collect()
            }
            Message::SaveStyle => {
                let name = self.style_name.trim().to_owned();
                if !name.is_empty() {
                    let style = SavedStyle {
                        name,
                        preset: self.selected,
                        edits: self.edits(),
                    };
                    self.library.save(style);
                }
            }
            Message::LoadStyle(index) => {
                if let Some(style) = self.library.styles.get(index).cloned() {
                    self.load(style.preset);
                    self.custom = self.custom.with_edits(&style.edits);
                    // Ready to be tweaked and saved again.
                    self.style_name = style.name;
                }
            }
            Message::DeleteStyle(index) => {
                if let Some(style) = self.library.styles.get(index).cloned() {
                    self.library.delete(&style.name);
                }
            }
        }
        Task::none()
    }

    fn export(&self, format: Export) -> String {
        let (text, _) = self.panel_text();
        match format {
            Export::Rust => self.custom.to_rust(),
            Export::Container => self.custom.to_container(text),
            Export::Css => self.custom.to_css(text),
            Export::Json => self.custom.to_json(text),
        }
    }

    /// Scene colour behind the live style when the backdrop is solid.
    fn solid(&self) -> Color {
        self.custom.scene.unwrap_or(plain_scene(self.dark))
    }

    /// Text colour on the live style, and its worst contrast ratio over
    /// everything the current backdrop can put behind it.
    fn panel_text(&self) -> (Color, f32) {
        let scene = scene_colors(self.backdrop, self.dark, self.solid());
        readable_text(self.custom.fg, tinted_fill(self.custom), &scene)
    }

    fn subscription(&self) -> Subscription<Message> {
        if self.animated() {
            time::every(Duration::from_millis(16)).map(Message::Tick)
        } else {
            Subscription::none()
        }
    }

    /// A solid scene never changes, so it needs no 60 fps redraw clock.
    fn animated(&self) -> bool {
        self.backdrop != Backdrop::Solid
    }

    /// A button drawn in `st`'s language. `text_color` is the label colour.
    fn styled_button<'a>(
        label: &'a str,
        msg: Option<Message>,
        primary: bool,
        st: GlassStyle,
        text_color: Color,
    ) -> Element<'a, Message> {
        button(text(label).size(14))
            .padding([8, 14])
            .on_press_maybe(msg)
            .style(move |_theme, status| {
                let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
                let mut fill = tinted_fill(st);
                let mut label_color = text_color;
                if primary {
                    // The style's own accent, else its ink colour (so brutalist
                    // is black-on-yellow inverted and terminal is solid green),
                    // else a generic blue. The label is picked for contrast.
                    let acc = st.accent.or(st.fg).unwrap_or(DEFAULT_ACCENT);
                    let acc = if hover { brighter(acc, 0.12) } else { acc };
                    label_color = contrast_text(acc);
                    fill = alpha(acc, fill.a.max(0.75));
                } else if hover {
                    fill = brighter(fill, 0.2);
                }
                button::Style {
                    background: Some(Background::Color(fill)),
                    text_color: label_color,
                    border: Border {
                        color: st.border,
                        width: st.border_w,
                        radius: border::radius(st.radius.min(12.0)),
                    },
                    shadow: Shadow {
                        color: st.shadow,
                        offset: Vector::new(st.shadow_x * 0.4, st.shadow_y * 0.4),
                        blur_radius: st.shadow_blur * 0.4,
                    },
                    snap: false,
                }
            })
            .into()
    }

    fn glass_button<'a>(
        &self,
        label: &'a str,
        msg: Option<Message>,
        primary: bool,
    ) -> Element<'a, Message> {
        let fg = if self.dark {
            Color::WHITE
        } else {
            rgb(0x14151a)
        };
        Self::styled_button(label, msg, primary, Material::Thin.style(self.dark), fg)
    }

    fn control<'a>(
        &self,
        label: &'a str,
        param: Param,
        value: f32,
        step: f32,
        fg: Color,
    ) -> Element<'a, Message> {
        row![
            text(label)
                .size(12)
                .color(alpha(fg, 0.8))
                .width(Length::Fixed(78.0)),
            slider(param.range(), value, move |v| Message::Set(param, v)).step(step),
            text(format!("{value:.2}"))
                .size(12)
                .color(alpha(fg, 0.6))
                .width(Length::Fixed(44.0)),
        ]
        .spacing(8)
        .align_y(iced::Center)
        .into()
    }

    fn view(&self) -> Element<'_, Message> {
        let dark = self.dark;
        let fg = if dark { Color::WHITE } else { rgb(0x14151a) };
        let t = self.now.duration_since(self.started).as_secs_f32();
        let c = self.custom;
        let (panel_fg, contrast) = self.panel_text();
        let solid = self.solid();

        let backdrop = canvas(Scene {
            t,
            dark,
            kind: self.backdrop,
            solid,
        })
        .width(Fill)
        .height(Fill);

        let header = row![
            text("Design Language Visualiser")
                .size(24)
                .color(fg)
                .width(Fill),
            self.glass_button(
                if dark { "Dark" } else { "Light" },
                Some(Message::ToggleTheme),
                false
            ),
        ]
        .spacing(12)
        .align_y(iced::Center);

        let picker = |items: &[(Material, &'static str)]| {
            row(items.iter().map(|&(m, label)| {
                self.glass_button(label, Some(Message::Select(m)), self.selected == m)
            }))
            .spacing(10)
        };
        let materials = column![
            text("Glass").size(12).color(alpha(fg, 0.6)),
            picker(&MATERIALS[..5]),
            picker(&MATERIALS[5..10]),
            text("Other design languages")
                .size(12)
                .color(alpha(fg, 0.6)),
            picker(&MATERIALS[10..14]),
            picker(&MATERIALS[14..17]),
            text("Native desktop").size(12).color(alpha(fg, 0.6)),
            picker(&MATERIALS[17..]),
        ]
        .spacing(8);

        let backdrops = row(BACKDROPS.iter().map(|&(b, label)| {
            self.glass_button(label, Some(Message::Backdrop(b)), self.backdrop == b)
        }))
        .spacing(10);

        let name = self.style_name.trim();
        let taken = self.library.styles.iter().any(|style| style.name == name);
        let can_save = (!name.is_empty()).then_some(Message::SaveStyle);
        let edits = self.edits();
        let mut saved = column![
            text("Saved styles").size(12).color(alpha(fg, 0.6)),
            row![
                text_input("Name", &self.style_name)
                    .size(14)
                    .padding([8, 10])
                    .width(Length::Fixed(220.0))
                    .on_input(Message::StyleName)
                    .on_submit_maybe(can_save.clone()),
                self.glass_button(
                    if taken {
                        "Replace saved style"
                    } else {
                        "Save style"
                    },
                    can_save,
                    false
                ),
            ]
            .spacing(10),
        ]
        .spacing(8);
        if !self.library.styles.is_empty() {
            let styles = self
                .library
                .styles
                .iter()
                .enumerate()
                .map(|(index, style)| {
                    let shown = style.preset == self.selected && style.edits == edits;
                    row![
                        self.glass_button(&style.name, Some(Message::LoadStyle(index)), shown),
                        self.glass_button("×", Some(Message::DeleteStyle(index)), false),
                    ]
                    .spacing(2)
                    .into()
                });
            saved = saved.push(row(styles).spacing(10).wrap());
        }
        if let Some(notice) = &self.library.notice {
            saved = saved.push(text(notice).size(12).color(fg));
        }

        let mac = matches!(self.selected, Material::MacOs | Material::MacSidebar);
        let dot = |hex: u32| {
            container(text(""))
                .width(Length::Fixed(12.0))
                .height(Length::Fixed(12.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(rgb(hex))),
                    border: Border {
                        radius: border::radius(6.0),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
        };
        let win = matches!(self.selected, Material::Win11 | Material::Acrylic);
        let glyph = |kind: Caption| {
            canvas(CaptionGlyph {
                kind,
                color: alpha(panel_fg, 0.85),
            })
            .width(Length::Fixed(16.0))
            .height(Length::Fixed(16.0))
        };
        let traffic_lights: Element<'_, Message> = if mac {
            row![dot(0xff5f57), dot(0xfebc2e), dot(0x28c840)]
                .spacing(8)
                .into()
        } else if win {
            row![
                text("Window").size(13).color(panel_fg).width(Fill),
                glyph(Caption::Minimize),
                glyph(Caption::Maximize),
                glyph(Caption::Close),
            ]
            .spacing(22)
            .align_y(iced::Center)
            .into()
        } else {
            column![].into()
        };

        let preview = panel(
            column![
                traffic_lights,
                text("Preview").size(18).color(panel_fg),
                text("Live style: preset values plus whatever the sliders have changed. Glass shows the scene through its fill; the other languages are opaque and care more about edges and shadows.")
                    .size(13)
                    .color(panel_fg),
                text(format!("text contrast {}, at its lowest over this backdrop", contrast_label(contrast)))
                    .size(12)
                    .color(panel_fg),
                text(format!(
                    "fill a={:.2}  border {:.0}px  radius={:.0}  shadow ({:.0},{:.0}) blur {:.0}  emboss {:.2}",
                    c.fill.a, c.border_w, c.radius, c.shadow_x, c.shadow_y, c.shadow_blur, c.emboss
                ))
                .size(12)
                .color(panel_fg),
                row![
                    Self::styled_button("Primary", None, true, c, panel_fg),
                    Self::styled_button("Secondary", None, false, c, panel_fg),
                ]
                .spacing(14),
            ]
            .spacing(12),
            c,
            Fill,
            Length::Fixed(300.0),
            24.0,
        );

        let copy = |label: &'static str, format: Export| {
            let copied = self.copied == Some(format);
            self.glass_button(
                if copied { "Copied!" } else { label },
                Some(Message::Copy(format)),
                copied,
            )
        };
        let sliders = SLIDERS.iter().map(|&(param, label, step)| {
            let mut style = c;
            self.control(label, param, *style.param(param), step, fg)
        });
        let controls = panel(
            column![
                text("Tweak").size(15).color(fg),
                column(sliders).spacing(9),
                row![
                    self.glass_button("Reset to preset", Some(Message::Reset), false),
                    copy("Copy as Rust", Export::Rust),
                ]
                .spacing(10),
                row![
                    copy("iced container", Export::Container),
                    copy("CSS", Export::Css),
                    copy("JSON", Export::Json),
                ]
                .spacing(10),
            ]
            .spacing(9),
            Material::Thick.style(dark),
            Length::Fixed(340.0),
            Length::Shrink,
            16.0,
        );

        let page = column![
            header,
            materials,
            saved,
            backdrops,
            row![preview, controls].spacing(24)
        ]
        .spacing(14)
        .padding(24);

        stack![backdrop, scrollable(page).width(Fill).height(Fill)].into()
    }
}

#[derive(Debug, Clone, Copy)]
enum Caption {
    Minimize,
    Maximize,
    Close,
}

/// A Windows caption-button glyph, drawn as strokes on a 16px grid so all
/// three share one size and baseline (a text "x" does not).
struct CaptionGlyph {
    kind: Caption,
    color: Color,
}

impl<Message> canvas::Program<Message> for CaptionGlyph {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let stroke = canvas::Stroke::default()
            .with_color(self.color)
            .with_width(1.0);
        let (lo, hi) = (3.5, 12.5);
        match self.kind {
            Caption::Minimize => frame.stroke(
                &canvas::Path::line(Point::new(lo, 8.5), Point::new(hi, 8.5)),
                stroke,
            ),
            Caption::Maximize => frame.stroke(
                &canvas::Path::rectangle(Point::new(lo, lo), Size::new(hi - lo, hi - lo)),
                stroke,
            ),
            Caption::Close => {
                frame.stroke(
                    &canvas::Path::line(Point::new(lo, lo), Point::new(hi, hi)),
                    stroke,
                );
                frame.stroke(
                    &canvas::Path::line(Point::new(hi, lo), Point::new(lo, hi)),
                    stroke,
                );
            }
        }
        vec![frame.into_geometry()]
    }
}

/// The scene the panels sit on: animated for glass, plain for the rest.
struct Scene {
    t: f32,
    dark: bool,
    kind: Backdrop,
    solid: Color,
}

const HUES: [f32; 6] = [260.0, 200.0, 160.0, 20.0, 320.0, 40.0];
const CARD_W: f32 = 220.0;
const GAP: f32 = 24.0;
const STRIPE_W: f32 = 56.0;

fn plain_scene(dark: bool) -> Color {
    if dark {
        rgb(0x101116)
    } else {
        rgb(0xf0f2f8)
    }
}

/// Background colour of a scene.
fn scene_base(kind: Backdrop, dark: bool, solid: Color) -> Color {
    if kind == Backdrop::Solid {
        solid
    } else {
        plain_scene(dark)
    }
}

/// Colour of the moving shapes with the given hue.
fn scene_shape(hue: f32, dark: bool) -> Color {
    let (sat, light) = if dark { (0.65, 0.45) } else { (0.75, 0.72) };
    hsl(hue, sat, light)
}

/// Every colour a scene can put behind a panel.
fn scene_colors(kind: Backdrop, dark: bool, solid: Color) -> Vec<Color> {
    let mut colors = vec![scene_base(kind, dark, solid)];
    if kind != Backdrop::Solid {
        colors.extend(HUES.map(|hue| scene_shape(hue, dark)));
    }
    colors
}

fn cards_span(t: f32, width: f32) -> (f32, usize, usize) {
    let pitch = CARD_W + GAP;
    let period = pitch * HUES.len() as f32;
    let offset = (t * 60.0).rem_euclid(period);
    let start = ((offset - CARD_W) / pitch).floor().max(0.0) as usize;
    let end = ((width + offset) / pitch).ceil().max(0.0) as usize;
    (offset, start, end)
}

fn stripes_span(t: f32, width: f32, height: f32) -> (f32, isize, isize) {
    let slant = height * 0.5;
    let pitch = STRIPE_W * 2.0;
    let period = pitch * HUES.len() as f32;
    let offset = (t * 50.0).rem_euclid(period);
    let start = ((offset - slant - STRIPE_W) / pitch).floor() as isize;
    let end = ((width + offset) / pitch).ceil().max(0.0) as isize;
    (offset, start, end)
}

fn hsl(h: f32, s: f32, l: f32) -> Color {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    Color::from_rgb(r + m, g + m, b + m)
}

impl<Message> canvas::Program<Message> for Scene {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let bg = scene_base(self.kind, self.dark, self.solid);
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), bg);

        match self.kind {
            Backdrop::Solid => {}
            Backdrop::Cards => {
                let (offset, start, end) = cards_span(self.t, bounds.width);
                let pitch = CARD_W + GAP;
                let card_h = bounds.height * 0.42;
                let y = bounds.height * 0.18;
                for i in start..=end {
                    let x = i as f32 * pitch - offset;
                    let path = canvas::Path::rounded_rectangle(
                        Point::new(x, y),
                        Size::new(CARD_W, card_h),
                        border::radius(28.0),
                    );
                    frame.fill(&path, scene_shape(HUES[i % HUES.len()], self.dark));
                }
            }
            Backdrop::Orbs => {
                for (i, hue) in HUES.iter().enumerate() {
                    let f = i as f32;
                    let x = bounds.width * (0.5 + 0.42 * (self.t * 0.30 + f * 1.3).sin());
                    let y = bounds.height * (0.5 + 0.38 * (self.t * 0.23 + f * 2.1).cos());
                    let r = 70.0 + 30.0 * (self.t * 0.5 + f).sin();
                    frame.fill(
                        &canvas::Path::circle(Point::new(x, y), r),
                        scene_shape(*hue, self.dark),
                    );
                }
            }
            Backdrop::Stripes => {
                let w = STRIPE_W;
                let slant = bounds.height * 0.5;
                let pitch = w * 2.0;
                let (offset, start, end) = stripes_span(self.t, bounds.width, bounds.height);
                for i in start..=end {
                    let x = i as f32 * pitch - offset + slant;
                    let path = canvas::Path::new(|b| {
                        b.move_to(Point::new(x, 0.0));
                        b.line_to(Point::new(x + w, 0.0));
                        b.line_to(Point::new(x + w - slant, bounds.height));
                        b.line_to(Point::new(x - slant, bounds.height));
                        b.close();
                    });
                    let idx = i.rem_euclid(HUES.len() as isize) as usize;
                    frame.fill(&path, scene_shape(HUES[idx], self.dark));
                }
            }
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thicker_materials_are_more_opaque() {
        for dark in [true, false] {
            let a: Vec<f32> = [
                Material::UltraThin,
                Material::Thin,
                Material::Regular,
                Material::Thick,
            ]
            .iter()
            .map(|m| m.style(dark).fill.a)
            .collect();
            assert!(a.windows(2).all(|w| w[0] < w[1]));
        }
    }

    #[test]
    fn light_appearance_needs_more_coverage() {
        for (m, _) in &MATERIALS[..4] {
            assert!(m.style(false).fill.a > m.style(true).fill.a);
        }
    }

    #[test]
    fn hsl_primaries() {
        let r = hsl(0.0, 1.0, 0.5);
        assert!((r.r - 1.0).abs() < 1e-6 && r.g < 1e-6 && r.b < 1e-6);
    }

    #[test]
    fn glass_family_is_the_first_ten_and_has_no_solid_scene() {
        for dark in [true, false] {
            for (m, _) in &MATERIALS {
                assert!(!m.is_glass() || m.style(dark).scene.is_none());
            }
        }
    }

    #[test]
    fn selecting_a_non_glass_style_switches_to_solid_and_back() {
        let mut app = App::new();
        let _ = app.update(Message::Select(Material::Brutal));
        assert_eq!(app.backdrop, Backdrop::Solid);
        let _ = app.update(Message::Select(Material::Thin));
        assert_eq!(app.backdrop, Backdrop::Cards);
    }

    #[test]
    fn primary_label_contrasts_with_its_fill() {
        for dark in [true, false] {
            for (m, _) in &MATERIALS {
                let st = m.style(dark);
                let acc = st.accent.or(st.fg).unwrap_or(DEFAULT_ACCENT);
                let label = contrast_text(acc);
                let l = |c: Color| 0.299 * c.r + 0.587 * c.g + 0.114 * c.b;
                assert!((l(acc) - l(label)).abs() > 0.3, "{m:?} dark={dark}");
            }
        }
    }

    #[test]
    fn solid_backdrop_stops_the_animation_clock() {
        let mut app = App::new();
        let _ = app.update(Message::Backdrop(Backdrop::Solid));
        assert!(!app.animated());
        let _ = app.update(Message::Backdrop(Backdrop::Orbs));
        assert!(app.animated());
    }

    #[test]
    fn export_round_trips_the_edited_values() {
        let mut app = App::new();
        let _ = app.update(Message::Select(Material::Brutal));
        let _ = app.update(Message::Set(Param::Radius, 5.0));
        let code = app.custom.to_rust();
        assert!(code.starts_with("GlassStyle {") && code.ends_with('}'));
        assert!(code.contains("radius: 5.0,"));
        assert!(code.contains("border_w: 3.0,"));
        assert!(code.contains("fg: Some(Color::from_rgba(0.067"));
        assert!(code.contains("accent: None,"));
    }

    #[test]
    fn copied_flag_clears_on_edit() {
        let mut app = App::new();
        let _ = app.update(Message::Copy(Export::Css));
        assert_eq!(app.copied, Some(Export::Css));
        let _ = app.update(Message::Tick(Instant::now()));
        assert_eq!(app.copied, Some(Export::Css));
        let _ = app.update(Message::Set(Param::Radius, 3.0));
        assert_eq!(app.copied, None);
    }

    #[test]
    fn slider_edits_survive_a_theme_switch() {
        let mut app = App::new();
        let _ = app.update(Message::Set(Param::Radius, 3.0));
        let _ = app.update(Message::Set(Param::Opacity, 0.9));
        let _ = app.update(Message::ToggleTheme);
        let light = Material::Regular.style(false);
        assert_eq!((app.custom.radius, app.custom.fill.a), (3.0, 0.9));
        // What was not edited still follows the theme.
        assert_eq!(app.custom.border.a, light.border.a);
        assert_eq!(app.custom.fill.r, light.fill.r);

        let _ = app.update(Message::ToggleTheme);
        assert_eq!(
            app.edits(),
            Edits::from([(Param::Opacity, 0.9), (Param::Radius, 3.0)])
        );
        let _ = app.update(Message::Reset);
        assert!(app.edits().is_empty());
    }

    #[test]
    fn every_preset_fits_its_sliders() {
        for dark in [true, false] {
            for (m, _) in &MATERIALS {
                for (param, ..) in SLIDERS {
                    let value = *m.style(dark).param(param);
                    assert!(param.range().contains(&value), "{m:?} {param:?} {value}");
                }
            }
        }
    }

    #[test]
    fn a_saved_style_loads_in_the_next_session_in_either_theme() {
        let dir = std::env::temp_dir().join(format!("design_lab_app_{}", std::process::id()));
        let open = || App {
            library: Library::open(Some(dir.join("styles.json"))),
            ..App::new()
        };
        let mut app = open();
        let _ = app.update(Message::SaveStyle);
        assert!(app.library.styles.is_empty(), "a style needs a name");

        let _ = app.update(Message::Select(Material::Clay));
        let _ = app.update(Message::Set(Param::Radius, 5.0));
        let _ = app.update(Message::StyleName(" Soft card ".into()));
        let _ = app.update(Message::SaveStyle);

        let mut next = open();
        let _ = next.update(Message::ToggleTheme);
        let _ = next.update(Message::LoadStyle(0));
        assert_eq!(next.style_name, "Soft card");
        assert_eq!(
            (next.selected, next.backdrop),
            (Material::Clay, Backdrop::Solid)
        );
        assert_eq!(next.custom.radius, 5.0);
        assert_eq!(next.custom.fill, Material::Clay.style(false).fill);

        let _ = next.update(Message::DeleteStyle(0));
        assert!(open().library.styles.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A light clay panel at half opacity: embossed, translucent, tinted.
    fn sample() -> App {
        let mut app = App::new();
        let _ = app.update(Message::ToggleTheme);
        let _ = app.update(Message::Select(Material::Clay));
        let _ = app.update(Message::Set(Param::Opacity, 0.5));
        let _ = app.update(Message::Set(Param::TintAmt, 0.25));
        app
    }

    /// The fixtures are the exported text itself, so building the tests
    /// proves that it compiles.
    #[test]
    fn exported_rust_compiles_and_paints_the_same() {
        let app = sample();
        let same = |code: String, fixture: &str| {
            assert_eq!(code, fixture.replace("\r\n", "\n").trim_end())
        };
        same(
            app.export(Export::Rust),
            include_str!("../tests/fixtures/glass_style.rs"),
        );
        same(
            app.export(Export::Container),
            include_str!("../tests/fixtures/container_style.rs"),
        );

        let near = |a: Color, b: Color| {
            [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)]
                .iter()
                .all(|(a, b)| (a - b).abs() < 0.01)
        };
        let expected = surface(app.custom);
        let literal: GlassStyle = include!("../tests/fixtures/glass_style.rs");
        let plain: container::Style = include!("../tests/fixtures/container_style.rs");
        for got in [surface(literal), plain] {
            let (Some(Background::Color(a)), Some(Background::Color(b))) =
                (got.background, expected.background)
            else {
                panic!("no fill");
            };
            assert!(near(a, b), "{a:?} {b:?}");
            assert!(near(got.border.color, expected.border.color));
            assert!(near(got.shadow.color, expected.shadow.color));
            assert_eq!(got.border.width, expected.border.width);
            assert_eq!(got.border.radius, expected.border.radius);
            assert_eq!(got.shadow.offset, expected.shadow.offset);
            assert_eq!(got.shadow.blur_radius, expected.shadow.blur_radius);
        }
    }

    #[test]
    fn css_and_json_exports_carry_the_live_style() {
        let mut app = App::new();
        let _ = app.update(Message::Select(Material::Brutal));
        assert_eq!(
            app.export(Export::Css),
            "color: rgba(17, 17, 17, 1.00);\nbackground: rgba(255, 225, 77, 1.00);\nbackground-clip: padding-box;\nborder: 3.0px solid rgba(244, 239, 228, 1.00);\nborder-radius: 0.0px;\nbox-shadow: 7.0px 7.0px 0.0px rgba(244, 239, 228, 1.00);\n"
        );
        let json = app.export(Export::Json);
        assert!(json.contains("\"background\": \"#ffe14dff\","));
        assert!(json.contains("\"text\": \"#111111ff\","));
        assert!(json.contains("\"border_w\": 3.0,"));
        assert!(json.ends_with("\"accent\": null\n}\n"));

        // The emboss is a second shadow the other way.
        let css = sample().export(Export::Css);
        assert!(
            css.contains(", -6.0px -6.0px 22.0px rgba(255, 255, 255, 0.70);"),
            "{css}"
        );
    }

    #[test]
    fn embossed_styles_paint_their_fill_once() {
        for dark in [true, false] {
            for m in [Material::Soft, Material::Clay] {
                let st = m.style(dark);
                assert!(st.emboss > 0.0 && surface(st).background.is_some());
                assert_eq!(emboss_surface(st).background, None, "{m:?} dark={dark}");
            }
        }
    }

    #[test]
    fn contrast_uses_the_blended_fill_and_the_worst_scene_colour() {
        let black = Color::BLACK;
        let white = Color::WHITE;
        assert!((worst_contrast(white, black, &[white]) - 21.0).abs() < 0.01);
        // The usual example of a grey that just passes AA on white.
        assert!((worst_contrast(rgb(0x767676), white, &[black]) - 4.54).abs() < 0.01);
        // Half-transparent white over black is mid grey, not white.
        let half = worst_contrast(black, alpha(white, 0.5), &[black]);
        assert!((half - 5.28).abs() < 0.01, "{half}");
        assert_eq!(
            half,
            worst_contrast(black, alpha(white, 0.5), &[white, black])
        );

        assert_eq!(contrast_label(4.499), "4.49:1 (AA for large text only)");
        assert_eq!(contrast_label(4.5), "4.50:1 (AA)");
    }

    #[test]
    fn text_colour_follows_the_blended_fill() {
        let scene = [rgb(0x101116)];
        let fill = |a| alpha(Color::WHITE, a);
        assert_eq!(readable_text(None, fill(0.0), &scene).0, Color::WHITE);
        assert_eq!(readable_text(None, fill(1.0), &scene).0, INK);
        // A style's own colour stays while it is readable.
        let green = rgb(0x33ff66);
        assert_eq!(readable_text(Some(green), fill(0.0), &scene).0, green);
        assert_eq!(readable_text(Some(green), fill(1.0), &scene).0, INK);
    }

    #[test]
    fn styles_with_their_own_scene_meet_aa() {
        for dark in [true, false] {
            for (m, _) in &MATERIALS {
                let mut app = App::new();
                if !dark {
                    let _ = app.update(Message::ToggleTheme);
                }
                let _ = app.update(Message::Select(*m));
                let (_, ratio) = app.panel_text();
                assert!(
                    app.custom.scene.is_none() || ratio >= AA,
                    "{m:?} dark={dark}: {ratio}"
                );
            }
        }
    }

    #[test]
    fn page_is_scrollable() {
        let app = App::new();
        let scrollable: Element<'_, Message> = scrollable(text("")).into();
        let tag = scrollable.as_widget().tag();
        assert!(app
            .view()
            .as_widget()
            .children()
            .iter()
            .any(|child| child.tag == tag));
    }

    #[test]
    fn forced_dark_and_light_glass_keep_readable_fg() {
        let luma = |c: Color| 0.299 * c.r + 0.587 * c.g + 0.114 * c.b;
        let dark_in_light = Material::Dark.style(false);
        assert!(luma(dark_in_light.fg.expect("Dark sets fg")) > 0.7);
        let light_in_dark = Material::Light.style(true);
        assert!(luma(light_in_dark.fg.expect("Light sets fg")) < 0.3);
    }

    #[test]
    fn cards_span_covers_full_viewport_at_any_phase() {
        let width = 1180.0;
        let pitch = CARD_W + GAP;
        let period = pitch * HUES.len() as f32;
        for t in [0.0, 10.0, (period - 1.0) / 60.0, period / 60.0 + 5.0] {
            let (offset, start, end) = cards_span(t, width);
            let first_left = start as f32 * pitch - offset;
            let last_right = end as f32 * pitch - offset + CARD_W;
            assert!(first_left <= 0.0, "t={t}: first_left={first_left}");
            assert!(last_right >= width, "t={t}: last_right={last_right}");
        }
    }

    #[test]
    fn stripes_span_covers_top_and_bottom_edges_at_any_phase() {
        let (width, height) = (1180.0, 900.0);
        let slant = height * 0.5;
        let pitch = STRIPE_W * 2.0;
        let period = pitch * HUES.len() as f32;
        for t in [0.0, 6.0, (period - 1.0) / 50.0, period / 50.0 + 3.0] {
            let (offset, start, end) = stripes_span(t, width, height);
            let first_top_right = start as f32 * pitch - offset + slant + STRIPE_W;
            let last_bottom_left = end as f32 * pitch - offset;
            assert!(
                first_top_right <= pitch,
                "t={t}: first_top_right={first_top_right}"
            );
            assert!(
                last_bottom_left >= width,
                "t={t}: last_bottom_left={last_bottom_left}"
            );
        }
    }
}
