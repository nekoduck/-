//! The interface between a mind and its sources of intelligence.
//!
//! System One (fast intuition): a mind describes its *believed* situation in bucketed words
//! and gets back a probability distribution over the intents it could pursue.
//! System Two (slow deliberation): plans, rumour wording, voiced lines, reflection.
//!
//! Both are asynchronous: submit now, poll later. A mind keeps acting on its old intent meanwhile.

use crate::basics::*;
use crate::social::*;
use serde::{Deserialize, Serialize};

/// Where a piece of thinking came from. Shown on the HUD and recorded in telemetry.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum MindSource {
    /// The mind's own built-in arbitration.
    Local,
    JevLive,
    JevCache,
    ClaudeLive,
    /// Offline template fallback for System Two.
    Template,
}

/// How a person talks. Sampled independently of personality.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Voice {
    /// 0 = says almost nothing, 1 = never shuts up.
    pub talkative: f32,
    /// 0 = mild, 1 = foul-mouthed.
    pub crude: f32,
    /// A pet phrase they overuse.
    pub catchphrase: String,
    /// Sentence-final particle or tic.
    pub tic: String,
    /// A short description of their manner of speech, e.g. "clipped, sarcastic, never asks questions".
    pub manner: String,
}

/// Everything a language model is told about who someone is. Words only, no numbers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PersonaSheet {
    pub agent: AgentId,
    pub name: String,
    pub body: BodyType,
    /// Trait words derived from the personality latent, e.g. "reckless", "holds grudges".
    pub traits: Vec<String>,
    /// What they care about most, in order, in words.
    pub cares_about: Vec<String>,
    pub voice: Voice,
}

/// One thing the mind could set out to do right now. Built by the mind from what is physically possible.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IntentOption {
    /// Stable machine key, e.g. "press:7", "grab:item", "flee:west", "yield", "betray:3".
    pub key: String,
    /// One literal sentence describing the option, written for a reader who knows nothing else.
    pub desc: String,
}

/// A yes/no proposition the mind wants a gut feeling about.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeliefQuery {
    pub key: String,
    pub statement: String,
}

/// The mind's believed situation, in bucketed words. Identical situations must produce identical briefs
/// (this is what makes intuition cacheable), so: no raw numbers, no ticks, no coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SituationBrief {
    /// One line: name and nature.
    pub who: String,
    pub traits: Vec<String>,
    /// (aspect, bucket) pairs, e.g. ("health", "badly hurt"), ("hunger", "starving").
    pub body: Vec<(String, String)>,
    /// (feeling, bucket) pairs, e.g. ("fear", "rising").
    pub feelings: Vec<(String, String)>,
    /// What they believe is going on, most salient first, at most 8 short sentences.
    pub beliefs: Vec<String>,
    /// What is at stake for them personally right now.
    pub stakes: Vec<String>,
    pub options: Vec<IntentOption>,
    pub queries: Vec<BeliefQuery>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IntuitionRequest {
    pub req_id: u64,
    pub agent: AgentId,
    pub tick: Tick,
    /// Higher = more urgent to answer (near the player, strong emotion, sudden event).
    pub salience: f32,
    pub brief: SituationBrief,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IntuitionResponse {
    pub req_id: u64,
    pub agent: AgentId,
    /// Probability per option key. Sums to about 1.
    pub probs: Vec<(String, f32)>,
    /// 0..1 if the source rated it.
    pub fear: Option<f32>,
    pub anger: Option<f32>,
    /// Believed probability per query key.
    pub nouls: Vec<(String, f32)>,
    pub source: MindSource,
    pub latency_ms: u32,
}

/// System One. Implemented by `cortex` (Jev, with cache). A mind that gets no answer in time
/// uses its own local arbitration instead.
pub trait Intuition {
    fn submit(&mut self, req: IntuitionRequest);
    /// Answers that have arrived since the last poll.
    fn poll(&mut self) -> Vec<IntuitionResponse>;
    /// Whether a live remote source is currently reachable.
    fn live(&self) -> bool;
}

/// The kinds of moment a spoken line can be for.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub enum BarkTag {
    Threat,
    Taunt,
    Fear,
    Pain,
    Regret,
    Greed,
    Suspicion,
    Yield,
    Demand,
    Thanks,
    Warning,
    Gossip,
    Vow,
    Grief,
    Betrayal,
    Bored,
    Hungry,
    Order,
}

impl BarkTag {
    pub const ALL: [BarkTag; 18] = [
        BarkTag::Threat,
        BarkTag::Taunt,
        BarkTag::Fear,
        BarkTag::Pain,
        BarkTag::Regret,
        BarkTag::Greed,
        BarkTag::Suspicion,
        BarkTag::Yield,
        BarkTag::Demand,
        BarkTag::Thanks,
        BarkTag::Warning,
        BarkTag::Gossip,
        BarkTag::Vow,
        BarkTag::Grief,
        BarkTag::Betrayal,
        BarkTag::Bored,
        BarkTag::Hungry,
        BarkTag::Order,
    ];
}

/// A place a plan can refer to, as the leader believes it to be.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainNote {
    pub fixture: FixtureId,
    pub what: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RosterEntry {
    pub agent: AgentId,
    pub name: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum DeliberationJob {
    /// A leader thinking about how to deal with someone, from what they believe about them.
    Plan {
        job_id: u64,
        leader: PersonaSheet,
        target: AgentId,
        /// What the leader believes about the target, in words (hearsay included, right or wrong).
        dossier: Vec<String>,
        /// The believed habits, strongest first.
        habits: Vec<(HabitFeature, f32)>,
        roster: Vec<RosterEntry>,
        terrain: Vec<TerrainNote>,
        /// How earlier plan shapes went against this target, as the leader remembers it.
        history: Vec<(TacticKind, String)>,
    },
    /// Wording for a rumour the teller is about to pass on, and possibly a street name for its subject.
    RumorWording { job_id: u64, teller: PersonaSheet, rumor: Rumor, subject_known_as: Option<String> },
    /// Coin a street name for someone from what is said about them.
    Nickname { job_id: u64, coiner: PersonaSheet, subject: AgentId, deeds: Vec<String> },
    /// A bank of short lines in this person's voice, a few per tag.
    Barks { job_id: u64, speaker: PersonaSheet, tags: Vec<BarkTag>, lang: Lang, recent_memories: Vec<String> },
    /// Looking back over recent events and drawing one lesson.
    Reflect { job_id: u64, thinker: PersonaSheet, episodes: Vec<String> },
}

impl DeliberationJob {
    pub fn job_id(&self) -> u64 {
        match self {
            DeliberationJob::Plan { job_id, .. }
            | DeliberationJob::RumorWording { job_id, .. }
            | DeliberationJob::Nickname { job_id, .. }
            | DeliberationJob::Barks { job_id, .. }
            | DeliberationJob::Reflect { job_id, .. } => *job_id,
        }
    }
}

/// The closed set of lessons reflection can produce. Each nudges one of the mind's own parameters.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Lesson {
    DistrustBait,
    DontFightAlone,
    StrikeFirst,
    KeepYourHeadDown,
    PayUpAndLive,
    NeverPayAgain,
    WatchYourBack,
    TrustNoOne,
    StandByYourOwn,
    WaitForWeakness,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum DeliberationOutput {
    Plan(Plan),
    RumorWording { text: String },
    Nickname { name: String },
    Barks { lines: Vec<(BarkTag, String)> },
    Reflect { lesson: Lesson, strength: f32, diary: String },
    /// The source declined or failed; the caller should fall back.
    Failed { why: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeliberationResult {
    pub job_id: u64,
    pub output: DeliberationOutput,
    pub source: MindSource,
    pub latency_ms: u32,
}

/// System Two. Implemented by `cortex` (Claude, with a template fallback).
pub trait Deliberator {
    fn submit(&mut self, job: DeliberationJob);
    fn poll(&mut self) -> Vec<DeliberationResult>;
    fn live(&self) -> bool;
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Lang {
    Zh,
    En,
}
