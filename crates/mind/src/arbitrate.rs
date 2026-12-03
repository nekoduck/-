//! Pairwise arbitration between values (DESIGN §3.3 d). A pure function of its arguments: no dice, no clock,
//! no common scale. Values only ever meet two at a time, through that person's own leaning for the pair.

use crate::persona::{pair_index, PairTable};
use contract::*;
use serde::{Deserialize, Serialize};

/// Real options plus the fighting micro-options that go through the same table.
pub const MAX_OPTS: usize = 22;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Cell {
    pub v: Verdict,
    /// Order among this value's own wanted options (lower first). Never compared across values.
    pub pref: u8,
}

/// What each value says about each option.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub cells: [[Cell; MAX_OPTS]; 7],
}

impl Default for Table {
    fn default() -> Self {
        Table { cells: [[Cell { v: Verdict::Silent, pref: 0 }; MAX_OPTS]; 7] }
    }
}

impl Table {
    pub fn get(&self, v: Value, o: usize) -> Verdict {
        self.cells[v.index()][o].v
    }
    pub fn want(&mut self, v: Value, o: usize, pref: u8) {
        self.cells[v.index()][o] = Cell { v: Verdict::Wants, pref };
    }
    pub fn forbid(&mut self, v: Value, o: usize) {
        self.cells[v.index()][o] = Cell { v: Verdict::Forbids, pref: 0 };
    }
    pub fn hush(&mut self, v: Value, o: usize) {
        self.cells[v.index()][o] = Cell { v: Verdict::Silent, pref: 0 };
    }
}

/// One value that currently has something to say.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ClaimIn {
    pub value: Value,
    /// When the thing that set it off happened.
    pub trigger: Tick,
    /// Tie-break from mood (higher first). Only used between claims set off on the same tick.
    pub mood: i8,
}

/// How a pair was settled the last time it came to a clash.
#[derive(Copy, Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Precedent {
    pub winner: Option<Value>,
    pub public: bool,
    pub tick: Tick,
}

pub struct Ctx<'a> {
    pub pairs: &'a PairTable,
    /// Bit per value: the moment speaks for it (watched for face, cornered for staying alive, ...).
    pub moments: u8,
    pub precedents: &'a [Precedent; 21],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub chosen: usize,
    pub because: Value,
    pub runner_up: Option<usize>,
    pub dilemma: Option<(Value, Value)>,
    pub resolved_by: Option<Resolution>,
    /// Bit per value: claims that lost a clash over this choice.
    pub unpaid: u8,
    /// Nobody carried an option: the person goes on with what they were doing, or stands by.
    pub carried_on: bool,
}

fn bit(v: Value) -> u8 {
    1 << v.index()
}

/// Which of two clashing values gives way, for this person, in this moment.
pub fn beats(ctx: &Ctx, a: &ClaimIn, b: &ClaimIn) -> (Value, Resolution) {
    let rule = ctx.pairs.rule(a.value, b.value);
    let lean = if (rule.w > 0.0) == (rule.a == a.value) { a.value } else { b.value };
    if rule.firm {
        return (lean, Resolution::Leaning);
    }
    let newer = if a.trigger != b.trigger {
        if a.trigger > b.trigger {
            a.value
        } else {
            b.value
        }
    } else {
        lean
    };
    let ma = ctx.moments & bit(a.value) != 0;
    let mb = ctx.moments & bit(b.value) != 0;
    let (cand, how) = match (ma, mb) {
        (true, false) => (a.value, if lean == a.value { Resolution::Leaning } else { Resolution::Moment }),
        (false, true) => (b.value, if lean == b.value { Resolution::Leaning } else { Resolution::Moment }),
        (true, true) => (newer, Resolution::Recency),
        (false, false) => (lean, Resolution::Leaning),
    };
    // What was done in front of people sticks: turning against it takes both the moment and the freshest reason.
    let prec = &ctx.precedents[pair_index(a.value, b.value)];
    if let (Some(pw), true) = (prec.winner, prec.public) {
        if pw != cand && how != Resolution::Leaning {
            let cand_moment_only = if cand == a.value { ma && !mb } else { mb && !ma };
            if !(cand_moment_only && newer == cand) {
                return (pw, Resolution::Precedent);
            }
        }
    }
    (cand, how)
}

/// An option is admissible when every value that forbids it is overridden by some value that wants it.
pub fn admissible(table: &Table, claims: &[ClaimIn], ctx: &Ctx, o: usize) -> bool {
    for b in claims {
        if table.get(b.value, o) != Verdict::Forbids {
            continue;
        }
        let overridden = claims.iter().any(|a| table.get(a.value, o) == Verdict::Wants && beats(ctx, a, b).0 == a.value);
        if !overridden {
            return false;
        }
    }
    true
}

/// The wanted options of one claim, best first.
fn wanted(table: &Table, v: Value, n: usize) -> impl Iterator<Item = usize> + '_ {
    let mut order: [(u8, u8); MAX_OPTS] = [(u8::MAX, 0); MAX_OPTS];
    let mut k = 0;
    for o in 0..n {
        let c = table.cells[v.index()][o];
        if c.v == Verdict::Wants {
            order[k] = (c.pref, o as u8);
            k += 1;
        }
    }
    order[..k].sort();
    (0..k).map(move |i| order[i].1 as usize)
}

fn best_admissible(table: &Table, claims: &[ClaimIn], ctx: &Ctx, v: Value, n: usize) -> Option<usize> {
    wanted(table, v, n).find(|o| admissible(table, claims, ctx, *o))
}

fn has_wants(table: &Table, v: Value, n: usize) -> bool {
    (0..n).any(|o| table.get(v, o) == Verdict::Wants)
}

/// Everything `a` wants is forbidden by `b`.
fn vetoed(table: &Table, a: Value, b: Value, n: usize) -> bool {
    has_wants(table, a, n) && (0..n).all(|o| table.get(a, o) != Verdict::Wants || table.get(b, o) == Verdict::Forbids)
}

fn forbidders(table: &Table, claims: &[ClaimIn], o: usize) -> u8 {
    claims.iter().filter(|c| table.get(c.value, o) == Verdict::Forbids).fold(0, |m, c| m | bit(c.value))
}

/// Settle on one of the first `n` options.
///
/// `current` is the option that continues what the person is already doing (if it is still on the table) and
/// `fallback` is standing by; they are used only when no value carries anything.
pub fn arbitrate(table: &Table, claims_in: &[ClaimIn], ctx: &Ctx, n: usize, current: Option<usize>, fallback: usize) -> Outcome {
    // The claim holding attention leads: freshest trigger first, then mood, then a fixed order for determinism.
    let mut claims: [ClaimIn; 7] = [ClaimIn { value: Value::Survive, trigger: 0, mood: 0 }; 7];
    let nc = claims_in.len().min(7);
    claims[..nc].copy_from_slice(&claims_in[..nc]);
    let claims = &mut claims[..nc];
    claims.sort_by(|x, y| y.trigger.cmp(&x.trigger).then(y.mood.cmp(&x.mood)).then(x.value.cmp(&y.value)));
    let claims = &*claims;

    // A dilemma: two claims that veto everything the other wants.
    for i in 0..nc {
        for j in (i + 1)..nc {
            let (a, b) = (&claims[i], &claims[j]);
            if !(vetoed(table, a.value, b.value, n) && vetoed(table, b.value, a.value, n)) {
                continue;
            }
            let (winner, how) = beats(ctx, a, b);
            let loser = if winner == a.value { b.value } else { a.value };
            if let Some(o) = best_admissible(table, claims, ctx, winner, n) {
                return Outcome {
                    chosen: o,
                    because: winner,
                    runner_up: wanted(table, loser, n).next(),
                    dilemma: Some((a.value, b.value)),
                    resolved_by: Some(how),
                    unpaid: bit(loser) | (forbidders(table, claims, o) & !bit(winner)),
                    carried_on: false,
                };
            }
        }
    }

    // The leading claim with something admissible to want carries the choice.
    for (i, c) in claims.iter().enumerate() {
        if let Some(o) = best_admissible(table, claims, ctx, c.value, n) {
            let runner_up = claims[i + 1..].iter().filter_map(|d| best_admissible(table, claims, ctx, d.value, n)).find(|r| *r != o);
            let forb = forbidders(table, claims, o);
            return Outcome {
                chosen: o,
                because: c.value,
                runner_up,
                dilemma: None,
                resolved_by: if forb != 0 { Some(Resolution::Leaning) } else { None },
                unpaid: forb,
                carried_on: false,
            };
        }
    }

    // A ring of vetoes with nobody on top: the reason that struck most recently wins.
    let wanting = claims.iter().filter(|c| has_wants(table, c.value, n)).count();
    if wanting >= 2 {
        let lead = claims.iter().find(|c| has_wants(table, c.value, n)).map(|c| c.value);
        if let Some(lead) = lead {
            if let Some(o) = wanted(table, lead, n).next() {
                let forb = forbidders(table, claims, o);
                let other = claims.iter().map(|c| c.value).find(|v| forb & bit(*v) != 0);
                return Outcome {
                    chosen: o,
                    because: lead,
                    runner_up: None,
                    dilemma: other.map(|x| (lead, x)),
                    resolved_by: Some(Resolution::Recency),
                    unpaid: forb,
                    carried_on: false,
                };
            }
        }
    }

    // Nobody carries anything: go on as before if nothing forbids it, else stand by.
    let keep = current.filter(|o| forbidders(table, claims, *o) == 0);
    let chosen = keep.unwrap_or(fallback);
    // The value that blocked the others is the reason for standing by.
    let blocker = claims.iter().find(|c| (0..n).any(|o| table.get(c.value, o) == Verdict::Forbids)).map(|c| c.value);
    Outcome {
        chosen,
        because: blocker.unwrap_or(Value::Ease),
        runner_up: None,
        dilemma: None,
        resolved_by: None,
        unpaid: 0,
        carried_on: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn latent_where(pred: impl Fn(&PairTable) -> bool) -> PairTable {
        let mut rng = Rng::new(5);
        loop {
            let mut z = [0.0f32; 8];
            for x in z.iter_mut() {
                *x = rng.normal();
            }
            let t = PairTable::from_latent(&z);
            if pred(&t) {
                return t;
            }
        }
    }

    #[test]
    fn dilemma_resolves_and_leaves_a_debt() {
        // Options: 0 flee, 1 strike back, 2 stand by. Staying alive wants 0 and forbids 1; face the reverse.
        let mut t = Table::default();
        t.want(Value::Survive, 0, 0);
        t.forbid(Value::Survive, 1);
        t.want(Value::Face, 1, 0);
        t.forbid(Value::Face, 0);
        let pairs = latent_where(|p| p.rule(Value::Survive, Value::Face).firm && p.leans(Value::Face, Value::Survive));
        let prec = [Precedent::default(); 21];
        let ctx = Ctx { pairs: &pairs, moments: 0, precedents: &prec };
        let claims = [ClaimIn { value: Value::Survive, trigger: 90, mood: 0 }, ClaimIn { value: Value::Face, trigger: 50, mood: 0 }];
        let out = arbitrate(&t, &claims, &ctx, 3, None, 2);
        assert_eq!(out.dilemma, Some((Value::Survive, Value::Face)));
        assert_eq!(out.chosen, 1);
        assert_eq!(out.because, Value::Face);
        assert_eq!(out.resolved_by, Some(Resolution::Leaning));
        assert_ne!(out.unpaid & bit(Value::Survive), 0);
        // Pure: the same history gives the same choice, every time.
        for _ in 0..50 {
            assert_eq!(arbitrate(&t, &claims, &ctx, 3, None, 2), out);
        }
    }

    #[test]
    fn a_soft_leaning_turns_with_the_moment_and_recency() {
        let mut t = Table::default();
        t.want(Value::Survive, 0, 0);
        t.forbid(Value::Survive, 1);
        t.want(Value::Face, 1, 0);
        t.forbid(Value::Face, 0);
        let pairs = latent_where(|p| !p.rule(Value::Survive, Value::Face).firm && p.leans(Value::Survive, Value::Face));
        let mut prec = [Precedent::default(); 21];
        let claims = [ClaimIn { value: Value::Survive, trigger: 50, mood: 0 }, ClaimIn { value: Value::Face, trigger: 90, mood: 0 }];
        // Nobody watching: the standing leaning holds.
        let quiet = arbitrate(&t, &claims, &Ctx { pairs: &pairs, moments: 0, precedents: &prec }, 3, None, 2);
        assert_eq!((quiet.chosen, quiet.resolved_by), (0, Some(Resolution::Leaning)));
        // Watched: this edge, and only this edge, turns.
        let watched = arbitrate(&t, &claims, &Ctx { pairs: &pairs, moments: bit(Value::Face), precedents: &prec }, 3, None, 2);
        assert_eq!((watched.chosen, watched.resolved_by), (1, Some(Resolution::Moment)));
        // Watched and cornered: pulled both ways, the freshest reason wins.
        let both = bit(Value::Face) | bit(Value::Survive);
        let torn = arbitrate(&t, &claims, &Ctx { pairs: &pairs, moments: both, precedents: &prec }, 3, None, 2);
        assert_eq!((torn.chosen, torn.resolved_by), (1, Some(Resolution::Recency)));
        // Having backed down in public before makes backing down again the sticky answer.
        prec[pair_index(Value::Survive, Value::Face)] = Precedent { winner: Some(Value::Survive), public: true, tick: 10 };
        let stuck = arbitrate(&t, &claims, &Ctx { pairs: &pairs, moments: both, precedents: &prec }, 3, None, 2);
        assert_eq!((stuck.chosen, stuck.resolved_by), (0, Some(Resolution::Precedent)));
    }

    #[test]
    fn no_single_ranking_fits_a_cyclic_person() {
        // For a person whose leanings run in a circle, three two-way clashes come out in a way no ranking allows.
        let firm = |p: &PairTable, a, b| p.rule(a, b).firm;
        let pairs = latent_where(|p| {
            p.leans(Value::Face, Value::Survive)
                && p.leans(Value::Survive, Value::Wealth)
                && p.leans(Value::Wealth, Value::Face)
                && firm(p, Value::Face, Value::Survive)
                && firm(p, Value::Survive, Value::Wealth)
                && firm(p, Value::Wealth, Value::Face)
        });
        let prec = [Precedent::default(); 21];
        let ctx = Ctx { pairs: &pairs, moments: 0, precedents: &prec };
        let clash = |a: Value, b: Value| {
            let mut t = Table::default();
            t.want(a, 0, 0);
            t.forbid(a, 1);
            t.want(b, 1, 0);
            t.forbid(b, 0);
            let c = [ClaimIn { value: a, trigger: 5, mood: 0 }, ClaimIn { value: b, trigger: 5, mood: 0 }];
            arbitrate(&t, &c, &ctx, 2, None, 0).because
        };
        assert_eq!(clash(Value::Face, Value::Survive), Value::Face);
        assert_eq!(clash(Value::Survive, Value::Wealth), Value::Survive);
        assert_eq!(clash(Value::Wealth, Value::Face), Value::Wealth);
    }

    #[test]
    fn unopposed_claims_lead_by_recency_and_idle_minds_carry_on() {
        let mut t = Table::default();
        t.want(Value::Eat, 0, 1);
        t.want(Value::Eat, 3, 0);
        t.want(Value::Ease, 1, 0);
        let pairs = PairTable::from_latent(&[0.3, -0.2, 0.1, 0.5, -0.4, 0.2, 0.0, 0.1]);
        let prec = [Precedent::default(); 21];
        let ctx = Ctx { pairs: &pairs, moments: 0, precedents: &prec };
        let claims = [ClaimIn { value: Value::Eat, trigger: 40, mood: 0 }, ClaimIn { value: Value::Ease, trigger: 20, mood: 0 }];
        let out = arbitrate(&t, &claims, &ctx, 4, None, 2);
        assert_eq!((out.chosen, out.because, out.runner_up, out.unpaid), (3, Value::Eat, Some(1), 0));
        let idle = arbitrate(&Table::default(), &[], &ctx, 4, Some(1), 2);
        assert!(idle.carried_on && idle.chosen == 1);
    }
}
