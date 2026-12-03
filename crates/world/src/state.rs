//! Private per-body machinery and the short memory of recent events that perception reads from.

use contract::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) enum Gait {
    Still,
    Walk,
    Run,
}

/// What a swing is meant to land on.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) enum Aim {
    Bodies,
    /// A fallen body, by name.
    Finish(AgentId),
    Fixture(FixtureId),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Swing {
    pub t: u32,
    pub windup: u32,
    pub active: u32,
    pub recover: u32,
    pub damage: f32,
    pub reach: f32,
    pub stamina: f32,
    pub heavy: bool,
    pub air: bool,
    pub knocks_down: bool,
    pub weapon: Option<(ItemId, ItemKind)>,
    /// The standing body this swing prefers, if one was named.
    pub at: Option<AgentId>,
    pub aim: Aim,
    pub struck: Vec<AgentId>,
    pub landed: bool,
}

/// A timed activity that occupies the body.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum Act {
    None,
    Swing(Swing),
    Bend { what: GrabFrom, t: u32 },
    Use { item: ItemId, t: u32, total: u32 },
    Reel { until: Tick },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Air {
    pub t: u32,
    pub vel: Vec2,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Down {
    pub since: Tick,
    pub until: Tick,
    /// Knocked to zero: stays down until health is back above the get-up line.
    pub out: bool,
}

/// One figure in an observer's unbroken view.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct InView {
    pub who: AgentId,
    pub since: Tick,
    /// The observer made out this figure's face at some point during this stretch.
    pub known: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Motor {
    pub act: Act,
    pub air: Option<Air>,
    pub down: Option<Down>,
    pub guarding: bool,
    pub gait: Gait,
    pub vel: Vec2,
    pub last_vel: Vec2,
    pub idle_ticks: u32,
    pub resting: bool,
    pub squared_until: Tick,
    pub grace_until: Tick,
    pub say_until: Tick,
    pub said_at: Option<Tick>,
    pub light_hits: Vec<Tick>,
    pub refused: Option<Refusal>,
    pub felt: Vec<Felt>,
    pub starve_ticks: u32,
    pub rest_ticks: u32,
    pub healed_at: Option<Tick>,
    pub view: Vec<InView>,
    /// Counts against the street's own population cap (bodies put in from outside do not).
    pub counted: bool,
    pub died_at: Option<Tick>,
}

impl Motor {
    pub fn new(counted: bool) -> Motor {
        Motor {
            act: Act::None,
            air: None,
            down: None,
            guarding: false,
            gait: Gait::Still,
            vel: Vec2::ZERO,
            last_vel: Vec2::ZERO,
            idle_ticks: 0,
            resting: false,
            squared_until: 0,
            grace_until: 0,
            say_until: 0,
            said_at: None,
            light_hits: Vec::new(),
            refused: None,
            felt: Vec::new(),
            starve_ticks: 0,
            rest_ticks: 0,
            healed_at: None,
            view: Vec::new(),
            counted,
            died_at: None,
        }
    }
    pub fn busy(&self) -> bool {
        !matches!(self.act, Act::None)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum TraceKind {
    /// Something that could be seen. `close`: only readable within hand-reading distance.
    Sight { event: Witnessed, close: bool },
    /// Speech, already stripped of how the story travelled.
    Voice { utterance: u64, by: AgentId, speech: Speech },
    Crash,
}

/// A recent event kept for as long as one round of looks needs it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Trace {
    /// First tick value at which a look can contain it.
    pub seen_from: Tick,
    pub pos: Vec2,
    pub kind: TraceKind,
}
