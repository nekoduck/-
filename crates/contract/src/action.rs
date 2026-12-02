//! The complete set of things a body can do. Everything social is composed from these.
//!
//! The rule table (what each verb does to what, and when it fails) is in `docs/DESIGN.md` §2.
//! The world treats every body alike: nothing here or in the world knows which body is the player.

use crate::basics::*;
use crate::social::{Role, Rumor};
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum ItemKind {
    Food,
    /// What food becomes after a day, and what dumpsters hold. Barely worth eating.
    Scraps,
    Medkit,
    /// Loose cash lying in the world. Carried cash is a plain number on the body.
    Cash,
    Pipe,
    Bat,
    /// Opens one lockable fixture. Worn in plain sight; cannot be put in a stash.
    Key,
}

impl ItemKind {
    pub const ALL: [ItemKind; 7] =
        [ItemKind::Food, ItemKind::Scraps, ItemKind::Medkit, ItemKind::Cash, ItemKind::Pipe, ItemKind::Bat, ItemKind::Key];
    pub fn is_weapon(self) -> bool {
        matches!(self, ItemKind::Pipe | ItemKind::Bat)
    }
    pub fn is_edible(self) -> bool {
        matches!(self, ItemKind::Food | ItemKind::Scraps)
    }
}

/// What part of your carried load an action refers to.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Carry {
    /// The item held in the hand.
    Hand,
    /// Pouch slot 0..=2.
    Pouch(u8),
    /// An amount of carried cash.
    Cash(u32),
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Target {
    Agent(AgentId),
    Fixture(FixtureId),
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum GrabFrom {
    /// Whatever is nearest in reach: an item on the ground, else a fixture, else a fallen body.
    Nearest,
    Item(ItemId),
    /// Take one thing from a fixture: a machine takes a coin, a stash needs its key in your pouch or hand.
    Fixture(FixtureId),
    /// Search a fallen body: takes its hand item, else a pouch item, else its cash.
    Body(AgentId),
}

/// The ten verbs.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Action {
    /// Do nothing. Staying idle and at ease for a while settles the body into rest.
    Idle,
    /// Desired direction (need not be normalised). Facing follows `dx`.
    /// A vector shorter than 0.1 turns to face `sign(dx)` without stepping.
    Move { dx: f32, dy: f32, run: bool },
    Jump,
    /// On the ground: light or heavy strike with whatever is in hand. In the air: air strike.
    /// The blow lands on bodies inside the arc; `at` chooses among them (else the nearest is hit).
    /// A fallen body is only ever hit by a heavy strike aimed at it by name, after a long wind-up.
    /// A fixture is only ever hit by a heavy or armed strike aimed at it by name.
    /// A heavy wind-up may be pulled back by `Guard` during its first few ticks (a feint).
    Strike { heavy: bool, at: Option<Target> },
    Guard,
    /// Bend and take. Bending leaves the body open for a moment.
    /// A picked item goes to the hand if empty, else to the first free pouch slot, else the grab fails.
    Grab { from: GrabFrom },
    /// Put something down at your feet, or into a stash you stand at and hold the key to.
    Drop { what: Carry, into: Option<FixtureId> },
    /// Hand something to an agent within reach. If their hands and pouch are full it falls at their feet.
    Give { to: AgentId, what: Carry },
    /// Eat food or scraps, apply a medkit; on a weapon or key in the pouch: swap it into the hand.
    Use { what: Carry },
    /// Takes the tick's action and occupies the speaker briefly (no striking), but does not stop their feet.
    /// A fallen body may still speak and give.
    Say { speech: Speech },
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Verb {
    Idle,
    Move,
    Jump,
    Strike,
    Guard,
    Grab,
    Drop,
    Give,
    Use,
    Say,
}

impl Verb {
    pub const ALL: [Verb; 10] =
        [Verb::Idle, Verb::Move, Verb::Jump, Verb::Strike, Verb::Guard, Verb::Grab, Verb::Drop, Verb::Give, Verb::Use, Verb::Say];
}

impl Action {
    pub fn verb(&self) -> Verb {
        match self {
            Action::Idle => Verb::Idle,
            Action::Move { .. } => Verb::Move,
            Action::Jump => Verb::Jump,
            Action::Strike { .. } => Verb::Strike,
            Action::Guard => Verb::Guard,
            Action::Grab { .. } => Verb::Grab,
            Action::Drop { .. } => Verb::Drop,
            Action::Give { .. } => Verb::Give,
            Action::Use { .. } => Verb::Use,
            Action::Say { .. } => Verb::Say,
        }
    }
}

/// Something that can be offered or asked for in talk. Only things and telling: nothing abstract.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Good {
    Items { kind: ItemKind, n: u8 },
    /// `Cash(0)` means "your money", amount unstated.
    Cash(u32),
    /// "Tell me / I will tell you what I know."
    News,
    Nothing,
}

/// A structured utterance. The world records that it was said and who could hear it; nothing more.
/// What it *means* is entirely up to the minds that hear it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Speech {
    pub act: SpeechAct,
    /// Who it is addressed to, if anyone.
    pub to: Option<AgentId>,
    /// Shouted speech carries further.
    pub loud: bool,
    /// The spoken line (never read by world rules).
    pub text: Option<String>,
}

/// Who a pledged deed is aimed at.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Whom {
    Agent(AgentId),
    WhoeverStrikesYou,
    WhoeverYouStrike,
}

/// What a pledge promises. Physical verbs only.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Deed {
    Give { what: Good },
    Strike { at: Whom },
    Warn,
    NotStrike,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Cond {
    Always,
    /// "...once you have given me this."
    AfterYouGive(Good),
    /// "...for as long as you keep giving."
    WhileYouGive,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum SpeechAct {
    /// Noise with a mood. Carries no proposal.
    Bark,
    Demand { what: Good },
    /// "I hand over `give`, you hand over `want`." Each side then hands over, or does not. Nothing enforces it;
    /// a gap in time between the two hand-overs is all that credit is.
    Offer { give: Good, want: Good },
    /// `re` is the utterance being answered.
    Accept { re: u64 },
    Refuse { re: u64 },
    Threaten,
    /// "I give up."
    Yield,
    Taunt,
    Warn { about: AgentId },
    CallHelp,
    /// `retells` is the utterance this was heard in, if any. The world blanks it before anyone hears it;
    /// it exists so the ledger can trace how a story travelled.
    Tell { rumor: Rumor, retells: Option<u64> },
    /// One person asking another to take a part in something against `target`. Anyone may ask; nobody has to.
    Ask { plan: u64, role: Role, target: AgentId },
    /// A promise to the addressee, heard by whoever is near, enforced by nobody.
    Pledge { deed: Deed, cond: Cond },
}

/// Speech acts without their payload, for counting and for patterns.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum SpeechKind {
    Bark,
    Demand,
    Offer,
    Accept,
    Refuse,
    Threaten,
    Yield,
    Taunt,
    Warn,
    CallHelp,
    Tell,
    Ask,
    Pledge,
}

impl SpeechKind {
    pub const ALL: [SpeechKind; 13] = [
        SpeechKind::Bark,
        SpeechKind::Demand,
        SpeechKind::Offer,
        SpeechKind::Accept,
        SpeechKind::Refuse,
        SpeechKind::Threaten,
        SpeechKind::Yield,
        SpeechKind::Taunt,
        SpeechKind::Warn,
        SpeechKind::CallHelp,
        SpeechKind::Tell,
        SpeechKind::Ask,
        SpeechKind::Pledge,
    ];
}

impl SpeechAct {
    pub fn kind(&self) -> SpeechKind {
        match self {
            SpeechAct::Bark => SpeechKind::Bark,
            SpeechAct::Demand { .. } => SpeechKind::Demand,
            SpeechAct::Offer { .. } => SpeechKind::Offer,
            SpeechAct::Accept { .. } => SpeechKind::Accept,
            SpeechAct::Refuse { .. } => SpeechKind::Refuse,
            SpeechAct::Threaten => SpeechKind::Threaten,
            SpeechAct::Yield => SpeechKind::Yield,
            SpeechAct::Taunt => SpeechKind::Taunt,
            SpeechAct::Warn { .. } => SpeechKind::Warn,
            SpeechAct::CallHelp => SpeechKind::CallHelp,
            SpeechAct::Tell { .. } => SpeechKind::Tell,
            SpeechAct::Ask { .. } => SpeechKind::Ask,
            SpeechAct::Pledge { .. } => SpeechKind::Pledge,
        }
    }
}
