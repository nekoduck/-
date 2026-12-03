//! The reflex layer: the current intent becomes one `Action` per tick. It is part of the mind and reads only
//! beliefs (already late, already filtered by attention). Distances and timing use believed positions.
//! Defence comes from what the other is predicted to do, plus a penalty when surprised; the micro-options of
//! a fight (a turned back, someone bending, joining in, chasing, letting up) were settled by the same
//! arbitration as everything else and are only looked up here. Nothing in this file draws a random number.

use crate::belief::ExpectKind;
use crate::feel::LEAD;
use crate::options::Opt;
use crate::plan::Standing;
use crate::Mind;
use contract::*;
use serde::{Deserialize, Serialize};

/// What is being done now, and how far along it is.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Current {
    pub live: bool,
    pub opt: Opt,
    pub since: Tick,
    pub done: bool,
    pub failed: bool,
    /// When the line that goes with it was spoken (0 = not yet).
    pub said_at: Tick,
    pub phase: u8,
    pub carried0: u8,
    pub cash0: u32,
    /// Stand this much closer after the world said "out of reach".
    pub closer: f32,
    /// The last undertaking that failed, left out of the options for a while.
    pub failed_key: Option<Intent>,
    pub blocked_until: Tick,
    /// When a guard last went up against a seen wind-up.
    pub flinch_at: Tick,
    /// The wind-up being reacted to, and when the reaction is due.
    pub windup_mark: Tick,
    pub react_at: Tick,
    pub stuck: u8,
    /// Stepping round an obstacle: until when, and to which side.
    pub detour_until: Tick,
    pub side: f32,
    pub last_pos: Vec2,
    pub wander: u8,
    pub strikes: u32,
    pub last_strike: Tick,
    pub talked_tough: bool,
}

/// The fighting micro-options as settled at the last decision.
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct Gates {
    pub behind: bool,
    pub bending: bool,
    pub pile_on: bool,
    pub chase: bool,
    pub relent: bool,
    pub guard: bool,
    /// Learned to keep a guard up against this one.
    pub wary: bool,
}

impl Default for Gates {
    fn default() -> Self {
        Gates { behind: false, bending: false, pile_on: false, chase: false, relent: true, guard: true, wary: false }
    }
}

fn sign(x: f32) -> f32 {
    if x < 0.0 {
        -1.0
    } else {
        1.0
    }
}

fn turn(dir: f32) -> Action {
    Action::Move { dx: sign(dir) * 0.05, dy: 0.0, run: false }
}

impl Mind {
    /// Walk toward a point; `None` once within `stop` of it. Slides sideways when something is in the way.
    fn go(&mut self, to: Vec2, run: bool, stop: f32) -> Option<Action> {
        let me = self.me.pos;
        let to = Vec2::new(to.x.clamp(10.0, WORLD_W - 10.0), to.y.clamp(6.0, WORLD_D - 6.0));
        let d = to.sub(me);
        if d.len() <= stop {
            self.cur.stuck = 0;
            return None;
        }
        let now = self.now;
        self.cur.stuck = if me.dist(self.cur.last_pos) < 0.3 { self.cur.stuck.saturating_add(1) } else { 0 };
        self.cur.last_pos = me;
        let mut dir = d.norm();
        if self.cur.stuck > 4 && now >= self.cur.detour_until {
            // Something is in the way: step round it. The side is kept from one try to the next (turning
            // only at a wall), so a second try carries on round instead of dancing back and forth.
            if self.cur.side == 0.0 {
                self.cur.side = if me.y > WORLD_D * 0.5 { -1.0 } else { 1.0 };
            }
            let sideways_y = dir.x * self.cur.side;
            if (me.y < 14.0 && sideways_y < 0.0) || (me.y > WORLD_D - 14.0 && sideways_y > 0.0) {
                self.cur.side = -self.cur.side;
            }
            self.cur.detour_until = now + 9;
            self.cur.stuck = 0;
        }
        if now < self.cur.detour_until {
            // Sideways to where I was heading, with a little headway kept.
            let s = self.cur.side;
            dir = Vec2::new(-dir.y * s + dir.x * 0.15, dir.x * s + dir.y * 0.15);
        }
        Some(Action::Move { dx: dir.x, dy: dir.y, run: run && self.me.wind != Wind::Spent })
    }

    /// A look over the shoulder, for those with reason to be wary. A real action: the body turns.
    fn look_back(&mut self) -> Option<Action> {
        let now = self.now;
        if now < self.att.look_until {
            return Some(turn(-self.cur_heading()));
        }
        let captured = self.feel.bends(Bias::Covet, now) || self.feel.bends(Bias::Overconfidence, now);
        // Settling down to rest, or keeping still in a doorway, means giving up on watching one's back.
        let settled = self.cur.live && matches!(self.cur.opt.intent.kind, IntentKind::Rest | IntentKind::Hide);
        if captured || settled {
            return None;
        }
        let noise = self.att.noise_behind_at > 0 && now.saturating_sub(self.att.noise_behind_at) < 12;
        let wary = self.feel.fear > 0.15 || self.feel.suspicion > 0.15 || self.me.squared;
        let in_reach = self.cur.live
            && self.cur.opt.intent.kind == IntentKind::Attack
            && self.cur.opt.intent.toward.and_then(|a| self.person(a)).is_some_and(|p| p.pos.dist(self.me.pos) < 130.0);
        if in_reach || !(noise || (wary && now >= self.att.next_look)) {
            return None;
        }
        self.att.noise_behind_at = 0;
        self.att.look_until = now + 5;
        self.att.next_look = now + self.k.lookback;
        Some(turn(-self.cur_heading()))
    }

    /// Which way the body would face if it were going about its business.
    fn cur_heading(&self) -> f32 {
        let goal = if self.cur.live {
            self.cur.opt.intent.toward.and_then(|a| self.person(a)).map(|p| p.pos.x).or((self.cur.opt.spot != Vec2::ZERO).then_some(self.cur.opt.spot.x))
        } else {
            None
        };
        match goal {
            Some(x) if (x - self.me.pos.x).abs() > 4.0 => sign(x - self.me.pos.x),
            _ => {
                // With nowhere to go, "ahead" is where the eyes were before the look began.
                if self.now < self.att.look_until {
                    -self.me.facing
                } else {
                    self.me.facing
                }
            }
        }
    }

    /// Guard if someone dangerous is close and facing me; otherwise stand.
    fn guard_or_idle(&mut self) -> Action {
        let now = self.now;
        let me = self.me.pos;
        let near = self
            .people
            .iter()
            .filter(|p| p.located && p.alive() && !p.down() && p.age(now) < secs(3.0))
            .filter(|p| p.pos.dist(me) < 130.0 && (p.squared || matches!(p.doing, Doing::WindingUp | Doing::WindingUpHeavy | Doing::Airborne)))
            .min_by(|a, b| a.pos.dist(me).total_cmp(&b.pos.dist(me)));
        match near {
            Some(p) if self.gates.guard => {
                let dx = p.pos.x - me.x;
                if dx * self.me.facing < 0.0 {
                    turn(dx)
                } else {
                    Action::Guard
                }
            }
            _ => Action::Idle,
        }
    }

    /// One action for this tick.
    pub(crate) fn reflex(&mut self) -> Action {
        let down = self.me.doing == Doing::Down;
        if !self.me.free && !down {
            return Action::Idle;
        }
        if self.hes.is_some_and(|h| self.now >= h.since + LEAD) {
            // Torn: stand, and at most keep a guard up.
            return if down { Action::Idle } else { self.guard_or_idle() };
        }
        if !down {
            if let Some(a) = self.look_back() {
                return a;
            }
        }
        if let Some(a) = self.remark() {
            return a;
        }
        if !self.cur.live {
            return self.make_room().unwrap_or(Action::Idle);
        }
        use IntentKind::*;
        let kind = self.cur.opt.intent.kind;
        if down && !matches!(kind, Give | Yield | CallHelp | Accept | Refuse | Pledge | Tell | Warn | Demand | Offer | Threaten | Taunt) {
            return Action::Idle;
        }
        match kind {
            Rest => {
                let friend = self.cur.opt.intent.toward.and_then(|a| self.person(a)).filter(|p| p.located).map(|p| p.pos);
                match friend.and_then(|pos| self.go(pos, false, 70.0)) {
                    Some(a) => a,
                    None => self.make_room().unwrap_or(Action::Idle),
                }
            }
            Watch => {
                let gaze = match self.att.foci[0] {
                    Some(Focus::Agent(a)) => self.person(a).map(|p| p.pos.x),
                    Some(Focus::Spot(p)) => Some(p.x),
                    Some(Focus::Fixture(f)) => self.place(f).map(|p| p.pos.x),
                    None => None,
                };
                if let Some(a) = self.make_room() {
                    return a;
                }
                match gaze {
                    Some(x) if (x - self.me.pos.x) * self.me.facing < -6.0 => turn(x - self.me.pos.x),
                    _ => Action::Idle,
                }
            }
            Wander => self.wander(),
            Eat => {
                self.cur.done = true;
                match self.me.edible() {
                    Some(c) => Action::Use { what: c },
                    None => Action::Idle,
                }
            }
            Heal => {
                if let Some(c) = self.me.find(|c| c.kind == ItemKind::Medkit) {
                    self.cur.done = true;
                    return Action::Use { what: c };
                }
                match self.cur.opt.intent.at {
                    Some(f) => self.use_fixture(f),
                    None => self.fail(),
                }
            }
            Fetch => self.fetch(),
            Buy | Scavenge | Retrieve => match self.cur.opt.intent.at {
                Some(f) => self.use_fixture(f),
                None => self.fail(),
            },
            Smash => self.smash(),
            Loot => {
                let Some(t) = self.cur.opt.intent.toward else { return self.fail() };
                let Some(pos) = self.person(t).filter(|p| p.located && p.down()).map(|p| p.pos) else { return self.fail() };
                let stop = (GRAB_REACH - 8.0 - self.cur.closer).max(4.0);
                self.go(pos, false, stop).unwrap_or(Action::Grab { from: GrabFrom::Body(t) })
            }
            Stash => {
                let Some(f) = self.cur.opt.intent.at else { return self.fail() };
                let Some(pos) = self.place(f).map(|p| p.pos) else { return self.fail() };
                let stop = (GRAB_REACH - 3.0 - self.cur.closer).max(4.0);
                if let Some(a) = self.go(pos, false, stop) {
                    return a;
                }
                let n = match self.cur.opt.good {
                    Good::Cash(n) => n.min(self.me.cash),
                    _ => 0,
                };
                if n == 0 {
                    return self.fail();
                }
                if let Some(pl) = self.places.iter_mut().find(|p| p.id == f) {
                    pl.saved += n;
                }
                self.cur.done = true;
                Action::Drop { what: Carry::Cash(n), into: Some(f) }
            }
            Attack => match self.cur.opt.intent.toward {
                Some(t) => self.fight(t, false),
                None => self.strike_figure(),
            },
            Finish => {
                let Some(t) = self.cur.opt.intent.toward else { return self.fail() };
                let Some(pos) = self.person(t).filter(|p| p.located && p.down()).map(|p| p.pos) else { return self.fail() };
                let reach = self.me.reach(true) - 10.0;
                let aim = Vec2::new(pos.x - sign(pos.x - self.me.pos.x) * (reach - 8.0), pos.y);
                if (pos.y - self.me.pos.y).abs() > LANE_TOLERANCE - 6.0 || (pos.x - self.me.pos.x).abs() > reach {
                    if let Some(a) = self.go(aim, false, 4.0) {
                        return a;
                    }
                }
                if (pos.x - self.me.pos.x) * self.me.facing < 0.0 {
                    return turn(pos.x - self.me.pos.x);
                }
                Action::Strike { heavy: true, at: Some(Target::Agent(t)) }
            }
            Hold => self.hold(),
            Approach => {
                let goal = self
                    .cur
                    .opt
                    .intent
                    .toward
                    .and_then(|a| self.person(a))
                    .filter(|p| p.located)
                    .map(|p| (p.pos, 70.0))
                    .or(self.cur.opt.intent.at.and_then(|f| self.place(f)).map(|p| (p.pos, 68.0)));
                let Some((pos, stop)) = goal else { return self.fail() };
                match self.go(pos, false, stop) {
                    Some(a) => a,
                    None => {
                        self.cur.done = true;
                        Action::Idle
                    }
                }
            }
            Flee => self.flee(),
            Hide => {
                let Some(pos) = self.cur.opt.intent.at.and_then(|f| self.place(f)).map(|p| p.pos) else { return self.fail() };
                self.go(pos, self.feel.fear > 0.4, 8.0).unwrap_or(Action::Idle)
            }
            Give => self.give(),
            TakePart => self.take_part(),
            Demand | Offer | Accept | Refuse | Threaten | Yield | Taunt | Warn | CallHelp | Tell | Ask | Pledge => self.speak_intent(),
        }
    }

    /// With nothing to do right at a machine or a bin, stand back from it so others can get at it.
    fn make_room(&mut self) -> Option<Action> {
        let me = self.me.pos;
        let near = self
            .places
            .iter()
            .filter(|p| matches!(p.kind, FixtureKind::Vending | FixtureKind::Dumpster | FixtureKind::ClinicBox | FixtureKind::Stash))
            .find(|p| p.pos.dist(me) < 62.0)
            .map(|p| p.pos)?;
        let away = me.sub(near);
        let dir = if away.len() < 2.0 { Vec2::new(if self.id.0 % 2 == 0 { 1.0 } else { -1.0 }, 0.0) } else { away.norm() };
        self.go(near.add(dir.scale(110.0)), false, 30.0)
    }

    fn fail(&mut self) -> Action {
        self.cur.failed = true;
        Action::Idle
    }

    /// Drift between the places I know; with none known yet, walk the street to find some.
    fn wander(&mut self) -> Action {
        // The round takes in every place I know and the middle of every block, so the map keeps growing.
        // Blocks are taken in order starting from the one I am in.
        let n = self.places.len() + N_BLOCKS as usize;
        let i = (self.cur.wander as usize + if self.places.is_empty() { 0 } else { self.id.0 as usize }) % n;
        let goal = match self.places.get(i) {
            Some(p) => Vec2::new(p.pos.x, p.pos.y.clamp(40.0, WORLD_D - 40.0)),
            None => {
                let b = (self.amb.block as usize + i - self.places.len()) % N_BLOCKS as usize;
                Vec2::new((b as f32 + 0.5) * BLOCK_W, WORLD_D * 0.5)
            }
        };
        match self.go(goal, false, 90.0) {
            Some(a) => a,
            None => {
                self.cur.wander = self.cur.wander.wrapping_add(1);
                Action::Idle
            }
        }
    }

    fn use_fixture(&mut self, f: FixtureId) -> Action {
        let Some(pos) = self.place(f).map(|p| p.pos) else { return self.fail() };
        let stop = (GRAB_REACH - 8.0 - self.cur.closer).max(4.0);
        let hurry = self.amb.dawn && self.cur.opt.intent.kind == IntentKind::Buy;
        self.go(pos, hurry, stop).unwrap_or(Action::Grab { from: GrabFrom::Fixture(f) })
    }

    fn fetch(&mut self) -> Action {
        let now = self.now;
        let spot = self.cur.opt.spot;
        let Some(i) = self.things.iter().position(|t| t.pos.dist(spot) < 40.0 && Some(t.kind) == self.cur.opt.intent.item) else {
            return self.fail();
        };
        let (pos, id) = (self.things[i].pos, self.things[i].id);
        let stop = (GRAB_REACH - 3.0 - self.cur.closer).max(4.0);
        if let Some(a) = self.go(pos, false, stop) {
            return a;
        }
        // Eyes locked on the thing: the look is on the face a moment before the back is bent.
        let covet = self.feel.state(Bias::Covet);
        if covet.on && now < covet.since + LEAD {
            return Action::Idle;
        }
        // Nobody seems to be minding it: it is taken to be safe to take.
        self.expect(ExpectKind::Unwatched, None, now + 30, true);
        Action::Grab { from: id.map(GrabFrom::Item).unwrap_or(GrabFrom::Nearest) }
    }

    fn smash(&mut self) -> Action {
        let Some(f) = self.cur.opt.intent.at else { return self.fail() };
        let Some((pos, broken)) = self.place(f).map(|p| (p.pos, p.broken)) else { return self.fail() };
        if broken {
            self.cur.done = true;
            return Action::Idle;
        }
        let reach = self.me.reach(true) - 12.0;
        let me = self.me.pos;
        if (pos.y - me.y).abs() > LANE_TOLERANCE - 6.0 || (pos.x - me.x).abs() > reach {
            let aim = Vec2::new(pos.x - sign(pos.x - me.x) * (reach - 10.0), pos.y);
            if let Some(a) = self.go(aim, false, 4.0) {
                return a;
            }
        }
        if (pos.x - me.x) * self.me.facing < 0.0 {
            return turn(pos.x - me.x);
        }
        if self.me.wind == Wind::Spent {
            // Nothing left to swing with: get some breath back first.
            return Action::Idle;
        }
        Action::Strike { heavy: true, at: Some(Target::Fixture(f)) }
    }

    fn give(&mut self) -> Action {
        let Some(t) = self.cur.opt.intent.toward else { return self.fail() };
        let Some(what) = self.carry_for(self.cur.opt.good) else { return self.fail() };
        let Some(pos) = self.person(t).filter(|p| p.located).map(|p| p.pos) else { return self.fail() };
        if self.me.doing != Doing::Down {
            if let Some(a) = self.go(pos, false, GIVE_REACH - 10.0 - self.cur.closer) {
                return a;
            }
        }
        let re = self.cur.opt.re;
        self.talk.inbox.retain(|m| m.utt != re);
        self.cur.done = true;
        if re != 0 && !self.cur.opt.deal {
            // Handing over because one was told to: it rankles, and it adds up.
            self.feel.shame = (self.feel.shame + 0.25).min(2.0);
            self.person_mut(t).embitter(0.3);
        }
        let bond = Value::Bond.index();
        self.unpaid[bond] = (self.unpaid[bond] - 1.0).max(0.0);
        // Entered in the ledger as it leaves the hand; taken back out if the world refuses.
        self.person_mut(t).gave += 1.0;
        if let Some(d) = self.talk.deals.iter_mut().find(|d| d.with == t) {
            d.i_gave = true;
        }
        for e in self.expects.iter_mut().filter(|e| e.from == Some(t) && matches!(e.kind, ExpectKind::WillGive(_))) {
            e.paid = true;
        }
        self.talk.gave_at = self.now;
        Action::Give { to: t, what }
    }

    /// Stand ground: face the danger, keep just out of its reach, guard when a blow is expected.
    pub(crate) fn hold(&mut self) -> Action {
        let now = self.now;
        let me = self.me.pos;
        let threat = self
            .people
            .iter()
            .filter(|p| p.located && p.alive() && !p.down() && p.age(now) < secs(4.0) && p.pos.dist(me) < 260.0)
            .filter(|p| p.squared || p.menace_at + secs(6.0) > now || self.fight.with == Some(p.id))
            .min_by(|a, b| a.pos.dist(me).total_cmp(&b.pos.dist(me)))
            .map(|p| (p.id, p.pos, p.body, p.armed_with(), p.doing));
        let Some((id, pos, body, weapon, doing)) = threat else { return Action::Idle };
        let dx = pos.x - me.x;
        if dx * self.me.facing < 0.0 {
            return turn(dx);
        }
        let their = body_spec(body.unwrap_or(BodyType::Medium)).reach + strike_spec(false, weapon).reach_bonus;
        let winding = matches!(doing, Doing::WindingUp | Doing::WindingUpHeavy | Doing::Airborne);
        let expected = self.person(id).is_some_and(|p| {
            let ctx = self.ctx_of(id, p.pos, p.hand);
            p.predicts(&ctx, |a| matches!(a, ActAtom::Does(Doing::WindingUp | Doing::WindingUpHeavy | Doing::Airborne)))
        });
        if dx.abs() < their + 24.0 && self.gates.guard && (winding || expected) {
            self.cur.flinch_at = now;
            return Action::Guard;
        }
        if dx.abs() < their + 10.0 {
            // Too close: give ground rather than stand inside their reach.
            return Action::Move { dx: -sign(dx), dy: 0.0, run: false };
        }
        if dx.abs() < their + 60.0 && self.gates.guard {
            return Action::Guard;
        }
        Action::Idle
    }

    fn flee(&mut self) -> Action {
        let now = self.now;
        let me = self.me.pos;
        // Backing off with face still owed: say something hard on the way out. A word pays part of the debt.
        if !self.cur.talked_tough && self.unpaid[Value::Face.index()] >= 0.5 && now.saturating_sub(self.talk.last_say) > SAY_TICKS + 2 {
            self.cur.talked_tough = true;
            if let Some(t) = self.cur.opt.intent.toward {
                self.unpaid[Value::Face.index()] = (self.unpaid[Value::Face.index()] - 0.5).max(0.0);
                return self.say(SpeechAct::Taunt, Some(t), false, BarkTag::Taunt, Some(t), None);
            }
        }
        let from = self
            .cur
            .opt
            .intent
            .toward
            .and_then(|a| self.person(a))
            .map(|p| p.guess(now))
            .or_else(|| self.figures.iter().map(|f| f.pos).min_by(|a, b| a.dist(me).total_cmp(&b.dist(me))));
        let Some(from) = from else { return Action::Idle };
        // Toward someone trusted if there is one on the far side of the danger from nobody; else simply away.
        let friend = self
            .people
            .iter()
            .filter(|p| p.located && p.alive() && !p.down() && p.counts_on() && (p.pos.x - me.x) * (from.x - me.x) < 0.0)
            .map(|p| p.pos)
            .min_by(|a, b| a.dist(me).total_cmp(&b.dist(me)));
        let away = if (me.x - from.x).abs() < 1.0 { if self.id.0 % 2 == 0 { 1.0 } else { -1.0 } } else { sign(me.x - from.x) };
        let mut goal = friend.unwrap_or(Vec2::new(me.x + away * 320.0, me.y));
        if goal.x < 30.0 || goal.x > WORLD_W - 30.0 {
            // A wall: slip past along the other side of the street instead.
            goal = Vec2::new(me.x - away * 320.0, if from.y > WORLD_D * 0.5 { 12.0 } else { WORLD_D - 12.0 });
        }
        self.go(goal, true, 20.0).unwrap_or(Action::Idle)
    }

    /// Swing at an unrecognised figure taken for a danger.
    fn strike_figure(&mut self) -> Action {
        let me = self.me.pos;
        let Some(pos) = self.figures.iter().map(|f| f.pos).min_by(|a, b| a.dist(me).total_cmp(&b.dist(me))) else { return self.fail() };
        let reach = self.me.reach(false) - 8.0;
        if (pos.y - me.y).abs() > LANE_TOLERANCE - 6.0 || (pos.x - me.x).abs() > reach {
            let aim = Vec2::new(pos.x - sign(pos.x - me.x) * (reach - 8.0), pos.y);
            if let Some(a) = self.go(aim, false, 4.0) {
                return a;
            }
        }
        if (pos.x - me.x) * self.me.facing < 0.0 {
            return turn(pos.x - me.x);
        }
        self.cur.done = true;
        Action::Strike { heavy: false, at: None }
    }

    /// Fight one person. `cautious` (hit-and-back-off parts) gives ground after each blow.
    pub(crate) fn fight(&mut self, target: AgentId, cautious: bool) -> Action {
        let now = self.now;
        let me = self.me.pos;
        let Some(p) = self.person(target) else { return self.fail() };
        if !p.located || !p.alive() {
            return self.fail();
        }
        let stale = !p.in_view && p.age(now) >= 12;
        let pos = p.guess(now);
        let (dx, dy) = (pos.x - me.x, pos.y - me.y);
        let adx = dx.abs();
        let their = body_spec(p.body.unwrap_or(BodyType::Medium)).reach + strike_spec(false, p.armed_with()).reach_bonus;
        // Never aim to stand closer than two bodies can.
        let reach = (self.me.reach(false) - 6.0 - self.cur.closer.min(10.0)).max(2.0 * BODY_RADIUS + 4.0);
        let aligned = dy.abs() <= LANE_TOLERANCE - 4.0;
        let faces_me = !p.back_to(me);
        let doing = p.doing;
        let doing_since = p.doing_since;
        let in_view = p.in_view;
        let squared = p.squared;
        let down = p.down();
        let belief_age = p.age(now);
        let believed = p.pos;
        let ctx = self.ctx_of(target, p.pos, p.hand);
        let expects_blow = p.predicts(&ctx, |a| matches!(a, ActAtom::Does(Doing::WindingUp | Doing::WindingUpHeavy)));
        let expects_jump = p.predicts(&ctx, |a| a == ActAtom::Does(Doing::Airborne));
        let gates = self.gates;
        let in_their_reach = adx < their + 16.0 && dy.abs() < LANE_TOLERANCE + 6.0;

        if down {
            return Action::Idle;
        }
        // Defence. A wind-up is only ever seen late. If it was expected the guard is already going up;
        // if not, the surprise costs extra ticks, which against a quick blow is all the time there is.
        let winding = in_view && matches!(doing, Doing::WindingUp | Doing::WindingUpHeavy | Doing::Airborne) && faces_me;
        if winding && adx < their + 40.0 && gates.guard {
            if self.cur.windup_mark != doing_since {
                self.cur.windup_mark = doing_since;
                let expected = expects_blow || (doing == Doing::Airborne && expects_jump);
                let surprise = if expected { 0 } else { 4 + (self.feel.fear * 4.0) as Tick };
                self.cur.react_at = now + surprise;
            }
            if now >= self.cur.react_at {
                self.cur.flinch_at = now;
                return if dx * self.me.facing < 0.0 { turn(dx) } else { Action::Guard };
            }
        }
        // Betting ahead on a known habit: guard as they come into reach, stay planted against a jumper.
        if gates.guard && faces_me && in_view {
            let beat = now.saturating_sub(self.cur.since) % 30;
            if (expects_blow || gates.wary) && in_their_reach && squared && beat < 10 {
                return if dx * self.me.facing < 0.0 { turn(dx) } else { Action::Guard };
            }
            if expects_jump && adx < their + 90.0 && adx > reach && self.fight.tide(now) == Tide::Opening {
                return if dx * self.me.facing < 0.0 { turn(dx) } else { Action::Guard };
            }
        }
        // A weapon carried but not in hand comes out before the first blow.
        if self.me.held.is_none() && adx > their + 20.0 {
            if let Some(i) = self.me.pouch.iter().position(|c| c.is_some_and(|c| c.kind.is_weapon())) {
                return Action::Use { what: Carry::Pouch(i as u8) };
            }
        }
        if self.me.wind == Wind::Spent {
            // Nothing left to swing with: give ground behind a guard.
            return if in_their_reach && faces_me { Action::Guard } else { Action::Move { dx: -sign(dx), dy: 0.0, run: false } };
        }
        if cautious && now.saturating_sub(self.cur.last_strike) < 40 && self.cur.strikes > 0 {
            return if adx < their + 50.0 { Action::Move { dx: -sign(dx), dy: 0.0, run: false } } else { Action::Idle };
        }
        // Close in on where they are believed to be.
        if !aligned || adx > reach {
            let aim = Vec2::new(pos.x - sign(dx) * (reach - 8.0).max(2.0 * BODY_RADIUS + 1.0), pos.y);
            let run = adx > 150.0 && (gates.chase || doing != Doing::Running);
            if let Some(a) = self.go(aim, run, 3.0) {
                return a;
            }
        }
        if dx * self.me.facing < 0.0 {
            return turn(dx);
        }
        // The searching look is up before a blow can go at an empty place.
        if stale && !self.feel.bends(Bias::StaleBelief, now) {
            return Action::Idle;
        }
        // Micro-options settled at the last decision.
        if !faces_me && !gates.behind {
            return Action::Guard;
        }
        if doing == Doing::Bending && !gates.bending {
            return Action::Idle;
        }
        let crowded = self.talk.seen_hits.iter().any(|(_, on, t)| *on == target && now.saturating_sub(*t) < secs(2.0));
        if crowded && !gates.pile_on {
            return if adx < their + 30.0 { Action::Move { dx: -sign(dx), dy: 0.0, run: false } } else { Action::Idle };
        }
        if !self.fight.live(now) {
            self.fight = crate::Engagement { with: Some(target), since: now, ..Default::default() };
        }
        self.fight.with = Some(target);
        self.fight.last = now;
        self.fight.swings += 1;
        self.cur.strikes += 1;
        self.cur.last_strike = now;
        if stale {
            self.ev.push(MindEvent::StruckAt { target: Some(target), believed_pos: believed, belief_age });
        }
        let opening = matches!(doing, Doing::Reeling | Doing::Recovering | Doing::Bending | Doing::Eating | Doing::Resting | Doing::Talking) || !faces_me;
        Action::Strike { heavy: opening && in_view, at: Some(Target::Agent(target)) }
    }

    /// Carry out a spoken intent: get within earshot, say it once, and (for asks) wait a little for an answer.
    fn speak_intent(&mut self) -> Action {
        let now = self.now;
        let it = self.cur.opt.intent.clone();
        let to = it.toward;
        if self.cur.said_at != 0 {
            // Said. Demands, offers and asks wait for an answer; silence counts as a no.
            if now.saturating_sub(self.cur.said_at) > secs(5.0) {
                if let Some(o) = self.talk.sent.take() {
                    let watched = self.audience().0 >= 1.0;
                    let p = self.person_mut(o.to);
                    p.refused += 0.5;
                    self.talk.refused_by = Some((o.to, now));
                    if o.kind == SpeechKind::Offer {
                        self.talk.note_trade(o.good, o.want, false);
                    }
                    if watched {
                        self.slight_at = now;
                        self.slight_by = Some(o.to);
                        self.poke(Value::Face);
                    }
                    self.plan_answer(o.to, false);
                }
                self.cur.done = true;
            }
            return self.guard_or_idle();
        }
        let down = self.me.doing == Doing::Down;
        let mut loud = it.kind == IntentKind::CallHelp;
        if let Some(pos) = to.and_then(|a| self.person(a)).filter(|p| p.located).map(|p| p.pos) {
            let d = pos.dist(self.me.pos);
            if d > 170.0 && !down && it.kind != IntentKind::CallHelp {
                if let Some(a) = self.go(pos, d > 400.0, 150.0) {
                    return a;
                }
            }
            loud |= d > HEARING * 0.8;
        } else if to.is_some() && !matches!(it.kind, IntentKind::Yield | IntentKind::CallHelp) {
            return self.fail();
        }
        if now.saturating_sub(self.talk.last_say) <= SAY_TICKS {
            return self.guard_or_idle();
        }
        self.speak_now(loud)
    }

    /// Do the part I agreed to.
    fn take_part(&mut self) -> Action {
        let now = self.now;
        // The answer comes first: "yes" is said out loud to the one who asked.
        if self.cur.opt.re != 0 && self.cur.said_at == 0 {
            if now.saturating_sub(self.talk.last_say) <= SAY_TICKS {
                return Action::Idle;
            }
            let re = self.cur.opt.re;
            let asker = self.cur.opt.about;
            let Some(target) = self.cur.opt.intent.toward else { return self.fail() };
            let Some(role) = self.cur.opt.role.clone() else { return self.fail() };
            self.talk.inbox.retain(|m| m.utt != re);
            self.cur.said_at = now;
            let serves = self.cur.opt.intent.serves.unwrap_or(Value::Bond);
            self.plans.role = Some(Standing {
                plan: self.cur.opt.plan,
                role,
                target,
                asked_by: asker.unwrap_or(self.id),
                since: now,
                expires: now + self.params.day_ticks / 2,
                serves,
                sprung: false,
                phase: 0,
            });
            self.ev.push(MindEvent::PlanJoined { plan: self.cur.opt.plan, asked_by: asker.unwrap_or(self.id) });
            return self.say(SpeechAct::Accept { re }, asker, false, BarkTag::Accept, asker, None);
        }
        let Some(st) = self.plans.role.clone() else { return self.fail() };
        let target = st.target;
        let tpos = self.person(target).filter(|p| p.located).map(|p| p.guess(now));
        let me = self.me.pos;
        let sprung = st.sprung;
        let spring = |m: &mut Mind| {
            if let Some(r) = m.plans.role.as_mut() {
                if !r.sprung {
                    r.sprung = true;
                    m.ev.push(MindEvent::PlanSprung { plan: r.plan });
                    m.talk.queue(BarkTag::Sprung, Some(target), now);
                }
            }
        };
        match st.role {
            Role::WaitHidden { at, trigger } => {
                let Some(post) = self.place(at).map(|p| p.pos) else { return self.fail() };
                if sprung || self.triggered(trigger, target, post) {
                    spring(self);
                    return self.fight(target, false);
                }
                self.go(post, false, 8.0).unwrap_or(Action::Idle)
            }
            Role::PlaceBait { item, near } => {
                let Some(post) = self.place(near).map(|p| p.pos) else { return self.fail() };
                let spot = Vec2::new(post.x + 44.0, post.y.clamp(30.0, WORLD_D - 30.0));
                if st.phase == 0 {
                    let Some(c) = self.me.find(|c| c.kind == item) else {
                        self.plans.role = None;
                        return self.fail();
                    };
                    if let Some(a) = self.go(spot, false, 10.0) {
                        return a;
                    }
                    if let Some(r) = self.plans.role.as_mut() {
                        r.phase = 1;
                    }
                    return Action::Drop { what: c, into: None };
                }
                // Walk off and leave it lying.
                let off = Vec2::new(spot.x + if me.x >= spot.x { 240.0 } else { -240.0 }, spot.y);
                self.go(off, false, 30.0).unwrap_or(Action::Idle)
            }
            Role::HoldGround { at } => {
                let Some(post) = self.place(at).map(|p| p.pos) else { return self.fail() };
                match self.go(post, false, 40.0) {
                    Some(a) => a,
                    None => self.hold(),
                }
            }
            Role::Screen { protect } => {
                let Some(ward) = self.person(protect).filter(|p| p.located).map(|p| p.pos) else { return self.fail() };
                match tpos {
                    Some(t) if t.dist(ward) < 130.0 => {
                        spring(self);
                        self.fight(target, false)
                    }
                    Some(t) => {
                        let between = ward.add(t.sub(ward).norm().scale(45.0));
                        self.go(between, false, 14.0).unwrap_or_else(|| self.hold())
                    }
                    None => self.go(ward, false, 60.0).unwrap_or(Action::Idle),
                }
            }
            Role::Harass => match tpos {
                Some(_) => {
                    spring(self);
                    self.fight(target, true)
                }
                None => Action::Idle,
            },
            Role::Brace => {
                // Stay planted, guard up, and punish the landing.
                let Some(t) = tpos else { return Action::Idle };
                let doing = self.person(target).map(|p| p.doing).unwrap_or(Doing::Idle);
                if matches!(doing, Doing::Recovering | Doing::Reeling) && t.dist(me) < self.me.reach(true) + 10.0 {
                    spring(self);
                    return self.fight(target, false);
                }
                if t.dist(me) < 200.0 {
                    return if (t.x - me.x) * self.me.facing < 0.0 { turn(t.x - me.x) } else { Action::Guard };
                }
                Action::Idle
            }
            Role::Flank { side } => {
                let Some(t) = tpos else { return Action::Idle };
                if sprung || self.triggered(Trigger::TargetEngaged, target, me) {
                    spring(self);
                    return self.fight(target, false);
                }
                let goal = Vec2::new(t.x + side as f32 * 110.0, if t.y > WORLD_D * 0.5 { t.y - 50.0 } else { t.y + 50.0 });
                self.go(goal, false, 24.0).unwrap_or(Action::Idle)
            }
            Role::Parley { offer, want } => {
                let Some(t) = tpos else { return Action::Idle };
                if let Some(a) = self.go(t, false, 150.0) {
                    return a;
                }
                if now.saturating_sub(self.talk.last_say) <= SAY_TICKS {
                    return Action::Idle;
                }
                self.plans.role = None;
                self.cur.done = true;
                self.talk.sent = Some(crate::talk::Outgoing { to: target, kind: SpeechKind::Offer, good: offer, want, at: now });
                self.say(SpeechAct::Offer { give: offer, want }, Some(target), false, BarkTag::Offer, Some(target), None)
            }
            Role::Lookout { block, side } => {
                let x = (block as f32 + if side > 0 { 1.0 } else { 0.0 }) * BLOCK_W - side as f32 * 90.0;
                let post = Vec2::new(x, WORLD_D * 0.5);
                if let Some(a) = self.go(post, false, 30.0) {
                    return a;
                }
                let seen = self.person(target).is_some_and(|p| p.in_view);
                if seen && !sprung && now.saturating_sub(self.talk.last_say) > SAY_TICKS {
                    if let Some(r) = self.plans.role.as_mut() {
                        r.sprung = true;
                    }
                    return self.say(SpeechAct::Warn { about: target }, Some(st.asked_by), true, BarkTag::Warning, Some(target), None);
                }
                if side as f32 * self.me.facing < 0.0 {
                    return turn(side as f32);
                }
                Action::Idle
            }
            Role::Deny { at } => {
                // Get to the supply first and empty it.
                let Some((post, empty)) = self.place(at).map(|p| (p.pos, p.empty_day == Some(self.amb.day))) else { return self.fail() };
                if let Some(a) = self.go(post, true, GRAB_REACH - 3.0) {
                    return a;
                }
                if !empty && self.me.cash >= COIN_PRICE && self.me.free_slots() > 0 {
                    return Action::Grab { from: GrabFrom::Fixture(at) };
                }
                self.hold()
            }
        }
    }

    /// Whether the moment a part was waiting for has come. Judged from where the target is believed to be
    /// and what they are known to do: ahead of the act, not after seeing it.
    fn triggered(&self, trigger: Trigger, target: AgentId, post: Vec2) -> bool {
        let now = self.now;
        let Some(p) = self.person(target).filter(|p| p.located && p.age(now) < secs(8.0)) else { return false };
        let pos = p.guess(now);
        match trigger {
            Trigger::Expect(Doing::Bending) => self.things.iter().any(|t| t.pos.dist(pos) < 110.0) && pos.dist(post) < 320.0,
            Trigger::Expect(Doing::Airborne) => pos.dist(self.me.pos) < 220.0,
            Trigger::Expect(Doing::Eating | Doing::Resting) => {
                pos.dist(post) < 260.0 && (matches!(p.doing, Doing::Eating | Doing::Resting) || (p.has_food && p.vel.len() < 0.5))
            }
            Trigger::Expect(_) => pos.dist(post) < 160.0,
            Trigger::TargetPasses => pos.dist(post) < 140.0,
            Trigger::TargetEngaged => (p.squared || matches!(p.doing, Doing::Striking | Doing::Reeling | Doing::Guarding)) && pos.dist(self.me.pos) < 280.0,
            Trigger::OnSignal => self.plans.signal_at > 0 && now.saturating_sub(self.plans.signal_at) < secs(4.0),
        }
    }
}
