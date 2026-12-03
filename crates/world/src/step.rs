//! One tick of the street: timers, the ten verbs, motion, blows, hands, metabolism.

use crate::state::*;
use crate::tune::*;
use crate::{Place, World};
use contract::*;
use truth::{EventKind, LedgerEvent};

impl World {
    /// Advance one tick. `actions` in ascending id; a body with no action idles. Returns this tick's events.
    pub fn step(&mut self, actions: &[(AgentId, Action)]) -> &[LedgerEvent] {
        if self.events_returned {
            self.events.clear();
        }
        self.stepping = true;
        let now = self.tick;
        self.traces.retain(|t| t.seen_from + SENSE_EVERY > now + 1);
        for m in &mut self.motors {
            m.felt.clear();
            m.refused = None;
            m.guarding = false;
            m.last_vel = m.vel;
            m.vel = Vec2::ZERO;
            m.gait = Gait::Still;
        }
        if now > 0 && now % self.day_ticks == 0 {
            self.dawn(now);
        }
        self.weather(now);
        let order = self.draw_order(now);
        self.advance(now);
        let mut wanted: Vec<Option<&Action>> = vec![None; self.bodies.len()];
        for (id, a) in actions {
            if let Some(i) = self.bi(*id) {
                wanted[i] = Some(a);
            }
        }
        for &i in &order {
            self.act(i, wanted[i].unwrap_or(&Action::Idle), now);
        }
        self.travel();
        self.resolve_blows(now, &order);
        self.finish_hands(now, &order);
        self.metabolise(now);
        self.items.retain(|it| it.place != Place::Gone);
        self.tick = now + 1;
        self.settle(now, &order);
        self.stepping = false;
        self.events_returned = true;
        &self.events
    }

    /// This tick's order of precedence among bodies: a draw, never the id.
    pub(crate) fn draw_order(&self, now: Tick) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.bodies.len()).collect();
        self.root.stream(Stream::Combat, (now ^ (now >> 32)) as u32).shuffle(&mut order);
        order
    }

    /// Run every body's clocks forward one tick.
    fn advance(&mut self, now: Tick) {
        for i in 0..self.bodies.len() {
            if !self.present(i) {
                continue;
            }
            self.bodies[i].since_hit = self.bodies[i].since_hit.saturating_add(1);
            if let Some(d) = self.motors[i].down {
                if now >= d.until && (!d.out || self.bodies[i].health >= GETUP_HEALTH) {
                    self.motors[i].down = None;
                    self.motors[i].grace_until = now + GETUP_GRACE;
                    let (who, pos) = (self.bodies[i].id, self.bodies[i].pos);
                    self.emit(EventKind::GotUp { who });
                    self.sight(pos, Witnessed::GotUp { who: Some(who) }, false);
                }
            }
            if let Some(mut a) = self.motors[i].air {
                a.t += 1;
                if a.t >= JUMP_TICKS {
                    self.motors[i].air = None;
                    self.bodies[i].z = 0.0;
                } else {
                    let u = a.t as f32 / JUMP_TICKS as f32;
                    self.bodies[i].z = JUMP_HEIGHT * 4.0 * u * (1.0 - u);
                    self.motors[i].air = Some(a);
                }
            }
            let m = &mut self.motors[i];
            let mut spend = 0.0;
            let done = match &mut m.act {
                Act::None => false,
                Act::Swing(s) => {
                    s.t += 1;
                    if s.t == s.windup {
                        // The blow goes out now: this is when it costs.
                        spend = s.stamina;
                        m.squared_until = now + SQUARED_TICKS;
                    }
                    s.t >= s.windup + s.active + s.recover
                }
                Act::Bend { t, .. } | Act::Use { t, .. } => {
                    *t += 1;
                    false
                }
                Act::Reel { until } => now >= *until,
            };
            if done {
                m.act = Act::None;
            }
            self.bodies[i].stamina = (self.bodies[i].stamina - spend).max(0.0);
        }
    }

    /// Apply one body's verb for this tick (the closed rule table of §2.2).
    /// Idle, Move and Guard are simply not taken up while the body is occupied; the other verbs are refused aloud.
    /// A mouth that is busy talking stops new strikes, jumps and grabs, but not the feet, the guard or the hands.
    fn act(&mut self, i: usize, a: &Action, now: Tick) {
        if !self.present(i) {
            return;
        }
        let m = &self.motors[i];
        let (down, busy, air, talking) = (m.down.is_some(), m.busy(), m.air.is_some(), now < m.say_until);
        if !matches!(a, Action::Idle) || down || busy || air || talking {
            self.motors[i].idle_ticks = 0;
        }
        match a {
            Action::Idle => {
                if !(down || busy || air || talking) {
                    self.motors[i].idle_ticks += 1;
                }
            }
            Action::Move { dx, dy, run } => {
                if !(down || busy || air) {
                    self.walk(i, *dx, *dy, *run);
                }
            }
            Action::Jump => {
                let b = &self.bodies[i];
                if down || busy || air || talking || !body_spec(b.body).can_jump || b.stamina < JUMP_STAMINA {
                    return self.refuse(i, Verb::Jump, Refusal::Busy);
                }
                self.bodies[i].stamina -= JUMP_STAMINA;
                self.motors[i].air = Some(Air { t: 0, vel: self.motors[i].last_vel });
            }
            Action::Strike { heavy, at } => self.begin_strike(i, *heavy, *at, now),
            Action::Guard => self.guard(i, now),
            Action::Grab { from } => {
                if down || busy || air || talking {
                    return self.refuse(i, Verb::Grab, Refusal::Busy);
                }
                self.begin_grab(i, *from);
            }
            Action::Drop { what, into } => {
                if busy || air {
                    return self.refuse(i, Verb::Drop, Refusal::Busy);
                }
                self.drop_it(i, *what, *into, now);
            }
            Action::Give { to, what } => {
                if busy || air {
                    return self.refuse(i, Verb::Give, Refusal::Busy);
                }
                self.give(i, *to, *what);
            }
            Action::Use { what } => {
                if busy || air {
                    return self.refuse(i, Verb::Use, Refusal::Busy);
                }
                self.begin_use(i, *what);
            }
            Action::Say { speech } => self.say(i, speech, now),
        }
    }

    fn walk(&mut self, i: usize, dx: f32, dy: f32, run: bool) {
        let len = (dx * dx + dy * dy).sqrt();
        if !len.is_finite() {
            return;
        }
        let b = &mut self.bodies[i];
        if dx.abs() > 0.05 * len.max(1e-6) {
            b.facing = dx.signum();
        }
        if len < 0.1 {
            return;
        }
        let spec = body_spec(b.body);
        let running = run && b.stamina > 0.0;
        let speed = if running { spec.run } else { spec.walk } * DT;
        if running {
            b.stamina = (b.stamina - RUN_STAMINA_PER_SEC * DT).max(0.0);
        }
        let m = &mut self.motors[i];
        m.vel = Vec2::new(dx / len * speed, dy / len * speed * DEPTH_SPEED);
        m.gait = if running { Gait::Run } else { Gait::Walk };
    }

    /// Move everyone at once. A standing body may not step closer to another standing body it already touches,
    /// so nobody passes through anybody and nobody is favoured by the order of processing.
    /// A body walked into shoulders past on its own right-hand side, so two meeting head-on slip by each other.
    fn travel(&mut self) {
        let n = self.bodies.len();
        let old: Vec<Vec2> = self.bodies.iter().map(|b| b.pos).collect();
        let solid: Vec<bool> = (0..n).map(|j| self.present(j) && self.motors[j].down.is_none() && self.motors[j].air.is_none()).collect();
        for i in 0..n {
            if !self.present(i) {
                continue;
            }
            let v = self.motors[i].air.map(|a| a.vel).unwrap_or(self.motors[i].vel);
            if v == Vec2::ZERO {
                continue;
            }
            let from = old[i];
            let clear = |p: Vec2| {
                !solid[i]
                    || (0..n).all(|j| {
                        let d = p.dist(old[j]);
                        j == i || !solid[j] || d >= 2.0 * BODY_RADIUS || d >= from.dist(old[j])
                    })
            };
            let aside = v.x * DEPTH_SPEED;
            let tries = [v, Vec2::new(v.x, 0.0), Vec2::new(0.0, v.y), Vec2::new(0.0, aside), Vec2::new(0.0, -aside)];
            let lands = |step: Vec2| Vec2::new((from.x + step.x).clamp(0.0, WORLD_W), (from.y + step.y).clamp(0.0, WORLD_D));
            if let Some(p) = tries.into_iter().map(lands).find(|p| *p != from && clear(*p)) {
                self.bodies[i].pos = p;
            }
        }
    }

    /// Bends and meals that have run their time and were not broken off by a blow.
    fn finish_hands(&mut self, now: Tick, order: &[usize]) {
        for &i in order {
            if !self.present(i) {
                continue;
            }
            match self.motors[i].act {
                Act::Bend { what, t } if t >= BEND_TICKS => {
                    self.motors[i].act = Act::None;
                    self.complete_grab(i, what);
                }
                Act::Use { item, t, total } if t >= total => {
                    self.motors[i].act = Act::None;
                    self.complete_use(i, item, now);
                }
                _ => {}
            }
        }
    }

    /// Doorways, the visible state of every body, and who has whom in view. Runs after the clock has moved.
    pub(crate) fn settle(&mut self, now: Tick, order: &[usize]) {
        // A doorway holds one body: whoever was there first, or the winner of the draw.
        for i in 0..self.bodies.len() {
            let Some(f) = self.bodies[i].in_doorway else { continue };
            let fi = self.fi(f).expect("doorway exists");
            let stays = self.present(i) && self.fixtures[fi].occupant == Some(self.bodies[i].id) && self.bodies[i].pos.dist(self.fixtures[fi].pos) <= DOORWAY_RADIUS;
            if !stays {
                self.bodies[i].in_doorway = None;
                self.fixtures[fi].occupant = None;
            }
        }
        for fi in 0..self.fixtures.len() {
            if self.fixtures[fi].kind != FixtureKind::Doorway || self.fixtures[fi].occupant.is_some() {
                continue;
            }
            let at = self.fixtures[fi].pos;
            let enters = |i: &usize| self.present(*i) && self.bodies[*i].in_doorway.is_none() && self.bodies[*i].pos.dist(at) <= DOORWAY_RADIUS;
            if let Some(i) = order.iter().copied().find(enters) {
                self.bodies[i].in_doorway = Some(self.fixtures[fi].id);
                self.fixtures[fi].occupant = Some(self.bodies[i].id);
            }
        }
        for i in 0..self.bodies.len() {
            let m = &self.motors[i];
            let b = &self.bodies[i];
            let squared = b.alive && (now < m.squared_until || matches!(m.act, Act::Swing(_)));
            let talking = now < m.say_until;
            let resting = b.alive && !b.left && m.down.is_none() && !m.busy() && m.air.is_none() && !talking && !squared && b.in_doorway.is_none() && m.idle_ticks >= REST_AFTER as u32;
            let posture = if !b.alive {
                Posture::Dead
            } else if m.down.is_some() {
                Posture::Down
            } else if matches!(m.act, Act::Reel { .. }) || b.health < POSTURE_STAGGER {
                Posture::Staggering
            } else if b.health < POSTURE_HURT {
                Posture::Hurt
            } else {
                Posture::Fine
            };
            let (doing, doing_t) = if !b.alive {
                (Doing::Down, 1.0)
            } else if let Some(d) = m.down {
                (Doing::Down, ((now - d.since) as f32 / DOWN_TICKS as f32).min(1.0))
            } else {
                match &m.act {
                    Act::Swing(s) => {
                        let phase = if s.t < s.windup {
                            if s.heavy {
                                Doing::WindingUpHeavy
                            } else {
                                Doing::WindingUp
                            }
                        } else if s.t < s.windup + s.active {
                            Doing::Striking
                        } else {
                            Doing::Recovering
                        };
                        (phase, s.t as f32 / (s.windup + s.active + s.recover) as f32)
                    }
                    Act::Bend { t, .. } => (Doing::Bending, *t as f32 / BEND_TICKS as f32),
                    Act::Use { t, total, .. } => (Doing::Eating, *t as f32 / *total as f32),
                    Act::Reel { until } => (Doing::Reeling, 1.0 - (until.saturating_sub(now)) as f32 / REEL_TICKS as f32),
                    Act::None => {
                        if let Some(a) = m.air {
                            (Doing::Airborne, a.t as f32 / JUMP_TICKS as f32)
                        } else if m.guarding {
                            (Doing::Guarding, 0.0)
                        } else if talking {
                            (Doing::Talking, 1.0 - (m.say_until - now) as f32 / SAY_TICKS as f32)
                        } else {
                            match m.gait {
                                Gait::Run => (Doing::Running, 0.0),
                                Gait::Walk => (Doing::Walking, 0.0),
                                Gait::Still if resting => (Doing::Resting, 0.0),
                                Gait::Still => (Doing::Idle, 0.0),
                            }
                        }
                    }
                }
            };
            self.motors[i].resting = resting;
            let b = &mut self.bodies[i];
            b.squared = squared;
            b.posture = posture;
            b.doing = doing;
            b.doing_t = doing_t.clamp(0.0, 1.0);
        }
        self.refresh_view();
    }
}
