//! Ids, geometry, time and the deterministic random number generator.

use serde::{Deserialize, Serialize};

/// Simulation ticks per second. The simulation always advances in fixed steps.
pub const TICK_HZ: u32 = 30;
/// Seconds per tick.
pub const DT: f32 = 1.0 / TICK_HZ as f32;

pub type Tick = u64;

/// Convert seconds to ticks (rounded up, at least 1).
pub fn secs(s: f32) -> Tick {
    ((s * TICK_HZ as f32).ceil() as Tick).max(1)
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Default, Serialize, Deserialize)]
pub struct AgentId(pub u32);

/// The human player is always agent 0. NPC minds treat the player as just another agent.
pub const PLAYER: AgentId = AgentId(0);

/// "People say": the named source of a rumour whose teller no longer knows who first saw it.
pub const HEARSAY: AgentId = AgentId(u32::MAX);

/// Ids for requests and jobs: unique across minds without any shared counter.
pub fn make_id(agent: AgentId, seq: u32) -> u64 {
    ((agent.0 as u64) << 32) | seq as u64
}

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Default, Serialize, Deserialize)]
pub struct ItemId(pub u32);

#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Debug, Default, Serialize, Deserialize)]
pub struct FixtureId(pub u32);

/// Street-plane position. `x` runs along the street, `y` is depth (0 = far wall, larger = nearer the camera).
#[derive(Copy, Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn dist(self, o: Vec2) -> f32 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }
    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    pub fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
    pub fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
    pub fn scale(self, k: f32) -> Vec2 {
        Vec2::new(self.x * k, self.y * k)
    }
    /// Unit vector, or zero if this vector is (nearly) zero.
    pub fn norm(self) -> Vec2 {
        let l = self.len();
        if l < 1e-6 {
            Vec2::ZERO
        } else {
            self.scale(1.0 / l)
        }
    }
}

/// World geometry constants (hard truth; minds learn the map by looking).
pub const BLOCK_W: f32 = 1400.0;
pub const N_BLOCKS: u8 = 4;
pub const WORLD_W: f32 = BLOCK_W * N_BLOCKS as f32;
pub const WORLD_D: f32 = 200.0;

/// Which block an x coordinate lies in (clamped to the street).
pub fn block_of(x: f32) -> u8 {
    ((x / BLOCK_W).floor().max(0.0) as u8).min(N_BLOCKS - 1)
}

/// Physical build. A hard fact about a body; it says nothing about social role.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum BodyType {
    Light,
    Medium,
    Heavy,
}

/// Namespaces for random streams, so that no two purposes ever share dice.
#[repr(u64)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum Stream {
    WorldGen = 1,
    Weather,
    Restock,
    Combat,
    Arrivals,
    Persona,
    Mind,
    Bot,
    Cortex,
    Audit,
}

fn mix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Stateless hash of four numbers to a u64 (for noise that must not consume dice).
pub fn hash4(seed: u64, a: u32, b: u32, epoch: u64) -> u64 {
    let k = seed ^ mix64(((a as u64) << 32) | b as u64) ^ mix64(epoch.wrapping_add(0x9E37_79B9_7F4A_7C15));
    mix64(k.wrapping_add(0xD6E8_FEB8_6659_FD93))
}

/// Stateless uniform in [0, 1).
pub fn hash01(seed: u64, a: u32, b: u32, epoch: u64) -> f32 {
    ((hash4(seed, a, b, epoch) >> 40) as f32) / (1u64 << 24) as f32
}

/// Stateless noise in [-1, 1)^2 for (observer, target, time bucket).
pub fn hash_noise(seed: u64, a: u32, b: u32, epoch: u64) -> (f32, f32) {
    let h = hash4(seed, a, b, epoch);
    let x = ((h >> 40) as f32) / (1u64 << 23) as f32 - 1.0;
    let y = (((h >> 16) & 0xFF_FFFF) as f32) / (1u64 << 23) as f32 - 1.0;
    (x, y)
}

/// Deterministic generator (xoshiro256**). Every crate uses this one so runs replay exactly.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        // splitmix64 expansion
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut s = [0u64; 4];
        for slot in s.iter_mut() {
            z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut x = z;
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *slot = x ^ (x >> 31);
        }
        Self { s }
    }
    /// An independent stream derived from this one and a label. Does not advance `self`.
    pub fn fork(&self, label: u64) -> Rng {
        Rng::new(self.s[0] ^ self.s[2].rotate_left(17) ^ label.wrapping_mul(0xD6E8_FEB8_6659_FD93))
    }
    /// The stream for one purpose and one id. Use this instead of ad-hoc labels.
    pub fn stream(&self, s: Stream, id: u32) -> Rng {
        self.fork(((s as u64) << 32) | id as u64)
    }
    pub fn next_u64(&mut self) -> u64 {
        let r = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        r
    }
    /// Uniform in [0, 1).
    pub fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / (1u64 << 24) as f32
    }
    /// Uniform in [lo, hi).
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
    /// Uniform integer in [0, n). Returns 0 when n == 0.
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }
    /// Standard normal (Box–Muller).
    pub fn normal(&mut self) -> f32 {
        let u1 = self.f32().max(1e-7);
        let u2 = self.f32();
        (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
    }
    /// Index sampled in proportion to non-negative weights. Falls back to uniform if all are zero.
    pub fn weighted(&mut self, w: &[f32]) -> usize {
        let total: f32 = w.iter().map(|x| x.max(0.0)).sum();
        if total <= 0.0 || w.is_empty() {
            return self.below(w.len());
        }
        let mut r = self.f32() * total;
        for (i, x) in w.iter().enumerate() {
            r -= x.max(0.0);
            if r <= 0.0 {
                return i;
            }
        }
        w.len() - 1
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
}
