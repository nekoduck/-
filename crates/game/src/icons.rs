//! Original pictograms, drawn from plain shapes: things, faces and kinds of speech.
//! Every icon fits a square of side `s` centred on (cx, cy); callers never pass less than 28.

use crate::text::Txt;
use crate::view::{alpha, arrow_head, rgb, round_rect};
use contract::{Expression, Good, ItemKind, SpeechKind};
use macroquad::prelude::*;
use std::f32::consts::TAU;

const INK: Color = Color::new(0.08, 0.07, 0.10, 1.0);

fn ln(x1: f32, y1: f32, x2: f32, y2: f32, t: f32, c: Color) {
    draw_line(x1, y1, x2, y2, t, c);
}

/// A line with round ends and a dark edge.
fn bar(x1: f32, y1: f32, x2: f32, y2: f32, t: f32, c: Color) {
    ln(x1, y1, x2, y2, t + 3.0, INK);
    draw_circle(x1, y1, t * 0.5 + 1.5, INK);
    draw_circle(x2, y2, t * 0.5 + 1.5, INK);
    ln(x1, y1, x2, y2, t, c);
    draw_circle(x1, y1, t * 0.5, c);
    draw_circle(x2, y2, t * 0.5, c);
}

fn poly_line(pts: &[(f32, f32)], t: f32, c: Color) {
    for w in pts.windows(2) {
        ln(w[0].0, w[0].1, w[1].0, w[1].1, t, c);
    }
}

pub fn item_icon(kind: ItemKind, cx: f32, cy: f32, s: f32) {
    let u = s / 2.0;
    match kind {
        ItemKind::Food => {
            // A heaped bowl with steam.
            draw_circle(cx, cy - 0.02 * u, 0.56 * u, INK);
            draw_circle(cx, cy - 0.02 * u, 0.48 * u, rgb(250, 248, 235));
            let (a, b) = (vec2(cx - 0.82 * u, cy + 0.04 * u), vec2(cx + 0.82 * u, cy + 0.04 * u));
            let (c, d) = (vec2(cx + 0.5 * u, cy + 0.74 * u), vec2(cx - 0.5 * u, cy + 0.74 * u));
            draw_triangle(a + vec2(-2.0, -2.0), b + vec2(2.0, -2.0), c + vec2(2.0, 2.0), INK);
            draw_triangle(a + vec2(-2.0, -2.0), c + vec2(2.0, 2.0), d + vec2(-2.0, 2.0), INK);
            draw_triangle(a, b, c, rgb(214, 62, 48));
            draw_triangle(a, c, d, rgb(214, 62, 48));
            ln(a.x + 3.0, a.y + 0.2 * u, b.x - 3.0, b.y + 0.2 * u, 2.0, rgb(250, 215, 120));
            for k in [-0.3, 0.3] {
                poly_line(
                    &[(cx + k * u, cy - 0.62 * u), (cx + (k + 0.12) * u, cy - 0.76 * u), (cx + k * u, cy - 0.9 * u)],
                    1.6,
                    alpha(WHITE, 0.85),
                );
            }
        }
        ItemKind::Scraps => {
            // A fish bone.
            let bone = rgb(222, 214, 180);
            for (t, c) in [(5.5, INK), (2.6, bone)] {
                ln(cx - 0.3 * u, cy, cx + 0.5 * u, cy, t, c);
                for (k, h) in [(-0.1, 0.42), (0.12, 0.34), (0.32, 0.24)] {
                    ln(cx + k * u, cy - h * u, cx + k * u, cy + h * u, t, c);
                }
                ln(cx + 0.5 * u, cy, cx + 0.84 * u, cy - 0.36 * u, t, c);
                ln(cx + 0.5 * u, cy, cx + 0.84 * u, cy + 0.36 * u, t, c);
            }
            draw_triangle(vec2(cx - 0.9 * u, cy), vec2(cx - 0.26 * u, cy - 0.4 * u), vec2(cx - 0.26 * u, cy + 0.4 * u), INK);
            draw_triangle(vec2(cx - 0.8 * u, cy), vec2(cx - 0.31 * u, cy - 0.3 * u), vec2(cx - 0.31 * u, cy + 0.3 * u), bone);
            draw_circle(cx - 0.5 * u, cy - 0.06 * u, 0.07 * u, INK);
        }
        ItemKind::Medkit => {
            // A white case with a green cross and a handle.
            draw_rectangle_lines(cx - 0.3 * u, cy - 0.78 * u, 0.6 * u, 0.34 * u, 4.0, INK);
            round_rect(cx - 0.84 * u, cy - 0.5 * u, 1.68 * u, 1.24 * u, 4.0, INK);
            round_rect(cx - 0.76 * u, cy - 0.42 * u, 1.52 * u, 1.08 * u, 3.0, rgb(245, 245, 240));
            draw_rectangle(cx - 0.14 * u, cy - 0.3 * u, 0.28 * u, 0.84 * u, rgb(40, 170, 90));
            draw_rectangle(cx - 0.42 * u, cy - 0.02 * u, 0.84 * u, 0.28 * u, rgb(40, 170, 90));
        }
        ItemKind::Cash => {
            // A coin with a square hole.
            draw_circle(cx, cy, 0.78 * u, INK);
            draw_circle(cx, cy, 0.68 * u, rgb(240, 190, 60));
            draw_circle_lines(cx, cy, 0.5 * u, 1.5, rgb(170, 120, 30));
            draw_rectangle(cx - 0.2 * u, cy - 0.2 * u, 0.4 * u, 0.4 * u, rgb(90, 60, 20));
            ln(cx - 0.42 * u, cy - 0.46 * u, cx - 0.16 * u, cy - 0.58 * u, 2.0, rgb(255, 240, 170));
        }
        ItemKind::Pipe => {
            // A length of pipe with an elbow.
            let steel = rgb(150, 160, 172);
            bar(cx - 0.74 * u, cy + 0.74 * u, cx + 0.3 * u, cy - 0.3 * u, 0.26 * u, steel);
            bar(cx + 0.3 * u, cy - 0.3 * u, cx + 0.8 * u, cy - 0.3 * u, 0.26 * u, steel);
            bar(cx + 0.1 * u, cy - 0.1 * u, cx + 0.24 * u, cy - 0.24 * u, 0.42 * u, rgb(105, 112, 125));
            ln(cx - 0.66 * u, cy + 0.6 * u, cx + 0.0 * u, cy - 0.06 * u, 1.5, rgb(215, 222, 230));
        }
        ItemKind::Bat => {
            // A wooden bat: thin grip, thick barrel.
            let wood = rgb(196, 140, 78);
            bar(cx - 0.72 * u, cy + 0.72 * u, cx - 0.1 * u, cy + 0.1 * u, 0.14 * u, rgb(120, 80, 45));
            bar(cx - 0.1 * u, cy + 0.1 * u, cx + 0.62 * u, cy - 0.62 * u, 0.36 * u, wood);
            draw_circle(cx - 0.76 * u, cy + 0.76 * u, 0.15 * u, INK);
            ln(cx + 0.04 * u, cy - 0.14 * u, cx + 0.5 * u, cy - 0.6 * u, 1.5, rgb(235, 200, 150));
        }
        ItemKind::Key => {
            // A ring, a shaft and two teeth.
            let brass = rgb(236, 196, 76);
            for (t, c) in [(0.3 * u + 3.0, INK), (0.3 * u, brass)] {
                draw_circle_lines(cx - 0.46 * u, cy, 0.3 * u, t * 0.7, c);
                ln(cx - 0.16 * u, cy, cx + 0.84 * u, cy, t * 0.7, c);
                ln(cx + 0.42 * u, cy, cx + 0.42 * u, cy + 0.42 * u, t * 0.7, c);
                ln(cx + 0.72 * u, cy, cx + 0.72 * u, cy + 0.34 * u, t * 0.7, c);
            }
        }
    }
}

/// Something asked for or offered. Counts are written beside the icon.
pub fn good_icon(txt: &Txt, good: Good, cx: f32, cy: f32, s: f32) {
    let u = s / 2.0;
    match good {
        Good::Items { kind, n } => {
            item_icon(kind, cx, cy, s);
            if n > 1 {
                txt.edged(&format!("{n}"), cx + 0.4 * u, cy + 0.9 * u, 15, WHITE);
            }
        }
        Good::Cash(n) => {
            item_icon(ItemKind::Cash, cx, cy, s);
            let label = if n == 0 { "?".to_string() } else { format!("{n}") };
            txt.edged(&label, cx + 0.4 * u, cy + 0.9 * u, 15, WHITE);
        }
        Good::News => {
            // A written note with a folded corner.
            round_rect(cx - 0.62 * u, cy - 0.8 * u, 1.24 * u, 1.6 * u, 3.0, INK);
            round_rect(cx - 0.54 * u, cy - 0.72 * u, 1.08 * u, 1.44 * u, 2.0, rgb(245, 236, 200));
            draw_triangle(vec2(cx + 0.54 * u, cy - 0.72 * u), vec2(cx + 0.16 * u, cy - 0.72 * u), vec2(cx + 0.54 * u, cy - 0.34 * u), INK);
            for k in [-0.2, 0.1, 0.4] {
                ln(cx - 0.36 * u, cy + k * u, cx + 0.36 * u, cy + k * u, 2.0, rgb(90, 80, 70));
            }
        }
        Good::Nothing => {
            draw_circle_lines(cx, cy, 0.62 * u, 3.0, rgb(150, 150, 155));
            ln(cx - 0.44 * u, cy + 0.44 * u, cx + 0.44 * u, cy - 0.44 * u, 3.0, rgb(150, 150, 155));
        }
    }
}

#[derive(Copy, Clone, PartialEq)]
enum Eyes {
    Dot,
    Wide,
    Coin,
    ShutDown,
    ShutUp,
    Slit,
    Side,
    Apart,
    Up,
    Low,
    Half,
    Squeeze,
    Hollow,
    Uneven,
    Glint,
}

#[derive(Copy, Clone, PartialEq)]
enum Mouth {
    Flat,
    Smile,
    Frown,
    Open,
    Zig,
    Teeth,
    Smirk,
    Wavy,
    Small,
    Tongue,
    Down,
}

#[derive(Copy, Clone, PartialEq)]
enum Extra {
    None,
    Sparkle,
    Sweat,
    Vein,
    Question,
    Arrows,
    Back,
    Blush,
    Bowl,
    Bolt,
    Nodes,
    Moon,
    Tears,
    Bang,
    Crack,
    Zz,
    Lens,
    Tally,
}

#[derive(Copy, Clone, PartialEq)]
enum Head {
    Round,
    Square,
    Burst,
}

struct FaceSpec {
    skin: (u8, u8, u8),
    head: Head,
    /// Positive: inner ends pulled down (anger). Negative: inner ends raised (worry). `None`: no brows.
    brow: Option<f32>,
    eyes: Eyes,
    mouth: Mouth,
    extra: Extra,
}

const fn f(skin: (u8, u8, u8), head: Head, brow: Option<f32>, eyes: Eyes, mouth: Mouth, extra: Extra) -> FaceSpec {
    FaceSpec { skin, head, brow, eyes, mouth, extra }
}

fn face_spec(e: Expression) -> FaceSpec {
    use Head::*;
    match e {
        Expression::Covet => f((250, 205, 80), Round, None, Eyes::Coin, Mouth::Tongue, Extra::None),
        Expression::Fear => f((190, 215, 245), Round, Some(-1.0), Eyes::Wide, Mouth::Wavy, Extra::Sweat),
        Expression::Rage => f((228, 72, 56), Round, Some(1.4), Eyes::Dot, Mouth::Teeth, Extra::Vein),
        Expression::Suspicion => f((178, 188, 96), Round, Some(0.5), Eyes::Uneven, Mouth::Flat, Extra::Question),
        Expression::Hesitate => f((192, 176, 218), Round, Some(-0.5), Eyes::Apart, Mouth::Wavy, Extra::Arrows),
        Expression::Smug => f((250, 160, 70), Round, None, Eyes::ShutUp, Mouth::Smirk, Extra::Sparkle),
        Expression::Regret => f((178, 150, 162), Round, Some(-1.0), Eyes::ShutDown, Mouth::Frown, Extra::Back),
        Expression::Shame => f((246, 170, 182), Round, Some(-0.6), Eyes::Low, Mouth::Small, Extra::Blush),
        Expression::Hungry => f((226, 190, 140), Round, Some(-0.3), Eyes::Dot, Mouth::Open, Extra::Bowl),
        Expression::Pain => f((240, 235, 225), Round, None, Eyes::Squeeze, Mouth::Zig, Extra::Bolt),
        Expression::Plotting => f((152, 104, 192), Round, Some(0.8), Eyes::Slit, Mouth::Smile, Extra::Nodes),
        Expression::Awe => f((88, 98, 172), Round, Some(-1.0), Eyes::Up, Mouth::Small, Extra::Moon),
        Expression::Grief => f((100, 146, 226), Round, Some(-1.2), Eyes::ShutDown, Mouth::Down, Extra::Tears),
        Expression::Alert => f((250, 230, 90), Round, Some(-0.2), Eyes::Wide, Mouth::Flat, Extra::Bang),
        Expression::Stubborn => f((166, 116, 76), Square, Some(0.0), Eyes::Dot, Mouth::Flat, Extra::None),
        Expression::Snapped => f((66, 44, 50), Round, None, Eyes::Hollow, Mouth::Zig, Extra::Crack),
        Expression::Bored => f((172, 172, 178), Round, Some(0.0), Eyes::Half, Mouth::Flat, Extra::Zz),
        Expression::Startled => f((250, 250, 250), Burst, Some(-0.8), Eyes::Wide, Mouth::Open, Extra::None),
        Expression::Searching => f((92, 192, 182), Round, Some(0.0), Eyes::Side, Mouth::Small, Extra::Lens),
        Expression::Grudge => f((72, 112, 82), Round, Some(1.2), Eyes::Glint, Mouth::Down, Extra::Tally),
    }
}

/// The colour that stands for an expression (its dotted line and caption take it).
pub fn face_colour(e: Expression) -> Color {
    let (r, g, b) = face_spec(e).skin;
    // Dark skins would vanish as line colours against the night street.
    let c = rgb(r, g, b);
    if c.r + c.g + c.b < 1.2 {
        rgb(235, 90, 90)
    } else {
        c
    }
}

fn eye(kind: Eyes, x: f32, y: f32, er: f32, side: f32, skin: Color) {
    let white = rgb(252, 252, 252);
    let pupil = |dx: f32, dy: f32, k: f32| {
        draw_circle(x, y, er * 1.5, INK);
        draw_circle(x, y, er * 1.5 - 1.2, white);
        draw_circle(x + dx * er, y + dy * er, er * k, INK);
    };
    match kind {
        Eyes::Dot => draw_circle(x, y, er, INK),
        Eyes::Wide => pupil(0.0, 0.0, 0.55),
        Eyes::Coin => {
            draw_circle(x, y, er * 1.6, INK);
            draw_circle(x, y, er * 1.6 - 1.2, rgb(255, 225, 90));
            draw_rectangle(x - er * 0.45, y - er * 0.45, er * 0.9, er * 0.9, rgb(120, 80, 20));
        }
        Eyes::ShutDown => poly_line(&[(x - er * 1.4, y - er * 0.3), (x, y + er * 0.7), (x + er * 1.4, y - er * 0.3)], 2.2, INK),
        Eyes::ShutUp => poly_line(&[(x - er * 1.4, y + er * 0.5), (x, y - er * 0.7), (x + er * 1.4, y + er * 0.5)], 2.2, INK),
        Eyes::Slit => ln(x - er * 1.5, y - side * er * 0.4, x + er * 1.5, y + side * er * 0.4, 2.6, INK),
        Eyes::Side => pupil(0.75, 0.0, 0.7),
        Eyes::Apart => pupil(0.75 * side, 0.0, 0.7),
        Eyes::Up => pupil(0.0, -0.75, 0.7),
        Eyes::Low => pupil(0.0, 0.8, 0.7),
        Eyes::Half => {
            pupil(0.0, 0.35, 0.7);
            draw_rectangle(x - er * 1.7, y - er * 1.7, er * 3.4, er * 1.6, skin);
            ln(x - er * 1.6, y - er * 0.1, x + er * 1.6, y - er * 0.1, 2.0, INK);
        }
        Eyes::Squeeze => poly_line(&[(x - side * er * 1.3, y - er), (x + side * er * 0.9, y), (x - side * er * 1.3, y + er)], 2.2, INK),
        Eyes::Hollow => {
            draw_circle(x, y, er * 1.5, white);
            draw_circle_lines(x, y, er * 1.5, 1.2, rgb(220, 60, 60));
        }
        Eyes::Uneven => {
            if side < 0.0 {
                ln(x - er * 1.5, y, x + er * 1.5, y, 2.6, INK);
            } else {
                pupil(-0.75, 0.0, 0.7);
            }
        }
        Eyes::Glint => {
            ln(x - er * 1.6, y - side * er * 0.5, x + er * 1.6, y + side * er * 0.5, 3.4, INK);
            draw_circle(x, y, er * 0.5, rgb(255, 70, 60));
        }
    }
}

fn mouth(kind: Mouth, cx: f32, y: f32, r: f32) {
    let m = 0.36 * r;
    match kind {
        Mouth::Flat => ln(cx - m, y, cx + m, y, 2.2, INK),
        Mouth::Smile => poly_line(&[(cx - m, y - 0.06 * r), (cx - m * 0.4, y + 0.12 * r), (cx + m * 0.4, y + 0.12 * r), (cx + m, y - 0.06 * r)], 2.2, INK),
        Mouth::Frown => poly_line(&[(cx - m, y + 0.12 * r), (cx - m * 0.4, y - 0.04 * r), (cx + m * 0.4, y - 0.04 * r), (cx + m, y + 0.12 * r)], 2.2, INK),
        Mouth::Down => poly_line(&[(cx - m, y + 0.2 * r), (cx, y - 0.1 * r), (cx + m, y + 0.2 * r)], 2.6, INK),
        Mouth::Open => draw_ellipse(cx, y, 0.22 * r, 0.26 * r, 0.0, INK),
        Mouth::Zig => poly_line(&[(cx - m, y), (cx - m * 0.5, y - 0.1 * r), (cx, y + 0.1 * r), (cx + m * 0.5, y - 0.1 * r), (cx + m, y)], 2.2, INK),
        Mouth::Teeth => {
            draw_rectangle(cx - m - 1.5, y - 0.13 * r - 1.5, 2.0 * m + 3.0, 0.26 * r + 3.0, INK);
            draw_rectangle(cx - m, y - 0.13 * r, 2.0 * m, 0.26 * r, WHITE);
            for k in [-0.5, 0.0, 0.5] {
                ln(cx + k * m, y - 0.13 * r, cx + k * m, y + 0.13 * r, 1.2, INK);
            }
        }
        Mouth::Smirk => poly_line(&[(cx - m, y + 0.04 * r), (cx + 0.3 * m, y + 0.06 * r), (cx + m, y - 0.16 * r)], 2.2, INK),
        Mouth::Wavy => poly_line(
            &[(cx - m, y), (cx - m * 0.5, y - 0.07 * r), (cx, y + 0.07 * r), (cx + m * 0.5, y - 0.07 * r), (cx + m, y + 0.05 * r)],
            1.8,
            INK,
        ),
        Mouth::Small => draw_circle_lines(cx, y, 0.1 * r, 2.0, INK),
        Mouth::Tongue => {
            draw_ellipse(cx, y, 0.26 * r, 0.2 * r, 0.0, INK);
            draw_circle(cx + 0.04 * r, y + 0.14 * r, 0.14 * r, rgb(240, 110, 130));
        }
    }
}

fn extra(kind: Extra, cx: f32, cy: f32, r: f32) {
    let (ex, ey) = (cx + 0.78 * r, cy - 0.74 * r);
    match kind {
        Extra::None => {}
        Extra::Sparkle => {
            let c = rgb(255, 245, 150);
            for (dx, dy) in [(0.0, 0.34), (0.34, 0.0), (0.0, -0.34), (-0.34, 0.0)] {
                draw_triangle(vec2(ex + dx * r, ey + dy * r), vec2(ex + dy * r * 0.25, ey - dx * r * 0.25), vec2(ex - dy * r * 0.25, ey + dx * r * 0.25), c);
            }
        }
        Extra::Sweat => {
            for (dx, dy) in [(0.0, 0.1), (-1.56, 0.3)] {
                let (x, y) = (ex + dx * r, ey + dy * r);
                draw_circle(x, y + 0.1 * r, 0.14 * r, rgb(90, 170, 250));
                draw_triangle(vec2(x - 0.12 * r, y + 0.04 * r), vec2(x + 0.12 * r, y + 0.04 * r), vec2(x, y - 0.26 * r), rgb(90, 170, 250));
            }
        }
        Extra::Vein => {
            let c = rgb(120, 10, 10);
            for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                poly_line(&[(ex + sx * 0.3 * r, ey + sy * 0.08 * r), (ex + sx * 0.08 * r, ey + sy * 0.08 * r), (ex + sx * 0.08 * r, ey + sy * 0.3 * r)], 2.4, c);
            }
        }
        Extra::Question => {
            let c = rgb(60, 70, 20);
            poly_line(
                &[(ex - 0.16 * r, ey - 0.14 * r), (ex, ey - 0.3 * r), (ex + 0.18 * r, ey - 0.14 * r), (ex, ey + 0.06 * r), (ex, ey + 0.16 * r)],
                2.6,
                c,
            );
            draw_circle(ex, ey + 0.32 * r, 0.07 * r, c);
        }
        Extra::Arrows => {
            let (y, c) = (cy - 0.98 * r, rgb(90, 60, 140));
            ln(cx - 0.5 * r, y, cx + 0.5 * r, y, 2.4, c);
            arrow_head(cx - 0.72 * r, y, -1.0, 0.0, 0.26 * r, c);
            arrow_head(cx + 0.72 * r, y, 1.0, 0.0, 0.26 * r, c);
        }
        Extra::Back => {
            let c = rgb(70, 50, 60);
            draw_arc(ex - 0.1 * r, ey + 0.1 * r, 12, 0.24 * r, 160.0, 2.6, 250.0, c);
            arrow_head(ex - 0.42 * r, ey + 0.3 * r, -0.3, 1.0, 0.24 * r, c);
        }
        Extra::Blush => {
            let c = rgb(225, 80, 110);
            for side in [-1.0, 1.0] {
                for k in 0..3 {
                    let x = cx + side * (0.42 + 0.1 * k as f32) * r;
                    ln(x, cy + 0.2 * r, x - 0.08 * r, cy + 0.38 * r, 1.6, c);
                }
            }
        }
        Extra::Bowl => {
            // An empty bowl.
            let c = rgb(120, 80, 40);
            poly_line(&[(ex - 0.3 * r, ey - 0.06 * r), (ex - 0.18 * r, ey + 0.24 * r), (ex + 0.18 * r, ey + 0.24 * r), (ex + 0.3 * r, ey - 0.06 * r)], 2.4, c);
            ln(ex - 0.36 * r, ey - 0.06 * r, ex + 0.36 * r, ey - 0.06 * r, 2.4, c);
        }
        Extra::Bolt => poly_line(
            &[(ex + 0.1 * r, ey - 0.34 * r), (ex - 0.14 * r, ey + 0.02 * r), (ex + 0.1 * r, ey + 0.02 * r), (ex - 0.12 * r, ey + 0.4 * r)],
            2.8,
            rgb(230, 40, 40),
        ),
        Extra::Nodes => {
            let pts = [(ex - 0.3 * r, ey + 0.2 * r), (ex, ey - 0.24 * r), (ex + 0.3 * r, ey + 0.16 * r)];
            poly_line(&pts, 1.6, WHITE);
            for (x, y) in pts {
                draw_circle(x, y, 0.1 * r, rgb(250, 220, 255));
            }
        }
        Extra::Moon => draw_arc(ex, ey, 14, 0.2 * r, 60.0, 0.14 * r, 220.0, rgb(255, 240, 150)),
        Extra::Tears => {
            for side in [-1.0, 1.0] {
                let x = cx + side * 0.34 * r;
                ln(x, cy - 0.02 * r, x, cy + 0.6 * r, 3.0, rgb(200, 235, 255));
            }
        }
        Extra::Bang => {
            let c = rgb(220, 40, 30);
            ln(ex, ey - 0.4 * r, ex, ey + 0.08 * r, 3.4, c);
            draw_circle(ex, ey + 0.3 * r, 0.09 * r, c);
        }
        Extra::Crack => poly_line(
            &[(cx - 0.1 * r, cy - 0.95 * r), (cx + 0.12 * r, cy - 0.5 * r), (cx - 0.1 * r, cy - 0.2 * r), (cx + 0.06 * r, cy + 0.12 * r)],
            2.2,
            rgb(240, 60, 60),
        ),
        Extra::Zz => {
            for (k, sz) in [(0.0, 0.2), (0.3, 0.14)] {
                let (x, y) = (ex - 0.1 * r + k * r, ey + 0.1 * r - k * 1.2 * r);
                poly_line(&[(x - sz * r, y - sz * r), (x + sz * r, y - sz * r), (x - sz * r, y + sz * r), (x + sz * r, y + sz * r)], 1.8, rgb(70, 70, 90));
            }
        }
        Extra::Lens => {
            draw_circle_lines(ex - 0.06 * r, ey, 0.2 * r, 2.4, rgb(20, 70, 70));
            ln(ex + 0.08 * r, ey + 0.14 * r, ex + 0.3 * r, ey + 0.38 * r, 3.0, rgb(20, 70, 70));
        }
        Extra::Tally => {
            let c = rgb(240, 80, 70);
            for k in 0..4 {
                let x = ex - 0.3 * r + k as f32 * 0.16 * r;
                ln(x, ey - 0.26 * r, x, ey + 0.26 * r, 1.8, c);
            }
            ln(ex - 0.4 * r, ey + 0.2 * r, ex + 0.3 * r, ey - 0.2 * r, 1.8, c);
        }
    }
}

/// A face for one expression. Skin colour, head shape, eyes, mouth and a mark differ from face to face.
pub fn face_icon(e: Expression, cx: f32, cy: f32, s: f32) {
    let spec = face_spec(e);
    let r = s * 0.5 - 2.0;
    let skin = rgb(spec.skin.0, spec.skin.1, spec.skin.2);
    match spec.head {
        Head::Round => {
            draw_circle(cx, cy, r + 2.0, INK);
            draw_circle(cx, cy, r, skin);
        }
        Head::Square => {
            round_rect(cx - r - 2.0, cy - r - 1.0, 2.0 * r + 4.0, 2.0 * r + 3.0, 5.0, INK);
            round_rect(cx - r, cy - r + 1.0, 2.0 * r, 2.0 * r - 1.0, 3.0, skin);
        }
        Head::Burst => {
            for k in 0..10 {
                let a = k as f32 / 10.0 * TAU;
                let (c, s2) = (a.cos(), a.sin());
                draw_triangle(
                    vec2(cx + c * (r + 7.0), cy + s2 * (r + 7.0)),
                    vec2(cx + (a + 0.3).cos() * r, cy + (a + 0.3).sin() * r),
                    vec2(cx + (a - 0.3).cos() * r, cy + (a - 0.3).sin() * r),
                    rgb(255, 200, 60),
                );
            }
            draw_circle(cx, cy, r + 1.0, INK);
            draw_circle(cx, cy, r - 1.0, skin);
        }
    }
    let (ey, er) = (cy - 0.14 * r, 0.15 * r);
    for side in [-1.0f32, 1.0] {
        let ex = cx + side * 0.36 * r;
        eye(spec.eyes, ex, ey, er, side, skin);
        if let Some(tilt) = spec.brow {
            let by = ey - 0.36 * r;
            // The inner end is the one nearer the nose.
            ln(ex - side * 0.24 * r, by + tilt * 0.14 * r, ex + side * 0.24 * r, by - tilt * 0.14 * r, 2.4, INK);
        }
    }
    mouth(spec.mouth, cx, cy + 0.48 * r, r);
    extra(spec.extra, cx, cy, r);
}

/// The pictogram for a kind of speech.
pub fn speech_icon(kind: SpeechKind, cx: f32, cy: f32, s: f32) {
    let u = s / 2.0;
    match kind {
        SpeechKind::Bark => {
            // An open mouth and the noise leaving it.
            poly_line(&[(cx + 0.1 * u, cy - 0.6 * u), (cx - 0.7 * u, cy), (cx + 0.1 * u, cy + 0.6 * u)], 4.0, INK);
            for (dy, len) in [(-0.5, 0.34), (0.0, 0.5), (0.5, 0.34)] {
                ln(cx + 0.3 * u, cy + dy * u, cx + (0.3 + len) * u, cy + dy * 1.5 * u, 3.0, rgb(230, 120, 30));
            }
        }
        SpeechKind::Demand => {
            // An open hand, palm up, and something dropping into it.
            let skin = rgb(240, 196, 150);
            for k in 0..4 {
                let x = cx - 0.42 * u + k as f32 * 0.28 * u;
                bar(x, cy + 0.1 * u, x, cy - 0.34 * u - if k == 1 || k == 2 { 0.1 * u } else { 0.0 }, 0.18 * u, skin);
            }
            bar(cx + 0.62 * u, cy + 0.3 * u, cx + 0.86 * u, cy - 0.02 * u, 0.18 * u, skin);
            round_rect(cx - 0.62 * u - 1.5, cy + 0.1 * u - 1.5, 1.24 * u + 3.0, 0.66 * u + 3.0, 6.0, INK);
            round_rect(cx - 0.62 * u, cy + 0.1 * u, 1.24 * u, 0.66 * u, 5.0, skin);
            arrow_head(cx, cy - 0.44 * u, 0.0, 1.0, 0.3 * u, rgb(210, 50, 40));
            ln(cx, cy - 0.94 * u, cx, cy - 0.6 * u, 3.0, rgb(210, 50, 40));
        }
        SpeechKind::Offer => {
            // Two arrows passing each other.
            let (a, b) = (rgb(40, 120, 220), rgb(230, 130, 30));
            ln(cx - 0.7 * u, cy - 0.32 * u, cx + 0.4 * u, cy - 0.32 * u, 4.0, a);
            arrow_head(cx + 0.8 * u, cy - 0.32 * u, 1.0, 0.0, 0.42 * u, a);
            ln(cx + 0.7 * u, cy + 0.32 * u, cx - 0.4 * u, cy + 0.32 * u, 4.0, b);
            arrow_head(cx - 0.8 * u, cy + 0.32 * u, -1.0, 0.0, 0.42 * u, b);
        }
        SpeechKind::Accept => {
            poly_line(&[(cx - 0.66 * u, cy + 0.02 * u), (cx - 0.2 * u, cy + 0.5 * u), (cx + 0.7 * u, cy - 0.52 * u)], 6.0, rgb(30, 160, 80));
        }
        SpeechKind::Refuse => {
            let c = rgb(210, 45, 40);
            ln(cx - 0.56 * u, cy - 0.56 * u, cx + 0.56 * u, cy + 0.56 * u, 6.0, c);
            ln(cx - 0.56 * u, cy + 0.56 * u, cx + 0.56 * u, cy - 0.56 * u, 6.0, c);
        }
        SpeechKind::Threaten => {
            // A fist, knuckles forward.
            let c = rgb(200, 90, 70);
            round_rect(cx - 0.6 * u - 1.5, cy - 0.5 * u - 1.5, 1.1 * u + 3.0, 1.1 * u + 3.0, 6.0, INK);
            round_rect(cx - 0.6 * u, cy - 0.5 * u, 1.1 * u, 1.1 * u, 5.0, c);
            for k in 1..4 {
                let y = cy - 0.5 * u + k as f32 * 0.275 * u;
                ln(cx - 0.1 * u, y, cx + 0.5 * u, y, 1.6, INK);
            }
            bar(cx - 0.5 * u, cy + 0.34 * u, cx - 0.02 * u, cy + 0.34 * u, 0.2 * u, c);
            for dy in [-0.5, 0.0, 0.5] {
                ln(cx + 0.66 * u, cy + dy * u, cx + 0.94 * u, cy + dy * 1.3 * u, 2.4, rgb(210, 45, 40));
            }
        }
        SpeechKind::Yield => {
            // A white flag.
            ln(cx - 0.5 * u, cy - 0.84 * u, cx - 0.5 * u, cy + 0.86 * u, 4.0, rgb(110, 80, 50));
            let pts = [vec2(cx - 0.42 * u, cy - 0.8 * u), vec2(cx + 0.8 * u, cy - 0.62 * u), vec2(cx + 0.72 * u, cy + 0.02 * u), vec2(cx - 0.42 * u, cy - 0.08 * u)];
            draw_triangle(pts[0], pts[1], pts[2], WHITE);
            draw_triangle(pts[0], pts[2], pts[3], WHITE);
            for k in 0..4 {
                let (p, q) = (pts[k], pts[(k + 1) % 4]);
                ln(p.x, p.y, q.x, q.y, 2.0, rgb(120, 120, 130));
            }
        }
        SpeechKind::Taunt => {
            // A grin with the tongue out.
            draw_ellipse(cx, cy - 0.1 * u, 0.74 * u, 0.4 * u, 0.0, INK);
            draw_rectangle(cx - 0.56 * u, cy - 0.34 * u, 1.12 * u, 0.18 * u, WHITE);
            draw_ellipse(cx + 0.12 * u, cy + 0.34 * u, 0.26 * u, 0.44 * u, 0.0, INK);
            draw_ellipse(cx + 0.12 * u, cy + 0.32 * u, 0.19 * u, 0.36 * u, 0.0, rgb(240, 100, 125));
            ln(cx + 0.12 * u, cy + 0.1 * u, cx + 0.12 * u, cy + 0.5 * u, 1.4, rgb(180, 50, 80));
        }
        SpeechKind::Warn => {
            // A warning triangle.
            let (a, b, c) = (vec2(cx, cy - 0.82 * u), vec2(cx + 0.86 * u, cy + 0.7 * u), vec2(cx - 0.86 * u, cy + 0.7 * u));
            draw_triangle(a + vec2(0.0, -3.0), b + vec2(3.5, 2.0), c + vec2(-3.5, 2.0), INK);
            draw_triangle(a, b, c, rgb(250, 205, 40));
            ln(cx, cy - 0.36 * u, cx, cy + 0.2 * u, 4.0, INK);
            draw_circle(cx, cy + 0.46 * u, 0.1 * u, INK);
        }
        SpeechKind::CallHelp => {
            // A figure with both arms up.
            let c = rgb(40, 110, 200);
            draw_circle(cx, cy - 0.36 * u, 0.2 * u, c);
            ln(cx, cy - 0.16 * u, cx, cy + 0.44 * u, 4.0, c);
            ln(cx, cy + 0.02 * u, cx - 0.52 * u, cy - 0.62 * u, 3.6, c);
            ln(cx, cy + 0.02 * u, cx + 0.52 * u, cy - 0.62 * u, 3.6, c);
            ln(cx, cy + 0.44 * u, cx - 0.32 * u, cy + 0.9 * u, 3.6, c);
            ln(cx, cy + 0.44 * u, cx + 0.32 * u, cy + 0.9 * u, 3.6, c);
            for dx in [-0.84, 0.84] {
                ln(cx + dx * u, cy - 0.9 * u, cx + dx * 0.9 * u, cy - 0.5 * u, 2.4, rgb(230, 60, 40));
            }
        }
        SpeechKind::Tell => {
            // Words passed on: one bubble behind another.
            round_rect(cx - 0.1 * u, cy - 0.84 * u, 0.96 * u, 0.7 * u, 5.0, rgb(150, 150, 160));
            round_rect(cx - 0.86 * u - 1.5, cy - 0.4 * u - 1.5, 1.4 * u + 3.0, 0.96 * u + 3.0, 6.0, INK);
            round_rect(cx - 0.86 * u, cy - 0.4 * u, 1.4 * u, 0.96 * u, 5.0, rgb(250, 250, 245));
            draw_triangle(vec2(cx - 0.6 * u, cy + 0.5 * u), vec2(cx - 0.2 * u, cy + 0.5 * u), vec2(cx - 0.66 * u, cy + 0.92 * u), INK);
            for k in [-0.5, -0.16, 0.18] {
                draw_circle(cx + k * u, cy + 0.08 * u, 0.1 * u, INK);
            }
        }
        SpeechKind::Ask => {
            // A figure, and an arrow sending it somewhere.
            let c = rgb(60, 60, 70);
            draw_circle(cx - 0.56 * u, cy - 0.4 * u, 0.2 * u, c);
            ln(cx - 0.56 * u, cy - 0.2 * u, cx - 0.56 * u, cy + 0.4 * u, 4.0, c);
            ln(cx - 0.56 * u, cy + 0.4 * u, cx - 0.8 * u, cy + 0.86 * u, 3.4, c);
            ln(cx - 0.56 * u, cy + 0.4 * u, cx - 0.3 * u, cy + 0.86 * u, 3.4, c);
            ln(cx - 0.56 * u, cy, cx - 0.2 * u, cy - 0.1 * u, 3.4, c);
            let a = rgb(40, 120, 220);
            ln(cx - 0.1 * u, cy - 0.1 * u, cx + 0.5 * u, cy - 0.1 * u, 5.0, a);
            arrow_head(cx + 0.92 * u, cy - 0.1 * u, 1.0, 0.0, 0.5 * u, a);
        }
        SpeechKind::Pledge => {
            // Two linked rings.
            draw_circle_lines(cx - 0.3 * u, cy, 0.46 * u, 5.5, INK);
            draw_circle_lines(cx + 0.3 * u, cy, 0.46 * u, 5.5, INK);
            draw_circle_lines(cx - 0.3 * u, cy, 0.46 * u, 3.0, rgb(240, 190, 60));
            draw_circle_lines(cx + 0.3 * u, cy, 0.46 * u, 3.0, rgb(200, 205, 215));
        }
    }
}

/// A shield, flashed when someone takes a blow meant for another.
pub fn shield_icon(cx: f32, cy: f32, s: f32, a: f32) {
    let u = s / 2.0;
    let (edge, fill) = (alpha(INK, a), alpha(rgb(90, 170, 250), a));
    for (k, c) in [(1.0, edge), (0.84, fill)] {
        let (w, h) = (0.74 * u * k, 0.9 * u * k);
        draw_rectangle(cx - w, cy - h, 2.0 * w, h, c);
        draw_triangle(vec2(cx - w, cy), vec2(cx + w, cy), vec2(cx, cy + h), c);
    }
    ln(cx, cy - 0.6 * u, cx, cy + 0.5 * u, 2.4, alpha(WHITE, a));
    ln(cx - 0.44 * u, cy - 0.2 * u, cx + 0.44 * u, cy - 0.2 * u, 2.4, alpha(WHITE, a));
}
