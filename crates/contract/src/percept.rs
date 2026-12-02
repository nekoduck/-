//! What one agent senses in one perception step: a lossy, local projection of the world.
//! This is the *only* channel from `world` to `mind`.

use crate::action::*;
use crate::basics::*;
use serde::{Deserialize, Serialize};

/// Coarse visible condition of a body. True health numbers are never shown to others.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Posture {
    Fine,
    Hurt,
    Staggering,
    Down,
    Dead,
}

/// What a body visibly appears to be doing right now.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Doing {
    Idle,
    Walking,
    Running,
    WindingUp,
    Striking,
    Recovering,
    Guarding,
    /// Bent over picking something up (vulnerable).
    Bending,
    Airborne,
    Eating,
    Talking,
    Reeling,
    Down,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum FixtureKind {
    Vending,
    Dumpster,
    ClinicBox,
    /// A doorway: someone standing inside cannot be seen from far away.
    Doorway,
    Stash,
    Gate,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum StockHint {
    Unknown,
    Empty,
    Low,
    Plenty,
}

/// The agent's sense of its own body (accurate).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SelfSense {
    pub id: AgentId,
    pub pos: Vec2,
    /// +1 facing east, -1 facing west.
    pub facing: f32,
    pub body: BodyType,
    pub health: f32,     // 0..1
    pub stamina: f32,    // 0..1
    pub hunger: f32,     // 0 full .. 1 starving
    pub held: Option<(ItemId, ItemKind)>,
    pub pouch: Vec<(ItemId, ItemKind)>,
    pub cash: u32,
    pub doing: Doing,
    pub in_doorway: Option<FixtureId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeenAgent {
    /// `None` when too far or too dark to tell who it is.
    pub id: Option<AgentId>,
    /// A stable handle for "that figure" within this percept, usable even when unrecognised.
    pub blob: u32,
    /// Noisy; error grows with distance, darkness and rain.
    pub pos: Vec2,
    pub facing: f32,
    pub body: BodyType,
    pub posture: Posture,
    pub doing: Doing,
    pub holding: Option<ItemKind>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeenItem {
    pub id: ItemId,
    pub kind: ItemKind,
    pub pos: Vec2,
    /// For a keepsake seen up close: whose it is.
    pub owner_mark: Option<AgentId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeenFixture {
    pub id: FixtureId,
    pub kind: FixtureKind,
    pub pos: Vec2,
    /// Only known when close enough to look inside.
    pub stock: StockHint,
    pub broken_open: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Heard {
    pub speech: Speech,
    /// `None` if the speaker was not seen or not recognised.
    pub from: Option<AgentId>,
    /// Rough location of the voice.
    pub pos: Vec2,
    pub addressed_to_me: bool,
}

/// Something that happened in plain sight of this agent.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Witnessed {
    Hit { by: Option<AgentId>, on: Option<AgentId>, heavy: bool, with: Option<ItemKind>, blocked: bool },
    /// A swing that hit nothing.
    Whiff { by: Option<AgentId> },
    Downed { who: Option<AgentId>, by: Option<AgentId> },
    /// A downed body was struck dead.
    Finished { who: Option<AgentId>, by: Option<AgentId> },
    Died { who: Option<AgentId> },
    GotUp { who: Option<AgentId> },
    Looted { by: Option<AgentId>, from: Option<AgentId>, what: ItemKind },
    Gave { by: Option<AgentId>, to: Option<AgentId>, what: Good },
    Took { by: Option<AgentId>, what: ItemKind, from_fixture: Option<FixtureId> },
    Dropped { by: Option<AgentId>, what: ItemKind, pos: Vec2 },
    Ate { who: Option<AgentId>, what: ItemKind },
    BrokeOpen { by: Option<AgentId>, fixture: FixtureId },
    Arrived { who: Option<AgentId> },
    OpenedGate { by: Option<AgentId> },
}

/// A blow the agent felt on its own body. `by` is `None` if it never saw who did it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Felt {
    pub by: Option<AgentId>,
    /// Fraction of max health lost.
    pub hurt: f32,
    pub from_behind: bool,
    pub knocked_down: bool,
}

#[derive(Copy, Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ambient {
    pub raining: bool,
    pub night: bool,
    pub day: u32,
    /// Time of day in 0..1 (0 = dawn).
    pub phase: f32,
    pub block: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Percepts {
    pub tick: Tick,
    pub me: SelfSense,
    pub seen: Vec<SeenAgent>,
    pub items: Vec<SeenItem>,
    pub fixtures: Vec<SeenFixture>,
    pub heard: Vec<Heard>,
    pub witnessed: Vec<Witnessed>,
    pub felt: Vec<Felt>,
    pub ambient: Ambient,
}
