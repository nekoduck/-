//! The lossy projection (§2.5): the only way anything gets from the street into a head.
//! Reading it never changes the world, and its noise is a stateless hash of (observer, target, time).

use crate::state::*;
use crate::tune::*;
use crate::{Place, World};
use contract::*;

// Salts that keep unrelated noise draws apart.
const BLOB_SALT: u64 = 0xB10B;
const ITEM_SALT: u64 = 0x17E3;
const CASH_SALT: u64 = 0xCA54;
const VOICE_SALT: u64 = 0x501CE;
const SOUND_SALT: u64 = 0x5011D;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Zone {
    /// In the half-plane the body faces, within sight.
    Front,
    /// Close behind: a presence is sensed, nothing more.
    Rear,
}

/// How well one body can see and hear at this moment.
struct Eyes {
    pos: Vec2,
    facing: f32,
    sight: f32,
    rear: f32,
    recognise: f32,
    /// Rest dulls everything by this factor.
    dull: f32,
    /// Position error per unit of distance right now.
    blur: f32,
}

impl Eyes {
    fn zone(&self, p: Vec2) -> Option<(Zone, f32)> {
        let d = self.pos.dist(p);
        if (p.x - self.pos.x) * self.facing >= 0.0 && d <= self.sight {
            Some((Zone::Front, d))
        } else if d <= self.rear {
            Some((Zone::Rear, d))
        } else {
            None
        }
    }
}

impl World {
    fn eyes(&self, o: usize) -> Eyes {
        let b = &self.bodies[o];
        let night = is_night(phase_of(self.tick, self.day_ticks));
        let dull = if b.doing == Doing::Resting { REST_SENSE_FACTOR } else { 1.0 };
        let wet = if self.raining { SIGHT_RAIN_FACTOR } else { 1.0 };
        Eyes {
            pos: b.pos,
            facing: b.facing,
            sight: if night { SIGHT_NIGHT } else { SIGHT_DAY } * wet * dull,
            rear: REAR_SENSE * dull,
            recognise: if night { RECOGNISE_NIGHT } else { RECOGNISE_DAY },
            dull,
            blur: POS_NOISE_PER_DIST * if night { NIGHT_NOISE } else { 1.0 } * if self.raining { RAIN_NOISE } else { 1.0 },
        }
    }

    /// Whether these eyes can make out body `t` at all: someone in a doorway only from close by,
    /// the long dead not at all.
    fn spot(&self, e: &Eyes, t: usize) -> Option<(Zone, f32)> {
        let b = &self.bodies[t];
        if b.left || self.motors[t].died_at.is_some_and(|at| self.tick > at + CORPSE_SEEN_DAYS * self.day_ticks) {
            return None;
        }
        e.zone(b.pos).filter(|&(_, d)| b.in_doorway.is_none() || d <= DOORWAY_REVEAL_DIST)
    }

    pub fn visibility(&self, observer: AgentId, target: AgentId) -> crate::Visibility {
        let (Some(o), Some(t)) = (self.bi(observer).filter(|&o| self.present(o)), self.bi(target)) else {
            return crate::Visibility::Unseen;
        };
        let e = self.eyes(o);
        match self.spot(&e, t) {
            _ if o == t => crate::Visibility::Recognised,
            None => crate::Visibility::Unseen,
            Some((Zone::Front, d)) if d <= e.recognise => crate::Visibility::Recognised,
            // A face made out earlier stays known for as long as the figure has not left view.
            Some(_) if self.motors[o].view.iter().any(|v| v.who == target && v.known) => crate::Visibility::Recognised,
            Some(_) => crate::Visibility::Unrecognised,
        }
    }

    /// Keep track of who has had whom in unbroken view, and since when.
    pub(crate) fn refresh_view(&mut self) {
        for o in 0..self.bodies.len() {
            if !self.present(o) {
                self.motors[o].view.clear();
                continue;
            }
            let e = self.eyes(o);
            let mut view = Vec::with_capacity(self.motors[o].view.len() + 1);
            for t in (0..self.bodies.len()).filter(|&t| t != o) {
                let Some((zone, d)) = self.spot(&e, t) else { continue };
                let who = self.bodies[t].id;
                let old = self.motors[o].view.iter().find(|v| v.who == who);
                let face = zone == Zone::Front && d <= e.recognise;
                view.push(InView { who, since: old.map_or(self.tick, |v| v.since), known: face || old.is_some_and(|v| v.known) });
            }
            self.motors[o].view = view;
        }
    }

    /// Whether an action sent now would be taken up by the next step.
    fn free_next(&self, i: usize) -> bool {
        let (m, now) = (&self.motors[i], self.tick);
        let up = m.down.is_none_or(|d| now >= d.until && (!d.out || self.bodies[i].health >= GETUP_HEALTH));
        let landed = m.air.is_none_or(|a| a.t + 1 >= JUMP_TICKS);
        let done = match &m.act {
            Act::None => true,
            Act::Swing(s) => s.t + 1 >= s.windup + s.active + s.recover,
            Act::Reel { until } => now >= *until,
            Act::Bend { .. } | Act::Use { .. } => false,
        };
        up && landed && done && now >= m.say_until
    }

    /// How a body feels to itself: steps, not numbers. Cheap; meant for every tick.
    pub fn self_sense(&self, who: AgentId) -> SelfSense {
        let Some(i) = self.bi(who) else {
            // Nobody by that id: the senses of a body that is not there.
            return SelfSense {
                id: who,
                pos: Vec2::ZERO,
                facing: 1.0,
                body: BodyType::Medium,
                condition: Condition::Critical,
                wind: Wind::Spent,
                hunger: HungerFeel::Starving,
                held: None,
                pouch: Vec::new(),
                cash: 0,
                doing: Doing::Down,
                in_doorway: None,
                free: false,
                squared: false,
                sight: 0.0,
                rear_sense: 0.0,
                hearing: 0.0,
                refused: None,
            };
        };
        let (b, m, e) = (&self.bodies[i], &self.motors[i], self.eyes(i));
        let carried = |id: ItemId| self.ii(id).map(|ix| CarriedItem { id, kind: self.items[ix].kind, opens: self.items[ix].opens, wear: self.items[ix].wear });
        let step = |v: f32, marks: &[f32]| marks.iter().filter(|m| v < **m).count();
        SelfSense {
            id: who,
            pos: b.pos,
            facing: b.facing,
            body: b.body,
            condition: [Condition::Fresh, Condition::Bruised, Condition::Hurt, Condition::Bad, Condition::Critical][step(b.health, &CONDITION_STEPS)],
            wind: [Wind::Fresh, Wind::Winded, Wind::Spent][step(b.stamina, &WIND_STEPS)],
            hunger: [HungerFeel::Starving, HungerFeel::Hungry, HungerFeel::Peckish, HungerFeel::Full][step(b.hunger, &HUNGER_STEPS)],
            held: b.held.and_then(carried),
            pouch: b.pouch.iter().flatten().filter_map(|id| carried(*id)).collect(),
            cash: b.cash,
            doing: b.doing,
            in_doorway: b.in_doorway,
            free: self.present(i) && self.free_next(i),
            squared: b.squared,
            sight: e.sight,
            rear_sense: e.rear,
            hearing: HEARING * e.dull,
            refused: m.refused,
        }
    }

    /// One look around for `who`, written into `out`. Holds the events of the last `SENSE_EVERY` steps,
    /// so an observer sampled every `SENSE_EVERY` ticks is handed each event exactly once.
    pub fn percepts_into(&self, who: AgentId, out: &mut Percepts) {
        out.tick = self.tick;
        out.seen.clear();
        out.items.clear();
        out.fixtures.clear();
        out.heard.clear();
        out.witnessed.clear();
        out.noises.clear();
        let phase = phase_of(self.tick, self.day_ticks);
        out.ambient = Ambient { raining: self.raining, night: is_night(phase), dawn: is_dawn(phase), day: day_of(self.tick, self.day_ticks), phase, block: 0 };
        let Some(o) = self.bi(who).filter(|&o| self.present(o)) else { return };
        let e = self.eyes(o);
        out.ambient.block = block_of(e.pos.x);
        let epoch = self.tick / SENSE_EVERY;
        let jitter = |key: u32, salt: u64, p: Vec2, amp: f32| {
            let (nx, ny) = hash_noise(self.seed ^ salt, who.0, key, epoch);
            Vec2::new((p.x + nx * amp).clamp(0.0, WORLD_W), (p.y + ny * amp * 0.5).clamp(0.0, WORLD_D))
        };
        let by_place = |a: Vec2, b: Vec2| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y));

        // People. `faces`: those this observer can put a name to right now. `figures`: every body it can see.
        let mut faces = vec![who];
        let mut figures = vec![who];
        for t in (0..self.bodies.len()).filter(|&t| t != o) {
            let Some((zone, d)) = self.spot(&e, t) else { continue };
            let b = &self.bodies[t];
            let front = zone == Zone::Front;
            let face = front && d <= e.recognise;
            let read = front && d <= READ_HANDS;
            figures.push(b.id);
            if face {
                faces.push(b.id);
            }
            let since = self.motors[o].view.iter().find(|v| v.who == b.id).map_or(self.tick, |v| v.since);
            let key_marks = |id: ItemId| self.ii(id).filter(|&ix| self.items[ix].kind == ItemKind::Key).and_then(|ix| self.items[ix].opens);
            out.seen.push(SeenAgent {
                id: face.then_some(b.id),
                blob: hash4(self.seed ^ BLOB_SALT, who.0, b.id.0, since) as u32,
                pos: jitter(b.id.0, 0, b.pos, e.blur * d),
                facing: b.facing,
                body: b.body,
                posture: b.posture,
                doing: read.then_some(b.doing),
                hand: match b.held.and_then(|id| self.kind_of(id)) {
                    None => HandSeen::Empty,
                    Some(k) if read => HandSeen::Holding(k),
                    Some(_) => HandSeen::Something,
                },
                keys: if front && d <= READ_MARK { self.carried_ids(t).into_iter().filter_map(key_marks).collect() } else { Vec::new() },
                in_doorway: b.in_doorway,
                squared: b.squared,
            });
        }
        // By where they appear to stand, so the order says nothing about who they are.
        out.seen.sort_by(|a, b| by_place(a.pos, b.pos).then(a.blob.cmp(&b.blob)));

        // Things on the ground: ahead and not too far, or right at the feet.
        for it in &self.items {
            let Place::Ground(p) = it.place else { continue };
            let d = e.pos.dist(p);
            let ahead = d <= ITEM_SIGHT && e.zone(p).is_some_and(|(z, _)| z == Zone::Front);
            if !(ahead || d <= GRAB_REACH) {
                continue;
            }
            let (sure, mark) = (d <= ITEM_ID_DIST, d <= READ_MARK);
            let cash = if it.kind != ItemKind::Cash || sure {
                it.cash
            } else {
                let (nx, _) = hash_noise(self.seed ^ CASH_SALT, who.0, it.id.0, epoch);
                ((it.cash as f32 * (1.0 + ROUGH_CASH * nx)).round() as u32).max(1)
            };
            out.items.push(SeenItem {
                id: sure.then_some(it.id),
                kind: it.kind,
                pos: jitter(it.id.0, ITEM_SALT, p, e.blur * d),
                cash,
                opens: it.opens.filter(|_| mark),
                wear: (mark && it.kind.is_weapon()).then_some(it.wear),
            });
        }
        out.items.sort_by(|a, b| by_place(a.pos, b.pos));

        for f in &self.fixtures {
            let Some((zone, d)) = e.zone(f.pos) else { continue };
            let hint = |n: u32| match n {
                0 => StockHint::Empty,
                n if n <= STOCK_LOW => StockHint::Low,
                _ => StockHint::Plenty,
            };
            let stock = match f.kind {
                _ if d > LOOK_INSIDE => StockHint::Unknown,
                FixtureKind::Vending | FixtureKind::Dumpster | FixtureKind::ClinicBox => hint(f.stock),
                FixtureKind::Stash if self.holds_key(o, f.id) => hint(f.cash + self.items.iter().filter(|it| it.place == Place::Stash(f.id)).count() as u32),
                _ => StockHint::Unknown,
            };
            let tell = match f.kind {
                // A shadow in the doorway, for whoever is facing it.
                FixtureKind::Doorway => f.occupant.is_some() && zone == Zone::Front && d <= DOORWAY_TELL_DIST,
                // A lockbox stands open while someone has a hand in it.
                FixtureKind::Stash => self.motors.iter().any(|m| matches!(m.act, Act::Bend { what: GrabFrom::Fixture(x), .. } if x == f.id)),
                _ => false,
            };
            out.fixtures.push(SeenFixture { id: f.id, kind: f.kind, pos: f.pos, gives: f.gives, price: f.price, stock, broken: f.broken, tell });
        }

        // What happened lately: speech, things done in plain sight, noises.
        for tr in &self.traces {
            if tr.seen_from > self.tick || self.tick >= tr.seen_from + SENSE_EVERY {
                continue;
            }
            let d = e.pos.dist(tr.pos);
            match &tr.kind {
                TraceKind::Voice { utterance, by, speech } => {
                    let mine = *by == who;
                    let carries = if speech.loud { SHOUT_RANGE } else { HEARING } * e.dull;
                    if !mine && d > carries {
                        continue;
                    }
                    out.heard.push(Heard {
                        utterance: *utterance,
                        speech: speech.clone(),
                        from: faces.contains(by).then_some(*by),
                        pos: if mine { tr.pos } else { jitter(by.0, VOICE_SALT, tr.pos, VOICE_NOISE * d) },
                        addressed_to_me: speech.to == Some(who),
                    });
                }
                TraceKind::Crash => {
                    if d <= CRASH_HEARD * e.dull {
                        out.noises.push(Noise { kind: NoiseKind::Crash, pos: jitter(tr.seen_from as u32, SOUND_SALT, tr.pos, SOUND_NOISE * d) });
                    }
                }
                TraceKind::Sight { event, close } => {
                    let [first, second] = parties(event);
                    if first == Some(who) || second == Some(who) {
                        // Its own doings, and what is done to it, it knows in full.
                        out.witnessed.push(Sighting { pos: tr.pos, event: event.clone() });
                        continue;
                    }
                    // Seen only if the spot is in view and at least one of those involved is visible there.
                    let gone = matches!(event, Witnessed::Left { .. });
                    let shows = gone || [first, second].iter().flatten().any(|id| figures.contains(id));
                    let readable = e.zone(tr.pos).filter(|_| shows).is_some_and(|(z, d)| !*close || (z == Zone::Front && d <= READ_HANDS));
                    if readable {
                        let key = first.map_or(0, |id| id.0);
                        let name = |id: AgentId| (faces.contains(&id) || (gone && d <= e.recognise)).then_some(id);
                        let mut event = relabel(event, &name);
                        if let Witnessed::Hit { with, .. } = &mut event {
                            // Too far to tell what was in the hand that struck.
                            *with = with.filter(|_| d <= READ_HANDS);
                        }
                        out.witnessed.push(Sighting { pos: jitter(key, 0, tr.pos, e.blur * d), event });
                    } else if matches!(event, Witnessed::Hit { .. }) && d <= BLOWS_HEARD * e.dull {
                        let key = first.map_or(0, |id| id.0);
                        out.noises.push(Noise { kind: NoiseKind::Blows, pos: jitter(key, SOUND_SALT, tr.pos, SOUND_NOISE * d) });
                    }
                }
            }
        }

        // Footsteps of whoever is moving out of sight.
        for t in (0..self.bodies.len()).filter(|&t| t != o && self.present(t)) {
            let b = &self.bodies[t];
            let carries = match self.motors[t].gait {
                Gait::Run => RUN_STEPS_HEARD,
                Gait::Walk => WALK_STEPS_HEARD,
                Gait::Still => continue,
            } * e.dull;
            let d = e.pos.dist(b.pos);
            if d <= carries && !figures.contains(&b.id) {
                out.noises.push(Noise { kind: NoiseKind::Steps, pos: jitter(b.id.0, SOUND_SALT, b.pos, SOUND_NOISE * d) });
            }
        }
    }
}

/// The (up to two) bodies an event involves: the doer first.
fn parties(ev: &Witnessed) -> [Option<AgentId>; 2] {
    match *ev {
        Witnessed::Hit { by, on, .. } => [by, on],
        Witnessed::Downed { who, by } | Witnessed::Finished { who, by } => [by, who],
        Witnessed::Looted { by, from, .. } => [by, from],
        Witnessed::Gave { by, to, .. } => [by, to],
        Witnessed::Whiff { by }
        | Witnessed::Feinted { by }
        | Witnessed::Took { by, .. }
        | Witnessed::Dropped { by, .. }
        | Witnessed::Stashed { by, .. }
        | Witnessed::BrokeOpen { by, .. } => [by, None],
        Witnessed::Died { who } | Witnessed::GotUp { who } | Witnessed::Ate { who, .. } | Witnessed::Arrived { who } | Witnessed::Left { who } => [who, None],
    }
}

/// The same event with every identity passed through `name` (which blanks those the observer cannot tell).
fn relabel(ev: &Witnessed, name: &dyn Fn(AgentId) -> Option<AgentId>) -> Witnessed {
    let n = |id: Option<AgentId>| id.and_then(name);
    match ev.clone() {
        Witnessed::Hit { by, on, heavy, with, blocked, from_behind, on_was_bending, airborne } => {
            Witnessed::Hit { by: n(by), on: n(on), heavy, with, blocked, from_behind, on_was_bending, airborne }
        }
        Witnessed::Whiff { by } => Witnessed::Whiff { by: n(by) },
        Witnessed::Feinted { by } => Witnessed::Feinted { by: n(by) },
        Witnessed::Downed { who, by } => Witnessed::Downed { who: n(who), by: n(by) },
        Witnessed::Finished { who, by } => Witnessed::Finished { who: n(who), by: n(by) },
        Witnessed::Died { who } => Witnessed::Died { who: n(who) },
        Witnessed::GotUp { who } => Witnessed::GotUp { who: n(who) },
        Witnessed::Looted { by, from, what } => Witnessed::Looted { by: n(by), from: n(from), what },
        Witnessed::Gave { by, to, what } => Witnessed::Gave { by: n(by), to: n(to), what },
        Witnessed::Took { by, what, from_fixture } => Witnessed::Took { by: n(by), what, from_fixture },
        Witnessed::Dropped { by, what } => Witnessed::Dropped { by: n(by), what },
        Witnessed::Stashed { by, fixture } => Witnessed::Stashed { by: n(by), fixture },
        Witnessed::Ate { who, what } => Witnessed::Ate { who: n(who), what },
        Witnessed::BrokeOpen { by, fixture } => Witnessed::BrokeOpen { by: n(by), fixture },
        Witnessed::Arrived { who } => Witnessed::Arrived { who: n(who) },
        Witnessed::Left { who } => Witnessed::Left { who: n(who) },
    }
}
