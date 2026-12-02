//! Things minds pass to each other by talking: rumours and plan roles.
//! These are *content of speech*. The world carries them; it never interprets them.

use crate::action::*;
use crate::basics::*;
use serde::{Deserialize, Serialize};

/// The fixed vocabulary of things one can notice about how somebody behaves.
/// NPCs count these about the player (and about each other) and jump to conclusions.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum HabitFeature {
    RushesWeapons,
    OpensWithJump,
    TargetsWeakest,
    TargetsStrongest,
    FinishesDowned,
    SparesDowned,
    LootsBodies,
    FleesWhenHurt,
    TakesBait,
    GuardsOften,
    HitsFromBehind,
    PaysWhenAsked,
    BreaksDeals,
    SharesFood,
    RaidsSupply,
}

impl HabitFeature {
    pub const ALL: [HabitFeature; 15] = [
        HabitFeature::RushesWeapons,
        HabitFeature::OpensWithJump,
        HabitFeature::TargetsWeakest,
        HabitFeature::TargetsStrongest,
        HabitFeature::FinishesDowned,
        HabitFeature::SparesDowned,
        HabitFeature::LootsBodies,
        HabitFeature::FleesWhenHurt,
        HabitFeature::TakesBait,
        HabitFeature::GuardsOften,
        HabitFeature::HitsFromBehind,
        HabitFeature::PaysWhenAsked,
        HabitFeature::BreaksDeals,
        HabitFeature::SharesFood,
        HabitFeature::RaidsSupply,
    ];
}

/// A circumstance that superstition can attach danger to.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Cue {
    Rain,
    Night,
    Dawn,
    Block(u8),
    Armed,
    Unarmed,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum DeedKind {
    BeatSomeone,
    KilledSomeone,
    SparedSomeone,
    RobbedSomeone,
    FedSomeone,
    BrokeAMachine,
    BrokeAPromise,
    KeptAPromise,
    TurnedOnPatron,
    RanAway,
    WarnedInTime,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Claim {
    /// "They always do X."
    Habit(HabitFeature),
    /// "They did X, this many times, over there."
    Deed { kind: DeedKind, count: u8, block: u8 },
    /// "They are dangerous when <cue>."
    Omen(Cue),
    /// "People call them ..."
    Nickname(String),
    /// "They are hurt right now."
    IsWeak,
    /// "They are carrying ..."
    Carries(ItemKind),
}

/// A piece of hearsay about one subject. Each retelling may change `claim`, `strength` and `hops`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Rumor {
    /// Stable id of the rumour lineage (unchanged by retelling; mutations keep the lineage).
    pub lineage: u64,
    pub subject: AgentId,
    pub claim: Claim,
    /// How strongly the teller puts it, 0..1.
    pub strength: f32,
    /// Number of retellings since someone who saw it with their own eyes.
    pub hops: u8,
    /// The claimed original witness.
    pub origin: AgentId,
    pub born: Tick,
}

/// When a role in a plan should spring into action.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Trigger {
    TargetBends,
    TargetPasses,
    TargetAirborne,
    TargetEngaged,
    OnSignal,
}

/// Plan primitives. A tactic is nothing but a set of these handed out to people.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Role {
    /// Wait out of sight at a doorway; strike when the trigger happens.
    WaitHidden { at: FixtureId, trigger: Trigger },
    /// Put an item down as bait near a place.
    PlaceBait { item: ItemKind, near: FixtureId },
    HoldGround { at: FixtureId },
    /// Stay between a person and harm.
    Screen { protect: AgentId },
    /// Hit and back off.
    Harass,
    /// Stay grounded, guard up, punish landings.
    AntiAir,
    /// Come around from the given side (-1 west, +1 east).
    Flank { side: i8 },
    /// Go and talk instead of fighting.
    Envoy { offer: Good },
    /// Watch an approach and shout when someone comes.
    Lookout { block: u8, side: i8 },
    /// Stay inside until it is over.
    LieLow,
}

/// A label for the overall shape of a plan (used for learning which shapes work against whom).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum TacticKind {
    BaitAmbush,
    Pincer,
    Turtle,
    HitAndRun,
    AntiAir,
    Swarm,
    Parley,
    LieLow,
}

impl TacticKind {
    pub const ALL: [TacticKind; 8] = [
        TacticKind::BaitAmbush,
        TacticKind::Pincer,
        TacticKind::Turtle,
        TacticKind::HitAndRun,
        TacticKind::AntiAir,
        TacticKind::Swarm,
        TacticKind::Parley,
        TacticKind::LieLow,
    ];
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Plan {
    pub tactic: TacticKind,
    /// Who is meant to counter whom.
    pub target: AgentId,
    pub assignments: Vec<(AgentId, Role)>,
    /// The believed habit this plan is built to exploit, if any.
    pub counters: Option<HabitFeature>,
    /// The leader's reasoning in their own words (flavour and debugging).
    pub rationale: String,
}
