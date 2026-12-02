//! The hard-truth event log. Every change of world state is one of these.
//! Note what is absent: there is no "tribute", "trade", "alliance" or "betrayal" event.
//! Those exist only as patterns that minds and the telemetry read into Give / Say / Hit.

use crate::action::*;
use crate::basics::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerEvent {
    pub tick: Tick,
    pub kind: EventKind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum EventKind {
    Spawned { who: AgentId, body: BodyType, pos: Vec2 },
    Hit { by: AgentId, on: AgentId, heavy: bool, with: Option<ItemKind>, blocked: bool, damage: f32, from_behind: bool, target_was_bending: bool },
    Whiff { by: AgentId, at: Vec2 },
    Downed { who: AgentId, by: Option<AgentId> },
    Finished { who: AgentId, by: AgentId },
    Died { who: AgentId, cause: DeathCause },
    GotUp { who: AgentId },
    Starved { who: AgentId, damage: f32 },
    Healed { who: AgentId, amount: f32, cause: HealCause },
    Picked { by: AgentId, item: ItemId, kind: ItemKind },
    Looted { by: AgentId, from: AgentId, item: Option<ItemId>, kind: ItemKind, cash: u32 },
    Dropped { by: AgentId, item: Option<ItemId>, kind: ItemKind, cash: u32, pos: Vec2 },
    Gave { by: AgentId, to: AgentId, item: Option<ItemId>, kind: ItemKind, cash: u32 },
    Bought { by: AgentId, fixture: FixtureId, item: ItemId, kind: ItemKind, paid: u32 },
    Scavenged { by: AgentId, fixture: FixtureId, item: ItemId, kind: ItemKind },
    Consumed { by: AgentId, item: ItemId, kind: ItemKind },
    ItemBroke { item: ItemId, kind: ItemKind, held_by: Option<AgentId> },
    BrokeOpen { by: AgentId, fixture: FixtureId, cash_spilled: u32 },
    Restocked { fixture: FixtureId, kind: ItemKind, count: u32 },
    Said { by: AgentId, speech: Speech, pos: Vec2 },
    GateOpened { by: AgentId },
    WeatherChanged { raining: bool },
    DayBegan { day: u32 },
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
