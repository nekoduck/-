//! What anyone who lives on the street knows about bodies and physics.
//! These are constants of nature, not world state: the world enforces them and a mind may reason with them.
//! Anything that could be read as a social rule is deliberately absent.

use crate::action::ItemKind;
use crate::basics::*;

#[derive(Copy, Clone, Debug)]
pub struct BodySpec {
    pub max_health: f32,
    /// Multiplier on strike damage.
    pub strength: f32,
    /// Units per second.
    pub walk: f32,
    pub run: f32,
    /// How far a bare-handed strike reaches along the street.
    pub reach: f32,
    /// Multiplier on how fast hunger grows.
    pub appetite: f32,
    pub can_jump: bool,
}

pub const fn body_spec(b: BodyType) -> BodySpec {
    match b {
        BodyType::Light => BodySpec { max_health: 80.0, strength: 0.85, walk: 150.0, run: 255.0, reach: 50.0, appetite: 0.85, can_jump: true },
        BodyType::Medium => BodySpec { max_health: 100.0, strength: 1.0, walk: 130.0, run: 215.0, reach: 56.0, appetite: 1.0, can_jump: true },
        BodyType::Heavy => BodySpec { max_health: 140.0, strength: 1.3, walk: 105.0, run: 165.0, reach: 64.0, appetite: 1.3, can_jump: false },
    }
}

#[derive(Copy, Clone, Debug)]
pub struct StrikeSpec {
    /// Ticks from deciding to swing until the blow can land. Visible to anyone watching.
    pub windup: Tick,
    pub active: Tick,
    /// Ticks after the blow during which the striker can do nothing else.
    pub recover: Tick,
    /// Before the striker's strength multiplier.
    pub damage: f32,
    /// Fraction of full stamina spent.
    pub stamina: f32,
    pub reach_bonus: f32,
    pub knocks_down: bool,
}

pub fn strike_spec(heavy: bool, weapon: Option<ItemKind>) -> StrikeSpec {
    let mut s = if heavy {
        StrikeSpec { windup: 11, active: 3, recover: 14, damage: 15.0, stamina: 0.14, reach_bonus: 6.0, knocks_down: true }
    } else {
        StrikeSpec { windup: 4, active: 3, recover: 7, damage: 6.0, stamina: 0.06, reach_bonus: 0.0, knocks_down: false }
    };
    match weapon {
        Some(ItemKind::Pipe) => {
            s.damage *= 1.5;
            s.reach_bonus += 22.0;
        }
        Some(ItemKind::Bat) => {
            s.damage *= 1.8;
            s.reach_bonus += 30.0;
            s.windup += 2;
            s.recover += 2;
        }
        _ => {}
    }
    s
}

/// A strike from the air.
pub const AIR_STRIKE: StrikeSpec = StrikeSpec { windup: 2, active: 4, recover: 6, damage: 9.0, stamina: 0.08, reach_bonus: 4.0, knocks_down: true };
/// A heavy strike aimed at a body on the ground takes this long to wind up. Light strikes never touch the fallen.
pub const FINISH_WINDUP: Tick = 20;
/// A heavy wind-up can be pulled back into a guard during its first ticks.
pub const FEINT_WINDOW: Tick = 4;
/// How many light hits inside `STAGGER_WINDOW` put a body on the ground.
pub const STAGGER_HITS: u32 = 4;
pub const STAGGER_WINDOW: Tick = 45;
pub const DOWN_TICKS: Tick = 75;
/// After getting up, blows do not connect for this long.
pub const GETUP_GRACE: Tick = 20;
/// A guarded blow from the front does this fraction of its damage and costs the guard stamina.
pub const GUARD_LEAK: f32 = 0.2;
/// After striking or guarding, a body stays squared up for this long. A strike from at-ease takes longer.
pub const SQUARED_TICKS: Tick = 75;
pub const AT_EASE_WINDUP_PENALTY: Tick = 3;

/// Two bodies whose depth differs by more than this cannot hit each other.
pub const LANE_TOLERANCE: f32 = 18.0;
pub const BODY_RADIUS: f32 = 16.0;
pub const GRAB_REACH: f32 = 36.0;
pub const GIVE_REACH: f32 = 48.0;
pub const DOORWAY_RADIUS: f32 = 26.0;
/// Someone standing in a doorway cannot be seen from further than this...
pub const DOORWAY_REVEAL_DIST: f32 = 60.0;
/// ...but an occupied doorway casts a shadow that can be noticed from this far when facing it.
pub const DOORWAY_TELL_DIST: f32 = 200.0;
pub const POUCH_SLOTS: usize = 3;

pub const SIGHT_DAY: f32 = 620.0;
pub const SIGHT_NIGHT: f32 = 330.0;
pub const SIGHT_RAIN_FACTOR: f32 = 0.75;
/// Within this distance a figure can be told apart by face.
pub const RECOGNISE_DAY: f32 = 420.0;
pub const RECOGNISE_NIGHT: f32 = 170.0;
/// Within this distance one can tell what someone is holding and doing.
pub const READ_HANDS: f32 = 300.0;
/// Within this distance one can read the mark on a key.
pub const READ_MARK: f32 = 150.0;
/// Someone right behind you is sensed even without looking.
pub const REAR_SENSE: f32 = 70.0;
pub const HEARING: f32 = 260.0;
pub const SHOUT_RANGE: f32 = 560.0;
/// While resting, sight and hearing shrink to this fraction.
pub const REST_SENSE_FACTOR: f32 = 0.35;
/// Standing idle and at ease this long settles a body into rest.
pub const REST_AFTER: Tick = 60;

/// No mind is handed anything it saw or heard sooner than this (200 ms).
pub const MIN_REACTION_TICKS: Tick = 6;
pub const MAX_REACTION_TICKS: Tick = 14;
/// Looking around is sampled this often.
pub const SENSE_EVERY: Tick = 3;

/// Speaking occupies the speaker this long; they cannot strike meanwhile.
pub const SAY_TICKS: Tick = 24;

/// One piece of food takes this much hunger away (hunger runs 0 full .. 1 starving).
pub const FOOD_VALUE: f32 = 0.36;
pub const SCRAPS_VALUE: f32 = 0.14;
/// Hunger gained per day by a body of appetite 1.
pub const HUNGER_PER_DAY: f32 = 1.08;
/// Fraction of full health lost per day while starving.
pub const STARVE_PER_DAY: f32 = 0.5;
/// Food turns to scraps one day after it enters the street; scraps rot away a day later.
pub const FOOD_KEEPS_DAYS: f32 = 1.0;
pub const MEDKIT_HEALS: f32 = 0.4;
/// Every machine takes one coin for one thing.
pub const COIN_PRICE: u32 = 1;

pub const DAWN_UNTIL: f32 = 0.08;
pub const NIGHT_FROM: f32 = 0.62;

pub fn day_of(tick: Tick, day_ticks: Tick) -> u32 {
    (tick / day_ticks.max(1)) as u32
}
/// Time of day in 0..1 (0 = dawn).
pub fn phase_of(tick: Tick, day_ticks: Tick) -> f32 {
    (tick % day_ticks.max(1)) as f32 / day_ticks.max(1) as f32
}
pub fn is_night(phase: f32) -> bool {
    phase >= NIGHT_FROM
}
pub fn is_dawn(phase: f32) -> bool {
    phase < DAWN_UNTIL
}
