//! cortex: where a mind's fast and slow thinking comes from.
//!
//! System One is Jev (`jev`): it rates options against one concern at a time and never weighs two
//! concerns against each other. System Two is Claude (`claude`): plans, wording, names, lines, reflection.
//! Both have offline stand-ins (`offline`, `standin`) whose results are always labelled `Local`/`Template`.
//! This crate sees only `contract`: no ledger, no snapshot, no run configuration.

mod canon;
mod claude;
mod jev;
mod keys;
mod lines;
mod offline;
pub mod sample;
mod standin;
mod wire;

use contract::{Deliberator, Intuition, Lang};
use std::path::PathBuf;

pub use offline::{OfflineDeliberator, OfflineIntuition};

#[derive(Clone, Debug)]
pub struct CortexConfig {
    pub offline: bool,
    pub lang: Lang,
    pub seed: u64,
    /// Where the intuition cache lives on disk. `None` keeps it in memory only.
    pub cache_path: Option<PathBuf>,
}

pub struct Sources {
    pub s1: Box<dyn Intuition>,
    pub s2: Box<dyn Deliberator>,
}

/// Each path is live when it has a key and `offline` is false, otherwise the offline stand-in.
/// A stand-in never carries a live label.
pub fn build(cfg: &CortexConfig) -> Sources {
    if cfg.offline {
        return build_offline(cfg.seed, cfg.lang);
    }
    let keys = keys::load();
    let record = std::env::var_os("STREET_CORTEX_RECORD").map(PathBuf::from);
    let s1: Box<dyn Intuition> = match keys.jev.and_then(|k| jev::JevIntuition::start(k, cfg.cache_path.clone(), record.clone())) {
        Some(live) => Box::new(live),
        None => Box::new(OfflineIntuition),
    };
    let s2: Box<dyn Deliberator> = match keys.claude.and_then(|k| claude::ClaudeDeliberator::start(k, cfg.lang, cfg.seed, record)) {
        Some(live) => Box::new(live),
        None => Box::new(OfflineDeliberator::new(cfg.seed, cfg.lang)),
    };
    Sources { s1, s2 }
}

/// No threads, no clock, no files.
pub fn build_offline(seed: u64, lang: Lang) -> Sources {
    Sources { s1: Box::new(OfflineIntuition), s2: Box::new(OfflineDeliberator::new(seed, lang)) }
}
