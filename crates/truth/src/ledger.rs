//! The hard-truth event log. Every change of world state is one of these.
//! Note what is absent: there is no "tribute", "trade", "alliance" or "betrayal" event.
//! Those exist only as patterns that minds and the telemetry read into Give / Say / Hit.

use contract::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerEvent {
    pub tick: Tick,
    pub kind: EventKind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum EventKind {
    Spawned { who: AgentId, body: BodyType, pos: Vec2, cash: u32, items: Vec<(ItemId, ItemKind)> },
    /// An item or a pile of cash came to lie on the ground (street generation, spills).
    Placed { item: ItemId, kind: ItemKind, cash: u32, pos: Vec2 },
    Hit {
        by: AgentId,
        on: AgentId,
        heavy: bool,
        with: Option<ItemKind>,
        blocked: bool,
        damage: f32,
        from_behind: bool,
        target_was_bending: bool,
        airborne: bool,
    },
    Whiff { by: AgentId, at: Vec2 },
    Feinted { by: AgentId },
    Downed { who: AgentId, by: Option<AgentId> },
    Finished { who: AgentId, by: AgentId },
    Died { who: AgentId, cause: DeathCause },
    GotUp { who: AgentId },
    /// Summed and emitted at most once a second per body.
    Starved { who: AgentId, damage: f32 },
    /// Summed and emitted at most once a second per body.
    Healed { who: AgentId, amount: f32, cause: HealCause },
    Picked { by: AgentId, item: ItemId, kind: ItemKind, cash: u32 },
    Looted { by: AgentId, from: AgentId, item: Option<ItemId>, kind: ItemKind, cash: u32 },
    Dropped { by: AgentId, item: Option<ItemId>, kind: ItemKind, cash: u32, pos: Vec2 },
    Gave { by: AgentId, to: AgentId, item: Option<ItemId>, kind: ItemKind, cash: u32 },
    /// A coin went into a machine and a thing came out (the item id is minted here).
    Bought { by: AgentId, fixture: FixtureId, item: ItemId, kind: ItemKind, paid: u32 },
    Scavenged { by: AgentId, fixture: FixtureId, item: ItemId, kind: ItemKind },
    Stashed { by: AgentId, fixture: FixtureId, item: Option<ItemId>, kind: ItemKind, cash: u32 },
    Retrieved { by: AgentId, fixture: FixtureId, item: Option<ItemId>, kind: ItemKind, cash: u32 },
    Consumed { by: AgentId, item: ItemId, kind: ItemKind },
    /// Food went to scraps (`to = Some(Scraps)`) or scraps rotted away (`to = None`).
    Spoiled { item: ItemId, from: ItemKind, to: Option<ItemKind> },
    ItemBroke { item: ItemId, kind: ItemKind, held_by: Option<AgentId> },
    FixtureHit { by: AgentId, fixture: FixtureId },
    BrokeOpen { by: AgentId, fixture: FixtureId, cash_spilled: u32 },
    Restocked { fixture: FixtureId, kind: ItemKind, count: u32 },
    Said { utterance: u64, by: AgentId, speech: Speech, pos: Vec2 },
    PaidToll { by: AgentId, fixture: FixtureId, paid: u32 },
    /// Went through the gate, taking this with them.
    Left { who: AgentId, cash: u32, items: Vec<(ItemId, ItemKind)> },
    /// An action that did nothing, and why.
    Refused { by: AgentId, verb: Verb, why: Refusal },
    WeatherChanged { raining: bool },
    DayBegan { day: u32 },
}

impl EventKind {
    pub fn name(&self) -> &'static str {
        match self {
            EventKind::Spawned { .. } => "Spawned",
            EventKind::Placed { .. } => "Placed",
            EventKind::Hit { .. } => "Hit",
            EventKind::Whiff { .. } => "Whiff",
            EventKind::Feinted { .. } => "Feinted",
            EventKind::Downed { .. } => "Downed",
            EventKind::Finished { .. } => "Finished",
            EventKind::Died { .. } => "Died",
            EventKind::GotUp { .. } => "GotUp",
            EventKind::Starved { .. } => "Starved",
            EventKind::Healed { .. } => "Healed",
            EventKind::Picked { .. } => "Picked",
            EventKind::Looted { .. } => "Looted",
            EventKind::Dropped { .. } => "Dropped",
            EventKind::Gave { .. } => "Gave",
            EventKind::Bought { .. } => "Bought",
            EventKind::Scavenged { .. } => "Scavenged",
            EventKind::Stashed { .. } => "Stashed",
            EventKind::Retrieved { .. } => "Retrieved",
            EventKind::Consumed { .. } => "Consumed",
            EventKind::Spoiled { .. } => "Spoiled",
            EventKind::ItemBroke { .. } => "ItemBroke",
            EventKind::FixtureHit { .. } => "FixtureHit",
            EventKind::BrokeOpen { .. } => "BrokeOpen",
            EventKind::Restocked { .. } => "Restocked",
            EventKind::Said { .. } => "Said",
            EventKind::PaidToll { .. } => "PaidToll",
            EventKind::Left { .. } => "Left",
            EventKind::Refused { .. } => "Refused",
            EventKind::WeatherChanged { .. } => "WeatherChanged",
            EventKind::DayBegan { .. } => "DayBegan",
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub enum DeathCause {
    Finished,
    Starvation,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub enum HealCause {
    Rest,
    Medkit,
}
