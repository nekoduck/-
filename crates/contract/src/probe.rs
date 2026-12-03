//! Names for what goes on inside a mind, so that the rest of the program can show it and record it.
//! Read-only and always on: there is no "test mode" a mind could detect.

use crate::action::ItemKind;
use crate::basics::*;
use crate::brain::MindSource;
use crate::percept::Posture;
use crate::social::*;
use serde::{Deserialize, Serialize};

/// The seven things a person on this street can care about. They share no unit and no ranking.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Value {
    Survive,
    Eat,
    Wealth,
    Face,
    /// Standing by the people one is tied to.
    Bond,
    Revenge,
    /// Not bothering.
    Ease,
}

impl Value {
    pub const ALL: [Value; 7] = [Value::Survive, Value::Eat, Value::Wealth, Value::Face, Value::Bond, Value::Revenge, Value::Ease];
    pub fn index(self) -> usize {
        self as usize
    }
    /// The 21 unordered pairs, in a fixed order.
    pub fn pairs() -> Vec<(Value, Value)> {
        let mut v = Vec::with_capacity(21);
        for i in 0..7 {
            for j in (i + 1)..7 {
                v.push((Value::ALL[i], Value::ALL[j]));
            }
        }
        v
    }
}

/// What one value, looking only at itself, says about one option.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Verdict {
    Wants,
    Forbids,
    Silent,
}

/// The structured ways a mind goes wrong. Each one bends an *input* to the choice (what is noticed, what is
/// believed, what a value says); none of them picks the outcome, and none is a dice roll.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Bias {
    /// Attention caught by something wanted; the rest of the world goes dim for a moment.
    Covet,
    /// Too much already put in to walk away.
    SunkCost,
    /// Fooled once; now reading threat into everything.
    Paranoia,
    /// Won too easily; guard down.
    Overconfidence,
    /// Acting on where things were, not where they are.
    StaleBelief,
    /// Hot blood: getting even matters more than getting hurt.
    Tilt,
    /// Dread of a circumstance that once went badly.
    Superstition,
}

impl Bias {
    pub const ALL: [Bias; 7] =
        [Bias::Covet, Bias::SunkCost, Bias::Paranoia, Bias::Overconfidence, Bias::StaleBelief, Bias::Tilt, Bias::Superstition];
    pub fn index(self) -> usize {
        self as usize
    }
    /// The face a bias wears. One to one.
    pub fn expression(self) -> Expression {
        match self {
            Bias::Covet => Expression::Covet,
            Bias::SunkCost => Expression::Stubborn,
            Bias::Paranoia => Expression::Suspicion,
            Bias::Overconfidence => Expression::Smug,
            Bias::StaleBelief => Expression::Searching,
            Bias::Tilt => Expression::Rage,
            Bias::Superstition => Expression::Awe,
        }
    }
}

/// What shows on a face.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum Expression {
    /// Eyes locked on something they want.
    Covet,
    Fear,
    Rage,
    Suspicion,
    /// Torn between two things that both matter.
    Hesitate,
    Smug,
    Regret,
    Shame,
    Hungry,
    Pain,
    Plotting,
    /// Dread of an omen.
    Awe,
    Grief,
    Alert,
    /// Dug in; will not back down.
    Stubborn,
    /// Nothing left to lose.
    Snapped,
    Bored,
    /// Caught out.
    Startled,
    /// Looking for someone who is not where they thought.
    Searching,
    /// Remembers what you did.
    Grudge,
}

impl Expression {
    pub const ALL: [Expression; 20] = [
        Expression::Covet,
        Expression::Fear,
        Expression::Rage,
        Expression::Suspicion,
        Expression::Hesitate,
        Expression::Smug,
        Expression::Regret,
        Expression::Shame,
        Expression::Hungry,
        Expression::Pain,
        Expression::Plotting,
        Expression::Awe,
        Expression::Grief,
        Expression::Alert,
        Expression::Stubborn,
        Expression::Snapped,
        Expression::Bored,
        Expression::Startled,
        Expression::Searching,
        Expression::Grudge,
    ];
}

/// What a state of mind is about, or what the eyes are on.
#[derive(Copy, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Focus {
    Agent(AgentId),
    Fixture(FixtureId),
    /// A place (a thing on the ground, or where someone is believed to be).
    Spot(Vec2),
}

/// What a mind lets show. An expression that goes with an exploitable lapse must be on the face
/// before the lapse can be exploited, and stays at least 12 ticks.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Face {
    /// The state driving what they are doing now.
    pub expr: Option<Expression>,
    /// What that state is about.
    pub about: Option<Focus>,
    /// The strongest feeling in the background.
    pub mood: Option<Expression>,
    /// Where the eyes are.
    pub gaze: Option<Focus>,
}

/// The closed alphabet of things a mind can set out to do. Physical words only: nothing here names a relationship.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum IntentKind {
    Rest,
    Wander,
    Eat,
    Heal,
    /// Go and pick something up off the ground.
    Fetch,
    /// Take from a fixture that wants a coin (or the gate, its toll).
    Buy,
    Scavenge,
    Smash,
    /// Search a fallen body.
    Loot,
    Stash,
    Retrieve,
    Attack,
    /// Strike a fallen body dead.
    Finish,
    /// Stand ground with guard up.
    Hold,
    Approach,
    Watch,
    Flee,
    Hide,
    Give,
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
    /// Do the part someone asked for.
    TakePart,
}

impl IntentKind {
    pub const ALL: [IntentKind; 32] = [
        IntentKind::Rest,
        IntentKind::Wander,
        IntentKind::Eat,
        IntentKind::Heal,
        IntentKind::Fetch,
        IntentKind::Buy,
        IntentKind::Scavenge,
        IntentKind::Smash,
        IntentKind::Loot,
        IntentKind::Stash,
        IntentKind::Retrieve,
        IntentKind::Attack,
        IntentKind::Finish,
        IntentKind::Hold,
        IntentKind::Approach,
        IntentKind::Watch,
        IntentKind::Flee,
        IntentKind::Hide,
        IntentKind::Give,
        IntentKind::Demand,
        IntentKind::Offer,
        IntentKind::Accept,
        IntentKind::Refuse,
        IntentKind::Threaten,
        IntentKind::Yield,
        IntentKind::Taunt,
        IntentKind::Warn,
        IntentKind::CallHelp,
        IntentKind::Tell,
        IntentKind::Ask,
        IntentKind::Pledge,
        IntentKind::TakePart,
    ];
}

/// When an intent has done its job. People stop when they have what they came for.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum StopCond {
    Done,
    GotIt,
    TheyYield,
    TheyFall,
    TheyLeave,
    Safe,
    NobodyWatching,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Intent {
    pub kind: IntentKind,
    pub toward: Option<AgentId>,
    pub at: Option<FixtureId>,
    pub item: Option<ItemKind>,
    /// The value that carried the choice.
    pub serves: Option<Value>,
    pub until: StopCond,
}

impl Intent {
    pub fn new(kind: IntentKind) -> Intent {
        Intent { kind, toward: None, at: None, item: None, serves: None, until: StopCond::Done }
    }
    /// Machine key: `<kind>[:a<agent>][:f<fixture>][:<item>]`, lower case. No relational words, ever.
    pub fn key(&self) -> String {
        let mut s = format!("{:?}", self.kind).to_lowercase();
        if let Some(a) = self.toward {
            s.push_str(&format!(":a{}", a.0));
        }
        if let Some(f) = self.at {
            s.push_str(&format!(":f{}", f.0));
        }
        if let Some(i) = self.item {
            s.push_str(&format!(":{:?}", i).to_lowercase());
        }
        s
    }
}

/// How a clash between two values was settled.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Resolution {
    /// This person's standing leaning between the two.
    Leaning,
    /// Something about the moment turned it (who was watching, what was already sunk, ...).
    Moment,
    /// Whichever reason struck them most recently.
    Recency,
    /// They did what they did last time in front of people.
    Precedent,
}

/// Why a choice came out the way it did. Every change of intent has one, with a `because`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct DecisionTrace {
    pub options: Vec<Intent>,
    /// The values that had something to say this time.
    pub active: Vec<Value>,
    /// (value, option index, verdict), `Silent` omitted.
    pub verdicts: Vec<(Value, u8, Verdict)>,
    pub chosen: u8,
    pub because: Value,
    pub runner_up: Option<u8>,
    /// The two values that vetoed each other's options, if it came to that.
    pub dilemma: Option<(Value, Value)>,
    pub resolved_by: Option<Resolution>,
    pub biases: Vec<Bias>,
    /// Where the verdicts came from.
    pub source: MindSource,
    pub watched: bool,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum RuleSource {
    OwnLoss,
    OwnWin,
    Saw,
    Told,
    Reflection,
}

/// Something learned: "when <circumstances> [with this person], doing <this> is good/bad for <value>".
/// A mind's store of these is what changes between hour one and hour fifty; they feed option
/// generation, each value's verdicts and the reflexes alike.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct LearnedRule {
    pub when: Vec<CtxAtom>,
    pub about: Option<AgentId>,
    pub option: IntentKind,
    pub value: Value,
    /// `Wants` or `Forbids`.
    pub effect: Verdict,
    pub strength: f32,
    pub source: RuleSource,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum MindEvent {
    Decided(DecisionTrace),
    BiasOn { bias: Bias, about: Option<Focus> },
    BiasOff { bias: Bias },
    /// A swing was thrown at where the target was believed to be.
    StruckAt { target: Option<AgentId>, believed_pos: Vec2, belief_age: Tick },
    /// Something they counted on did not happen, and it cost them.
    Deceived { by: Option<AgentId> },
    /// A confident guess about what someone would do next was wrong.
    Surprised { by: Option<AgentId> },
    Regret { bias: Option<Bias>, blamed: Option<AgentId> },
    Learned(LearnedRule),
    /// A claim that lost a clash and is still owed (shame not yet answered, a friend not yet stood by).
    Unpaid { value: Value },
    PlanMade { plan: Plan, source: MindSource },
    PlanJoined { plan: u64, asked_by: AgentId },
    PlanSprung { plan: u64 },
    NewBelief { subject: AgentId, claim: Claim, firsthand: bool },
    Named { subject: AgentId, name: String },
    /// An answer from the fast source reached this mind, and this is what became of it.
    Reconsidered { source: MindSource, fate: AnswerFate },
}

/// What became of one answer from the fast source.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum AnswerFate {
    /// Too old, superseded, or the options had changed by the time it came: not used.
    Dropped,
    /// Merged into the verdicts; the choice stayed what it was.
    Upheld,
    /// Merged into the verdicts; the choice changed.
    Changed,
}

impl AnswerFate {
    pub const ALL: [AnswerFate; 3] = [AnswerFate::Dropped, AnswerFate::Upheld, AnswerFate::Changed];
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MindProbe {
    pub agent: AgentId,
    pub latent: [f32; 8],
    pub biases: Vec<Bias>,
    pub active: Vec<Value>,
    pub unpaid: Vec<Value>,
    pub intent: Option<Intent>,
    pub fear: f32,
    pub anger: f32,
    /// Leaky build-up of being made small.
    pub shame: f32,
    pub suspicion: f32,
    /// The level fear never again drops below.
    pub dread_floor: f32,
    /// Trust in the people this mind leans on, as a whole.
    pub trust_general: f32,
    pub rules: Vec<LearnedRule>,
    pub plan: Option<u64>,
    pub debug: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RelationProbe {
    pub trust: f32,
    pub fear: f32,
    pub resent: f32,
    /// Things handed over, each way.
    pub gave: u32,
    pub got: u32,
    pub struck: u32,
    pub struck_by: u32,
    pub aided_by: u32,
    /// How strong this mind thinks the other is compared with itself (1 = even).
    pub est_power: f32,
    pub believed_pos: Option<Vec2>,
    pub last_seen: Option<Tick>,
    pub believed_posture: Option<Posture>,
    /// Believes this person would step in for them.
    pub counts_on: bool,
    /// Believes this person would do a thing if asked.
    pub would_follow: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeldBelief {
    pub claim: Claim,
    pub weight: f32,
    pub firsthand: bool,
}
