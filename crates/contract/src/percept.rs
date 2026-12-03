//! What one agent senses: a lossy, local, late projection of the world.
//! This is the *only* channel from `world` to `mind`.
//!
//! Two clocks. A body feels itself at once (`SelfSense`, `Felt`). Everything it sees and hears
//! (`Percepts`) is handed over only after that mind's reaction delay, never sooner than
//! `rules::MIN_REACTION_TICKS`. The delay line belongs to `sim`; the mind never sees a fresher world.

use crate::action::*;
use crate::basics::*;
use serde::{Deserialize, Serialize};

/// Coarse visible condition of a body. True health numbers are never shown to anyone.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Posture {
    Fine,
    Hurt,
    Staggering,
    Down,
    Dead,
}

/// What a body visibly appears to be doing right now.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Doing {
    Idle,
    /// Settled, at ease, recovering. Senses are dulled.
    Resting,
    Walking,
    Running,
    WindingUp,
    WindingUpHeavy,
    Striking,
    Recovering,
    Guarding,
    /// Bent over taking something (open to a blow).
    Bending,
    Airborne,
    Eating,
    Talking,
    Reeling,
    Down,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum FixtureKind {
    /// Takes a coin, gives food. Filled at dawn. A heavy blow breaks it open: the coins spill, and it gives nothing until next dawn.
    Vending,
    /// Scraps, free, few.
    Dumpster,
    /// A medkit now and then.
    ClinicBox,
    /// Someone standing inside cannot be seen from far away. Holds one person. No door.
    Doorway,
    /// A locked box. Whoever carries its key can put things in and take them out.
    Stash,
    /// The east end of the street. Opens for whoever pays its toll, lets that one body through, and shuts.
    Gate,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum StockHint {
    Unknown,
    Empty,
    Low,
    Plenty,
}

/// How one's own body feels. Five steps, no numbers.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Condition {
    Fresh,
    Bruised,
    Hurt,
    Bad,
    Critical,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Wind {
    Fresh,
    Winded,
    Spent,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum HungerFeel {
    Full,
    Peckish,
    Hungry,
    Starving,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Wear {
    Good,
    Worn,
    Failing,
}

/// Why the body's last action did nothing.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Refusal {
    OutOfReach,
    HandsFull,
    NoCoin,
    Empty,
    Locked,
    Busy,
    Occupied,
    Nothing,
}

#[derive(Copy, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct CarriedItem {
    pub id: ItemId,
    pub kind: ItemKind,
    /// For a key: the fixture it opens.
    pub opens: Option<FixtureId>,
    pub wear: Wear,
}

/// The agent's sense of its own body. Felt at once, every tick.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SelfSense {
    pub id: AgentId,
    pub pos: Vec2,
    /// +1 facing east, -1 facing west.
    pub facing: f32,
    pub body: BodyType,
    pub condition: Condition,
    pub wind: Wind,
    pub hunger: HungerFeel,
    pub held: Option<CarriedItem>,
    /// In slot order with no holes: `pouch[i]` is `Carry::Pouch(i)`. At most `rules::POUCH_SLOTS` long.
    pub pouch: Vec<CarriedItem>,
    pub cash: u32,
    pub doing: Doing,
    pub in_doorway: Option<FixtureId>,
    /// False while wound up, recovering, reeling, bending, eating, talking, airborne or down:
    /// an action sent now would be ignored (except Say and Give while down, and Guard inside the feint window).
    pub free: bool,
    pub squared: bool,
    /// How far this body can see ahead right now (dark, rain and rest shorten it), and how far behind it senses.
    pub sight: f32,
    pub rear_sense: f32,
    pub hearing: f32,
    /// Set for one tick when the previous action failed.
    pub refused: Option<Refusal>,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum HandSeen {
    Empty,
    /// Too far to tell what.
    Something,
    Holding(ItemKind),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeenAgent {
    /// `None` when too far or too dark to tell who it is.
    pub id: Option<AgentId>,
    /// A handle for "that figure". Stays the same while the figure is continuously in this observer's view;
    /// a new number after any gap. Means nothing to anyone else.
    pub blob: u32,
    /// Noisy; error grows with distance, darkness and rain.
    pub pos: Vec2,
    pub facing: f32,
    pub body: BodyType,
    pub posture: Posture,
    /// `None` when too far to tell.
    pub doing: Option<Doing>,
    pub hand: HandSeen,
    /// Keys seen on them, by the fixture each opens. Only readable up close.
    pub keys: Vec<FixtureId>,
    pub in_doorway: Option<FixtureId>,
    pub squared: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeenItem {
    /// Only when close enough to be sure which one it is.
    pub id: Option<ItemId>,
    pub kind: ItemKind,
    pub pos: Vec2,
    /// For loose cash: roughly how much (exact only up close).
    pub cash: u32,
    /// For a key seen up close: what it opens.
    pub opens: Option<FixtureId>,
    pub wear: Option<Wear>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeenFixture {
    pub id: FixtureId,
    pub kind: FixtureKind,
    pub pos: Vec2,
    /// What a grab here yields (painted on the box).
    pub gives: Option<ItemKind>,
    /// What it takes: a coin for a machine, the toll for the gate.
    pub price: Option<u32>,
    /// Only known when close enough to look inside.
    pub stock: StockHint,
    pub broken: bool,
    /// For a doorway: a shadow says someone may be inside. For a stash: it stands open.
    pub tell: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Heard {
    /// World-assigned, ever increasing. Lets a reply say what it answers.
    pub utterance: u64,
    pub speech: Speech,
    /// `None` if the speaker was not seen or not recognised.
    pub from: Option<AgentId>,
    /// Rough location of the voice.
    pub pos: Vec2,
    pub addressed_to_me: bool,
}

/// Something that happened in plain sight of this agent.
/// Whatever an agent does, or has done to it, appears in its own sightings fully identified.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Witnessed {
    Hit {
        by: Option<AgentId>,
        on: Option<AgentId>,
        heavy: bool,
        with: Option<ItemKind>,
        blocked: bool,
        from_behind: bool,
        on_was_bending: bool,
        airborne: bool,
    },
    /// A swing that hit nothing.
    Whiff { by: Option<AgentId> },
    /// A heavy wind-up pulled back.
    Feinted { by: Option<AgentId> },
    Downed { who: Option<AgentId>, by: Option<AgentId> },
    /// A fallen body was struck dead.
    Finished { who: Option<AgentId>, by: Option<AgentId> },
    Died { who: Option<AgentId> },
    GotUp { who: Option<AgentId> },
    Looted { by: Option<AgentId>, from: Option<AgentId>, what: ItemKind },
    Gave { by: Option<AgentId>, to: Option<AgentId>, what: Good },
    Took { by: Option<AgentId>, what: ItemKind, from_fixture: Option<FixtureId> },
    Dropped { by: Option<AgentId>, what: ItemKind },
    Stashed { by: Option<AgentId>, fixture: FixtureId },
    Ate { who: Option<AgentId>, what: ItemKind },
    BrokeOpen { by: Option<AgentId>, fixture: FixtureId },
    Arrived { who: Option<AgentId> },
    /// Paid the gate and went through.
    Left { who: Option<AgentId> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sighting {
    pub pos: Vec2,
    pub event: Witnessed,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum NoiseKind {
    Blows,
    Crash,
    Steps,
}

/// A sound with no words in it. Heard even from behind.
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct Noise {
    pub kind: NoiseKind,
    /// Rough.
    pub pos: Vec2,
}

/// A blow the agent felt on its own body. `by` is `None` if it never saw who did it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Felt {
    pub by: Option<AgentId>,
    /// Fraction of full health lost.
    pub hurt: f32,
    pub from_behind: bool,
    pub knocked_down: bool,
    pub blocked: bool,
}

#[derive(Copy, Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ambient {
    pub raining: bool,
    pub night: bool,
    pub dawn: bool,
    pub day: u32,
    /// Time of day in 0..1 (0 = dawn).
    pub phase: f32,
    pub block: u8,
}

/// One look around. All lists are in ascending id (or position) order.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Percepts {
    /// When the look was taken (not when it is handed over).
    pub tick: Tick,
    pub seen: Vec<SeenAgent>,
    pub items: Vec<SeenItem>,
    pub fixtures: Vec<SeenFixture>,
    pub heard: Vec<Heard>,
    pub witnessed: Vec<Sighting>,
    pub noises: Vec<Noise>,
    pub ambient: Ambient,
}

/// Everything a mind is given for one tick.
pub struct MindInput<'a> {
    pub now: Tick,
    pub me: &'a SelfSense,
    /// Blows that landed on this body in the last tick.
    pub felt: &'a [Felt],
    /// Looks that have aged past this mind's reaction delay since the last tick, oldest first. Usually none or one.
    pub senses: &'a [Percepts],
    /// Whether a fast source is listening. When false, do not spend time building briefs.
    /// The choice itself is made by the same code either way.
    pub s1_live: bool,
}
