//! The interface between a mind and its sources of intelligence.
//!
//! System One (fast): the mind describes its *believed* situation in bucketed words and, for each thing it
//! currently cares about, asks which options would serve that one concern and which would hurt it.
//! The source never weighs one concern against another. That clash is settled inside the mind, by that
//! person's own leanings, the same way whether the source is live or not.
//!
//! System Two (slow): plans, rumour wording, names, voiced lines, reflection.
//!
//! Both are asynchronous: submit now, poll later. A mind keeps acting meanwhile.

use crate::basics::*;
use crate::probe::*;
use crate::social::*;
use serde::{Deserialize, Serialize};

/// Where a piece of thinking came from. Shown on the HUD and recorded in telemetry.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum MindSource {
    /// The mind's own built-in appraisal.
    #[default]
    Local,
    JevLive,
    JevCache,
    ClaudeLive,
    /// Offline stand-in for System Two.
    Template,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Lang {
    Zh,
    En,
}

/// What a mind is told about the run it lives in. It never sees the seed, the scarcity setting or any other
/// experiment switch.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MindParams {
    pub lang: Lang,
    pub day_ticks: Tick,
    /// For street names: `names::agent_name(name_salt, id, lang)`.
    pub name_salt: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SourceStatus {
    pub live: bool,
    pub calls: u64,
    pub cache_hits: u64,
    pub errors: u64,
    pub avg_latency_ms: u32,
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

/// Everything a language model is told about who someone is. Words only, no numbers, no social titles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PersonaSheet {
    pub agent: AgentId,
    pub name: String,
    pub body: BodyType,
    /// Trait words derived from the personality latent, e.g. "reckless", "holds grudges".
    pub traits: Vec<String>,
    /// Unordered "would rather ... than ..." sentences, one per strong leaning.
    pub leanings: Vec<String>,
    pub voice: Voice,
}

/// One thing the mind believes it could set out to do right now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IntentOption {
    pub intent: Intent,
    /// `intent.key()`.
    pub key: String,
    /// What the model sees as the option's name: short, id-free, unique within the brief.
    pub label: String,
    /// One literal sentence describing the option, written for a reader who knows nothing else.
    pub desc: String,
}

/// One thing the person cares about right now, stated on its own terms.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Concern {
    pub value: Value,
    /// E.g. "not being seen to back down in front of the two who are watching".
    pub text: String,
}

/// A yes/no proposition the mind wants a gut feeling about.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeliefQuery {
    pub key: String,
    pub statement: String,
}

/// The mind's believed situation, in bucketed English words. Identical situations must produce identical
/// briefs (this is what makes intuition cacheable): no raw numbers, no ticks, no coordinates, no proper names
/// (others are "the stranger", "the big one I gave food to", ...).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SituationBrief {
    /// One line: what kind of person this is.
    pub who: String,
    pub traits: Vec<String>,
    /// (aspect, bucket) pairs, e.g. ("health", "badly hurt"), ("hunger", "starving").
    pub body: Vec<(String, String)>,
    /// (feeling, bucket) pairs, e.g. ("fear", "rising").
    pub feelings: Vec<(String, String)>,
    /// What they believe is going on, most salient first, at most 8 short sentences.
    /// Includes what they have learned to expect ("giving to the big one has kept others off me").
    pub beliefs: Vec<String>,
    pub stakes: Vec<String>,
    /// Who is watching, in role words.
    pub audience: Vec<String>,
    pub concerns: Vec<Concern>,
    pub options: Vec<IntentOption>,
    pub queries: Vec<BeliefQuery>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IntuitionRequest {
    pub req_id: u64,
    pub agent: AgentId,
    pub tick: Tick,
    /// Higher = more urgent to answer (near the player, strong feeling, sudden event).
    pub salience: f32,
    pub brief: SituationBrief,
}

/// For one concern: how strongly each option was picked, by option key. `none` is the weight on "none of these".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Votes {
    pub value: Value,
    pub votes: Vec<(String, f32)>,
    pub none: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IntuitionResponse {
    pub req_id: u64,
    pub agent: AgentId,
    pub asked_tick: Tick,
    /// Per concern: which option would serve it best.
    pub helps: Vec<Votes>,
    /// Per concern: which option would hurt it most.
    pub harms: Vec<Votes>,
    /// Coarse, 0..1, if the source rated it. A nudge, not a replacement for the mind's own feeling.
    pub fear: Option<f32>,
    pub anger: Option<f32>,
    /// Believed probability per query key.
    pub nouls: Vec<(String, f32)>,
    pub source: MindSource,
    pub latency_ms: u32,
}

/// System One. Implemented by `cortex` (Jev, with cache). With no live source `poll` returns nothing
/// and the mind uses its own appraisal.
pub trait Intuition: Send {
    /// At most one request per agent is kept waiting; a newer one replaces it.
    fn submit(&mut self, req: IntuitionRequest);
    /// Answers that have arrived. Answers older than the staleness limit (counted in ticks) are dropped.
    fn poll(&mut self, now: Tick) -> Vec<IntuitionResponse>;
    fn live(&self) -> bool;
    fn status(&self) -> SourceStatus;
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
    Offer,
    Accept,
    Refuse,
    Thanks,
    Warning,
    Gossip,
    Pledge,
    Grief,
    /// To someone who let them down.
    Reproach,
    Bored,
    Hungry,
    Ask,
    /// On seeing again someone who wronged them.
    Grudge,
    /// "Where did he go?"
    Searching,
    Startled,
    /// Said as a trap closes.
    Sprung,
}

impl BarkTag {
    pub const ALL: [BarkTag; 25] = [
        BarkTag::Threat,
        BarkTag::Taunt,
        BarkTag::Fear,
        BarkTag::Pain,
        BarkTag::Regret,
        BarkTag::Greed,
        BarkTag::Suspicion,
        BarkTag::Yield,
        BarkTag::Demand,
        BarkTag::Offer,
        BarkTag::Accept,
        BarkTag::Refuse,
        BarkTag::Thanks,
        BarkTag::Warning,
        BarkTag::Gossip,
        BarkTag::Pledge,
        BarkTag::Grief,
        BarkTag::Reproach,
        BarkTag::Bored,
        BarkTag::Hungry,
        BarkTag::Ask,
        BarkTag::Grudge,
        BarkTag::Searching,
        BarkTag::Startled,
        BarkTag::Sprung,
    ];
}

/// A place a plan can refer to, as the planner believes it to be.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainNote {
    pub fixture: FixtureId,
    pub what: String,
}

/// Someone the planner believes might take a part if asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RosterEntry {
    pub agent: AgentId,
    pub name: String,
    pub note: String,
}

/// How an earlier plan against the same person went, as the planner remembers it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanMemory {
    pub roles: Vec<RoleKind>,
    pub exploited: Option<Pattern>,
    /// In words: who got hurt, who lost face, what was gained.
    pub went: String,
}

/// What is said about someone, for lines that refer to them.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Reputation {
    pub known_as: Option<String>,
    pub sayings: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum DeliberationJob {
    /// Someone thinking about how to deal with someone else, from what they believe about them.
    Plan {
        job_id: u64,
        planner: PersonaSheet,
        target: AgentId,
        /// What the planner believes about the target, in words (hearsay included, right or wrong).
        dossier: Vec<String>,
        /// The believed patterns, strongest first, with how sure the planner is.
        patterns: Vec<(Pattern, f32)>,
        roster: Vec<RosterEntry>,
        terrain: Vec<TerrainNote>,
        history: Vec<PlanMemory>,
    },
    /// Wording for a rumour the teller is about to pass on.
    RumorWording { job_id: u64, teller: PersonaSheet, rumor: Rumor, subject_known_as: Option<String> },
    /// Coin a street name for someone from what is said about them.
    Nickname { job_id: u64, coiner: PersonaSheet, subject: AgentId, deeds: Vec<String> },
    /// A bank of short lines in this person's voice, a few per tag. Lines may use the slots
    /// `{nick}` (what the street calls the one addressed), `{habit}` and `{thing}`.
    Barks { job_id: u64, speaker: PersonaSheet, tags: Vec<BarkTag>, about: Option<Reputation>, recent_memories: Vec<String> },
    /// Looking back over something that went wrong (or right) and drawing one rule from it.
    Reflect { job_id: u64, thinker: PersonaSheet, episodes: Vec<String>, blamed: Option<AgentId>, bias: Option<Bias> },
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
    pub fn agent(&self) -> AgentId {
        match self {
            DeliberationJob::Plan { planner, .. } => planner.agent,
            DeliberationJob::RumorWording { teller, .. } => teller.agent,
            DeliberationJob::Nickname { coiner, .. } => coiner.agent,
            DeliberationJob::Barks { speaker, .. } => speaker.agent,
            DeliberationJob::Reflect { thinker, .. } => thinker.agent,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum DeliberationOutput {
    Plan(Plan),
    RumorWording { text: String },
    Nickname { name: String },
    Barks { lines: Vec<(BarkTag, String)> },
    Reflect { rule: LearnedRule, diary: String },
    /// The source declined or failed; the caller falls back.
    Failed { why: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeliberationResult {
    pub job_id: u64,
    pub agent: AgentId,
    /// A stand-in that a later live result with the same `job_id` replaces.
    pub provisional: bool,
    pub output: DeliberationOutput,
    pub source: MindSource,
    pub latency_ms: u32,
}

/// System Two. Implemented by `cortex` (Claude, with an offline stand-in).
pub trait Deliberator: Send {
    fn submit(&mut self, now: Tick, job: DeliberationJob);
    fn poll(&mut self, now: Tick) -> Vec<DeliberationResult>;
    fn live(&self) -> bool;
    fn status(&self) -> SourceStatus;
}
