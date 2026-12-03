//! Where things land on the screen: the fixed 1280x720 canvas, the street camera, and a few drawing helpers.

use contract::{Vec2 as Wv, WORLD_D, WORLD_W};
use macroquad::camera::Camera;
use macroquad::prelude::*;

pub const SCREEN_W: f32 = 1280.0;
pub const SCREEN_H: f32 = 720.0;
/// Screen pixels per world unit along the street.
pub const PX: f32 = 1.6;
/// Screen rows of the far and near edge of the walkable ground (world y = 0 and y = 200).
pub const GROUND_TOP: f32 = 444.0;
pub const GROUND_BOT: f32 = 698.0;
/// Where building fronts meet the pavement.
pub const WALL_BASE: f32 = 426.0;
/// World units visible across the screen.
pub const VIEW_UNITS: f32 = SCREEN_W / PX;

pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a.clamp(0.0, 1.0))
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

/// A dashed line; `dash` and `gap` in pixels.
pub fn dotted(x1: f32, y1: f32, x2: f32, y2: f32, dash: f32, gap: f32, thick: f32, c: Color) {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let mut d = 0.0;
    while d < len {
        let e = (d + dash).min(len);
        draw_line(x1 + ux * d, y1 + uy * d, x1 + ux * e, y1 + uy * e, thick, c);
        d += dash + gap;
    }
}

/// A small arrow head at (x, y) pointing along (dx, dy).
pub fn arrow_head(x: f32, y: f32, dx: f32, dy: f32, size: f32, c: Color) {
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (ux, uy) = (dx / len, dy / len);
    let (bx, by) = (x - ux * size, y - uy * size);
    draw_triangle(vec2(x, y), vec2(bx - uy * size * 0.5, by + ux * size * 0.5), vec2(bx + uy * size * 0.5, by - ux * size * 0.5), c);
}

/// A rectangle with rounded corners, filled. No part is painted twice, so translucent colours stay even.
pub fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    draw_rectangle(x + r, y, w - 2.0 * r, h, c);
    draw_rectangle(x, y + r, r, h - 2.0 * r, c);
    draw_rectangle(x + w - r, y + r, r, h - 2.0 * r, c);
    let quarter = std::f32::consts::FRAC_PI_2;
    for (cx, cy, from) in [(x + w - r, y + h - r, 0.0), (x + r, y + h - r, 1.0), (x + r, y + r, 2.0), (x + w - r, y + r, 3.0)] {
        for k in 0..4 {
            let (a0, a1) = ((from + k as f32 / 4.0) * quarter, (from + (k + 1) as f32 / 4.0) * quarter);
            draw_triangle(vec2(cx, cy), vec2(cx + a0.cos() * r, cy + a0.sin() * r), vec2(cx + a1.cos() * r, cy + a1.sin() * r), c);
        }
    }
}

/// A panel: rounded dark plate with a thin edge.
pub fn panel(x: f32, y: f32, w: f32, h: f32, fill: Color, edge: Color) {
    round_rect(x - 1.5, y - 1.5, w + 3.0, h + 3.0, 7.5, edge);
    round_rect(x, y, w, h, 6.0, fill);
}

/// The street camera: follows the player along x, and carries the screen shake.
pub struct Cam {
    /// World x at the left edge of the screen.
    pub x: f32,
    pub shake: (f32, f32),
}

impl Cam {
    pub fn new() -> Cam {
        Cam { x: 0.0, shake: (0.0, 0.0) }
    }

    /// Where the camera wants to be: centred on the player, and a little past both ends of the street
    /// so that the wall and the gate show.
    fn wanted(player_x: f32) -> f32 {
        (player_x - VIEW_UNITS * 0.5).clamp(-70.0, WORLD_W + 70.0 - VIEW_UNITS)
    }

    pub fn snap_to(&mut self, player_x: f32) {
        self.x = Cam::wanted(player_x);
    }

    /// Ease toward the player over `dt` seconds.
    pub fn follow(&mut self, player_x: f32, dt: f32) {
        let k = 1.0 - (-dt * 9.0).exp();
        self.x += (Cam::wanted(player_x) - self.x) * k;
    }

    pub fn sx(&self, wx: f32) -> f32 {
        (wx - self.x) * PX + self.shake.0
    }

    pub fn sy(&self, wy: f32) -> f32 {
        GROUND_TOP + wy / WORLD_D * (GROUND_BOT - GROUND_TOP) + self.shake.1
    }

    pub fn at(&self, p: Wv) -> (f32, f32) {
        (self.sx(p.x), self.sy(p.y))
    }
}

/// Maps the fixed canvas onto whatever size the window really has, letterboxed.
pub struct Fit;

impl Camera for Fit {
    fn matrix(&self) -> Mat4 {
        Mat4::orthographic_rh_gl(0.0, SCREEN_W, SCREEN_H, 0.0, -1.0, 1.0)
    }
    fn depth_enabled(&self) -> bool {
        false
    }
    fn render_pass(&self) -> Option<RenderPass> {
        None
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        let (w, h) = (screen_width() * screen_dpi_scale(), screen_height() * screen_dpi_scale());
        let k = (w / SCREEN_W).min(h / SCREEN_H);
        let (vw, vh) = (SCREEN_W * k, SCREEN_H * k);
        Some((((w - vw) * 0.5) as i32, ((h - vh) * 0.5) as i32, vw as i32, vh as i32))
    }
}
