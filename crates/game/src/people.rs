//! Bodies and what can be read off them: pose, face, name, what they hold, what they say and to whom.
//! Poses the art lacks (guard, bend, eat, give, run, rest, stagger) are made here by tilting, squashing and adding marks.

use crate::assets::{Assets, Frame, Slot};
use crate::fxs::Effects;
use crate::icons::{face_colour, face_icon, good_icon, item_icon, speech_icon};
use crate::text::Txt;
use crate::view::*;
use contract::{
    body_spec, expression_glyph, strike_spec, AgentId, BodyType, Focus, ItemKind, Lang, Posture, SpeechKind, Tick, Vec2 as Wv, PLAYER,
};
use macroquad::prelude::*;
use std::collections::BTreeMap;
use truth::{AgentView, Anim, Snapshot, SpeechView, TieKind};

/// Screen pixels per world unit of height off the ground.
const Z_PX: f32 = 1.3;

/// What the frontend remembers about a body between snapshots: enough to glide and to tell one punch from the next.
struct Memo {
    prev: Wv,
    cur: Wv,
    anim: Anim,
    /// Ticks spent in the current pose.
    since: u32,
    strikes: u32,
    heavy: bool,
    /// Walk cycles covered so far, from the ground actually covered, so feet do not slide.
    stride: f32,
}

/// Where a body is drawn this frame.
pub struct Placed {
    pub x: f32,
    pub y: f32,
    /// Screen y of the top of the head.
    pub head: f32,
    /// Drawn in normal play (seen by the player's own eyes).
    pub shown: bool,
}

pub type Layout = BTreeMap<AgentId, Placed>;

pub struct People {
    memo: BTreeMap<AgentId, Memo>,
    last_tick: Tick,
}

fn pick(frames: &[Frame], lo: usize, hi: usize, t: f32) -> Option<&Frame> {
    if frames.is_empty() {
        return None;
    }
    let lo = lo.min(frames.len() - 1);
    let hi = hi.clamp(lo + 1, frames.len());
    Some(&frames[(lo + ((hi - lo) as f32 * t.clamp(0.0, 0.999)) as usize).min(hi - 1)])
}

/// Frame ranges (wind-up, blow, recovery) within a body's light attack.
fn light_ranges(b: BodyType, alt: bool) -> [(usize, usize); 3] {
    match (b, alt) {
        (BodyType::Light, false) => [(0, 1), (1, 2), (0, 1)],
        (BodyType::Light, true) => [(2, 3), (3, 4), (2, 3)],
        (BodyType::Medium, _) => [(0, 2), (2, 3), (3, 4)],
        (BodyType::Heavy, _) => [(0, 1), (1, 3), (3, 4)],
    }
}

fn heavy_ranges(b: BodyType) -> [(usize, usize); 3] {
    match b {
        BodyType::Light => [(0, 2), (2, 3), (3, 4)],
        BodyType::Medium => [(0, 3), (3, 6), (6, 9)],
        BodyType::Heavy => [(0, 5), (5, 10), (10, 15)],
    }
}

/// Street units covered by one full walk cycle (two steps).
fn stride_len(b: BodyType) -> f32 {
    match b {
        BodyType::Light => 92.0,
        BodyType::Medium => 100.0,
        BodyType::Heavy => 112.0,
    }
}

fn kind_colour(k: SpeechKind) -> Color {
    match k {
        SpeechKind::Demand | SpeechKind::Threaten | SpeechKind::Refuse => rgb(214, 54, 46),
        SpeechKind::Offer | SpeechKind::Accept | SpeechKind::Pledge => rgb(34, 150, 84),
        SpeechKind::Warn | SpeechKind::CallHelp => rgb(226, 160, 20),
        SpeechKind::Tell | SpeechKind::Ask => rgb(46, 110, 210),
        SpeechKind::Taunt => rgb(226, 110, 30),
        SpeechKind::Yield | SpeechKind::Bark => rgb(96, 98, 110),
    }
}

pub fn tie_colour(k: TieKind) -> Color {
    match k {
        TieKind::Backs => rgb(110, 190, 255),
        TieKind::GivesTo => rgb(244, 200, 80),
        TieKind::Fears => rgb(190, 130, 240),
        TieKind::Resents => rgb(240, 90, 80),
    }
}

impl People {
    pub fn new() -> People {
        People { memo: BTreeMap::new(), last_tick: 0 }
    }

    /// Once per new snapshot: note where everybody is and what pose just began.
    pub fn absorb(&mut self, snap: &Snapshot, fx: &mut Effects) {
        if snap.tick == self.last_tick && !self.memo.is_empty() {
            return;
        }
        for a in &snap.agents {
            let m = self.memo.entry(a.id).or_insert(Memo { prev: a.pos, cur: a.pos, anim: a.anim, since: 100, strikes: 0, heavy: false, stride: 0.0 });
            m.prev = m.cur;
            m.cur = a.pos;
            if m.prev.dist(m.cur) > 40.0 {
                m.prev = m.cur;
            }
            m.stride = (m.stride + m.prev.dist(m.cur) / stride_len(a.body)).fract();
            if a.anim == m.anim {
                m.since += 1;
            } else {
                match a.anim {
                    Anim::Windup => {
                        m.strikes += 1;
                        m.heavy = false;
                    }
                    Anim::WindupHeavy => {
                        m.strikes += 1;
                        m.heavy = true;
                    }
                    Anim::StrikeLight => m.heavy = false,
                    Anim::StrikeHeavy => m.heavy = true,
                    _ => {}
                }
                m.anim = a.anim;
                m.since = 0;
            }
            if a.anim == Anim::Run && !a.unseen && snap.tick % 3 == 0 {
                fx.puff(Wv::new(a.pos.x - a.facing.signum() * 12.0, a.pos.y));
            }
        }
        self.memo.retain(|id, _| snap.agents.iter().any(|a| a.id == *id));
        self.last_tick = snap.tick;
    }

    /// Where a body is between the last two snapshots, `blend` (0..1) of the way to the newer one.
    pub fn glide(&self, id: AgentId, blend: f32) -> Option<Wv> {
        self.memo.get(&id).map(|m| m.prev.add(m.cur.sub(m.prev).scale(blend.clamp(0.0, 1.0))))
    }

    /// Where everybody is drawn this frame.
    pub fn layout(&self, snap: &Snapshot, cam: &Cam, assets: &Assets, blend: f32) -> Layout {
        let mut out = Layout::new();
        for a in &snap.agents {
            let pos = self.glide(a.id, blend).unwrap_or(a.pos);
            let (x, y) = cam.at(pos);
            let stand = assets.body(a.body).stand;
            let tall = match a.anim {
                Anim::Down | Anim::Dead => 40.0,
                Anim::Rest | Anim::Bend => stand * 0.72,
                Anim::Guard => stand * 0.92,
                _ => stand,
            };
            out.insert(a.id, Placed { x, y, head: y - tall - a.z * Z_PX, shown: !a.unseen });
        }
        out
    }

    /// Shadows, the player's ring and the target ring: everything that lies flat under the bodies.
    pub fn draw_ground(&self, snap: &Snapshot, layout: &Layout, assets: &Assets, show_unseen: bool) {
        for a in &snap.agents {
            let Some(p) = layout.get(&a.id) else { continue };
            if !p.shown && !show_unseen {
                continue;
            }
            let w = assets.body(a.body).stand * if matches!(a.anim, Anim::Down | Anim::Dead) { 0.5 } else { 0.3 };
            draw_ellipse(p.x, p.y, w, w * 0.26, 0.0, alpha(BLACK, 0.32));
            if a.is_player {
                draw_ellipse_lines(p.x, p.y, 34.0, 11.0, 0.0, 3.0, rgb(90, 225, 255));
                draw_ellipse_lines(p.x, p.y, 39.0, 13.5, 0.0, 1.2, alpha(rgb(90, 225, 255), 0.5));
            }
            if snap.hud.target == Some(a.id) && !a.is_player {
                let c = rgb(255, 120, 60);
                let spin = snap.tick as f32 * 0.08;
                for k in 0..8 {
                    let (a0, a1) = (spin + k as f32 * 0.785, spin + k as f32 * 0.785 + 0.5);
                    draw_line(p.x + a0.cos() * 42.0, p.y + a0.sin() * 14.0, p.x + a1.cos() * 42.0, p.y + a1.sin() * 14.0, 3.5, c);
                }
                draw_triangle(vec2(p.x - 7.0, p.head - 20.0), vec2(p.x + 7.0, p.head - 20.0), vec2(p.x, p.head - 8.0), c);
            }
        }
    }

    /// One body. `ghost` draws it faintly: someone the player cannot see (debug layers), or the player's own
    /// body a second time, over whoever stands in front of it.
    pub fn draw_body(&self, a: &AgentView, p: &Placed, assets: &Assets, snap: &Snapshot, ghost: bool) {
        let body = assets.body(a.body);
        let memo = self.memo.get(&a.id);
        let since = memo.map_or(100, |m| m.since);
        let alt = memo.map_or(0, |m| m.strikes) % 2 == 1;
        let heavy_last = memo.map_or(false, |m| m.heavy);
        let stride = memo.map_or(0.0, |m| m.stride);
        let t = a.anim_t;
        let face = if a.facing < 0.0 { -1.0 } else { 1.0 };
        let tick = snap.tick as f32;
        let fr = |slot: Slot| body.frames(a.palette, slot);
        let all = usize::MAX;
        let lr = light_ranges(a.body, alt);
        let hr = heavy_ranges(a.body);
        // Loops and the three parts of a swing are timed here, from ticks, ground covered and the rules of
        // striking, so that they play the same whatever progress the snapshot reports for them.
        let breath = |ticks_per_frame: f32, n: usize| ((tick + a.id.0 as f32 * 7.0) / (ticks_per_frame * n.max(1) as f32)).fract();
        let spec = strike_spec(heavy_last, a.held);
        let part = |ticks: Tick| (since as f32 + 0.5) / ticks.max(1) as f32;

        let (mut lean, mut sx, mut sy, mut drop, mut shift) = (0.0f32, 1.0f32, 1.0f32, 0.0f32, 0.0f32);
        let frame = match a.anim {
            Anim::Idle => pick(fr(Slot::Idle), 0, all, breath(5.0, fr(Slot::Idle).len())),
            Anim::AtEase | Anim::Eat => pick(fr(Slot::Ease), 0, 1, 0.0),
            Anim::Talk => {
                drop = (tick * 0.7).sin() * 1.5;
                pick(fr(Slot::Ease), 0, 1, 0.0)
            }
            Anim::Give => {
                lean = 0.12;
                pick(fr(Slot::Ease), 0, 1, 0.0)
            }
            Anim::Rest => {
                if !fr(Slot::Rest).is_empty() {
                    pick(fr(Slot::Rest), 0, all, breath(12.0, fr(Slot::Rest).len()))
                } else if !fr(Slot::Crouch).is_empty() {
                    pick(fr(Slot::Crouch), 0, 1, 0.0)
                } else {
                    sy = 0.8;
                    pick(fr(Slot::Ease), 0, 1, 0.0)
                }
            }
            Anim::Walk => pick(fr(Slot::Walk), 0, all, stride),
            Anim::Run => {
                lean = 0.2;
                pick(fr(Slot::Walk), 0, all, stride)
            }
            Anim::Windup => pick(fr(Slot::Light), lr[0].0, lr[0].1, part(spec.windup)),
            Anim::StrikeLight => pick(fr(Slot::Light), lr[1].0, lr[1].1, part(spec.active)),
            Anim::WindupHeavy => pick(fr(Slot::Heavy), hr[0].0, hr[0].1, part(spec.windup)),
            Anim::StrikeHeavy => pick(fr(Slot::Heavy), hr[1].0, hr[1].1, part(spec.active)),
            Anim::Recover if heavy_last => pick(fr(Slot::Heavy), hr[2].0, hr[2].1, part(spec.recover)),
            Anim::Recover => pick(fr(Slot::Light), lr[2].0, lr[2].1, part(spec.recover)),
            Anim::Jump if !fr(Slot::Jump).is_empty() => pick(fr(Slot::Jump), 0, all, t),
            Anim::Jump => pick(fr(Slot::Idle), 0, all, t),
            Anim::AirStrike if !fr(Slot::Air).is_empty() => pick(fr(Slot::Air), 0, all, t),
            Anim::AirStrike => pick(fr(Slot::Light), lr[1].0, lr[1].1, t),
            Anim::Guard => {
                sy = 0.9;
                sx = 1.06;
                pick(fr(Slot::Idle), 0, 1, 0.0)
            }
            Anim::Hurt => {
                lean = -0.1;
                pick(fr(Slot::Hurt), 0, all, t)
            }
            Anim::Bend => {
                if fr(Slot::Crouch).is_empty() {
                    lean = 0.61;
                    sy = 0.9;
                    drop = 8.0;
                    pick(fr(Slot::Idle), 0, 1, 0.0)
                } else {
                    lean = 0.26;
                    pick(fr(Slot::Crouch), 0, 1, 0.0)
                }
            }
            // The fall plays out over the first ten ticks on the ground; after that the body lies (or kneels).
            Anim::Down => pick(fr(Slot::Ko), 0, all, since as f32 / 10.0),
            Anim::Dead => {
                if a.body == BodyType::Heavy {
                    lean = -1.45;
                    drop = -14.0;
                }
                pick(fr(Slot::Ko), all, all, 0.0)
            }
        };
        let Some(frame) = frame else { return };
        if !matches!(a.anim, Anim::Down | Anim::Dead | Anim::Hurt) {
            match a.posture {
                Posture::Hurt => {
                    lean += 0.13;
                    sy *= 0.97;
                }
                Posture::Staggering => {
                    lean += 0.16 * (tick * 0.45).sin();
                    shift = 4.0 * (tick * 0.3).sin();
                }
                _ => {}
            }
        }

        let dead = a.anim == Anim::Dead;
        let flash = if a.since_hit < 4 { 1.0 - a.since_hit as f32 / 4.0 } else { 0.0 };
        let fade = if ghost { 0.45 } else { 1.0 };
        let (mix_c, grey, tint): (Color, f32, Color) = if a.unrecognised {
            // A figure in the dusk: its build and what it is doing show, its colours and face do not.
            (Color::new(0.11, 0.13, 0.22, 0.84), 1.0, WHITE)
        } else if flash > 0.0 {
            (Color::new(1.0, 1.0, 1.0, 0.9 * flash), 0.0, WHITE)
        } else if dead {
            (Color::new(0.0, 0.0, 0.0, 0.0), 1.0, Color::new(0.66, 0.66, 0.7, 1.0))
        } else if a.anim == Anim::Guard {
            (Color::new(0.5, 0.9, 1.0, 0.22), 0.0, WHITE)
        } else {
            (Color::new(0.0, 0.0, 0.0, 0.0), 0.0, WHITE)
        };
        let s = body.scale;
        let (w, h) = (frame.w * s * sx, frame.h * s * sy);
        let (ax, ay) = (frame.ax * s * sx, frame.ay * s * sy);
        let (fx, fy) = (p.x + shift, p.y + drop - a.z * Z_PX);
        let x0 = if face > 0.0 { fx - ax } else { fx - (w - ax) };
        let stand = body.stand;

        if a.anim == Anim::Rest && !fr(Slot::Rest).is_empty() && !a.unrecognised {
            // Something to sit on.
            round_rect(fx - 30.0, fy - stand * 0.36, 60.0, stand * 0.36, 4.0, alpha(rgb(60, 44, 34), fade));
            draw_rectangle_lines(fx - 26.0, fy - stand * 0.36 + 4.0, 52.0, stand * 0.36 - 8.0, 2.0, alpha(rgb(110, 84, 60), fade));
        }
        match &assets.body_mat {
            Some(mat) => {
                mat.set_uniform("Mix", (mix_c.r, mix_c.g, mix_c.b, mix_c.a));
                mat.set_uniform("Grey", grey);
                gl_use_material(mat);
            }
            None => {}
        }
        let plain_tint = if assets.body_mat.is_some() {
            tint
        } else if a.unrecognised {
            rgb(44, 48, 70)
        } else if dead {
            rgb(120, 120, 128)
        } else {
            tint
        };
        draw_texture_ex(
            &frame.tex,
            x0,
            fy - ay,
            alpha(plain_tint, fade),
            DrawTextureParams { dest_size: Some(vec2(w, h)), flip_x: face < 0.0, rotation: lean * face, pivot: Some(vec2(fx, fy)), ..Default::default() },
        );
        if assets.body_mat.is_some() {
            gl_use_default_material();
        }
        if a.unrecognised {
            return;
        }

        // Marks that stand in for poses the art does not have.
        let chest = fy - stand * 0.6;
        match a.anim {
            Anim::Guard => {
                let c = rgb(170, 235, 255);
                let rot = if face > 0.0 { -70.0 } else { 110.0 };
                draw_arc(fx + face * 8.0, chest - 8.0, 16, 36.0, rot, 6.0, 140.0, c);
                draw_arc(fx + face * 8.0, chest - 8.0, 16, 44.0, rot + 20.0, 2.0, 100.0, alpha(c, 0.6));
            }
            Anim::Eat => {
                let kind = a.held.filter(|k| k.is_edible() || *k == ItemKind::Medkit).unwrap_or(ItemKind::Food);
                let up = (t * 3.0 * std::f32::consts::PI).sin().abs();
                item_icon(kind, fx + face * 14.0, fy - stand * (0.56 + 0.3 * up), 28.0);
            }
            Anim::Give => {
                let reach = 18.0 + 30.0 * (since as f32 / 10.0).min(1.0);
                match a.held {
                    Some(kind) => item_icon(kind, fx + face * reach, chest, 28.0),
                    None => item_icon(ItemKind::Cash, fx + face * reach, chest, 28.0),
                }
                draw_line(fx + face * 6.0, chest + 4.0, fx + face * (reach - 10.0), chest + 2.0, 5.0, alpha(rgb(240, 200, 160), 0.9));
            }
            Anim::Talk => {
                let (mx, my) = (fx + face * 16.0, fy - stand * 0.86);
                let open = ((tick * 0.5).sin() * 0.5 + 0.5) * 6.0;
                for dy in [-7.0, 0.0, 7.0] {
                    draw_line(mx, my + dy * 0.4, mx + face * (8.0 + open), my + dy, 2.0, alpha(WHITE, 0.9));
                }
            }
            Anim::Rest => {
                for (k, sz) in [(0.0f32, 5.0f32), (1.0, 7.0)] {
                    let (zx, zy) = (fx + 14.0 + k * 12.0, p.head - 8.0 - k * 14.0 - (tick * 0.1).sin() * 2.0);
                    for (a0, a1) in [((-sz, -sz), (sz, -sz)), ((sz, -sz), (-sz, sz)), ((-sz, sz), (sz, sz))] {
                        draw_line(zx + a0.0, zy + a0.1, zx + a1.0, zy + a1.1, 2.0, alpha(rgb(220, 225, 255), 0.9));
                    }
                }
            }
            Anim::StrikeLight | Anim::StrikeHeavy => {
                if let Some(wpn) = a.held.filter(|k| k.is_weapon()) {
                    // The true reach of the weapon, as a swept arc.
                    let heavy = a.anim == Anim::StrikeHeavy;
                    let reach = (body_spec(a.body).reach + strike_spec(heavy, Some(wpn)).reach_bonus) * PX;
                    let c = if wpn == ItemKind::Pipe { rgb(170, 200, 235) } else { rgb(245, 170, 80) };
                    let rot = if face > 0.0 { -48.0 } else { 150.0 };
                    draw_arc(fx, chest, 20, reach, rot, 6.0, 78.0, alpha(c, 0.85));
                    draw_arc(fx, chest, 20, reach - 9.0, rot + 10.0, 2.0, 58.0, alpha(WHITE, 0.6));
                }
            }
            _ => {}
        }
        if a.posture == Posture::Staggering && !matches!(a.anim, Anim::Down | Anim::Dead) {
            for k in 0..3 {
                let ang = tick * 0.3 + k as f32 * 2.09;
                draw_circle(fx + ang.cos() * 20.0, p.head - 4.0 + ang.sin() * 5.0, 3.0, rgb(255, 230, 90));
            }
        }
        let low = matches!(a.anim, Anim::Down | Anim::Dead);
        if let (Some(kind), false) = (a.held, matches!(a.anim, Anim::Eat | Anim::Give)) {
            let (hx, hy) = if low { (fx + face * 34.0, fy - 14.0) } else { (fx + face * 22.0, fy - stand * 0.42) };
            item_icon(kind, hx, hy, 28.0);
        }
        if !a.keys.is_empty() && !dead {
            let (kx, ky) = if low { (fx - face * 34.0, fy - 14.0) } else { (fx - face * 20.0, fy - stand * 0.4) };
            item_icon(ItemKind::Key, kx, ky, 28.0);
        }
    }

    /// Faces, the lines to what they are about, names and speech: drawn over everything on the street.
    /// `hud` lists the panels already on screen; faces and bubbles keep clear of them where they can.
    pub fn draw_overhead(&self, snap: &Snapshot, layout: &Layout, cam: &Cam, txt: &Txt, hud: &[Rect]) {
        let focus_point = |f: Focus| -> Option<(f32, f32, bool)> {
            match f {
                Focus::Agent(id) => layout.get(&id).map(|q| (q.x, q.head + 34.0, q.shown)),
                Focus::Fixture(id) => snap.fixtures.iter().find(|x| x.id == id).map(|x| (cam.sx(x.pos.x), cam.sy(x.pos.y) - 46.0, true)),
                Focus::Spot(v) => Some((cam.sx(v.x), cam.sy(v.y) - 8.0, true)),
            }
        };
        // A line toward someone the player cannot see stops short: it shows where the eyes went, not who is there.
        let line_to = |from: (f32, f32), to: (f32, f32, bool), dash: f32, gap: f32, thick: f32, c: Color| {
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            let k = if to.2 { 1.0 } else { (70.0 / len).min(1.0) };
            let (ex, ey) = (from.0 + dx * k, from.1 + dy * k);
            dotted(from.0, from.1, ex, ey, dash, gap, thick, c);
            if to.2 {
                draw_circle_lines(ex, ey, 5.0, 2.0, c);
            }
        };
        let mut taken: Vec<Rect> = Vec::new();
        for a in &snap.agents {
            let Some(p) = layout.get(&a.id) else { continue };
            if !p.shown || p.x < -80.0 || p.x > SCREEN_W + 80.0 {
                continue;
            }
            let dead = a.posture == Posture::Dead;
            if !a.unrecognised && !dead {
                let c = if a.is_player { rgb(120, 230, 255) } else { WHITE };
                txt.centered_edged(&a.name, p.x, p.y + 17.0, 15, c);
            }
            let mut top = p.head - 6.0;
            if a.unrecognised && !dead {
                // Somebody is there; who, the player's eyes cannot tell from here.
                txt.centered_edged("?", p.x, p.head - 6.0, 22, rgb(170, 180, 215));
                top -= 22.0;
            }
            if let (Some(e), false, false) = (a.face.expr, a.unrecognised, dead) {
                let c = face_colour(e);
                let glyph = expression_glyph(e, txt.lang);
                let size = if txt.lang == Lang::Zh { 22 } else { 15 };
                let mood = a.face.mood.filter(|m| *m != e).map(|m| expression_glyph(m, txt.lang));
                let gw = txt.width(glyph, size);
                let mw = mood.map_or(0.0, |m| txt.width(m, 15) + 8.0);
                let w = 34.0 + gw + mw + 12.0;
                let bx = p.x - w * 0.5;
                // Under a panel the face plate slides down over the head rather than hide.
                let by = hud.iter().filter(|r| r.overlaps(&Rect::new(bx, p.head - 42.0, w, 32.0))).map(|r| r.y + r.h + 4.0).fold(p.head - 42.0, f32::max);
                if let Some(about) = a.face.about.and_then(focus_point) {
                    line_to((p.x, by + 30.0), about, 6.0, 5.0, 2.2, alpha(c, 0.95));
                }
                if let Some(gaze) = a.face.gaze.filter(|g| Some(*g) != a.face.about).and_then(focus_point) {
                    line_to((p.x + a.facing.signum() * 8.0, p.head + 14.0), gaze, 2.0, 6.0, 1.6, alpha(WHITE, 0.55));
                }
                panel(bx, by, w, 32.0, alpha(rgb(18, 18, 26), 0.82), c);
                face_icon(e, bx + 17.0, by + 16.0, 30.0);
                txt.draw(glyph, bx + 36.0, by + if size == 22 { 24.0 } else { 21.0 }, size, c);
                if let Some(m) = mood {
                    txt.draw(m, bx + 36.0 + gw + 8.0, by + 21.0, 15, alpha(rgb(200, 200, 210), 0.8));
                }
                top = by - 4.0;
            }
            if a.is_player {
                // The player's own body is always findable, even in a crowd.
                let c = rgb(90, 225, 255);
                let bob = (snap.tick as f32 * 0.2).sin() * 2.0;
                draw_triangle(vec2(p.x - 11.0, top - 19.0 + bob), vec2(p.x + 11.0, top - 19.0 + bob), vec2(p.x, top - 1.0 + bob), rgb(8, 30, 40));
                draw_triangle(vec2(p.x - 7.5, top - 17.0 + bob), vec2(p.x + 7.5, top - 17.0 + bob), vec2(p.x, top - 5.0 + bob), c);
                top -= 22.0;
            }
            if let Some(s) = &a.speech {
                self.bubble(s, a.is_player, (p.x, top), layout, txt, &mut taken, hud, true);
            }
        }
        // Voices of people the player cannot see: the words, roughly where they came from, and no body.
        for a in snap.agents.iter().filter(|a| a.unseen) {
            if let (Some(s), Some(p)) = (&a.speech, layout.get(&a.id)) {
                if p.x > 0.0 && p.x < SCREEN_W {
                    self.bubble(s, false, (p.x, p.y - 120.0), layout, txt, &mut taken, hud, false);
                }
            }
        }
    }

    /// A pictogram bubble: what kind of thing is being said, the goods it concerns, the words under it,
    /// and a line to whoever it is said to.
    #[allow(clippy::too_many_arguments)]
    fn bubble(&self, s: &SpeechView, mine: bool, anchor: (f32, f32), layout: &Layout, txt: &Txt, taken: &mut Vec<Rect>, hud: &[Rect], tail: bool) {
        let colour = kind_colour(s.kind);
        let lines = s.text.as_deref().map(|t| txt.wrap(t, 15, 210.0)).unwrap_or_default();
        let lines = &lines[..lines.len().min(2)];
        let text_w = lines.iter().map(|l| txt.width(l, 15)).fold(0.0, f32::max);
        let icons = 1 + s.good.is_some() as usize + s.want.is_some() as usize;
        let row_w = icons as f32 * 34.0 + if s.want.is_some() { 16.0 } else { 0.0 };
        let w = row_w.max(text_w) + 18.0;
        let h = 40.0 + lines.len() as f32 * 18.0 + if lines.is_empty() { 0.0 } else { 4.0 };
        // Overhead if there is room; under a panel it goes beside the head, on the side toward mid-screen.
        let overhead = Rect::new((anchor.0 - w * 0.5).clamp(6.0, SCREEN_W - w - 6.0), anchor.1 - h - 12.0, w, h);
        let (mut spot, side) = if overhead.y >= 6.0 && !hud.iter().any(|r| r.overlaps(&overhead)) {
            (overhead, 0.0)
        } else {
            let side = if anchor.0 > SCREEN_W * 0.5 { -1.0 } else { 1.0 };
            let bx = if side > 0.0 { anchor.0 + 46.0 } else { anchor.0 - 46.0 - w };
            let by = hud.iter().filter(|r| r.x < bx + w && r.x + r.w > bx).map(|r| r.y + r.h + 8.0).fold(anchor.1 - 6.0, f32::max);
            (Rect::new(bx, by, w, h), side)
        };
        // Bubbles never cover each other: a later one moves on, up when overhead and down when beside.
        let mut guard = 0;
        while let Some(hit) = taken.iter().find(|r| r.overlaps(&spot)) {
            spot.y = if side == 0.0 { hit.y - h - 6.0 } else { hit.y + hit.h + 6.0 };
            guard += 1;
            if guard > 8 {
                break;
            }
        }
        spot.x = spot.x.clamp(6.0, SCREEN_W - w - 6.0);
        spot.y = spot.y.clamp(6.0, SCREEN_H - h - 6.0);
        taken.push(spot);
        let (x, y) = (spot.x, spot.y);

        if let Some(q) = s.to.and_then(|id| layout.get(&id)).filter(|q| q.shown) {
            let to_me = s.to == Some(PLAYER);
            let from = (if q.x < x { x } else if q.x > x + w { x + w } else { anchor.0 }, y + h * 0.5);
            let (tx, ty) = (q.x, q.head + 26.0);
            draw_line(from.0, from.1, tx, ty, if to_me { 3.5 } else { 2.0 }, alpha(colour, if to_me { 0.95 } else { 0.7 }));
            arrow_head(tx, ty, tx - from.0, ty - from.1, if to_me { 14.0 } else { 10.0 }, colour);
        }
        let edge = if s.loud { 4.5 } else { 2.0 };
        if s.loud {
            // Shouted: a spiked rim.
            let n = (w / 16.0) as usize;
            for k in 0..=n {
                let sx = x + k as f32 * w / n.max(1) as f32;
                draw_triangle(vec2(sx - 7.0, y), vec2(sx + 7.0, y), vec2(sx, y - 9.0), colour);
                draw_triangle(vec2(sx - 7.0, y + h), vec2(sx + 7.0, y + h), vec2(sx, y + h + 9.0), colour);
            }
        }
        if tail && side == 0.0 {
            draw_triangle(vec2(anchor.0 - 9.0, y + h - 1.0), vec2(anchor.0 + 9.0, y + h - 1.0), vec2(anchor.0, y + h + 12.0), colour);
        } else if tail {
            let ex = if side > 0.0 { x + 1.0 } else { x + w - 1.0 };
            draw_triangle(vec2(ex, y + 12.0), vec2(ex, y + 30.0), vec2(ex - side * 22.0, y + 26.0), colour);
        }
        round_rect(x - edge, y - edge, w + 2.0 * edge, h + 2.0 * edge, 9.0 + edge, colour);
        round_rect(x, y, w, h, 9.0, if mine { rgb(226, 246, 255) } else if tail { rgb(250, 250, 244) } else { rgb(214, 214, 220) });
        let mut ix = x + (w - row_w) * 0.5 + 17.0;
        let iy = y + 20.0;
        speech_icon(s.kind, ix, iy, 30.0);
        if let Some(g) = s.good {
            ix += 34.0;
            good_icon(txt, g, ix, iy, 28.0);
        }
        if let Some(g) = s.want {
            // What is wanted in return.
            draw_line(ix + 18.0, iy, ix + 30.0, iy, 3.0, rgb(60, 60, 70));
            arrow_head(ix + 34.0, iy, 1.0, 0.0, 8.0, rgb(60, 60, 70));
            ix += 50.0;
            good_icon(txt, g, ix, iy, 28.0);
        }
        for (i, l) in lines.iter().enumerate() {
            txt.centered(l, x + w * 0.5, y + 54.0 + i as f32 * 18.0, 15, rgb(24, 24, 30));
        }
    }

    /// Ties the player has seen with their own eyes: thin dotted lines on the ground. With `all`, every tie.
    pub fn draw_ties(&self, snap: &Snapshot, layout: &Layout, txt: &Txt, all: bool) {
        for t in &snap.ties {
            if !(all || t.witnessed) {
                continue;
            }
            let (Some(a), Some(b)) = (layout.get(&t.from), layout.get(&t.to)) else { continue };
            if !all && !(a.shown && b.shown) {
                continue;
            }
            let c = tie_colour(t.kind);
            if all {
                let (y0, y1) = (a.y - 60.0, b.y - 60.0);
                draw_line(a.x, y0, b.x, y1, 1.0 + 4.0 * t.strength.clamp(0.0, 1.0), alpha(c, if t.witnessed { 0.95 } else { 0.6 }));
                arrow_head(b.x, y1, b.x - a.x, y1 - y0, 12.0, c);
                let label = match t.kind {
                    TieKind::Backs => txt.p("挡过", "backs"),
                    TieKind::GivesTo => txt.p("给过", "gives"),
                    TieKind::Fears => txt.p("怕", "fears"),
                    TieKind::Resents => txt.p("恨", "resents"),
                };
                txt.edged(&format!("{label} {:.1}", t.strength), (a.x + b.x) * 0.5 - 20.0, (y0 + y1) * 0.5 - 4.0, 15, c);
            } else {
                dotted(a.x, a.y + 3.0, b.x, b.y + 3.0, 3.0, 5.0, 1.6, alpha(c, 0.85));
                arrow_head(b.x, b.y + 3.0, b.x - a.x, b.y - a.y, 8.0, alpha(c, 0.85));
            }
        }
        if all {
            for a in &snap.agents {
                if let (Some(k), Some(p)) = (a.crew, layout.get(&a.id)) {
                    let hues = [rgb(240, 90, 90), rgb(90, 200, 120), rgb(100, 150, 250), rgb(240, 200, 80), rgb(200, 120, 240), rgb(120, 220, 230)];
                    draw_rectangle(p.x - 7.0, p.y + 22.0, 14.0, 8.0, hues[k as usize % hues.len()]);
                }
            }
        }
    }

    /// Debug: what each mind believes about where the player is, against where the player really is.
    pub fn draw_beliefs(&self, snap: &Snapshot, layout: &Layout, cam: &Cam, txt: &Txt) {
        let me = layout.get(&PLAYER).map(|p| (p.x, p.y));
        for a in snap.agents.iter().filter(|a| !a.is_player) {
            let Some(p) = layout.get(&a.id) else { continue };
            let hp = a.health.clamp(0.0, 1.0);
            draw_rectangle(p.x - 21.0, p.y + 32.0, 42.0, 6.0, rgb(20, 20, 26));
            draw_rectangle(p.x - 20.0, p.y + 33.0, 40.0 * hp, 4.0, mix(rgb(230, 60, 50), rgb(90, 220, 110), hp));
            if a.unseen || a.unrecognised {
                // Normal play shows no name for these; the layer does.
                let tag = if a.unseen { txt.p("看不见", "unseen") } else { txt.p("认不出", "unrecognised") };
                txt.centered_edged(&format!("{} · {tag}", a.name), p.x, p.y + 52.0, 15, rgb(255, 200, 120));
            }
            if let Some(b) = a.believes_player_at {
                let (bx, by) = cam.at(b);
                let c = rgb(255, 120, 220);
                dotted(p.x, p.y - 40.0, bx, by - 40.0, 2.0, 5.0, 1.2, alpha(c, 0.55));
                draw_circle_lines(bx, by - 40.0, 7.0, 1.6, c);
                if let Some((mx, my)) = me {
                    draw_line(bx, by - 40.0, mx, my - 40.0, 1.2, alpha(rgb(255, 60, 60), 0.5));
                }
            }
            for (i, line) in a.debug.iter().take(3).enumerate() {
                txt.edged(&txt.clip(line, 15, 190.0), p.x + 24.0, p.y - 96.0 + i as f32 * 16.0, 15, rgb(190, 255, 200));
            }
        }
    }
}
