//! Scripted players, for screenshots and short checks. Each one reads what a person at the keyboard could
//! read (their own body, the people and things in view, the hints and menus on screen) and answers with
//! key presses. They go through the same controller as a person: none of them ever writes an `Action`.

use crate::player::{carry_for, Player};
use crate::Sim;
use contract::*;
use truth::{PlayerInput, Press};
use world::{BodyTruth, Place, Visibility, World};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum BotKind {
    /// Tries every control once.
    Tour,
    /// Walks east, buys food when hungry, eats, keeps out of fights.
    Shopper,
    /// Takes any weapon in view and fights whoever is nearest.
    Rusher,
    /// Stands and guards.
    Watcher,
}

impl BotKind {
    pub fn name(self) -> &'static str {
        match self {
            BotKind::Tour => "tour",
            BotKind::Shopper => "shopper",
            BotKind::Rusher => "rusher",
            BotKind::Watcher => "watcher",
        }
    }
}

impl std::str::FromStr for BotKind {
    type Err = String;
    fn from_str(s: &str) -> Result<BotKind, String> {
        match s {
            "tour" => Ok(BotKind::Tour),
            "shopper" => Ok(BotKind::Shopper),
            "rusher" => Ok(BotKind::Rusher),
            "watcher" => Ok(BotKind::Watcher),
            other => Err(format!("unknown bot '{other}' (tour, shopper, rusher, watcher)")),
        }
    }
}

/// The tour, one control at a time.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum Step {
    Walk,
    Run,
    Jump,
    Light,
    Heavy,
    Guard,
    Buy,
    Drop,
    PickUp,
    Eat,
    Tab,
    GiveCoin,
    Say,
    Answer,
    Done,
}

impl Step {
    fn name(self) -> &'static str {
        match self {
            Step::Walk => "walk",
            Step::Run => "run",
            Step::Jump => "jump",
            Step::Light => "light strike",
            Step::Heavy => "heavy strike",
            Step::Guard => "guard",
            Step::Buy => "buy",
            Step::Drop => "drop",
            Step::PickUp => "pick up",
            Step::Eat => "eat",
            Step::Tab => "tab",
            Step::GiveCoin => "give coin",
            Step::Say => "say",
            Step::Answer => "answer",
            Step::Done => "done",
        }
    }
    fn next(self) -> Step {
        match self {
            Step::Walk => Step::Run,
            Step::Run => Step::Jump,
            Step::Jump => Step::Light,
            Step::Light => Step::Heavy,
            Step::Heavy => Step::Guard,
            Step::Guard => Step::Buy,
            Step::Buy => Step::Drop,
            Step::Drop => Step::PickUp,
            Step::PickUp => Step::Eat,
            Step::Eat => Step::Tab,
            Step::Tab => Step::GiveCoin,
            Step::GiveCoin => Step::Say,
            Step::Say => Step::Answer,
            Step::Answer | Step::Done => Step::Done,
        }
    }
    /// How long the tour stays on a control before moving on without it.
    fn patience(self) -> Tick {
        match self {
            Step::Walk | Step::Run | Step::Guard => 30,
            Step::Jump | Step::Light => 26,
            Step::Heavy => 40,
            Step::Drop | Step::PickUp | Step::Eat => 150,
            // Sold out everywhere means waiting for the next dawn.
            Step::Buy => 12_000,
            Step::Tab | Step::GiveCoin | Step::Say => 2400,
            // People put things to a stranger when they are short themselves: that can take most of a day.
            Step::Answer => 13_500,
            Step::Done => Tick::MAX,
        }
    }
}

pub(crate) struct Bot {
    kind: BotKind,
    rng: Rng,
    step: Step,
    /// When the current step of the tour began, and when a key last went down in it.
    since: Tick,
    pressed_at: Option<Tick>,
    /// What the body carried when the step began (to tell that a key did something).
    carried: usize,
    cash: u32,
    /// Machines and bins found empty today.
    empty: Vec<FixtureId>,
    /// Which way a rusher with nobody in view is walking.
    heading: f32,
}

/// What the person at the keyboard has in front of them this tick.
struct Screen<'a> {
    world: &'a World,
    p: &'a Player,
    me: SelfSense,
    now: Tick,
}

fn press(p: Press) -> PlayerInput {
    PlayerInput { press: Some(p), ..PlayerInput::default() }
}

fn hold(dir: Vec2, run: bool) -> PlayerInput {
    PlayerInput { dir, run, ..PlayerInput::default() }
}

impl Screen<'_> {
    /// Living people in view, nearest first.
    fn people(&self) -> Vec<&BodyTruth> {
        let mut v: Vec<&BodyTruth> = self
            .world
            .bodies()
            .iter()
            .filter(|b| b.id != PLAYER && b.alive && !b.left && self.world.visibility(PLAYER, b.id) != Visibility::Unseen)
            .collect();
        v.sort_by(|a, b| self.me.pos.dist(a.pos).total_cmp(&self.me.pos.dist(b.pos)).then(a.id.cmp(&b.id)));
        v
    }

    fn carries(&self, kind: ItemKind) -> Option<Carry> {
        carry_for(&self.me, Good::Items { kind, n: 1 })
    }

    fn carried(&self) -> usize {
        self.me.pouch.len() + usize::from(self.me.held.is_some())
    }

    /// Walk (or run) to a spot, stepping round anyone standing in the way. Still once there.
    fn go(&self, to: Vec2, run: bool, near: f32) -> PlayerInput {
        let me = self.me.pos;
        if me.dist(to) <= near {
            return PlayerInput::default();
        }
        let dir = to.sub(me).norm();
        let in_the_way = self.people().into_iter().find(|b| {
            let rel = b.pos.sub(me);
            let along = rel.x * dir.x + rel.y * dir.y;
            let across = (rel.x * dir.y - rel.y * dir.x).abs();
            // Only someone the walk would really run into: a body a full two radii off the line is passed, not met.
            along > 0.0 && along < 3.0 * BODY_RADIUS && across < 2.0 * BODY_RADIUS && b.pos.dist(to) > near
        });
        match in_the_way {
            // Past them on whichever side has more street.
            Some(b) => {
                let side = if b.pos.y > me.y || b.pos.y > WORLD_D - 3.0 * BODY_RADIUS { -1.0 } else { 1.0 };
                let side = if me.y < 3.0 * BODY_RADIUS { 1.0 } else { side };
                hold(Vec2::new(dir.x * 0.4, side).norm(), run)
            }
            None => hold(dir, run),
        }
    }

    /// Stand where one is without settling into rest (rest dulls sight and hearing): shift the feet now and then.
    fn stay_awake(&self) -> PlayerInput {
        if self.now % 40 == 0 {
            hold(Vec2::new(self.me.facing, 0.0), false)
        } else {
            PlayerInput::default()
        }
    }

    /// The nearest fixture of a kind that has not been found empty today.
    fn nearest(&self, kind: FixtureKind, skip: &[FixtureId]) -> Option<(FixtureId, Vec2)> {
        self.world
            .fixtures()
            .iter()
            .filter(|f| f.kind == kind && !skip.contains(&f.id))
            .map(|f| (self.me.pos.dist(f.pos), f.id, f.pos))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|f| (f.1, f.2))
    }

    /// Someone in view is swinging at this body from within reach.
    fn blow_coming(&self) -> bool {
        self.people().iter().any(|b| {
            let swinging = matches!(b.doing, Doing::WindingUp | Doing::WindingUpHeavy | Doing::Striking);
            let at_me = (self.me.pos.x - b.pos.x) * b.facing >= 0.0 && (self.me.pos.y - b.pos.y).abs() <= LANE_TOLERANCE + 6.0;
            swinging && at_me && self.me.pos.dist(b.pos) <= body_spec(b.body).reach + 40.0
        })
    }

    /// Something lying in view, nearest first.
    fn on_ground(&self, want: impl Fn(ItemKind) -> bool) -> Option<Vec2> {
        self.world
            .items()
            .iter()
            .filter_map(|it| match it.place {
                Place::Ground(pos) if want(it.kind) && Player::sees_spot(&self.me, pos, false) && self.me.pos.dist(pos) <= world::ITEM_SIGHT => Some(pos),
                _ => None,
            })
            .min_by(|a, b| self.me.pos.dist(*a).total_cmp(&self.me.pos.dist(*b)))
    }

    /// Go to a machine or bin and take from it. `Err` when the hint on screen says there is nothing to be had.
    fn take_from(&self, fixture: FixtureId, pos: Vec2) -> Result<PlayerInput, ()> {
        match self.world.grab_preview(PLAYER) {
            Some((GrabFrom::Fixture(f), None)) if f == fixture => Ok(if self.me.free { press(Press::Grab) } else { PlayerInput::default() }),
            Some((GrabFrom::Fixture(f), Some(Refusal::Empty | Refusal::NoCoin))) if f == fixture => Err(()),
            Some((GrabFrom::Fixture(f), Some(Refusal::HandsFull))) if f == fixture => Ok(press(Press::Drop)),
            // Something lies in the way: pick it up.
            Some((GrabFrom::Item(_), None)) if self.me.pos.dist(pos) <= GRAB_REACH => Ok(if self.me.free { press(Press::Grab) } else { PlayerInput::default() }),
            _ => Ok(self.go(pos, false, 4.0)),
        }
    }
}

impl Bot {
    pub(crate) fn new(kind: BotKind, rng: Rng) -> Bot {
        Bot { kind, rng, step: Step::Walk, since: 0, pressed_at: None, carried: 0, cash: 0, empty: Vec::new(), heading: 1.0 }
    }

    /// The control the tour is on.
    pub(crate) fn stage(&self) -> Option<&'static str> {
        (self.kind == BotKind::Tour).then(|| self.step.name())
    }

    /// This tick's keys.
    pub(crate) fn drive(&mut self, sim: &Sim) -> PlayerInput {
        let world = &sim.world;
        let Some(p) = sim.player.as_ref().filter(|p| p.over.is_none() && world.body(PLAYER).is_some_and(|b| b.alive && !b.left)) else {
            return PlayerInput::default();
        };
        let now = world.tick();
        let s = Screen { world, p, me: world.self_sense(PLAYER), now };
        if now % world.day_ticks() == 0 {
            self.empty.clear();
        }
        match self.kind {
            BotKind::Tour => self.tour(&s),
            BotKind::Shopper => self.shopper(&s),
            BotKind::Rusher => self.rusher(&s),
            BotKind::Watcher => PlayerInput { guard: true, ..PlayerInput::default() },
        }
    }

    // ---- shopper ----

    fn shopper(&mut self, s: &Screen) -> PlayerInput {
        let me = &s.me;
        if s.blow_coming() {
            return PlayerInput { guard: true, ..PlayerInput::default() };
        }
        // Struck a moment ago: get away from whoever is nearest.
        if s.p.fight_at.is_some_and(|t| s.now.saturating_sub(t) < 90) {
            if let Some(b) = s.people().first() {
                let away = if me.pos.x >= b.pos.x { 1.0 } else { -1.0 };
                return hold(Vec2::new(away, 0.0), true);
            }
        }
        // Asked for something by someone within arm's reach: hand it over rather than fight about it.
        let asked = s.p.pending.iter().any(|q| {
            q.kind == SpeechKind::Demand && q.owed().and_then(|g| carry_for(me, g)).is_some() && world_dist(s, q.from) <= GIVE_REACH
        });
        if asked {
            return press(Press::Give);
        }
        let hungry = me.hunger >= HungerFeel::Hungry;
        let food = s.carries(ItemKind::Food).or(s.carries(ItemKind::Scraps));
        if hungry && food.is_some() {
            return press(Press::Use);
        }
        if hungry {
            // A machine while there are coins, a bin when there are none.
            let kind = if me.cash > 0 { FixtureKind::Vending } else { FixtureKind::Dumpster };
            if let Some((f, pos)) = s.nearest(kind, &self.empty) {
                match s.take_from(f, pos) {
                    Ok(input) => return input,
                    Err(()) => self.empty.push(f),
                }
            }
        }
        if let Some(pos) = s.on_ground(|k| k == ItemKind::Cash).filter(|pos| me.pos.dist(*pos) <= 160.0) {
            if me.pos.dist(pos) <= GRAB_REACH - 6.0 && me.free {
                return press(Press::Grab);
            }
            return s.go(pos, false, 2.0);
        }
        // Otherwise east, to the gate, and through it once the toll is in hand.
        match s.nearest(FixtureKind::Gate, &[]) {
            Some((_, pos)) if me.pos.dist(pos) <= GRAB_REACH - 4.0 => {
                if me.cash >= s.world.toll() && me.free {
                    press(Press::Grab)
                } else {
                    PlayerInput::default()
                }
            }
            Some((_, pos)) => s.go(pos, false, 4.0),
            None => PlayerInput::default(),
        }
    }

    // ---- rusher ----

    fn rusher(&mut self, s: &Screen) -> PlayerInput {
        let me = &s.me;
        if me.hunger >= HungerFeel::Hungry && (s.carries(ItemKind::Food).is_some() || s.carries(ItemKind::Scraps).is_some()) {
            return press(Press::Use);
        }
        let armed = me.held.is_some_and(|c| c.kind.is_weapon());
        if !armed {
            if let Some(pos) = s.on_ground(|k| k.is_weapon()) {
                if me.pos.dist(pos) <= GRAB_REACH - 6.0 {
                    return if me.free { press(Press::Grab) } else { PlayerInput::default() };
                }
                return s.go(pos, true, 2.0);
            }
        }
        let Some(foe) = s.people().first().copied() else {
            // Nobody in view: up the street, and back again from either end.
            if me.pos.x > WORLD_W - 80.0 {
                self.heading = -1.0;
            } else if me.pos.x < 80.0 {
                self.heading = 1.0;
            }
            return hold(Vec2::new(self.heading, 0.0), false);
        };
        let weapon = me.held.filter(|c| c.kind.is_weapon()).map(|c| c.kind);
        let reach = body_spec(me.body).reach + strike_spec(false, weapon).reach_bonus;
        let (dx, dy) = (foe.pos.x - me.pos.x, foe.pos.y - me.pos.y);
        let in_lane = dy.abs() <= LANE_TOLERANCE * 0.7;
        if in_lane && dx.abs() <= reach * 0.9 {
            if dx * me.facing < 0.0 {
                // Turn to face them.
                return hold(Vec2::new(dx.signum(), 0.0), false);
            }
            if !me.free || me.wind == Wind::Spent {
                // Mid-swing, or out of breath: nothing to press until the body is ready again.
                return PlayerInput::default();
            }
            let heavy = foe.posture == Posture::Down || self.rng.chance(0.3);
            return press(if heavy { Press::Heavy } else { Press::Light });
        }
        // Close in along their lane, stopping just inside reach. Running is for long gaps and fresh legs.
        let stand = Vec2::new(foe.pos.x - dx.signum() * reach * 0.7, foe.pos.y);
        s.go(stand, me.pos.dist(foe.pos) > 160.0 && me.wind == Wind::Fresh, 3.0)
    }

    // ---- the tour ----

    fn advance(&mut self, s: &Screen) {
        self.step = self.step.next();
        self.since = s.now;
        self.pressed_at = None;
        self.carried = s.carried();
        self.cash = s.me.cash;
    }

    /// Press a key once per `every` ticks while the step lasts.
    fn tap(&mut self, s: &Screen, key: Press, every: Tick) -> PlayerInput {
        if self.pressed_at.is_some_and(|t| s.now < t + every) {
            return PlayerInput::default();
        }
        self.pressed_at = Some(s.now);
        press(key)
    }

    fn tour(&mut self, s: &Screen) -> PlayerInput {
        let me = &s.me;
        if self.since == 0 {
            self.since = s.now;
            self.carried = s.carried();
            self.cash = me.cash;
        }
        let waited = s.now.saturating_sub(self.since);
        if waited >= self.step.patience() {
            self.advance(s);
            return PlayerInput::default();
        }
        // Whatever the step, a blow on its way is met with a guard.
        if s.blow_coming() && !matches!(self.step, Step::Jump | Step::Light | Step::Heavy) {
            return PlayerInput { guard: true, ..PlayerInput::default() };
        }
        let east = Vec2::new(1.0, 0.0);
        match self.step {
            Step::Walk => hold(east, false),
            Step::Run => hold(east, true),
            Step::Jump => self.tap(s, Press::Jump, 60),
            Step::Light => self.tap(s, Press::Light, 60),
            Step::Heavy => self.tap(s, Press::Heavy, 60),
            Step::Guard => PlayerInput { guard: true, ..PlayerInput::default() },
            Step::Buy => {
                if s.carries(ItemKind::Food).is_some() {
                    self.advance(s);
                    return PlayerInput::default();
                }
                let Some((f, pos)) = s.nearest(FixtureKind::Vending, &self.empty) else {
                    // Every machine is sold out: be standing at one when the dawn delivery comes.
                    return match s.nearest(FixtureKind::Vending, &[]) {
                        Some((_, pos)) if me.pos.dist(pos) > GRAB_REACH - 8.0 => s.go(pos, false, GRAB_REACH - 10.0),
                        _ => s.stay_awake(),
                    };
                };
                match s.take_from(f, pos) {
                    Ok(input) => input,
                    Err(()) => {
                        self.empty.push(f);
                        PlayerInput::default()
                    }
                }
            }
            Step::Drop => {
                if s.carried() < self.carried {
                    self.advance(s);
                    return PlayerInput::default();
                }
                self.tap(s, Press::Drop, 30)
            }
            Step::PickUp => {
                if s.carried() > self.carried {
                    self.advance(s);
                    return PlayerInput::default();
                }
                self.tap(s, Press::Grab, 30)
            }
            Step::Eat => {
                if s.carried() < self.carried {
                    self.advance(s);
                    return PlayerInput::default();
                }
                self.tap(s, Press::Use, 40)
            }
            Step::Tab => {
                if self.pressed_at.is_some_and(|t| s.now > t + 3) {
                    self.advance(s);
                    return PlayerInput::default();
                }
                // Tab means something once two people are near enough to tell apart.
                if s.p.candidates(s.world, me).len() >= 2 {
                    return self.tap(s, Press::CycleTarget, 60);
                }
                self.seek_company(s)
            }
            Step::GiveCoin => {
                if me.cash < self.cash {
                    self.advance(s);
                    return PlayerInput::default();
                }
                match s.p.target.and_then(|t| s.world.body(t)) {
                    Some(b) if me.pos.dist(b.pos) <= GIVE_REACH - 6.0 => self.tap(s, Press::GiveCoin, 30),
                    Some(b) => s.go(b.pos, me.pos.dist(b.pos) > 150.0, GIVE_REACH - 10.0),
                    None => self.seek_company(s),
                }
            }
            Step::Say => {
                if self.pressed_at.is_some_and(|t| s.now > t + SAY_TICKS) {
                    self.advance(s);
                    return PlayerInput::default();
                }
                if s.p.target.is_none() {
                    return self.seek_company(s);
                }
                // Read the menu and pick something civil if it is there.
                let pick = [SpeechKind::Offer, SpeechKind::Pledge, SpeechKind::Tell]
                    .iter()
                    .find_map(|k| s.p.menu.iter().position(|m| m.kind == *k))
                    .unwrap_or(0);
                self.tap(s, Press::Say(pick as u8), 90)
            }
            Step::Answer => {
                if self.pressed_at.is_some_and(|t| s.now > t + SAY_TICKS) {
                    self.advance(s);
                    return PlayerInput::default();
                }
                // The first two menu entries answer whatever was last put to the player: yes, then no.
                let asked = s.p.pending.iter().any(|q| q.answerable());
                let answer = s.p.menu.first().is_some_and(|m| m.kind == SpeechKind::Accept);
                if asked && answer {
                    return self.tap(s, Press::Say(0), 90);
                }
                self.seek_company(s)
            }
            Step::Done => PlayerInput::default(),
        }
    }

    /// Stand near the nearest person in view who is on their feet, facing them and awake; with nobody in
    /// view, walk up the street and back.
    fn seek_company(&mut self, s: &Screen) -> PlayerInput {
        match s.people().into_iter().find(|b| b.posture != Posture::Down) {
            Some(b) if s.me.pos.dist(b.pos) > 70.0 => s.go(b.pos, false, 60.0),
            Some(b) if (b.pos.x - s.me.pos.x) * s.me.facing < 0.0 => hold(Vec2::new((b.pos.x - s.me.pos.x).signum(), 0.0), false),
            Some(_) => s.stay_awake(),
            None => {
                if s.me.pos.x > WORLD_W - 80.0 {
                    self.heading = -1.0;
                } else if s.me.pos.x < 80.0 {
                    self.heading = 1.0;
                }
                hold(Vec2::new(self.heading, 0.0), false)
            }
        }
    }
}

fn world_dist(s: &Screen, id: AgentId) -> f32 {
    s.world.body(id).map_or(f32::MAX, |b| s.me.pos.dist(b.pos))
}
