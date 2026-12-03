//! Light counters kept up as the street runs: enough for the short checks and the debug layer.
//! Truth-side only. Nothing here is ever shown to a mind.

use contract::*;
use serde::{Deserialize, Serialize};
use truth::{DeathCause, EventKind, GameOver, LedgerEvent};
use world::World;

/// Every ledger event kind, in the order counts are printed.
pub const EVENT_NAMES: [&str; 31] = [
    "Spawned", "Placed", "Hit", "Whiff", "Feinted", "Downed", "Finished", "Died", "GotUp", "Starved", "Healed", "Picked", "Looted",
    "Dropped", "Gave", "Bought", "Scavenged", "Stashed", "Retrieved", "Consumed", "Spoiled", "ItemBroke", "FixtureHit", "BrokeOpen",
    "Restocked", "Said", "PaidToll", "Left", "Refused", "WeatherChanged", "DayBegan",
];

pub const SOURCES: [MindSource; 5] = [MindSource::Local, MindSource::JevLive, MindSource::JevCache, MindSource::ClaudeLive, MindSource::Template];

/// A demand still counts as the reason for a hand-over this long after it was spoken.
const DEMAND_HOLDS: Tick = 300;
/// A blow on someone who struck another this recently is stepping in.
const STEP_IN_WINDOW: Tick = 150;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Telemetry {
    /// Ledger events by kind, in `EVENT_NAMES` order.
    pub events: [u64; 31],
    /// Changes of intent by what was chosen (`IntentKind::ALL` order) and by where the verdicts came from.
    pub decisions: [u64; 32],
    pub by_source: [u64; 5],
    /// Fast-source answers that reached a mind, by what became of them (`AnswerFate::ALL` order).
    pub answers: [u64; 3],
    /// Deliberation results applied, by source (`SOURCES` order).
    pub deliberations: [u64; 5],
    pub dilemmas: u64,
    /// How many times each bias switched on (`Bias::ALL` order).
    pub biases: [u64; 7],
    /// Speech acts by kind (`SpeechKind::ALL` order).
    pub speech: [u64; 13],
    pub refusals: [u64; 8],
    pub gives: u64,
    /// Hand-overs to someone who had just asked for it; and how many of those went from the weaker body to the stronger.
    pub gives_after_demand: u64,
    pub gives_up_the_slope: u64,
    /// A blow on someone who had just struck a third person.
    pub stepped_in: u64,
    /// A blow on someone who had earlier handed the striker something.
    pub struck_a_giver: u64,
    pub rumours_told: u64,
    pub rumours_retold: u64,
    pub plans_made: u64,
    pub plans_joined: u64,
    pub plans_sprung: u64,
    pub lessons: u64,
    pub names_coined: u64,
    pub deceived: u64,
    pub swings_at_nothing: u64,
    pub deaths_finished: u64,
    pub deaths_starved: u64,
    /// (day, people alive not counting the one at the keyboard) at each dawn.
    pub dawn_population: Vec<(u32, u32)>,
    /// The youngest look ever handed to a mind, in ticks. `Tick::MAX` until one has been.
    pub min_delay: Tick,
    pub cash_ok: bool,
    pub ticks: u64,
    pub ended: Option<(GameOver, Tick)>,
    /// How the street treats the body at the keyboard: things said to it, things put to it that can be
    /// answered (a demand, an offer, a request), and blows landed on it.
    pub said_to_player: u64,
    pub put_to_player: u64,
    pub blows_on_player: u64,
    // Short working memory behind the counters above.
    demands: Vec<(AgentId, AgentId, Tick)>,
    blows: Vec<(AgentId, AgentId, Tick)>,
    step_ins: Vec<(AgentId, AgentId, Tick)>,
    /// (giver, receiver) pairs seen so far, sorted.
    gifts: Vec<(AgentId, AgentId)>,
}

impl Default for Telemetry {
    fn default() -> Self {
        Telemetry {
            events: [0; 31],
            decisions: [0; 32],
            by_source: [0; 5],
            answers: [0; 3],
            deliberations: [0; 5],
            dilemmas: 0,
            biases: [0; 7],
            speech: [0; 13],
            refusals: [0; 8],
            gives: 0,
            gives_after_demand: 0,
            gives_up_the_slope: 0,
            stepped_in: 0,
            struck_a_giver: 0,
            rumours_told: 0,
            rumours_retold: 0,
            plans_made: 0,
            plans_joined: 0,
            plans_sprung: 0,
            lessons: 0,
            names_coined: 0,
            deceived: 0,
            swings_at_nothing: 0,
            deaths_finished: 0,
            deaths_starved: 0,
            dawn_population: Vec::new(),
            min_delay: Tick::MAX,
            cash_ok: true,
            ticks: 0,
            ended: None,
            said_to_player: 0,
            put_to_player: 0,
            blows_on_player: 0,
            demands: Vec::new(),
            blows: Vec::new(),
            step_ins: Vec::new(),
            gifts: Vec::new(),
        }
    }
}

pub fn source_index(s: MindSource) -> usize {
    SOURCES.iter().position(|x| *x == s).unwrap_or(0)
}

fn speech_index(k: SpeechKind) -> usize {
    SpeechKind::ALL.iter().position(|x| *x == k).unwrap_or(0)
}

const REFUSALS: [Refusal; 8] =
    [Refusal::OutOfReach, Refusal::HandsFull, Refusal::NoCoin, Refusal::Empty, Refusal::Locked, Refusal::Busy, Refusal::Occupied, Refusal::Nothing];

/// How much a body could bring to a fight right now: build, health, and whether it is armed.
fn might(world: &World, id: AgentId) -> f32 {
    let Some(b) = world.body(id) else { return 0.0 };
    let spec = body_spec(b.body);
    let armed = b.held.and_then(|h| world.items().iter().find(|it| it.id == h)).is_some_and(|it| it.kind.is_weapon());
    spec.max_health * spec.strength * b.health * if armed { 1.4 } else { 1.0 }
}

impl Telemetry {
    pub fn event_count(&self, name: &str) -> u64 {
        EVENT_NAMES.iter().position(|n| *n == name).map_or(0, |i| self.events[i])
    }

    pub fn refusal_counts(&self) -> Vec<(Refusal, u64)> {
        REFUSALS.iter().copied().zip(self.refusals.iter().copied()).collect()
    }

    /// One ledger event. `world` is the street just after the step that produced it.
    pub fn on_event(&mut self, e: &LedgerEvent, world: &World, player: Option<AgentId>) {
        if let Some(i) = EVENT_NAMES.iter().position(|n| *n == e.kind.name()) {
            self.events[i] += 1;
        }
        let now = e.tick;
        match &e.kind {
            EventKind::Said { by, speech, .. } => {
                self.speech[speech_index(speech.act.kind())] += 1;
                if player.is_some() && speech.to == player {
                    self.said_to_player += 1;
                    if matches!(speech.act.kind(), SpeechKind::Demand | SpeechKind::Offer | SpeechKind::Ask) {
                        self.put_to_player += 1;
                    }
                }
                match &speech.act {
                    SpeechAct::Demand { .. } => {
                        if let Some(to) = speech.to {
                            self.demands.retain(|d| now.saturating_sub(d.2) < DEMAND_HOLDS && !(d.0 == *by && d.1 == to));
                            self.demands.push((*by, to, now));
                        }
                    }
                    SpeechAct::Tell { retells, .. } => {
                        self.rumours_told += 1;
                        if retells.is_some() {
                            self.rumours_retold += 1;
                        }
                    }
                    _ => {}
                }
            }
            EventKind::Gave { by, to, .. } => {
                self.gives += 1;
                if self.demands.iter().any(|d| d.0 == *to && d.1 == *by && now.saturating_sub(d.2) < DEMAND_HOLDS) {
                    self.gives_after_demand += 1;
                    if might(world, *by) < might(world, *to) {
                        self.gives_up_the_slope += 1;
                    }
                }
                if let Err(i) = self.gifts.binary_search(&(*by, *to)) {
                    self.gifts.insert(i, (*by, *to));
                }
            }
            EventKind::Hit { by, on, .. } => {
                if Some(*on) == player {
                    self.blows_on_player += 1;
                }
                self.blows.retain(|b| now.saturating_sub(b.2) < STEP_IN_WINDOW);
                self.step_ins.retain(|b| now.saturating_sub(b.2) < 2 * STEP_IN_WINDOW);
                // `on` lately struck someone else, and has not been trading blows with `by`.
                let third = self.blows.iter().any(|b| b.0 == *on && b.1 != *by);
                let own_fight = self.blows.iter().any(|b| (b.0 == *on && b.1 == *by) || (b.0 == *by && b.1 == *on));
                if third && !own_fight && !self.step_ins.iter().any(|s| s.0 == *by && s.1 == *on) {
                    self.stepped_in += 1;
                    self.step_ins.push((*by, *on, now));
                }
                if self.gifts.binary_search(&(*on, *by)).is_ok() {
                    self.struck_a_giver += 1;
                }
                self.blows.push((*by, *on, now));
            }
            EventKind::Died { who, cause } => {
                match cause {
                    DeathCause::Finished => self.deaths_finished += 1,
                    DeathCause::Starvation => self.deaths_starved += 1,
                }
                if Some(*who) == player && self.ended.is_none() {
                    self.ended = Some((GameOver::Died, now));
                }
            }
            EventKind::Left { who, .. } => {
                if Some(*who) == player && self.ended.is_none() {
                    self.ended = Some((GameOver::ThroughTheGate, now));
                }
            }
            EventKind::Refused { why, .. } => {
                if let Some(i) = REFUSALS.iter().position(|r| r == why) {
                    self.refusals[i] += 1;
                }
            }
            EventKind::DayBegan { day } => {
                let living = world.living().into_iter().filter(|id| Some(*id) != player).count() as u32;
                self.dawn_population.push((*day, living));
            }
            _ => {}
        }
    }

    pub fn on_mind_event(&mut self, e: &MindEvent) {
        match e {
            MindEvent::Decided(t) => {
                if let Some(o) = t.options.get(t.chosen as usize) {
                    self.decisions[o.kind as usize] += 1;
                }
                self.by_source[source_index(t.source)] += 1;
                if t.dilemma.is_some() {
                    self.dilemmas += 1;
                }
            }
            MindEvent::Reconsidered { fate, .. } => self.answers[*fate as usize] += 1,
            MindEvent::BiasOn { bias, .. } => self.biases[bias.index()] += 1,
            MindEvent::PlanMade { .. } => self.plans_made += 1,
            MindEvent::PlanJoined { .. } => self.plans_joined += 1,
            MindEvent::PlanSprung { .. } => self.plans_sprung += 1,
            MindEvent::Learned(_) => self.lessons += 1,
            MindEvent::Named { .. } => self.names_coined += 1,
            MindEvent::Deceived { .. } => self.deceived += 1,
            MindEvent::StruckAt { .. } => self.swings_at_nothing += 1,
            _ => {}
        }
    }
}
