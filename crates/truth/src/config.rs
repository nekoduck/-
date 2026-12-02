//! Run configuration. Defaults describe the real game; the other settings exist for ablation checks.
//! No mind ever sees this.

use contract::{Lang, Tick};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimConfig {
    pub seed: u64,
    /// People on the street when it is first made (not counting the player).
    pub n_npcs: u32,
    /// Newcomers arrive only while fewer than this many people (not counting the player) are alive.
    pub pop_cap: u32,
    /// Ticks per in-game day.
    pub day_ticks: Tick,
    /// Days lived before the player first arrives, so that relations and customs already exist.
    pub warmup_days: u32,
    /// Days that pass on the street between two runs of the same save.
    pub interlude_days: u32,
    /// 1.0 = the real, scarce game. 0.0 = abundance (deliveries far above need). Ablation only.
    pub scarcity: f32,
    /// false removes the structural traps (supply off the main path, no keys, gate free). Ablation only.
    pub gravity_wells: bool,
    /// Whether the player's body is on the street at all.
    pub player_present: bool,
    /// Never touch the network: local appraisal, stand-in deliberation.
    pub offline: bool,
    /// Where the street (world and every mind) is kept between runs. `None` = always a fresh street, never saved.
    pub save_path: Option<String>,
    /// Where cached intuitions live. `None` = no disk cache.
    pub intuition_cache_path: Option<String>,
    pub lang: Lang,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            seed: 1,
            n_npcs: 22,
            pop_cap: 22,
            day_ticks: 9000,
            warmup_days: 5,
            interlude_days: 2,
            scarcity: 1.0,
            gravity_wells: true,
            player_present: true,
            offline: false,
            save_path: Some("save/street.json".into()),
            intuition_cache_path: Some("save/intuition_cache.json".into()),
            lang: Lang::Zh,
        }
    }
}

impl SimConfig {
    /// A deterministic, network-free, memory-free configuration for checks.
    pub fn headless(seed: u64) -> Self {
        Self { seed, offline: true, save_path: None, intuition_cache_path: None, ..Self::default() }
    }
}
