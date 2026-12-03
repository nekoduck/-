//! The street itself: sky, building fronts, pavement, and the things that stand or lie on it.

use crate::assets::Assets;
use crate::icons::{good_icon, item_icon};
use crate::text::Txt;
use crate::view::*;
use contract::{fixture_name, FixtureKind, Good, ItemKind, Posture, WORLD_W};
use macroquad::prelude::*;
use truth::{FixtureView, ItemView, Snapshot};

/// Drawn height of a building front on screen.
const FRONT_H: f32 = 356.0;
const LAMP_EVERY: f32 = 700.0;
/// How dark the side behind the player's back is drawn.
const BACK_VEIL: f32 = 0.34;

enum Piece {
    Front(usize),
    Brick,
}

/// The far side of the street, laid out once: fronts with stretches of brick wall between them.
pub struct Street {
    /// (start in street pixels, width in pixels, what).
    segs: Vec<(f32, f32, Piece)>,
}

fn tex_full(t: &Texture2D, x: f32, y: f32, w: f32, h: f32, tint: Color) {
    draw_texture_ex(t, x, y, tint, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
}

/// How much daylight there is, 0 (deep night) to 1, with a short dusk and dawn.
pub fn daylight(snap: &Snapshot) -> f32 {
    let p = snap.phase;
    let dusk = ((contract::NIGHT_FROM - p) / 0.05).clamp(0.0, 1.0);
    let dawn = ((p - 0.0) / 0.04).clamp(0.0, 1.0);
    if snap.night {
        0.0
    } else {
        dusk.min(0.35 + 0.65 * dawn)
    }
}

impl Street {
    pub fn new(assets: &Assets) -> Street {
        let mut segs = Vec::new();
        let mut x = -260.0;
        let mut i = 0;
        let end = WORLD_W * PX + 260.0;
        while x < end {
            let brick_w = if i % 2 == 0 { 300.0 } else { 190.0 };
            segs.push((x, brick_w, Piece::Brick));
            x += brick_w;
            let k = i % assets.stage.fronts.len();
            let t = &assets.stage.fronts[k];
            let w = t.width() * FRONT_H / t.height();
            segs.push((x, w, Piece::Front(k)));
            x += w;
            i += 1;
        }
        Street { segs }
    }

    /// Everything behind the people: sky, skyline, fronts, doorways, pavement and road.
    pub fn backdrop(&self, assets: &Assets, cam: &Cam, snap: &Snapshot) {
        let day = daylight(snap);
        let sky = mix(rgb(38, 44, 92), WHITE, day);
        let glow = mix(sky, rgb(255, 190, 150), (1.0 - (day - 0.5).abs() * 2.0).clamp(0.0, 1.0) * 0.5);
        tex_full(&assets.stage.sky, 0.0, 0.0, SCREEN_W, 300.0, glow);
        draw_rectangle(0.0, 300.0, SCREEN_W, WALL_BASE - 300.0, mix(rgb(30, 30, 60), rgb(232, 200, 232), day));

        let far = mix(rgb(40, 44, 90), rgb(225, 225, 245), day);
        let (cw, ch) = (assets.stage.city.width() * 0.44, assets.stage.city.height() * 0.44);
        let scroll = (cam.x * PX * 0.18).rem_euclid(cw + 60.0);
        let mut x = -scroll - 40.0;
        while x < SCREEN_W {
            tex_full(&assets.stage.city, x, WALL_BASE - ch - 10.0, cw, ch, far);
            x += cw + 60.0;
        }

        let wall = mix(rgb(70, 74, 120), WHITE, day);
        let ox = -cam.x * PX + cam.shake.0;
        let top = WALL_BASE - FRONT_H + cam.shake.1;
        for (start, w, piece) in &self.segs {
            let x = start + ox;
            if x > SCREEN_W || x + w < 0.0 {
                continue;
            }
            match piece {
                Piece::Front(k) => tex_full(&assets.stage.fronts[*k], x, top, *w, FRONT_H, wall),
                Piece::Brick => {
                    let tile = FRONT_H / 2.0;
                    let brick = Color::new(wall.r * 0.62, wall.g * 0.36, wall.b * 0.32, 1.0);
                    let mut bx = 0.0;
                    while bx < *w {
                        let bw = tile.min(w - bx);
                        for row in 0..2 {
                            draw_texture_ex(
                                &assets.stage.brick,
                                x + bx,
                                top + row as f32 * tile,
                                brick,
                                DrawTextureParams {
                                    dest_size: Some(vec2(bw, tile)),
                                    source: Some(Rect::new(0.0, 0.0, assets.stage.brick.width() * bw / tile, assets.stage.brick.height())),
                                    ..Default::default()
                                },
                            );
                        }
                        bx += tile;
                    }
                    draw_rectangle(x, top, *w, 10.0, alpha(BLACK, 0.5));
                }
            }
        }

        // Pavement, kerb and road.
        let kerb = GROUND_TOP + 30.0 + cam.shake.1;
        let wb = WALL_BASE + cam.shake.1;
        draw_rectangle(0.0, wb, SCREEN_W, kerb - wb, mix(rgb(52, 54, 78), rgb(158, 158, 168), day));
        draw_rectangle(0.0, kerb, SCREEN_W, 5.0, mix(rgb(30, 30, 46), rgb(96, 96, 106), day));
        draw_rectangle(0.0, kerb + 5.0, SCREEN_W, SCREEN_H - kerb, mix(rgb(26, 27, 40), rgb(74, 76, 86), day));
        let joint = alpha(BLACK, 0.18);
        let mut jx = (-(cam.x * PX)).rem_euclid(90.0) + cam.shake.0 - 90.0;
        while jx < SCREEN_W {
            draw_line(jx, wb, jx - 8.0, kerb, 1.5, joint);
            jx += 90.0;
        }
        let dash_y = cam.sy(150.0);
        let mut dx = (-(cam.x * PX)).rem_euclid(160.0) + cam.shake.0 - 160.0;
        while dx < SCREEN_W {
            draw_rectangle(dx, dash_y, 70.0, 5.0, alpha(rgb(230, 220, 170), 0.22 + 0.25 * day));
            dx += 160.0;
        }
        draw_rectangle(0.0, GROUND_BOT + 14.0, SCREEN_W, SCREEN_H - GROUND_BOT, alpha(BLACK, 0.35));

        // Doorways: dark openings in the wall. A shadow inside is the only sign that someone is there.
        for f in snap.fixtures.iter().filter(|f| f.kind == FixtureKind::Doorway) {
            let x = cam.sx(f.pos.x);
            let (w, h) = (74.0, 150.0);
            round_rect(x - w * 0.5 - 6.0, wb - h - 6.0, w + 12.0, h + 8.0, 10.0, mix(rgb(40, 36, 50), rgb(92, 84, 80), day));
            round_rect(x - w * 0.5, wb - h, w, h + 2.0, 8.0, rgb(8, 8, 14));
            draw_rectangle(x - w * 0.5 - 8.0, wb, w + 16.0, 5.0, mix(rgb(40, 40, 56), rgb(120, 118, 122), day));
            if f.tell {
                let shade = rgb(34, 30, 46);
                draw_circle(x + 4.0, wb - 110.0, 14.0, shade);
                round_rect(x - 15.0, wb - 96.0, 38.0, 96.0, 10.0, shade);
                let (a, b) = (vec2(x - 20.0, wb + 3.0), vec2(x + 30.0, wb + 3.0));
                draw_triangle(a, b, vec2(x + 96.0, wb + 34.0), alpha(BLACK, 0.4));
                draw_triangle(a, vec2(x + 96.0, wb + 34.0), vec2(x + 38.0, wb + 38.0), alpha(BLACK, 0.4));
            }
        }

        // Lamp posts along the wall, lit when it gets dark, and the pool of light under each.
        let k = 0.6;
        let (lamp_w, lamp_h) = (assets.stage.lamp.width() * k, assets.stage.lamp.height() * k);
        let lit = (1.0 - day / 0.6).clamp(0.0, 1.0);
        let mut lx = (cam.x / LAMP_EVERY).floor() * LAMP_EVERY + LAMP_EVERY * 0.5 - LAMP_EVERY;
        while lx < cam.x + VIEW_UNITS + LAMP_EVERY {
            let x = cam.sx(lx);
            // The post's foot is at (123, 592) on its canvas.
            let (left, top) = (x - 123.0 * k, wb + 8.0 - 592.0 * k);
            tex_full(&assets.stage.lamp, left, top, lamp_w, lamp_h, wall);
            if lit > 0.0 {
                tex_full(&assets.stage.lamp_glow, left, top, lamp_w, lamp_h, alpha(WHITE, lit));
                draw_ellipse(x, cam.sy(36.0), 130.0, 36.0, 0.0, alpha(rgb(255, 220, 140), 0.16 * lit));
            }
            lx += LAMP_EVERY;
        }

        // The two ends: a blank wall to the west, the barred gate line to the east.
        let west = cam.sx(0.0);
        if west > 0.0 {
            // A brick wall right across the street, and the shade it throws on the ground.
            let tone = mix(rgb(40, 30, 40), rgb(128, 70, 60), day);
            let tile = 128.0;
            let mut ty = cam.shake.1 - 8.0;
            while ty < SCREEN_H {
                let mut tx = west - tile;
                while tx > -tile {
                    tex_full(&assets.stage.brick, tx, ty, tile, tile, tone);
                    tx -= tile;
                }
                ty += tile;
            }
            draw_rectangle(west - 9.0, 0.0, 9.0, SCREEN_H, alpha(BLACK, 0.6));
            for k in 0..6 {
                draw_rectangle(west + k as f32 * 9.0, wb, 9.0, SCREEN_H - wb, alpha(BLACK, 0.32 * (1.0 - k as f32 / 6.0)));
            }
        }
        if let Some(gate) = snap.fixtures.iter().find(|f| f.kind == FixtureKind::Gate) {
            let gx = cam.sx(gate.pos.x);
            if gx < SCREEN_W + 40.0 {
                draw_rectangle(gx + 22.0, 0.0, SCREEN_W - gx, SCREEN_H, mix(rgb(16, 14, 22), rgb(44, 36, 40), day));
                let mut by = wb - 150.0;
                while by < GROUND_BOT + 20.0 {
                    draw_line(gx + 4.0, by, gx + 22.0, by + 10.0, 5.0, rgb(40, 40, 48));
                    by += 22.0;
                }
                draw_rectangle(gx + 2.0, wb - 160.0, 6.0, GROUND_BOT + 30.0 - wb + 160.0, rgb(30, 30, 36));
                draw_rectangle(gx + 20.0, wb - 160.0, 6.0, GROUND_BOT + 30.0 - wb + 160.0, rgb(30, 30, 36));
            }
        }
    }

    /// Rain, the dark of night, and the dark beyond what the player's own eyes reach.
    pub fn weather(&self, cam: &Cam, snap: &Snapshot, player_x: Option<f32>) {
        let day = daylight(snap);
        if day < 1.0 {
            draw_rectangle(0.0, 0.0, SCREEN_W, SCREEN_H, alpha(rgb(8, 12, 44), 0.34 * (1.0 - day)));
        }
        if snap.raining {
            draw_rectangle(0.0, 0.0, SCREEN_W, SCREEN_H, alpha(rgb(40, 60, 80), 0.16));
            let t = snap.tick as f32;
            for k in 0..150u32 {
                let h = contract::hash01(7, k, 0, 0);
                let x = (h * (SCREEN_W + 200.0) + t * 7.0 + k as f32 * 13.0).rem_euclid(SCREEN_W + 200.0) - 100.0;
                let y = (contract::hash01(9, k, 1, 0) * SCREEN_H + t * (26.0 + (k % 5) as f32 * 3.0)).rem_euclid(SCREEN_H);
                draw_line(x, y, x - 6.0, y + 18.0, 1.2, alpha(rgb(200, 220, 255), 0.36));
            }
        }
        // The player's body sees the side it faces and only a step behind its back: the rest is veiled,
        // so that people appearing from there are no surprise to the person at the keyboard.
        let me = snap.agents.iter().find(|a| a.is_player).filter(|a| a.posture != Posture::Dead && snap.hud.game_over.is_none());
        if let (Some(a), Some(px)) = (me, player_x) {
            let back = if a.facing < 0.0 { 1.0 } else { -1.0 };
            let edge = cam.sx(px + back * contract::REAR_SENSE);
            let (strip, fade) = (8.0, 56.0);
            let mut d = 0.0;
            while (back > 0.0 && edge + d < SCREEN_W) || (back < 0.0 && edge - d > 0.0) {
                let x = if back > 0.0 { edge + d } else { edge - d - strip };
                draw_rectangle(x, 0.0, strip, SCREEN_H, alpha(rgb(6, 8, 22), BACK_VEIL * ((d + strip) / fade).min(1.0)));
                d += strip;
            }
        }
        // Beyond sight the street goes dark; in clear daylight sight reaches past the screen and nothing is drawn.
        if let (Some(px), true) = (player_x, snap.night || snap.raining) {
            let strip = 16.0;
            let mut x = 0.0;
            while x < SCREEN_W {
                let wx = cam.x + (x + strip * 0.5) / PX;
                let beyond = ((wx - px).abs() - snap.player_sight) / 70.0;
                if beyond > 0.0 {
                    draw_rectangle(x, 0.0, strip, SCREEN_H, alpha(rgb(4, 5, 14), 0.74 * beyond.min(1.0)));
                }
                x += strip;
            }
        }
    }
}

fn shadow(x: f32, y: f32, w: f32) {
    draw_ellipse(x, y, w, w * 0.26, 0.0, alpha(BLACK, 0.3));
}

/// A thing lying on the ground.
pub fn draw_item(it: &ItemView, cam: &Cam, txt: &Txt) {
    let (x, y) = cam.at(it.pos);
    shadow(x, y, 14.0);
    match it.kind {
        ItemKind::Cash => good_icon(txt, Good::Cash(it.cash), x, y - 13.0, 28.0),
        kind => item_icon(kind, x, y - 13.0, 30.0),
    }
}

/// A fixture that stands on the street (doorways are part of the wall and drawn with the backdrop).
pub fn draw_fixture(f: &FixtureView, cam: &Cam, assets: &Assets, txt: &Txt, near_player: bool) {
    let (x, y) = cam.at(f.pos);
    let label_y;
    match f.kind {
        FixtureKind::Doorway => return,
        FixtureKind::Vending => {
            let t = &assets.stage.vending[f.id.0 as usize % assets.stage.vending.len()];
            let (w, h) = (t.width() * 0.84, t.height() * 0.84);
            shadow(x, y, w * 0.6);
            let tint = if f.broken { rgb(110, 110, 120) } else { WHITE };
            draw_texture_ex(
                t,
                x - w * 0.5,
                y - h,
                tint,
                DrawTextureParams { dest_size: Some(vec2(w, h)), rotation: if f.broken { 0.09 } else { 0.0 }, pivot: Some(vec2(x, y)), ..Default::default() },
            );
            if f.broken {
                // Smashed front: a star of cracks.
                for (dx, dy) in [(-22.0, -30.0), (20.0, -34.0), (-12.0, 26.0), (26.0, 14.0), (0.0, -44.0)] {
                    draw_line(x + 2.0, y - h * 0.58, x + 2.0 + dx, y - h * 0.58 + dy, 2.0, rgb(20, 20, 26));
                }
            } else {
                for k in 0..f.stock.min(6) {
                    draw_rectangle(x - w * 0.5 + 6.0 + k as f32 * 11.0, y - h - 9.0, 9.0, 7.0, rgb(250, 248, 235));
                    draw_rectangle_lines(x - w * 0.5 + 6.0 + k as f32 * 11.0, y - h - 9.0, 9.0, 7.0, 1.5, rgb(214, 62, 48));
                }
            }
            if let Some(p) = f.price {
                good_icon(txt, Good::Cash(p), x + w * 0.5 + 12.0, y - h * 0.5, 28.0);
            }
            label_y = y + 16.0;
        }
        FixtureKind::Dumpster => {
            shadow(x, y, 54.0);
            round_rect(x - 50.0, y - 50.0, 100.0, 50.0, 5.0, rgb(20, 40, 30));
            round_rect(x - 47.0, y - 47.0, 94.0, 44.0, 4.0, rgb(52, 110, 76));
            for k in 0..4 {
                draw_line(x - 34.0 + k as f32 * 23.0, y - 44.0, x - 34.0 + k as f32 * 23.0, y - 6.0, 2.0, rgb(36, 84, 56));
            }
            let lid = if f.stock > 0 { -0.5f32 } else { 0.0 };
            let (lx, ly) = (x - 52.0, y - 52.0);
            draw_line(lx, ly, lx + 104.0 * lid.cos(), ly + 104.0 * lid.sin(), 7.0, rgb(24, 52, 36));
            draw_circle(x - 34.0, y - 2.0, 6.0, rgb(20, 20, 24));
            draw_circle(x + 34.0, y - 2.0, 6.0, rgb(20, 20, 24));
            if f.stock > 0 {
                item_icon(ItemKind::Scraps, x + 8.0, y - 62.0, 28.0);
            }
            label_y = y + 16.0;
        }
        FixtureKind::ClinicBox => {
            shadow(x, y, 20.0);
            draw_rectangle(x - 3.0, y - 70.0, 6.0, 70.0, rgb(80, 84, 96));
            round_rect(x - 25.0, y - 116.0, 50.0, 50.0, 6.0, rgb(30, 34, 44));
            round_rect(x - 22.0, y - 113.0, 44.0, 44.0, 5.0, rgb(240, 242, 240));
            let c = if f.stock > 0 { rgb(40, 180, 96) } else { rgb(150, 160, 152) };
            draw_rectangle(x - 5.0, y - 106.0, 10.0, 30.0, c);
            draw_rectangle(x - 15.0, y - 96.0, 30.0, 10.0, c);
            label_y = y + 16.0;
        }
        FixtureKind::Stash => {
            shadow(x, y, 26.0);
            let edge = if f.player_has_key { rgb(240, 196, 70) } else { rgb(24, 26, 34) };
            round_rect(x - 25.0, y - 34.0, 50.0, 34.0, 4.0, edge);
            round_rect(x - 22.0, y - 31.0, 44.0, 28.0, 3.0, rgb(104, 112, 130));
            if f.tell {
                // Standing open.
                draw_line(x - 24.0, y - 34.0, x + 14.0, y - 60.0, 6.0, rgb(80, 88, 104));
                draw_rectangle(x - 20.0, y - 30.0, 40.0, 8.0, rgb(16, 16, 22));
            } else {
                draw_circle(x, y - 19.0, 4.0, rgb(20, 20, 26));
                draw_rectangle(x - 1.5, y - 18.0, 3.0, 8.0, rgb(20, 20, 26));
            }
            if f.player_has_key {
                item_icon(ItemKind::Key, x, y - 60.0, 28.0);
            }
            label_y = y + 16.0;
        }
        FixtureKind::Gate => {
            let t = &assets.stage.gate;
            let h = 380.0;
            let w = t.width() * h / t.height();
            draw_texture_ex(t, x - w * 0.55, y - h + 8.0, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
            if let Some(p) = f.price {
                panel(x - 78.0, y - 96.0, 66.0, 38.0, rgb(24, 22, 30), rgb(240, 196, 70));
                item_icon(ItemKind::Cash, x - 60.0, y - 77.0, 28.0);
                txt.draw(&format!("{p}"), x - 40.0, y - 70.0, 22, rgb(250, 230, 150));
            }
            label_y = y + 24.0;
        }
    }
    if near_player {
        txt.centered_edged(fixture_name(f.kind, txt.lang), x, label_y, 15, rgb(225, 225, 235));
    }
}
