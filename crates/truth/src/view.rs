//! A read-only picture of the moment, for drawing. Built by `sim` from world truth plus what each mind shows on its face.
//!
//! In normal play the picture is limited to what the player's own body could perceive: people the player
//! cannot see are flagged `unseen` and must not be drawn. The debug layers may show everything.

use contract::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Anim {
    Idle,
    /// Idle, at ease (arms down).
    AtEase,
    Rest,
    Walk,
    Run,
    Windup,
    WindupHeavy,
    StrikeLight,
    StrikeHeavy,
    Recover,
    Jump,
    AirStrike,
    Guard,
    Hurt,
    Bend,
    Down,
    Dead,
    Eat,
    Talk,
    Give,
}

/// Something being said right now, with enough structure to draw a pictogram bubble.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpeechView {
    pub utterance: u64,
    pub kind: SpeechKind,
    pub to: Option<AgentId>,
    /// What is demanded or offered, if anything.
    pub good: Option<Good>,
    /// What is wanted in return (offers only).
    pub want: Option<Good>,
    pub loud: bool,
    pub text: Option<String>,
    pub ticks_left: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentView {
    pub id: AgentId,
    pub name: String,
    pub is_player: bool,
    pub body: BodyType,
    /// Index into the recolour table for this body type (0 = original colours).
    pub palette: u8,
    pub pos: Vec2,
    /// Height above the ground while airborne.
    pub z: f32,
    pub facing: f32,
    pub anim: Anim,
    /// Progress through the current animation, 0..1 (looping ones wrap).
    pub anim_t: f32,
    pub posture: Posture,
    /// True health, 0..1. Drawn only for the player's own bar and in the debug layer.
    pub health: f32,
    pub held: Option<ItemKind>,
    /// Keys worn, by the fixture each opens.
    pub keys: Vec<FixtureId>,
    pub squared: bool,
    /// The player's body cannot see this person right now (in a doorway, behind, too far). Do not draw outside debug.
    pub unseen: bool,
    /// Seen but too far or too dark to tell who: draw as a silhouette without name or face.
    pub unrecognised: bool,
    pub face: Face,
    pub speech: Option<SpeechView>,
    /// Ticks since this body last took a blow (for a hit flash); large when never.
    pub since_hit: u32,
    /// Debug layer: an index for "who seems to run with whom", derived by telemetry.
    pub crew: Option<u8>,
    /// Debug layer: where this agent believes the player is, if it has any idea.
    pub believes_player_at: Option<Vec2>,
    /// Debug layer: a few lines of what this agent currently believes and intends.
    pub debug: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemView {
    pub id: ItemId,
    pub kind: ItemKind,
    pub pos: Vec2,
    pub cash: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureView {
    pub id: FixtureId,
    pub kind: FixtureKind,
    pub pos: Vec2,
    pub stock: u32,
    pub price: Option<u32>,
    pub broken: bool,
    /// Doorway: a shadow shows that someone is inside. Stash: open.
    pub tell: bool,
    /// The player carries the key to this.
    pub player_has_key: bool,
}

/// Something that just happened within the player's sight or hearing, for effects.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Fx {
    Hit { on: AgentId, heavy: bool, blocked: bool, from_behind: bool, caught_bending: bool },
    Whiff,
    Feint { by: AgentId },
    Downed { who: AgentId },
    Finished { who: AgentId },
    Gave { from: AgentId, to: AgentId, what: Good },
    Looted { by: AgentId, from: AgentId, what: ItemKind },
    Took { by: AgentId, what: ItemKind },
    Dropped { by: AgentId, what: ItemKind },
    Ate { who: AgentId },
    BrokeOpen { fixture: FixtureId },
    /// A noise from somewhere the player cannot see.
    Noise { kind: NoiseKind },
    /// A trap someone planned has just closed (on anyone).
    Sprung { by: AgentId },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FxView {
    pub tick: Tick,
    pub pos: Vec2,
    pub fx: Fx,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub enum TieKind {
    /// Has stepped in for.
    Backs,
    /// Has given to, without return.
    GivesTo,
    Fears,
    Resents,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TieView {
    pub from: AgentId,
    pub to: AgentId,
    pub kind: TieKind,
    pub strength: f32,
    /// True when the player personally saw enough to know it (shown in normal play); false = debug layer only.
    pub witnessed: bool,
}

/// Something said to the player that can still be answered.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Proposition {
    pub utterance: u64,
    pub from: AgentId,
    pub name: String,
    pub kind: SpeechKind,
    pub good: Option<Good>,
    pub want: Option<Good>,
    pub text: Option<String>,
    pub ticks_left: u32,
}

/// One thing the player can say right now.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SayOption {
    pub kind: SpeechKind,
    pub label: String,
}

/// A line for the street-talk panel: something the player heard.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TalkLine {
    pub tick: Tick,
    pub speaker: String,
    pub text: String,
    /// It was about the player.
    pub about_me: bool,
    /// It came from somewhere off screen.
    pub offscreen: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Hud {
    pub health: f32,
    pub stamina: f32,
    pub hunger: f32,
    pub held: Option<ItemKind>,
    pub pouch: Vec<ItemKind>,
    pub keys: u32,
    pub cash: u32,
    /// What the gate takes.
    pub toll: u32,
    /// What the street has come to call the player, once enough people agree.
    pub nickname: Option<String>,
    /// Going rates the player has seen deals struck at, e.g. ("pipe", "3 food"). Empty until trades have been seen.
    pub street_prices: Vec<(String, String)>,
    /// Things heard, newest last.
    pub talk: Vec<TalkLine>,
    /// What the player has heard said about themselves, beside what they actually did.
    pub said_of_me: Vec<String>,
    pub did_in_fact: Vec<String>,
    pub pending: Vec<Proposition>,
    pub say_menu: Vec<SayOption>,
    /// Who the target ring is on.
    pub target: Option<AgentId>,
    /// What the grab key would do right now, in words.
    pub grab_hint: Option<String>,
    /// One-line hints shown the first time something comes up.
    pub prompts: Vec<String>,
    pub jev: SourceStatus,
    pub claude: SourceStatus,
    /// Days since the player arrived.
    pub day: u32,
    pub phase: f32,
    pub alive_npcs: u32,
    pub game_over: Option<GameOver>,
    /// After the end: what led to it, and what the street will remember.
    pub epilogue: Vec<String>,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub enum GameOver {
    Died,
    ThroughTheGate,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub tick: Tick,
    pub raining: bool,
    pub night: bool,
    pub phase: f32,
    /// How far the player's body can see right now (for darkening what lies beyond).
    pub player_sight: f32,
    pub agents: Vec<AgentView>,
    pub items: Vec<ItemView>,
    pub fixtures: Vec<FixtureView>,
    /// Recent events (about the last second), oldest first.
    pub fx: Vec<FxView>,
    pub ties: Vec<TieView>,
    pub hud: Hud,
    /// Which source produced the most recent appraisal / deliberation (for the HUD lights).
    pub last_s1: Option<MindSource>,
    pub last_s2: Option<MindSource>,
}
