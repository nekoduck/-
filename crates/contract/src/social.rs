//! Things minds pass to each other by talking: what people are said to do, and parts in a plan.
//! These are *content of speech*. The world carries them; it never interprets them.
//!
//! There is no vocabulary here for gangs, bosses, turf, tribute or protection. If such things exist on the
//! street, they exist as patterns in who gives to whom and who hits whom.

use crate::action::*;
use crate::basics::*;
use crate::percept::{Doing, FixtureKind, Posture};
use serde::{Deserialize, Serialize};

/// How many people are about.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Company {
    Alone,
    Few,
    Crowd,
}

/// How a fight is going for the one being described.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Tide {
    Opening,
    Winning,
    Losing,
}

/// One observable circumstance. Patterns are built from at most two of these.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum CtxAtom {
    Rain,
    Night,
    Dawn,
    Block(u8),
    /// An item of this kind is lying in view.
    ItemInView(ItemKind),
    NearFixture(FixtureKind),
    /// The other party in the scene looks like this.
    OtherPosture(Posture),
    OtherDoing(Doing),
    /// The subject is holding this.
    Holding(ItemKind),
    EmptyHanded,
    Company(Company),
    Tide(Tide),
    /// Somebody just asked them for something.
    Asked,
}

/// Whom, among those present, an act was aimed at.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Pick {
    Weakest,
    Strongest,
    Armed,
    Fallen,
    FromBehind,
    Bending,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum DeedKind {
    Beat,
    Killed,
    Spared,
    Robbed,
    Fed,
    Paid,
    SmashedMachine,
    BrokeWord,
    KeptWord,
    Tricked,
    Ran,
    StoodBy,
    Warned,
}

/// One observable thing a person does.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum ActAtom {
    /// Is seen doing this (bending for an item, jumping, guarding, running, ...).
    Does(Doing),
    Did(DeedKind),
    Said(SpeechKind),
    /// Goes for this kind of person.
    Strikes(Pick),
    /// Goes for this kind of thing.
    Takes(ItemKind),
}

/// "When <circumstances>, they <act>." The unit of what one person can notice about another,
/// believe on hearsay, predict from, and build a plan around. Superstition is a pattern held on thin evidence.
#[derive(Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub struct Pattern {
    /// At most two, sorted. Empty means "always".
    pub when: Vec<CtxAtom>,
    pub does: ActAtom,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Claim {
    /// "They always do this."
    Does(Pattern),
    /// "They did this, this many times, over there."
    Deed { kind: DeedKind, count: u8, block: u8 },
    /// "People call them ..."
    Called(String),
    /// "They are hurt right now."
    IsWeak,
    /// "They are carrying ..." (`Cash` = "a lot of money").
    Carries(ItemKind),
    /// "They are not like they used to be."
    HasChanged,
}

/// A piece of hearsay as it is spoken and heard. Everything in it is what the teller *says*;
/// any of it may be wrong, exaggerated or made up. How a story really travelled is known only to the ledger.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Rumor {
    pub subject: AgentId,
    pub claim: Claim,
    /// How strongly the teller puts it, 0..1.
    pub strength: f32,
    /// "I saw it myself."
    pub firsthand: bool,
    /// "I had it from ..."
    pub said_to_come_from: Option<AgentId>,
}

/// When someone holding a part in a plan should move.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Trigger {
    /// Move when the target is about to do this (judged from where they are and what they are known to do),
    /// not after seeing it.
    Expect(Doing),
    TargetPasses,
    TargetEngaged,
    /// On hearing the asker call out.
    OnSignal,
}

/// Plan primitives. A plan is nothing but a set of these that people were asked to take.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Role {
    /// Wait out of sight at a doorway; strike when the trigger comes.
    WaitHidden { at: FixtureId, trigger: Trigger },
    /// Put an item down near a place and walk away from it.
    PlaceBait { item: ItemKind, near: FixtureId },
    HoldGround { at: FixtureId },
    /// Stay between a person and harm.
    Screen { protect: AgentId },
    /// Hit and back off.
    Harass,
    /// Stay grounded, guard up, punish landings.
    Brace,
    /// Come around from the given side (-1 west, +1 east).
    Flank { side: i8 },
    /// Go and talk.
    Parley { offer: Good, want: Good },
    /// Watch an approach and shout when the target comes.
    Lookout { block: u8, side: i8 },
    /// Keep the target from a supply point by getting there first.
    Deny { at: FixtureId },
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum RoleKind {
    WaitHidden,
    PlaceBait,
    HoldGround,
    Screen,
    Harass,
    Brace,
    Flank,
    Parley,
    Lookout,
    Deny,
}

impl Role {
    pub fn kind(&self) -> RoleKind {
        match self {
            Role::WaitHidden { .. } => RoleKind::WaitHidden,
            Role::PlaceBait { .. } => RoleKind::PlaceBait,
            Role::HoldGround { .. } => RoleKind::HoldGround,
            Role::Screen { .. } => RoleKind::Screen,
            Role::Harass => RoleKind::Harass,
            Role::Brace => RoleKind::Brace,
            Role::Flank { .. } => RoleKind::Flank,
            Role::Parley { .. } => RoleKind::Parley,
            Role::Lookout { .. } => RoleKind::Lookout,
            Role::Deny { .. } => RoleKind::Deny,
        }
    }
}

/// Something one person has thought up against another. It lives in the planner's head and in the
/// heads of those who agreed to a part; the world knows nothing of it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Plan {
    pub id: u64,
    pub planner: AgentId,
    pub target: AgentId,
    /// The believed pattern this is built around, if any.
    pub exploits: Option<Pattern>,
    pub arm: Trigger,
    pub assignments: Vec<(AgentId, Role)>,
    /// What the planner means to say when it springs (names the habit, maybe the informant).
    pub line: String,
}
