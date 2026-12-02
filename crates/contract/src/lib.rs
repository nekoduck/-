//! Shared types for Echo Street. No game logic lives here.
//!
//! This crate is the only thing `world`, `mind` and `cortex` have in common.
//! `mind` must never depend on `world`: an NPC only ever receives [`Percepts`].
//! See `docs/DESIGN.md`.

pub mod action;
pub mod basics;
pub mod brain;
pub mod config;
pub mod ledger;
pub mod percept;
pub mod social;
pub mod view;

pub use action::*;
pub use basics::*;
pub use brain::*;
pub use config::*;
pub use ledger::*;
pub use percept::*;
pub use social::*;
pub use view::*;
