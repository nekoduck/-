//! A read-only picture of the moment, for drawing. Built by `sim` from world truth plus what each mind shows on its face.

use crate::action::*;
use crate::basics::*;
use crate::brain::MindSource;
use crate::percept::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum Anim {
    Idle,
    Walk,
    Run,
    Windup,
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
    /// Sitting at ease (only some bodies have art for it; others fall back to Idle).
    Seated,
}

/// What shows on a face. Every bias or strong feeling a mind is in maps to exactly one of these.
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
    /// Something inside has broken for good.
    Snapped,
    Bored,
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
    /// Inside a doorway.
    pub hidden: bool,
    pub expr: Option<Expression>,
    /// A line being spoken right now.
    pub bark: Option<String>,
    /// Derived by telemetry: an index for "who seems to run with whom" (debug layer only).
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureView {
    pub id: FixtureId,
    pub kind: FixtureKind,
    pub pos: Vec2,
    pub stock: u32,
    pub broken_open: bool,
    pub gate_open: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SourceStatus {
    pub live: bool,
    pub calls: u64,
    pub cache_hits: u64,
    pub errors: u64,
    pub avg_latency_ms: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Hud {
    pub health: f32,
    pub stamina: f32,
    pub hunger: f32,
    pub held: Option<ItemKind>,
    pub pouch: Vec<ItemKind>,
    pub cash: u32,
    /// What the street has come to call the player, once enough people agree.
    pub nickname: Option<String>,
    /// Emergent going rates, e.g. ("pipe", "3.2 food"). Empty until trades have happened.
    pub street_prices: Vec<(String, String)>,
    /// Recent things said within earshot of the player, newest last.
    pub overheard: Vec<String>,
    pub jev: SourceStatus,
    pub claude: SourceStatus,
    pub day: u32,
    pub phase: f32,
    pub alive_npcs: u32,
    pub game_over: Option<GameOver>,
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
    pub agents: Vec<AgentView>,
    pub items: Vec<ItemView>,
    pub fixtures: Vec<FixtureView>,
    pub hud: Hud,
    /// Which source produced the most recent decision of each kind (for the HUD lights).
    pub last_s1: Option<MindSource>,
    pub last_s2: Option<MindSource>,
}
