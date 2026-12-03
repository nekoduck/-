//! What one person has noticed another to do: "when <circumstances>, they <act>", as counts with a bounded
//! effective sample size. Seen acts add whole numbers, hearsay adds fractions, a fright adds grip.

use crate::belief::{CtxSet, Person};
use contract::*;
use serde::{Deserialize, Serialize};

/// The effective sample size never grows past this: recent conduct outweighs old.
pub const N_EFF: f32 = 12.0;
/// A pattern believed this strongly is predicted from.
pub const CONFIDENT: f32 = 0.66;
const MAX_PATS: usize = 14;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatStat {
    pub when: [Option<CtxAtom>; 2],
    pub does: ActAtom,
    /// Times the act followed the circumstances (hearsay counts as fractions).
    pub hits: f32,
    /// Times the circumstances came up.
    pub n: f32,
    pub last: Tick,
    /// Weight left by one bad experience: belief beyond the evidence.
    pub grip: f32,
    pub firsthand: bool,
}

impl PatStat {
    /// How strongly it is believed. One imagined miss keeps a single sighting from being a law.
    pub fn conf(&self) -> f32 {
        (self.hits + self.grip) / (self.n + self.grip + 1.0)
    }
    pub fn confident(&self) -> bool {
        self.conf() >= CONFIDENT
    }
    /// Believed hard on thin evidence.
    pub fn superstition(&self) -> bool {
        self.grip >= 1.0 && self.hits < 2.5 && self.confident()
    }
    pub fn holds(&self, ctx: &CtxSet) -> bool {
        self.when.iter().flatten().all(|c| ctx.has(*c))
    }
    pub fn conditioned(&self) -> bool {
        self.when[0].is_some()
    }
    pub fn pattern(&self) -> Pattern {
        let mut when: Vec<CtxAtom> = self.when.iter().flatten().copied().collect();
        when.sort();
        Pattern { when, does: self.does }
    }
}

fn key(when: &[CtxAtom]) -> [Option<CtxAtom>; 2] {
    let mut k = [when.first().copied(), when.get(1).copied()];
    if let (Some(a), Some(b)) = (k[0], k[1]) {
        if b < a {
            k.swap(0, 1);
        }
    }
    k
}

impl Person {
    fn pat_slot(&mut self, when: [Option<CtxAtom>; 2], does: ActAtom, now: Tick) -> usize {
        if let Some(i) = self.pats.iter().position(|p| p.when == when && p.does == does) {
            return i;
        }
        if self.pats.len() >= MAX_PATS {
            // The least believed, oldest pattern is forgotten. Indices shift, so open predictions are dropped.
            let worst = (0..self.pats.len())
                .min_by(|a, b| {
                    let (x, y) = (&self.pats[*a], &self.pats[*b]);
                    (x.hits + x.grip).total_cmp(&(y.hits + y.grip)).then(x.last.cmp(&y.last)).then(a.cmp(b))
                })
                .unwrap_or(0);
            self.pats.remove(worst);
            self.armed = 0;
            self.expect = None;
        }
        self.pats.push(PatStat { when, does, hits: 0.0, n: 0.0, last: now, grip: 0.0, firsthand: false });
        self.pats.len() - 1
    }

    fn bump(&mut self, when: [Option<CtxAtom>; 2], does: ActAtom, hit: f32, now: Tick, firsthand: bool) {
        let i = self.pat_slot(when, does, now);
        let p = &mut self.pats[i];
        if p.n + hit > N_EFF {
            let k = (N_EFF - hit).max(0.0) / p.n.max(1e-3);
            p.hits *= k;
            p.n *= k;
        }
        p.hits += hit;
        p.n += hit;
        p.last = now;
        p.firsthand |= firsthand;
    }

    /// Record an act seen with my own eyes: unconditionally, under the circumstance most to do with it,
    /// and under the weather or hour (which is how omens start).
    pub fn observe(&mut self, does: ActAtom, ctx: &CtxSet, primary: Option<CtxAtom>, now: Tick) {
        self.bump([None, None], does, 1.0, now, true);
        if let Some(c) = primary {
            self.bump([Some(c), None], does, 1.0, now, true);
        }
        if let Some(c) = ctx.ambient() {
            if Some(c) != primary {
                self.bump([Some(c), None], does, 1.0, now, true);
            }
        }
        if let Some((i, _)) = self.expect {
            if self.pats.get(i as usize).is_some_and(|p| p.does == does) {
                self.expect = None;
            }
        }
    }

    /// Hearsay: a fraction of a sighting, by how far the teller is trusted and how hard they put it.
    pub fn hear_pattern(&mut self, pat: &Pattern, credit: f32, now: Tick) {
        if credit <= 0.01 {
            return;
        }
        self.bump(key(&pat.when), pat.does, credit.min(1.0) * 2.0, now, false);
    }

    /// A bad experience stamps the circumstances it happened under far harder than one sighting deserves.
    pub fn scar(&mut self, does: ActAtom, ctx: &CtxSet, grip: f32, now: Tick) {
        if let Some(c) = ctx.ambient() {
            let i = self.pat_slot([Some(c), None], does, now);
            let p = &mut self.pats[i];
            p.grip = (p.grip + grip).min(4.0);
            p.hits = p.hits.max(1.0);
            p.n = p.n.max(1.0);
            p.last = now;
        }
    }

    /// Whether, as things stand, they are confidently expected to do something matching `f`.
    pub fn predicts(&self, ctx: &CtxSet, f: impl Fn(ActAtom) -> bool) -> bool {
        self.pats.iter().any(|p| f(p.does) && p.confident() && p.n + p.grip >= 2.0 && p.holds(ctx))
    }

    /// Start a prediction for each confident conditioned pattern whose circumstances have just come about.
    pub fn arm_predictions(&mut self, ctx: &CtxSet, now: Tick) {
        let mut mask = 0u32;
        for (i, p) in self.pats.iter().enumerate() {
            if p.conditioned() && p.holds(ctx) {
                mask |= 1 << i;
            }
        }
        let fresh = mask & !self.armed;
        self.armed = mask;
        if self.expect.is_some() || fresh == 0 {
            return;
        }
        for (i, p) in self.pats.iter().enumerate() {
            let checkable = matches!(p.does, ActAtom::Does(_) | ActAtom::Takes(_) | ActAtom::Said(_));
            if fresh & (1 << i) != 0 && checkable && p.confident() && p.n + p.grip >= 2.0 {
                self.expect = Some((i as u8, now + secs(5.0)));
                return;
            }
        }
    }

    /// A confident prediction ran out of time: the belief is halved. Returns the pattern that failed.
    pub fn prediction_missed(&mut self, now: Tick) -> Option<Pattern> {
        let (i, due) = self.expect?;
        if now < due {
            return None;
        }
        self.expect = None;
        let p = self.pats.get_mut(i as usize)?;
        p.n += 1.0;
        p.hits *= 0.5;
        p.grip *= 0.5;
        Some(p.pattern())
    }

    /// The pattern most worth building on: confident, conditioned, first-hand before hearsay.
    pub fn best_pattern(&self) -> Option<&PatStat> {
        let mut best: Option<&PatStat> = None;
        for p in &self.pats {
            if !p.confident() || p.n + p.grip < 2.0 {
                continue;
            }
            let score = |q: &PatStat| (q.conditioned() as u8 as f32) * 2.0 + q.conf() + (q.firsthand as u8 as f32) * 0.5;
            if best.is_none_or(|b| score(p) > score(b)) {
                best = Some(p);
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_size_is_bounded_and_a_miss_halves_the_belief() {
        let mut p = Person::new(AgentId(3), 0, 0.0);
        let mut ctx = CtxSet::default();
        ctx.push(CtxAtom::ItemInView(ItemKind::Pipe));
        for t in 0..40 {
            p.observe(ActAtom::Does(Doing::Bending), &ctx, Some(CtxAtom::ItemInView(ItemKind::Pipe)), t);
        }
        assert!(p.pats.iter().all(|s| s.n <= N_EFF + 1e-3));
        p.armed = 0;
        p.arm_predictions(&ctx, 100);
        assert!(p.expect.is_some());
        let before = p.pats[p.expect.unwrap().0 as usize].hits;
        let missed = p.prediction_missed(100 + secs(5.0)).expect("a missed prediction");
        assert_eq!(missed.does, ActAtom::Does(Doing::Bending));
        assert!(p.pats.iter().any(|s| s.conditioned() && (s.hits - before * 0.5).abs() < 1e-3));
    }

    #[test]
    fn one_fright_in_the_rain_outweighs_its_evidence() {
        let mut p = Person::new(AgentId(3), 0, 0.0);
        let mut ctx = CtxSet::default();
        ctx.push(CtxAtom::Rain);
        p.scar(ActAtom::Did(DeedKind::Beat), &ctx, 3.0, 5);
        assert!(p.pats[0].superstition());
        assert!(p.predicts(&ctx, |a| a == ActAtom::Did(DeedKind::Beat)));
        assert!(!p.predicts(&CtxSet::default(), |a| a == ActAtom::Did(DeedKind::Beat)));
    }
}
