//! Shared types for Echo Street: everything a mind is allowed to know about. No game logic lives here.
//!
//! `mind` and `cortex` depend on this crate and on nothing else of ours. Hard truth (the ledger, the
//! drawable snapshot, run configuration) lives in the `truth` crate, which they cannot see.
//! An NPC only ever receives [`MindInput`]. See `docs/DESIGN.md`.

pub mod action;
pub mod basics;
pub mod brain;
pub mod names;
pub mod percept;
pub mod probe;
pub mod rules;
pub mod social;
pub mod words;

pub use action::*;
pub use basics::*;
pub use brain::*;
pub use names::*;
pub use percept::*;
pub use probe::*;
pub use rules::*;
pub use social::*;
pub use words::*;
