//! World-only tuning numbers. Anything a mind may reason with lives in `contract::rules` instead.

use contract::Tick;

// ---- street generation ----
pub const N_KEYS_MAX: usize = 8;
pub const START_CASH_MIN: u32 = 4;
pub const START_CASH_SPAN: usize = 5; // 4..=8
pub const STASH_START_CASH_SPAN: usize = 7; // 0..=6
pub const TOLL_FRACTION: f32 = 0.4;
/// Share of builds in a street of 22: about 8 light, 9 medium, 5 heavy.
pub const LIGHT_SHARE: f32 = 8.0 / 22.0;
pub const HEAVY_SHARE: f32 = 5.0 / 22.0;
pub const START_HUNGER: (f32, f32) = (0.15, 0.45);
pub const WEAPONS_ON_GROUND: [bool; 5] = [false, false, false, true, true]; // true = bat
/// Depth of the main path, and of the kerb machines move to when the traps are switched off.
pub const CENTRE_Y: f32 = 100.0;
pub const KERB_Y: f32 = 186.0;
pub const WALL_Y: (f32, f32) = (10.0, 30.0);
pub const SPAWN_X: f32 = 24.0;
/// Where things stand inside one block: (offset from the block's west edge, jitter either way).
pub const VENDING_AT: (f32, f32) = (700.0, 150.0);
pub const VENDING_DEPTH_JITTER: f32 = 4.0;
pub const DUMPSTER_AT: (f32, f32) = (270.0, 40.0);
pub const DOORWAYS_AT: [(f32, f32); 2] = [(450.0, 80.0), (1060.0, 70.0)];
pub const STASHES_AT: [(f32, f32); 2] = [(150.0, 60.0), (1250.0, 60.0)];
pub const CLINIC_AT: (f32, f32) = (900.0, 60.0);
pub const GATE_INSET: f32 = 10.0;
/// Bodies and loose things start inside this band of depth, and this far from a block's edges.
pub const START_DEPTH: (f32, f32) = (40.0, 170.0);
pub const START_MARGIN: f32 = 100.0;

// ---- dawn ----
pub const FOOD_PER_DAY: u32 = 46;
pub const FOOD_ABUNDANCE_EXTRA: f32 = 60.0;
pub const FOOD_MIN_PER_MACHINE: u32 = 5;
pub const DUMPSTER_SCRAPS: u32 = 3;
pub const CLINIC_EVERY_DAYS: u32 = 2;
pub const ARRIVAL_CHANCE: f32 = 0.5;
pub const ARRIVAL_CASH_MIN: u32 = 3;
pub const ARRIVAL_CASH_SPAN: usize = 4; // 3..=6
/// Rain and dry spells as fractions of a day; chosen so it rains about 30% of the time.
pub const RAIN_SPELL: (f32, f32) = (0.05, 0.15);
pub const DRY_SPELL: (f32, f32) = (0.12, 0.35);

// ---- bodies in motion ----
pub const DEPTH_SPEED: f32 = 0.6;
pub const RUN_STAMINA_PER_SEC: f32 = 0.10;
pub const REST_STAMINA_PER_SEC: f32 = 0.20;
pub const JUMP_TICKS: u32 = 18;
pub const JUMP_HEIGHT: f32 = 42.0;
pub const JUMP_STAMINA: f32 = 0.05;

// ---- hands ----
/// Long enough that a light swing begun the moment someone bends always lands while they are bent
/// (slowest light swing: 4 + 3 at ease + 2 for a bat = 9).
pub const BEND_TICKS: u32 = 10;
pub const EAT_TICKS: u32 = 20;
/// A full second, so two medkit heals can never fall inside one second.
pub const MEDKIT_TICKS: u32 = 30;

// ---- fighting ----
pub const REEL_TICKS: Tick = 8;
pub const BEND_DAMAGE: f32 = 1.5;
/// Stamina a guard pays per point of incoming damage.
pub const BLOCK_STAMINA_PER_DAMAGE: f32 = 0.006;
/// A target this far behind the striker's centre still counts as in the arc (bodies may overlap a little).
pub const ARC_BACK: f32 = 4.0;
/// Fixtures are wide: a strike reaches one from this much further than it reaches a body.
pub const FIXTURE_PAD: f32 = 20.0;
pub const VENDING_HITS_BARE: u32 = 5;
pub const VENDING_HITS_ARMED: u32 = 3;
pub const SPILL_PILES: u32 = 5;
/// How far spilled coins scatter (along the street, in depth), and how far apart a dead body's things land.
pub const SPILL_SCATTER: (f32, f32) = (45.0, 25.0);
pub const DROP_SPACING: f32 = 8.0;
pub const WEAPON_BREAKS_AT: u32 = 25;
pub const WEAR_WORN_AT: u32 = 10;
pub const WEAR_FAILING_AT: u32 = 19;
pub const START_WEAR_SPAN: usize = 12;
/// A body knocked to zero stays down until it is back above this.
pub const GETUP_HEALTH: f32 = 0.15;

// ---- metabolism ----
pub const REST_HEAL_PER_DAY: f32 = 0.8;
pub const REST_HEAL_MAX_HUNGER: f32 = 0.5;
/// Starvation and rest healing are applied in lumps this far apart, one ledger event each.
pub const LUMP_TICKS: Tick = 30;

// ---- how a body feels to itself, and looks to others ----
pub const CONDITION_STEPS: [f32; 4] = [0.85, 0.6, 0.35, 0.15];
pub const WIND_STEPS: [f32; 2] = [0.5, 0.15];
pub const HUNGER_STEPS: [f32; 3] = [0.3, 0.55, 0.85];
pub const POSTURE_HURT: f32 = 0.5;
pub const POSTURE_STAGGER: f32 = 0.2;

// ---- the lossy projection ----
/// Position error per unit of distance, by day and in the dry.
pub const POS_NOISE_PER_DIST: f32 = 0.04;
pub const NIGHT_NOISE: f32 = 1.8;
pub const RAIN_NOISE: f32 = 1.4;
/// Things lying on the ground cannot be made out further than this.
pub const ITEM_SIGHT: f32 = 300.0;
/// Close enough to be sure which item it is and to count loose coins exactly.
pub const ITEM_ID_DIST: f32 = 120.0;
pub const ROUGH_CASH: f32 = 0.4;
pub const LOOK_INSIDE: f32 = 60.0;
pub const STOCK_LOW: u32 = 3;
pub const VOICE_NOISE: f32 = 0.12;
pub const SOUND_NOISE: f32 = 0.25;
pub const BLOWS_HEARD: f32 = 320.0;
pub const CRASH_HEARD: f32 = 520.0;
pub const RUN_STEPS_HEARD: f32 = 160.0;
pub const WALK_STEPS_HEARD: f32 = 50.0;
/// The dead stop being part of what people perceive after this many days.
pub const CORPSE_SEEN_DAYS: Tick = 2;
