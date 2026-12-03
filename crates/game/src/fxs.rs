//! Effects: what the frontend adds to recent events so that they can be read at a glance.
//! Sparks, dust, coins, things flying from hand to hand, and marks that fade. Driven by ticks, never by the clock.

use crate::icons::{good_icon, item_icon, shield_icon};
use crate::text::Txt;
use crate::view::{alpha, arrow_head, rgb, Cam, SCREEN_W};
use contract::{AgentId, Good, ItemKind, NoiseKind, Rng, Tick, Vec2 as Wv};
use macroquad::prelude::*;
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use truth::{Fx, Snapshot, TieKind};

#[derive(Copy, Clone, PartialEq)]
enum Bit {
    Spark,
    Dust,
    Coin,
    Crumb,
    Shard,
}

/// A particle in street coordinates: `x` along, `y` deep, `h` screen pixels above the ground.
struct Particle {
    kind: Bit,
    x: f32,
    y: f32,
    h: f32,
    vx: f32,
    vh: f32,
    age: u32,
    life: u32,
    colour: Color,
}

enum End {
    Agent(AgentId),
    Ground(Wv),
}

/// A thing on its way from one place or person to another.
struct Flyer {
    what: Good,
    from: Wv,
    from_h: f32,
    to: End,
    age: u32,
    life: u32,
}

#[derive(Copy, Clone, PartialEq)]
enum MarkKind {
    Whiff,
    Feint,
    Blocked,
    Behind,
    Bending,
    Finished,
    Sprung,
    Noise(NoiseKind),
    Shield,
}

struct Mark {
    kind: MarkKind,
    pos: Wv,
    /// Follows this person while it lasts.
    on: Option<AgentId>,
    age: u32,
    life: u32,
}

pub struct Effects {
    rng: Rng,
    last_tick: Tick,
    particles: Vec<Particle>,
    flyers: Vec<Flyer>,
    marks: Vec<Mark>,
    /// Screen shake, in pixels; dies away by itself.
    pub shake: f32,
    /// Strength of each witnessed "stepped in for" tie when last seen, to notice it growing.
    backs: BTreeMap<(u32, u32), f32>,
    primed: bool,
}

impl Effects {
    pub fn new() -> Effects {
        Effects {
            rng: Rng::new(0xEC40),
            last_tick: 0,
            particles: Vec::new(),
            flyers: Vec::new(),
            marks: Vec::new(),
            shake: 0.0,
            backs: BTreeMap::new(),
            primed: false,
        }
    }

    fn burst(&mut self, kind: Bit, at: Wv, h: f32, n: usize, speed: f32, life: u32, colour: Color) {
        for _ in 0..n {
            let a = self.rng.range(0.0, TAU);
            let s = self.rng.range(0.4, 1.0) * speed;
            self.particles.push(Particle {
                kind,
                x: at.x + self.rng.range(-4.0, 4.0),
                y: at.y + self.rng.range(-3.0, 3.0),
                h,
                vx: a.cos() * s,
                vh: a.sin().abs() * s * 1.6 + self.rng.range(0.0, 1.5),
                age: 0,
                life: life + self.rng.below(8) as u32,
                colour,
            });
        }
    }

    fn mark(&mut self, kind: MarkKind, pos: Wv, on: Option<AgentId>, life: u32) {
        self.marks.push(Mark { kind, pos, on, age: 0, life });
    }

    /// Dust at someone's heels (running).
    pub fn puff(&mut self, at: Wv) {
        self.burst(Bit::Dust, at, 2.0, 1, 0.8, 10, rgb(200, 190, 170));
    }

    /// Take in a new snapshot: start an effect for every event not seen before, and advance the old ones a tick.
    pub fn absorb(&mut self, snap: &Snapshot) {
        self.advance();
        for f in snap.fx.iter().filter(|f| f.tick > self.last_tick) {
            match f.fx {
                Fx::Hit { on, heavy, blocked, from_behind, caught_bending } => {
                    let colour = if blocked { rgb(160, 210, 255) } else { rgb(255, 235, 140) };
                    self.burst(Bit::Spark, f.pos, 70.0, if heavy { 16 } else { 7 }, if heavy { 5.0 } else { 3.2 }, 8, colour);
                    if heavy {
                        self.shake = self.shake.max(if blocked { 4.0 } else { 9.0 });
                    }
                    if blocked {
                        self.mark(MarkKind::Blocked, f.pos, Some(on), 12);
                    }
                    if from_behind {
                        self.mark(MarkKind::Behind, f.pos, Some(on), 24);
                    }
                    if caught_bending {
                        self.mark(MarkKind::Bending, f.pos, Some(on), 24);
                    }
                }
                Fx::Whiff => self.mark(MarkKind::Whiff, f.pos, None, 10),
                Fx::Feint { by } => self.mark(MarkKind::Feint, f.pos, Some(by), 20),
                Fx::Downed { .. } => {
                    self.burst(Bit::Dust, f.pos, 4.0, 10, 2.6, 16, rgb(205, 195, 175));
                    self.shake = self.shake.max(3.0);
                }
                Fx::Finished { .. } => {
                    self.burst(Bit::Spark, f.pos, 20.0, 12, 3.0, 12, rgb(200, 30, 30));
                    self.mark(MarkKind::Finished, f.pos, None, 36);
                    self.shake = self.shake.max(5.0);
                }
                Fx::Gave { to, what, .. } => self.flyers.push(Flyer { what, from: f.pos, from_h: 70.0, to: End::Agent(to), age: 0, life: 14 }),
                Fx::Looted { by, what, .. } => {
                    self.flyers.push(Flyer { what: Good::Items { kind: what, n: 1 }, from: f.pos, from_h: 14.0, to: End::Agent(by), age: 0, life: 16 })
                }
                Fx::Took { by, what } => {
                    self.flyers.push(Flyer { what: Good::Items { kind: what, n: 1 }, from: f.pos, from_h: 6.0, to: End::Agent(by), age: 0, life: 10 })
                }
                Fx::Dropped { what, .. } => {
                    self.flyers.push(Flyer { what: Good::Items { kind: what, n: 1 }, from: f.pos, from_h: 60.0, to: End::Ground(f.pos), age: 0, life: 9 })
                }
                Fx::Ate { .. } => self.burst(Bit::Crumb, f.pos, 96.0, 6, 1.2, 12, rgb(250, 240, 210)),
                Fx::BrokeOpen { .. } => {
                    self.burst(Bit::Coin, f.pos, 60.0, 16, 4.0, 40, rgb(240, 190, 60));
                    self.burst(Bit::Shard, f.pos, 80.0, 10, 4.5, 18, rgb(190, 230, 250));
                    self.shake = self.shake.max(10.0);
                }
                Fx::Noise { kind } => self.mark(MarkKind::Noise(kind), f.pos, None, 30),
                Fx::Sprung { by } => {
                    self.mark(MarkKind::Sprung, f.pos, Some(by), 30);
                    self.shake = self.shake.max(3.0);
                }
            }
        }
        self.last_tick = snap.tick;
        // Someone was seen taking a blow for someone else again: flash a shield over them.
        for t in snap.ties.iter().filter(|t| t.kind == TieKind::Backs && t.witnessed) {
            let key = (t.from.0, t.to.0);
            let before = self.backs.insert(key, t.strength);
            if self.primed && before.map_or(true, |b| t.strength > b + 0.02) {
                if let Some(a) = snap.agents.iter().find(|a| a.id == t.from) {
                    self.mark(MarkKind::Shield, a.pos, Some(t.from), 30);
                }
            }
        }
        self.primed = true;
    }

    fn advance(&mut self) {
        self.shake *= 0.82;
        if self.shake < 0.3 {
            self.shake = 0.0;
        }
        for p in &mut self.particles {
            p.age += 1;
            p.x += p.vx;
            p.h += p.vh;
            match p.kind {
                Bit::Dust => {
                    p.vx *= 0.9;
                    p.vh *= 0.85;
                }
                _ => p.vh -= 0.7,
            }
            if p.h < 0.0 {
                p.h = 0.0;
                p.vh = if p.kind == Bit::Coin { -p.vh * 0.45 } else { 0.0 };
                p.vx *= 0.6;
            }
        }
        self.particles.retain(|p| p.age < p.life);
        for f in &mut self.flyers {
            f.age += 1;
        }
        self.flyers.retain(|f| f.age <= f.life);
        for m in &mut self.marks {
            m.age += 1;
        }
        self.marks.retain(|m| m.age < m.life);
    }

    /// The camera offset for this tick's shake.
    pub fn shake_offset(&self, tick: Tick) -> (f32, f32) {
        let t = tick as f32;
        ((t * 2.9).sin() * self.shake, (t * 3.7).cos() * self.shake * 0.6)
    }

    pub fn draw(&self, cam: &Cam, snap: &Snapshot, txt: &Txt) {
        let where_is = |id: AgentId| snap.agents.iter().find(|a| a.id == id).map(|a| a.pos);
        for p in &self.particles {
            let (x, y) = (cam.sx(p.x), cam.sy(p.y) - p.h);
            let k = 1.0 - p.age as f32 / p.life as f32;
            match p.kind {
                Bit::Spark => draw_line(x, y, x - p.vx * 3.0, y + p.vh * 3.0, 2.2, alpha(p.colour, k + 0.2)),
                Bit::Dust => draw_circle(x, y, 4.0 + p.age as f32 * 0.9, alpha(p.colour, 0.5 * k)),
                Bit::Coin => {
                    draw_circle(x, y - 3.0, 4.5, rgb(90, 60, 20));
                    draw_circle(x, y - 3.0, 3.3, p.colour);
                }
                Bit::Crumb => draw_rectangle(x, y, 3.0, 3.0, alpha(p.colour, k + 0.3)),
                Bit::Shard => draw_triangle(vec2(x, y - 5.0), vec2(x + 4.0, y + 2.0), vec2(x - 3.0, y + 3.0), alpha(p.colour, k + 0.3)),
            }
        }
        for f in &self.flyers {
            let t = f.age as f32 / f.life as f32;
            let (to, to_h) = match f.to {
                End::Agent(id) => (where_is(id).unwrap_or(f.from), 70.0),
                End::Ground(p) => (p, 6.0),
            };
            let x = cam.sx(f.from.x + (to.x - f.from.x) * t);
            let y = cam.sy(f.from.y + (to.y - f.from.y) * t) - (f.from_h + (to_h - f.from_h) * t) - 34.0 * (PI * t).sin();
            match f.what {
                Good::Nothing => {}
                Good::Items { kind, .. } => item_icon(kind, x, y, 30.0),
                other => good_icon(txt, other, x, y, 30.0),
            }
        }
        for m in &self.marks {
            let pos = m.on.and_then(where_is).unwrap_or(m.pos);
            let (x, y) = cam.at(pos);
            let t = m.age as f32 / m.life as f32;
            let fade = 1.0 - t;
            match m.kind {
                MarkKind::Whiff => draw_arc(x, y - 74.0, 14, 22.0 + 30.0 * t, -60.0, 3.0, 120.0, alpha(WHITE, fade)),
                MarkKind::Feint => {
                    // A swing pulled back: a zigzag and a returning arrow.
                    let c = alpha(rgb(255, 220, 80), fade);
                    let (bx, by) = (x, y - 150.0 - 10.0 * t);
                    for k in 0..4 {
                        let (x0, x1) = (bx - 20.0 + k as f32 * 10.0, bx - 10.0 + k as f32 * 10.0);
                        draw_line(x0, by + if k % 2 == 0 { 0.0 } else { 8.0 }, x1, by + if k % 2 == 0 { 8.0 } else { 0.0 }, 3.0, c);
                    }
                    arrow_head(bx - 26.0, by + 4.0, -1.0, 0.0, 9.0, c);
                }
                MarkKind::Blocked => {
                    let c = alpha(rgb(150, 210, 255), fade);
                    draw_circle_lines(x, y - 72.0, 16.0 + 26.0 * t, 3.0, c);
                    draw_arc(x, y - 72.0, 16, 40.0, -70.0, 5.0, 140.0, c);
                    draw_arc(x, y - 72.0, 16, 40.0, 110.0, 5.0, 140.0, c);
                }
                MarkKind::Behind => {
                    // Struck in the back: red chevrons driving in.
                    let c = alpha(rgb(240, 50, 50), fade);
                    for k in 0..2 {
                        let bx = x - 46.0 + 12.0 * t + k as f32 * 12.0;
                        draw_line(bx, y - 96.0, bx + 10.0, y - 84.0, 3.5, c);
                        draw_line(bx + 10.0, y - 84.0, bx, y - 72.0, 3.5, c);
                    }
                }
                MarkKind::Bending => {
                    let c = alpha(rgb(255, 150, 40), fade);
                    draw_circle_lines(x, y - 50.0, 14.0 + 20.0 * t, 3.0, c);
                    draw_line(x, y - 70.0, x, y - 50.0, 4.0, c);
                    draw_circle(x, y - 40.0, 2.6, c);
                }
                MarkKind::Finished => {
                    let c = alpha(rgb(150, 10, 20), fade);
                    let r = 16.0 + 22.0 * t;
                    draw_line(x - r, y - 30.0 - r, x + r, y - 30.0 + r, 6.0, c);
                    draw_line(x - r, y - 30.0 + r, x + r, y - 30.0 - r, 6.0, c);
                }
                MarkKind::Sprung => {
                    // A trap closing: lines running in to one point.
                    let c = alpha(rgb(250, 80, 60), fade);
                    let r0 = 90.0 * (1.0 - (t * 2.5).min(1.0)) + 18.0;
                    for k in 0..8 {
                        let a = k as f32 / 8.0 * TAU;
                        draw_line(x + a.cos() * r0, y - 60.0 + a.sin() * r0 * 0.7, x + a.cos() * (r0 + 22.0), y - 60.0 + a.sin() * (r0 + 22.0) * 0.7, 3.0, c);
                    }
                    draw_circle_lines(x, y - 60.0, r0, 2.0, c);
                }
                MarkKind::Noise(kind) => {
                    // Heard, not seen: ripples, pinned to the edge of the screen when the source is beyond it.
                    let off = !(24.0..=SCREEN_W - 24.0).contains(&x);
                    let nx = x.clamp(34.0, SCREEN_W - 34.0);
                    let ny = y - 40.0;
                    let c = alpha(rgb(235, 235, 245), fade);
                    for k in 0..3 {
                        draw_circle_lines(nx, ny, 10.0 + (t * 30.0 + k as f32 * 9.0) % 34.0, 1.6, alpha(c, 0.6));
                    }
                    match kind {
                        NoiseKind::Blows => {
                            for k in 0..8 {
                                let a = k as f32 / 8.0 * TAU;
                                draw_line(nx + a.cos() * 4.0, ny + a.sin() * 4.0, nx + a.cos() * 11.0, ny + a.sin() * 11.0, 2.6, alpha(rgb(255, 210, 90), fade));
                            }
                        }
                        NoiseKind::Crash => {
                            for (dx, dy) in [(-7.0, -3.0), (5.0, -6.0), (1.0, 6.0)] {
                                draw_triangle(vec2(nx + dx, ny + dy - 6.0), vec2(nx + dx + 6.0, ny + dy + 4.0), vec2(nx + dx - 5.0, ny + dy + 3.0), alpha(rgb(170, 225, 250), fade));
                            }
                        }
                        NoiseKind::Steps => {
                            for (dx, dy) in [(-6.0, 3.0), (6.0, -4.0)] {
                                draw_ellipse(nx + dx, ny + dy, 4.0, 7.0, 15.0, alpha(rgb(210, 200, 185), fade));
                            }
                        }
                    }
                    if off {
                        arrow_head(if x < nx { 6.0 } else { SCREEN_W - 6.0 }, ny, if x < nx { -1.0 } else { 1.0 }, 0.0, 12.0, c);
                    }
                }
                MarkKind::Shield => shield_icon(x, y - 150.0 - 8.0 * t, 34.0, (fade * 1.6).min(1.0)),
            }
        }
    }

    /// The icon a thing in the hand is drawn with (weapons at the hip and so on use the same pictograms).
    pub fn held_icon(kind: ItemKind, x: f32, y: f32) {
        item_icon(kind, x, y, 28.0);
    }
}
