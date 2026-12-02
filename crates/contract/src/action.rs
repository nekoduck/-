//! The complete set of things a body can do. Everything social is composed from these.

use crate::basics::*;
use crate::social::{Role, Rumor};
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum ItemKind {
    Food,
    Medkit,
    /// Loose cash lying in the world. Carried cash is a plain number on the body.
    Cash,
    Pipe,
    Bat,
    /// Opens the east gate.
    GatePass,
    /// A personal token. Carries the id of the agent it belongs to.
    Keepsake,
}

impl ItemKind {
    pub fn is_weapon(self) -> bool {
        matches!(self, ItemKind::Pipe | ItemKind::Bat)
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

/// The ten verbs. `Action::VERB_COUNT` is checked by the audit (axis 1).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Action {
    Idle,
    /// Desired direction (need not be normalised; zero means stand). Facing follows `dx`.
    Move { dx: f32, dy: f32, run: bool },
    Jump,
    /// On the ground: light or heavy strike with whatever is in hand. In the air: air strike.
    Strike { heavy: bool },
    Guard,
    /// Bend and take: the nearest item in reach, else stock from a fixture in reach
    /// (paying its price if it has one), else something from a downed body in reach.
    /// Striking a fixture breaks it open instead.
    Grab,
    Drop { what: Carry },
    /// Hand something to an agent within reach.
    Give { to: AgentId, what: Carry },
    /// Eat food or apply a medkit.
    Use { what: Carry },
    Say { speech: Speech },
}

impl Action {
    pub const VERB_COUNT: usize = 10;
}

/// Something that can be offered or asked for in talk.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Good {
    Item(ItemKind),
    Cash(u32),
    /// "I will stand with you." Nothing in the world enforces it.
    Protection,
    /// "I will tell you what I know."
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
    /// Optional spoken line (flavour only; never read by game rules).
    pub text: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum SpeechAct {
    /// Flavour only.
    Bark,
    Demand { what: Good },
    /// `later == true` means "I will hand over my side later" (credit).
    Offer { give: Good, want: Good, later: bool },
    Accept,
    Refuse,
    Threaten,
    /// "I give up."
    Yield,
    Taunt,
    Warn { about: AgentId },
    CallHelp,
    Tell { rumor: Rumor },
    /// A leader assigning a role in a plan. Followers decide for themselves whether to obey.
    Order { role: Role },
    /// A pledge to the addressee. Heard by whoever is near; enforced by nobody.
    Vow,
}
