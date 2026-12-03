//! world — the street's physics and its ledger (docs/DESIGN.md §2). The only thing that changes world state.
//!
//! Every body is handled alike: nothing in this crate knows which one a person steers.
//! Minds never see anything here except through `self_sense`, `felt` and `percepts_into`.

mod dawn;
mod fight;
mod gen;
mod hands;
mod sense;
mod state;
mod step;
#[cfg(test)]
mod tests;
mod tune;

use contract::*;
use serde::{Deserialize, Serialize};
use state::{Act, Motor, Trace, TraceKind};
/// The few rule numbers a truth-side picture of the street needs (what a swing reaches, what can be made out).
pub use tune::{ARC_BACK, BLOWS_HEARD, CRASH_HEARD, FIXTURE_PAD, GETUP_HEALTH, ITEM_SIGHT, REST_HEAL_MAX_HUNGER, REST_HEAL_PER_DAY};
use truth::{EventKind, LedgerEvent};

#[derive(Clone, Debug)]
pub struct WorldConfig {
    pub seed: u64,
    pub n_npcs: u32,
    pub pop_cap: u32,
    pub day_ticks: Tick,
    pub scarcity: f32,
    pub gravity_wells: bool,
}

impl From<&truth::SimConfig> for WorldConfig {
    fn from(c: &truth::SimConfig) -> Self {
        WorldConfig {
            seed: c.seed,
            n_npcs: c.n_npcs,
            pop_cap: c.pop_cap,
            day_ticks: c.day_ticks,
            scarcity: c.scarcity,
            gravity_wells: c.gravity_wells,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BodyTruth {
    pub id: AgentId,
    pub body: BodyType,
    pub pos: Vec2,
    pub z: f32,
    pub facing: f32,
    /// 0..1 of this build's full health.
    pub health: f32,
    pub stamina: f32,
    pub hunger: f32,
    pub doing: Doing,
    /// Progress through the current activity, 0..1.
    pub doing_t: f32,
    pub posture: Posture,
    pub held: Option<ItemId>,
    /// Kept packed: filled slots come first.
    pub pouch: [Option<ItemId>; 3],
    pub cash: u32,
    pub in_doorway: Option<FixtureId>,
    pub squared: bool,
    pub alive: bool,
    pub left: bool,
    pub since_hit: u32,
    pub arrived: Tick,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Place {
    Ground(Vec2),
    Hand(AgentId),
    Pouch(AgentId, u8),
    Stash(FixtureId),
    Gone,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemTruth {
    pub id: ItemId,
    pub kind: ItemKind,
    pub place: Place,
    pub opens: Option<FixtureId>,
    pub wear: Wear,
    pub cash: u32,
    /// For food and scraps: the dawn it came in with.
    pub born: Tick,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureTruth {
    pub id: FixtureId,
    pub kind: FixtureKind,
    pub pos: Vec2,
    pub gives: Option<ItemKind>,
    pub price: Option<u32>,
    pub stock: u32,
    pub cash: u32,
    pub broken: bool,
    pub occupant: Option<AgentId>,
    pub hits: u32,
}

/// Where all the cash is. Cash that ever entered the street must equal the sum of the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Census {
    /// Includes the dead; excludes bodies that went through the gate.
    pub cash_on_bodies: u64,
    pub cash_on_ground: u64,
    /// Machines, lockboxes and the gate box.
    pub cash_in_fixtures: u64,
    /// Carried out through the gate.
    pub cash_left: u64,
    /// Everything that ever came onto the street: generation plus what later arrivals carried in.
    pub cash_total_at_start: u64,
    pub items_live: u32,
}

impl Census {
    pub fn balanced(&self) -> bool {
        self.cash_on_bodies + self.cash_on_ground + self.cash_in_fixtures + self.cash_left == self.cash_total_at_start
    }
}

/// A swing in progress, for drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrikeTruth {
    pub heavy: bool,
    pub air: bool,
    /// The fallen body this swing is winding up over.
    pub finishing: Option<AgentId>,
}

/// How one body sees another right now, by the same rules as `percepts_into`, plus what an unbroken
/// view lets anyone keep: a figure whose face was made out stays that person until it leaves view.
/// Truth-side: for drawing and checks, never for minds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Unseen,
    /// A figure with no name to it: too far, too dark, or only sensed close behind.
    Unrecognised,
    Recognised,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    seed: u64,
    pop_cap: u32,
    day_ticks: Tick,
    scarcity: f32,
    gravity_wells: bool,
    root: Rng,
    tick: Tick,
    raining: bool,
    weather_next: Tick,
    weather_n: u32,
    toll: u32,
    /// Ascending id. `motors` runs parallel.
    bodies: Vec<BodyTruth>,
    motors: Vec<Motor>,
    /// Ascending id; items that are gone are dropped at the end of the step.
    items: Vec<ItemTruth>,
    /// Landed blows per weapon.
    uses: Vec<(ItemId, u32)>,
    /// Ids are 1..=len in order.
    fixtures: Vec<FixtureTruth>,
    events: Vec<LedgerEvent>,
    events_returned: bool,
    traces: Vec<Trace>,
    stepping: bool,
    next_item: u32,
    next_utterance: u64,
    next_agent: u32,
    cash_in: u64,
    cash_out: u64,
}

impl World {
    pub fn tick(&self) -> Tick {
        self.tick
    }
    pub fn day_ticks(&self) -> Tick {
        self.day_ticks
    }
    pub fn raining(&self) -> bool {
        self.raining
    }
    pub fn toll(&self) -> u32 {
        self.toll
    }
    /// Ascending. Includes the fallen; excludes the dead and whoever went through the gate.
    pub fn living(&self) -> Vec<AgentId> {
        self.bodies.iter().filter(|b| b.alive && !b.left).map(|b| b.id).collect()
    }
    /// Blows that landed on `who` during the last step.
    pub fn felt(&self, who: AgentId) -> &[Felt] {
        self.bi(who).map(|i| self.motors[i].felt.as_slice()).unwrap_or(&[])
    }
    pub fn body(&self, id: AgentId) -> Option<&BodyTruth> {
        self.bi(id).map(|i| &self.bodies[i])
    }
    /// Includes the dead and the departed.
    pub fn bodies(&self) -> &[BodyTruth] {
        &self.bodies
    }
    pub fn items(&self) -> &[ItemTruth] {
        &self.items
    }
    pub fn fixtures(&self) -> &[FixtureTruth] {
        &self.fixtures
    }
    pub fn census(&self) -> Census {
        let on_ground = |it: &&ItemTruth| it.kind == ItemKind::Cash && matches!(it.place, Place::Ground(_));
        Census {
            cash_on_bodies: self.bodies.iter().filter(|b| !b.left).map(|b| b.cash as u64).sum(),
            cash_on_ground: self.items.iter().filter(on_ground).map(|it| it.cash as u64).sum(),
            cash_in_fixtures: self.fixtures.iter().map(|f| f.cash as u64).sum(),
            cash_left: self.cash_out,
            cash_total_at_start: self.cash_in,
            items_live: self.items.iter().filter(|it| it.kind != ItemKind::Cash && it.place != Place::Gone).count() as u32,
        }
    }
    /// Events since the last step began (generation and `spawn_body` events wait here until a step returns them).
    pub fn events(&self) -> &[LedgerEvent] {
        &self.events
    }
    /// Whether `id` lies knocked out: down, and unable to rise until its health is back above `GETUP_HEALTH`.
    pub fn knocked_out(&self, id: AgentId) -> bool {
        self.bi(id).is_some_and(|i| self.present(i) && self.motors[i].down.is_some_and(|d| d.out) && self.bodies[i].health < GETUP_HEALTH)
    }
    /// The swing `id` is in the middle of, if any.
    pub fn strike_in_progress(&self, id: AgentId) -> Option<StrikeTruth> {
        let i = self.bi(id)?;
        match &self.motors[i].act {
            Act::Swing(s) => Some(StrikeTruth {
                heavy: s.heavy,
                air: s.air,
                finishing: match s.aim {
                    state::Aim::Finish(a) => Some(a),
                    _ => None,
                },
            }),
            _ => None,
        }
    }

    // ---- shared helpers ----

    fn bi(&self, id: AgentId) -> Option<usize> {
        self.bodies.binary_search_by_key(&id, |b| b.id).ok()
    }
    fn ii(&self, id: ItemId) -> Option<usize> {
        self.items.binary_search_by_key(&id, |it| it.id).ok()
    }
    fn fi(&self, id: FixtureId) -> Option<usize> {
        let i = id.0.checked_sub(1)? as usize;
        (i < self.fixtures.len()).then_some(i)
    }
    fn present(&self, i: usize) -> bool {
        self.bodies[i].alive && !self.bodies[i].left
    }
    fn emit(&mut self, kind: EventKind) {
        self.events.push(LedgerEvent { tick: self.tick, kind });
    }
    fn trace(&mut self, pos: Vec2, kind: TraceKind) {
        let seen_from = if self.stepping { self.tick + 1 } else { self.tick };
        self.traces.push(Trace { seen_from, pos, kind });
    }
    /// Record something that could be seen. `close` = only readable at hand-reading distance.
    fn sight(&mut self, pos: Vec2, event: Witnessed, close: bool) {
        self.trace(pos, TraceKind::Sight { event, close });
    }
    /// The action did nothing: tell the ledger and the body.
    fn refuse(&mut self, i: usize, verb: Verb, why: Refusal) {
        self.motors[i].refused = Some(why);
        let by = self.bodies[i].id;
        self.emit(EventKind::Refused { by, verb, why });
    }
    fn mint(&mut self, kind: ItemKind, place: Place, opens: Option<FixtureId>, cash: u32, born: Tick) -> ItemId {
        let id = ItemId(self.next_item);
        self.next_item += 1;
        self.items.push(ItemTruth { id, kind, place, opens, wear: Wear::Good, cash, born });
        id
    }
    fn kind_of(&self, item: ItemId) -> Option<ItemKind> {
        self.ii(item).map(|i| self.items[i].kind)
    }
    fn has_room(&self, b: usize) -> bool {
        self.bodies[b].held.is_none() || self.bodies[b].pouch.iter().any(|s| s.is_none())
    }
    /// Put an item on a body: the hand first (or the pouch first), then the other. False if there is no room.
    fn stow(&mut self, b: usize, item: ItemId, pouch_first: bool) -> bool {
        let who = self.bodies[b].id;
        let slot = self.bodies[b].pouch.iter().position(|s| s.is_none());
        let hand_free = self.bodies[b].held.is_none();
        let place = match slot {
            Some(k) if pouch_first || !hand_free => {
                self.bodies[b].pouch[k] = Some(item);
                Place::Pouch(who, k as u8)
            }
            _ if hand_free => {
                self.bodies[b].held = Some(item);
                Place::Hand(who)
            }
            _ => return false,
        };
        if let Some(i) = self.ii(item) {
            self.items[i].place = place;
        }
        true
    }
    fn carried(&self, b: usize, what: Carry) -> Option<ItemId> {
        match what {
            Carry::Hand => self.bodies[b].held,
            Carry::Pouch(k) => self.bodies[b].pouch.get(k as usize).copied().flatten(),
            Carry::Cash(_) => None,
        }
    }
    /// Everything a body carries: the hand, then the pouch in slot order.
    fn carried_ids(&self, b: usize) -> Vec<ItemId> {
        self.bodies[b].held.into_iter().chain(self.bodies[b].pouch.iter().flatten().copied()).collect()
    }
    /// Take an item off a body, keeping the pouch packed. The caller gives the item its new place.
    fn unhand(&mut self, b: usize, item: ItemId) {
        if self.bodies[b].held == Some(item) {
            self.bodies[b].held = None;
            return;
        }
        let who = self.bodies[b].id;
        let mut pouch = self.bodies[b].pouch;
        let Some(k) = pouch.iter().position(|s| *s == Some(item)) else { return };
        pouch.copy_within(k + 1.., k);
        pouch[POUCH_SLOTS - 1] = None;
        self.bodies[b].pouch = pouch;
        for (j, id) in pouch.iter().enumerate() {
            if let Some(i) = id.and_then(|id| self.ii(id)) {
                self.items[i].place = Place::Pouch(who, j as u8);
            }
        }
    }
    fn holds_key(&self, b: usize, fixture: FixtureId) -> bool {
        self.carried_ids(b).into_iter().filter_map(|id| self.ii(id)).any(|i| self.items[i].kind == ItemKind::Key && self.items[i].opens == Some(fixture))
    }
    /// The dawn of the current day.
    fn today(&self) -> Tick {
        self.tick - self.tick % self.day_ticks
    }
}
