//! Feeling: the leaky integrators (fear, anger, shame, suspicion), the floor that fright leaves behind,
//! the seven biases with their onset and decay, and what shows on the face.
//!
//! A bias never chooses anything. `bends()` only tells the code that builds a choice's inputs (attention,
//! belief, one value's verdicts) that the input is now bent, and it says so no sooner than `LEAD` ticks after
//! the matching expression went up on the face.

use crate::persona::Knobs;
use contract::*;
use serde::{Deserialize, Serialize};

/// An expression is on the face this long before the lapse behind it can be exploited.
pub const LEAD: Tick = 6;
/// And it stays at least this long.
pub const STAY: Tick = 12;
/// Fear at which someone runs on sight. The floor that fright leaves is always below it.
pub const PANIC: f32 = 0.8;

#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BiasState {
    pub on: bool,
    pub since: Tick,
    /// 0 = until something ends it.
    pub until: Tick,
    pub about: Option<Focus>,
    pub who: Option<AgentId>,
    pub level: f32,
}

#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    pub expr: Expression,
    pub about: Option<Focus>,
    pub until: Tick,
}

/// A loss waiting for its second beat (the moment of being out of danger).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PendingRegret {
    pub at: Tick,
    pub bias: Option<Bias>,
    pub blamed: Option<AgentId>,
    pub kind: DeedKind,
    /// What I was doing when it happened.
    pub doing: IntentKind,
    pub ctx: Vec<CtxAtom>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Feel {
    pub fear: f32,
    pub anger: f32,
    pub shame: f32,
    pub suspicion: f32,
    pub fear_peak: f32,
    pub dread_floor: f32,
    /// One slow, autocorrelated process per person. The only dice a mind has after birth.
    pub mood: f32,
    pub pain_at: Tick,
    pub bias: [BiasState; 7],
    pub shown: Option<Shown>,
    pub regret: Option<PendingRegret>,
    /// After being humbled, strength is under-rated for a while (the overshoot).
    pub humbled_until: Tick,
    /// Unbroken wins against each build (light, medium, heavy).
    pub class_wins: [u8; 3],
}

impl Default for Feel {
    fn default() -> Self {
        Feel {
            fear: 0.0,
            anger: 0.0,
            shame: 0.0,
            suspicion: 0.0,
            fear_peak: 0.0,
            dread_floor: 0.0,
            mood: 0.0,
            pain_at: 0,
            bias: [BiasState::default(); 7],
            shown: None,
            regret: None,
            humbled_until: 0,
            class_wins: [0; 3],
        }
    }
}

/// Steady-state order in which an active bias takes the face.
const FACE_ORDER: [Bias; 7] =
    [Bias::Tilt, Bias::Covet, Bias::StaleBelief, Bias::Superstition, Bias::Paranoia, Bias::SunkCost, Bias::Overconfidence];

impl Feel {
    pub fn on(&self, b: Bias) -> bool {
        self.bias[b.index()].on
    }
    /// The bias is on *and* has been showing long enough to be allowed to bend an input.
    pub fn bends(&self, b: Bias, now: Tick) -> bool {
        let s = &self.bias[b.index()];
        s.on && now >= s.since + LEAD
    }
    pub fn state(&self, b: Bias) -> &BiasState {
        &self.bias[b.index()]
    }

    pub fn turn_on(&mut self, b: Bias, about: Option<Focus>, who: Option<AgentId>, until: Tick, level: f32, now: Tick, ev: &mut Vec<MindEvent>) {
        let s = &mut self.bias[b.index()];
        if s.on {
            // Already showing: only the object and the horizon move.
            s.until = if until == 0 || s.until == 0 { 0 } else { s.until.max(until) };
            s.level = s.level.max(level);
            if about.is_some() {
                s.about = about;
            }
            if who.is_some() {
                s.who = who;
            }
            return;
        }
        *s = BiasState { on: true, since: now, until, about, who, level };
        ev.push(MindEvent::BiasOn { bias: b, about });
    }

    /// Ask for a bias to end. It still stays its minimum time on the face.
    pub fn turn_off(&mut self, b: Bias, now: Tick, ev: &mut Vec<MindEvent>) {
        let s = &mut self.bias[b.index()];
        if !s.on {
            return;
        }
        if now < s.since + STAY {
            s.until = s.since + STAY;
            return;
        }
        s.on = false;
        ev.push(MindEvent::BiasOff { bias: b });
    }

    pub fn expire(&mut self, now: Tick, ev: &mut Vec<MindEvent>) {
        for b in Bias::ALL {
            let s = &mut self.bias[b.index()];
            if s.on && s.until != 0 && now >= s.until && now >= s.since + STAY {
                s.on = false;
                ev.push(MindEvent::BiasOff { bias: b });
            }
        }
        if self.shown.is_some_and(|s| now >= s.until) {
            self.shown = None;
        }
    }

    /// Put a passing expression on the face for at least the minimum stay.
    pub fn show(&mut self, expr: Expression, about: Option<Focus>, now: Tick, ticks: Tick) {
        self.shown = Some(Shown { expr, about, until: now + ticks.max(STAY) });
    }

    /// A fright. Each one adds less than the last, and the peak leaves a floor fear never drops below again;
    /// the floor is capped below the level at which one would simply run on sight.
    pub fn frighten(&mut self, amount: f32, k: &Knobs) {
        let used = 1.0 / (1.0 + 2.0 * self.dread_floor);
        self.fear = (self.fear + amount * (1.0 - self.fear).max(0.0) * used).min(1.0);
        self.fear_peak = self.fear_peak.max(self.fear);
        self.dread_floor = self.dread_floor.max((0.6 * self.fear_peak).min(k.dread_cap.min(PANIC - 0.1)));
    }

    /// One tick of fading.
    pub fn leak(&mut self, k: &Knobs) {
        self.fear = (self.fear * k.keep.powi(4)).max(self.dread_floor);
        self.anger *= k.keep.powi(3);
        self.shame *= k.keep.powi(3);
        // Suspicion halves in 30 to 90 seconds, by patience.
        self.suspicion *= k.keep.powi(2);
    }

    pub fn active_biases(&self) -> Vec<Bias> {
        Bias::ALL.into_iter().filter(|b| self.on(*b)).collect()
    }

    /// What shows. A bias in its first moments always owns the face, so its tell is never hidden.
    pub fn face(&self, now: Tick, gaze: Option<Focus>, hungry: bool, idle: bool, plotting: bool) -> Face {
        let mut expr = None;
        let mut about = None;
        let mut newest: Option<&BiasState> = None;
        for b in Bias::ALL {
            let s = &self.bias[b.index()];
            if s.on && now < s.since + STAY && newest.is_none_or(|n| s.since >= n.since) {
                newest = Some(s);
                expr = Some(b.expression());
                about = s.about;
            }
        }
        if expr.is_none() {
            if let Some(s) = self.shown.filter(|s| now < s.until) {
                expr = Some(s.expr);
                about = s.about;
            }
        }
        if expr.is_none() {
            if let Some(b) = FACE_ORDER.into_iter().find(|b| self.on(*b)) {
                expr = Some(b.expression());
                about = self.bias[b.index()].about;
            }
        }
        let mood = self.mood_expr(hungry, idle);
        if expr.is_none() {
            expr = if plotting {
                Some(Expression::Plotting)
            } else if self.fear > 0.5 {
                Some(Expression::Fear)
            } else if self.fear > 0.2 || self.suspicion > 0.2 {
                Some(Expression::Alert)
            } else {
                None
            };
            about = gaze;
        }
        Face { expr, about, mood, gaze: about.or(gaze) }
    }

    /// The strongest feeling in the background.
    fn mood_expr(&self, hungry: bool, idle: bool) -> Option<Expression> {
        let c = [
            (self.fear, Expression::Fear),
            (self.anger, Expression::Rage),
            (self.shame, Expression::Shame),
            (self.suspicion, Expression::Suspicion),
        ];
        let mut best = (0.25, None);
        for (x, e) in c {
            if x > best.0 {
                best = (x, Some(e));
            }
        }
        best.1.or(if hungry {
            Some(Expression::Hungry)
        } else if idle {
            Some(Expression::Bored)
        } else {
            None
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fright_leaves_a_floor_below_panic_and_adds_less_each_time() {
        let k = Knobs::from_latent(&[-2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let mut f = Feel::default();
        f.frighten(0.6, &k);
        let first = f.fear;
        for _ in 0..20_000 {
            f.leak(&k);
        }
        assert!((f.fear - f.dread_floor).abs() < 1e-4 && f.dread_floor > 0.2);
        let before = f.fear;
        f.frighten(0.6, &k);
        assert!(f.fear - before < first, "a second fright adds less");
        for _ in 0..40 {
            f.frighten(1.0, &k);
        }
        assert!(f.dread_floor < PANIC, "the floor stays below running on sight");
    }

    #[test]
    fn a_bias_shows_before_it_bends_and_stays() {
        let mut f = Feel::default();
        let mut ev = Vec::new();
        f.turn_on(Bias::Covet, Some(Focus::Spot(Vec2::new(1.0, 2.0))), None, 20, 1.0, 10, &mut ev);
        assert!(matches!(ev[0], MindEvent::BiasOn { bias: Bias::Covet, .. }));
        for t in 10..10 + LEAD {
            assert!(!f.bends(Bias::Covet, t));
            assert_eq!(f.face(t, None, false, false, false).expr, Some(Expression::Covet));
        }
        assert!(f.bends(Bias::Covet, 10 + LEAD));
        f.turn_off(Bias::Covet, 12, &mut ev);
        f.expire(15, &mut ev);
        assert!(f.on(Bias::Covet), "kept on the face for its minimum stay");
        f.expire(10 + STAY, &mut ev);
        assert!(!f.on(Bias::Covet));
    }
}
