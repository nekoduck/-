//! Run configuration. Defaults describe the real game; the other settings exist for the audit's ablations.

use crate::brain::Lang;
use crate::basics::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimConfig {
    pub seed: u64,
    pub n_npcs: u32,
    /// Population the street drifts back toward through slow immigration.
    pub pop_cap: u32,
    /// Ticks per in-game day.
    pub day_ticks: Tick,
    /// Days simulated before the player arrives, so that relations and customs already exist.
    pub warmup_days: u32,
    /// 1.0 = the real, scarce game. 0.0 = abundance (restock far above need). Audit ablation only.
    pub scarcity: f32,
    /// false removes the structural traps (supply off the main path, open street ends, no keepsakes or pass).
    /// Audit ablation only.
    pub gravity_wells: bool,
    /// Whether the human/bot player is present at all (false during prehistory and in some audit runs).
    pub player_present: bool,
    /// Never touch the network: local intuition, template deliberation.
    pub offline: bool,
    /// Where cross-run street memory lives. `None` = start with no memory and save nothing.
    pub legacy_path: Option<String>,
    /// Where cached intuitions live. `None` = no disk cache.
    pub intuition_cache_path: Option<String>,
    pub lang: Lang,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            seed: 1,
            n_npcs: 22,
            pop_cap: 24,
            day_ticks: 7200,
            warmup_days: 6,
            scarcity: 1.0,
            gravity_wells: true,
            player_present: true,
            offline: false,
            legacy_path: Some("save/legacy.json".into()),
            intuition_cache_path: Some("save/intuition_cache.json".into()),
            lang: Lang::Zh,
        }
    }
}

impl SimConfig {
    /// A fully deterministic, network-free, memory-free configuration for audits and tests.
    pub fn headless(seed: u64) -> Self {
        Self { seed, offline: true, legacy_path: None, intuition_cache_path: None, ..Self::default() }
    }
}
