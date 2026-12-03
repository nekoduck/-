//! The only social primitive: a ledger kept on each other person, plus one general trust.
//! Every entry is a leaky sum. Nothing here names a kind of relationship.

use crate::belief::{body_power, Me, Person};
use crate::persona::Knobs;
use contract::*;

impl Person {
    /// How much there is between us: trust, backed by things actually handed over and blows taken for me.
    pub fn tie(&self) -> f32 {
        let dealings = self.gave + self.got + 2.0 * self.aided_by;
        self.trust.max(0.0) * (1.0 - (-dealings / 3.0).exp())
    }

    /// What I have had from them beyond what I gave.
    pub fn owed(&self) -> f32 {
        (self.got + 2.0 * self.aided_by - self.gave).max(0.0)
    }

    pub fn shift_trust(&mut self, d: f32) {
        self.trust = (self.trust + d).clamp(-1.0, 1.0);
    }

    /// Fear of them rises by less each time, and what it once reached leaves a floor.
    pub fn frighten(&mut self, amount: f32) {
        let room = (1.0 - self.fear).max(0.0);
        let used = 1.0 / (1.0 + 2.0 * self.fear_peak);
        self.fear = (self.fear + amount * room * used).min(1.0);
        self.fear_peak = self.fear_peak.max(self.fear);
    }

    /// The level fear of them never drops below again.
    pub fn dread(&self, k: &Knobs) -> f32 {
        (0.6 * self.fear_peak).min(k.dread_cap)
    }

    pub fn embitter(&mut self, amount: f32) {
        self.resent = (self.resent + amount).min(4.0);
        self.resent_peak = self.resent_peak.max(self.resent);
    }

    /// Their fighting weight against mine as believed, before what can be seen of their state right now.
    pub fn seed_power(&mut self, mine: BodyType, theirs: BodyType) {
        if self.body.is_none() {
            self.est_power = body_power(theirs) / body_power(mine);
        }
        self.body = Some(theirs);
    }

    /// Believed power ratio right now (above 1: they are the stronger).
    pub fn power_now(&self, me: &Me) -> f32 {
        let mut p = self.est_power;
        p *= match self.posture {
            Posture::Fine => 1.0,
            Posture::Hurt => 0.75,
            Posture::Staggering => 0.5,
            Posture::Down | Posture::Dead => 0.12,
        };
        p *= match self.armed_with() {
            Some(ItemKind::Bat) => 1.45,
            Some(_) => 1.3,
            None => 1.0,
        };
        let mut mine = match me.condition {
            Condition::Fresh | Condition::Bruised => 1.0,
            Condition::Hurt => 0.8,
            Condition::Bad => 0.55,
            Condition::Critical => 0.3,
        };
        mine *= match me.wind {
            Wind::Fresh => 1.0,
            Wind::Winded => 0.85,
            Wind::Spent => 0.55,
        };
        mine *= match me.weapon() {
            Some(ItemKind::Bat) => 1.45,
            Some(_) => 1.3,
            None => 1.0,
        };
        p / mine
    }

    /// Would they do a thing if I asked? Judged from my own ledger only.
    pub fn would_follow(&self) -> bool {
        self.alive() && (self.complied >= 1.0 && self.complied > self.refused || self.tie() > 0.45 && self.aided_by >= 0.8)
    }

    /// Would they step in for me?
    pub fn counts_on(&self) -> bool {
        self.alive() && self.aided_by >= 0.8 && self.trust > 0.2
    }

    /// One slow step of forgetting. Feelings fade at the personal rate, counts much more slowly,
    /// and fear and resentment stop at what their peaks left behind.
    pub fn leak(&mut self, k: &Knobs, steps: f32, trust_rest: f32) {
        let fast = k.keep.powf(steps);
        let mid = k.keep.powf(steps / 3.0);
        let slow = k.keep.powf(steps / 8.0);
        self.fear = (self.fear * fast).max(self.dread(k));
        self.resent = (self.resent * mid).max(self.resent_peak * k.resent_floor);
        self.trust = trust_rest + (self.trust - trust_rest) * mid;
        for x in [&mut self.gave, &mut self.got, &mut self.struck, &mut self.struck_by, &mut self.aided_by, &mut self.complied, &mut self.refused] {
            *x *= slow;
        }
        // A learned sense of who is stronger drifts back toward what their build suggests.
        self.familiar *= slow;
    }
}
