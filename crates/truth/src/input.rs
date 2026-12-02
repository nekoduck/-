//! What the person at the keyboard asks their body to do, and the one interface the frontend needs.
//! The world turns this into an ordinary `Action`; from there on the player's body is a body like any other.

use crate::view::Snapshot;
use contract::{Tick, Vec2};
use serde::{Deserialize, Serialize};

/// One edge-triggered command.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Press {
    Jump,
    Light,
    Heavy,
    /// Take whatever the grab hint on the HUD names.
    Grab,
    /// Put down what is in the hand.
    Drop,
    /// Eat / heal with the first fitting thing carried.
    Use,
    /// Use pouch slot 0..=2 (eat it, or swap it into the hand).
    UseSlot(u8),
    /// Hand the targeted person what they asked for if anything is pending, else what is in the hand.
    Give,
    /// Hand the targeted person one coin.
    GiveCoin,
    /// Move the target ring to the next person in front.
    CycleTarget,
    /// Say entry `i` of `Hud::say_menu`.
    Say(u8),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerInput {
    pub dir: Vec2,
    pub run: bool,
    pub guard: bool,
    pub press: Option<Press>,
}

/// Everything the frontend needs from a running street.
pub trait Stage {
    /// Advance exactly one tick.
    fn step(&mut self, input: &PlayerInput);
    fn snapshot(&self) -> Snapshot;
    fn tick(&self) -> Tick;
}
