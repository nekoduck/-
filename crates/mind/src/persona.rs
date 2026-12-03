//! Who a person is: an isotropic eight-dimensional latent, the knobs it drives, the 21 pairwise leanings
//! between values, and a voice sampled independently of all of it.

use contract::*;
use serde::{Deserialize, Serialize};

pub const RISK: usize = 0;
pub const PATIENCE: usize = 1;
pub const SOCIAL: usize = 2;
pub const IMPULSE: usize = 3;
pub const FACE: usize = 4;
pub const GREED: usize = 5;
pub const LOYAL: usize = 6;
pub const GRUDGE: usize = 7;

/// Share of a pair leaning that comes from the value loadings (the rest comes from a direction private to
/// the pair, which is what lets leanings run in circles). Tuned so that about seven in ten people have a cycle.
pub const ALPHA: f32 = 0.7;
/// A leaning weaker than this can be turned by the moment.
pub const FLIP_BAND: f32 = 0.45;
/// A population is accepted when its mean sliced Epps-Pulley statistic is below this.
pub const EP_PASS: f32 = 0.115;
const EP_DIRS: usize = 48;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Persona {
    pub latent: [f32; 8],
    pub voice: Voice,
}

fn sig(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Mechanism parameters read off the latent. Each latent dimension drives at least two that no other does.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Knobs {
    // risk
    /// Believed power ratio above which staying alive forbids hitting someone.
    pub dare: f32,
    /// Whether an uncertain outcome counts as forbidden (timid) or is left alone (gambler).
    pub timid: bool,
    /// Believed power ratio up to which they still dare to ask for things.
    pub ask_power: f32,
    // patience
    /// Per-tick retention of every leaky integrator.
    pub keep: f32,
    /// Whether "wait until they are weak" lessons get formed.
    pub waits_weak: bool,
    /// Quiet ticks before taking it easy starts to speak.
    pub idle_before_rest: Tick,
    // social
    /// Least ticks between unprompted remarks.
    pub talk_gap: Tick,
    /// Attention share for people (things get the complement).
    pub people_w: f32,
    pub things_w: f32,
    /// Unease at having taken more than given.
    pub debt_unease: f32,
    // impulse
    /// How long a dilemma freezes them.
    pub hesitate: Tick,
    /// Humiliation level at which the blood goes hot.
    pub tilt_at: f32,
    pub mood_amp: f32,
    // face
    /// Audience weight needed before face speaks.
    pub face_need: f32,
    /// Share of blame for a loss that goes outward (the rest turns into shame).
    pub outward: f32,
    // greed
    /// How hard a wanted thing grabs the eyes.
    pub covet_gain: f32,
    /// Opportunity size at which money speaks.
    pub wealth_at: f32,
    // loyalty
    /// Tie strength needed before a struck acquaintance moves them.
    pub bond_at: f32,
    pub trust_base: f32,
    // grudge
    /// Fraction of peak resentment that never fades.
    pub resent_floor: f32,
    pub revenge_on: f32,
    pub revenge_off: f32,
    // derived, shared
    /// Base reaction delay in ticks.
    pub react: Tick,
    /// Ticks between looks over the shoulder when wary.
    pub lookback: Tick,
    /// Ceiling of the fear floor: always below the level at which one runs on sight.
    pub dread_cap: f32,
}

impl Knobs {
    pub fn from_latent(z: &[f32; 8]) -> Knobs {
        let half = lerp(40.0, 260.0, sig(z[PATIENCE])) * TICK_HZ as f32;
        let revenge_on = lerp(1.7, 0.6, sig(z[GRUDGE] * 1.2));
        let people_w = lerp(0.7, 1.4, sig(z[SOCIAL]));
        Knobs {
            dare: lerp(0.85, 1.45, sig(z[RISK] * 1.2)),
            timid: z[RISK] < -0.25,
            ask_power: lerp(0.8, 1.6, sig(z[RISK] * 1.2)),
            keep: 0.5f32.powf(1.0 / half),
            waits_weak: z[PATIENCE] > 0.3,
            idle_before_rest: secs(lerp(8.0, 45.0, sig(z[PATIENCE]))),
            talk_gap: secs(lerp(40.0, 6.0, sig(z[SOCIAL]))),
            people_w,
            things_w: 2.1 - people_w,
            debt_unease: sig(z[SOCIAL]),
            hesitate: lerp(36.0, 12.0, sig(z[IMPULSE] * 1.2)).round() as Tick,
            tilt_at: lerp(0.9, 0.35, sig(z[IMPULSE])),
            mood_amp: lerp(0.05, 0.3, sig(z[IMPULSE])),
            face_need: lerp(3.0, 0.5, sig(z[FACE] * 1.2)),
            outward: sig(z[FACE] * 1.5),
            covet_gain: lerp(0.6, 1.6, sig(z[GREED])),
            wealth_at: lerp(1.2, 0.3, sig(z[GREED] * 1.2)),
            bond_at: lerp(0.7, 0.15, sig(z[LOYAL] * 1.2)),
            trust_base: lerp(0.2, 0.6, sig(z[LOYAL])),
            resent_floor: lerp(0.0, 0.5, sig(z[GRUDGE] * 1.2)),
            revenge_on,
            revenge_off: revenge_on * lerp(0.8, 0.35, sig(z[GRUDGE])),
            react: (8.0 + 1.5 * sig(-z[IMPULSE]) + 1.5 * sig(z[PATIENCE])).round() as Tick,
            lookback: secs(lerp(2.0, 6.0, sig(z[RISK] * 0.8 + z[PATIENCE] * 0.4))),
            dread_cap: lerp(0.4, 0.62, sig(-z[RISK])),
        }
    }
}

/// How one person leans between two values.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PairRule {
    pub a: Value,
    pub b: Value,
    /// Positive: `a` overrides `b`.
    pub w: f32,
    /// A firm leaning is not turned by the moment.
    pub firm: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PairTable {
    pub rules: [PairRule; 21],
}

/// Index of the unordered pair in `Value::pairs()` order.
pub fn pair_index(a: Value, b: Value) -> usize {
    let (i, j) = if a.index() < b.index() { (a.index(), b.index()) } else { (b.index(), a.index()) };
    // Pairs (i, j) with i < j, row by row.
    i * 7 - i * (i + 1) / 2 + (j - i - 1)
}

/// How much each value draws on each latent dimension.
const LOAD: [[f32; 8]; 7] = [
    // risk  patience social impulse face  greed loyal grudge
    [-1.0, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],  // Survive
    [0.0, -0.5, 0.0, 0.3, 0.0, 0.2, 0.0, 0.0],  // Eat
    [0.0, 0.3, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],   // Wealth
    [0.2, 0.0, 0.0, 0.2, 1.0, 0.0, 0.0, 0.0],   // Face
    [0.0, 0.0, 0.4, 0.0, 0.0, 0.0, 1.0, 0.0],   // Bond
    [0.0, 0.0, 0.0, 0.3, 0.0, 0.0, 0.0, 1.0],   // Revenge
    [0.0, 0.3, -0.2, -0.4, 0.0, -0.3, 0.0, 0.0], // Ease
];

/// The fixed direction private to one pair of values. The same for everybody, forever.
fn pair_direction(idx: usize) -> [f32; 8] {
    let mut r = Rng::new(0xEC40_57EE_7000 + idx as u64);
    let mut d = [0.0f32; 8];
    let mut n = 0.0;
    for x in d.iter_mut() {
        *x = r.normal();
        n += *x * *x;
    }
    let n = n.sqrt().max(1e-6);
    for x in d.iter_mut() {
        *x /= n;
    }
    d
}

impl PairTable {
    pub fn from_latent(z: &[f32; 8]) -> PairTable {
        let pairs = Value::pairs();
        let mut rules = [PairRule { a: Value::Survive, b: Value::Eat, w: 0.0, firm: true }; 21];
        for (idx, (a, b)) in pairs.into_iter().enumerate() {
            let dir = pair_direction(idx);
            let mut w = 0.0;
            for k in 0..8 {
                w += ALPHA * (LOAD[a.index()][k] - LOAD[b.index()][k]) * z[k] + (1.0 - ALPHA) * 1.6 * dir[k] * z[k];
            }
            if w == 0.0 {
                w = 1e-4;
            }
            rules[idx] = PairRule { a, b, w, firm: w.abs() >= FLIP_BAND };
        }
        PairTable { rules }
    }

    pub fn rule(&self, a: Value, b: Value) -> &PairRule {
        &self.rules[pair_index(a, b)]
    }

    /// Whether `a` overrides `b` by standing leaning alone.
    pub fn leans(&self, a: Value, b: Value) -> bool {
        let r = self.rule(a, b);
        (r.w > 0.0) == (r.a == a)
    }

    /// True when some three values override each other in a circle.
    pub fn has_cycle(&self) -> bool {
        let v = Value::ALL;
        for i in 0..7 {
            for j in (i + 1)..7 {
                for k in (j + 1)..7 {
                    let ij = self.leans(v[i], v[j]);
                    let jk = self.leans(v[j], v[k]);
                    let ki = self.leans(v[k], v[i]);
                    if ij == jk && jk == ki {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn draw_latent(rng: &mut Rng) -> [f32; 8] {
    let mut z = [0.0f32; 8];
    for x in z.iter_mut() {
        *x = rng.normal();
    }
    z
}

/// Centre and whiten so the sample covariance is the identity. Left as drawn when there are too few rows.
fn whiten(rows: &mut [[f32; 8]]) {
    let n = rows.len();
    if n < 12 {
        return;
    }
    let mut mean = [0.0f64; 8];
    for r in rows.iter() {
        for k in 0..8 {
            mean[k] += r[k] as f64 / n as f64;
        }
    }
    let mut c = [[0.0f64; 8]; 8];
    for r in rows.iter() {
        for i in 0..8 {
            for j in 0..8 {
                c[i][j] += (r[i] as f64 - mean[i]) * (r[j] as f64 - mean[j]) / n as f64;
            }
        }
    }
    // Cholesky c = l l^T.
    let mut l = [[0.0f64; 8]; 8];
    for i in 0..8 {
        for j in 0..=i {
            let mut s = c[i][j];
            for k in 0..j {
                s -= l[i][k] * l[j][k];
            }
            if i == j {
                if s <= 1e-9 {
                    return;
                }
                l[i][j] = s.sqrt();
            } else {
                l[i][j] = s / l[j][j];
            }
        }
    }
    // y = l^-1 (x - mean), by forward substitution.
    for r in rows.iter_mut() {
        let mut y = [0.0f64; 8];
        for i in 0..8 {
            let mut s = r[i] as f64 - mean[i];
            for k in 0..i {
                s -= l[i][k] * y[k];
            }
            y[i] = s / l[i][i];
        }
        for i in 0..8 {
            r[i] = y[i] as f32;
        }
    }
}

/// Mean Epps-Pulley statistic of the sample against a standard normal, over random one-dimensional projections.
/// Zero for a perfect match; grows with any departure in any direction (Cramer-Wold).
pub fn sliced_epps_pulley(latents: &[[f32; 8]], n_dirs: usize, rng: &mut Rng) -> f32 {
    let n = latents.len();
    if n == 0 || n_dirs == 0 {
        return 0.0;
    }
    let nf = n as f64;
    let mut total = 0.0f64;
    let mut proj = vec![0.0f64; n];
    for _ in 0..n_dirs {
        let d = draw_latent(rng);
        let norm = d.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>().sqrt().max(1e-9);
        for (p, row) in proj.iter_mut().zip(latents.iter()) {
            *p = (0..8).map(|k| row[k] as f64 * d[k] as f64).sum::<f64>() / norm;
        }
        // Weighted L2 distance between the empirical and the standard normal characteristic functions,
        // with a standard normal weight: closed form.
        let mut pairs = 0.0;
        let mut singles = 0.0;
        for i in 0..n {
            singles += (-proj[i] * proj[i] / 4.0).exp();
            for j in 0..n {
                let dlt = proj[i] - proj[j];
                pairs += (-dlt * dlt / 2.0).exp();
            }
        }
        total += pairs / nf - std::f64::consts::SQRT_2 * singles + nf / 3.0f64.sqrt();
    }
    (total / n_dirs as f64) as f32
}

const EN_CATCH: [&str; 12] = [
    "you hear me", "no joke", "mark my words", "like I said", "plain as day", "I swear", "listen", "end of story", "you'll see",
    "trust me on that", "one way or another", "bet on it",
];
const EN_TIC: [&str; 10] = ["eh", "huh", "see", "right", "heh", "tch", "yeah", "", "mm", "pal"];
const EN_MANNER: [&str; 10] = [
    "clipped, sarcastic, never asks questions",
    "slow and flat, long pauses",
    "loud, repeats the last word",
    "mutters, trails off",
    "sing-song, mocking",
    "blunt, short words only",
    "wheedling, over-polite when scared",
    "dry, counts things out loud",
    "rambling, loses the thread",
    "cold, no slang at all",
];
const ZH_CATCH: [&str; 12] =
    ["我跟你讲", "说白了", "你信不信", "不是我说", "讲真的", "听好了", "明摆着", "走着瞧", "老实讲", "记着", "一句话", "丑话说前头"];
const ZH_TIC: [&str; 10] = ["啊", "嘛", "哈", "呗", "啧", "嗯", "哼", "", "呐", "是吧"];
const ZH_MANNER: [&str; 10] = [
    "话短，带刺，从不发问",
    "慢吞吞，爱停顿",
    "嗓门大，爱重复最后几个字",
    "嘟囔，说半句咽半句",
    "阴阳怪气，拖长音",
    "直来直去，只用短句",
    "一害怕就客气得过头",
    "干巴巴，爱数数",
    "东拉西扯，常跑题",
    "冷冰冰，一个脏字不带",
];

/// A way of talking, drawn on its own stream so it says nothing about the latent.
fn draw_voice(lang: Lang, rng: &mut Rng) -> Voice {
    let (c, t, m): (&[&str], &[&str], &[&str]) = match lang {
        Lang::En => (&EN_CATCH, &EN_TIC, &EN_MANNER),
        Lang::Zh => (&ZH_CATCH, &ZH_TIC, &ZH_MANNER),
    };
    Voice {
        talkative: rng.f32(),
        crude: rng.f32(),
        catchphrase: c[rng.below(c.len())].to_string(),
        tic: t[rng.below(t.len())].to_string(),
        manner: m[rng.below(m.len())].to_string(),
    }
}

/// Draw a population whose latents are isotropic: N(0, I), whitened to identity sample covariance,
/// redrawn until the sliced Epps-Pulley statistic passes.
pub fn sample_population(n: usize, lang: Lang, rng: &mut Rng) -> Vec<Persona> {
    let dirs = rng.fork(0x51CE);
    let mut best: Vec<[f32; 8]> = Vec::new();
    let mut best_stat = f32::INFINITY;
    for _ in 0..200 {
        let mut rows: Vec<[f32; 8]> = (0..n).map(|_| draw_latent(rng)).collect();
        whiten(&mut rows);
        let stat = sliced_epps_pulley(&rows, EP_DIRS, &mut dirs.clone());
        if stat < best_stat {
            best_stat = stat;
            best = rows;
        }
        if best_stat < EP_PASS {
            break;
        }
    }
    let mut vrng = rng.fork(0x0701CE);
    best.into_iter().map(|latent| Persona { latent, voice: draw_voice(lang, &mut vrng) }).collect()
}

/// Someone new: of several candidates, the one that leaves the street's spread of characters most isotropic.
pub fn sample_newcomer(existing: &[[f32; 8]], lang: Lang, rng: &mut Rng) -> Persona {
    let dirs = rng.fork(0x51CE);
    let mut all: Vec<[f32; 8]> = existing.to_vec();
    all.push([0.0; 8]);
    let last = all.len() - 1;
    let mut best = draw_latent(rng);
    let mut best_stat = f32::INFINITY;
    for i in 0..16 {
        let cand = if i == 0 { best } else { draw_latent(rng) };
        all[last] = cand;
        let stat = sliced_epps_pulley(&all, 24, &mut dirs.clone());
        if stat < best_stat {
            best_stat = stat;
            best = cand;
        }
    }
    Persona { latent: best, voice: draw_voice(lang, &mut rng.fork(0x0701CE)) }
}

const TRAIT_HI: [&str; 8] =
    ["reckless", "patient", "seeks company", "hot-headed", "proud", "grasping", "stands by people", "holds grudges"];
const TRAIT_LO: [&str; 8] = [
    "cautious",
    "lives for today",
    "keeps to themselves",
    "cool-headed",
    "thick-skinned",
    "content with little",
    "looks out for themselves",
    "lets things go",
];

/// Trait words for the marked dimensions, in latent order.
pub fn trait_words(z: &[f32; 8]) -> Vec<String> {
    let mut v = Vec::new();
    for k in 0..8 {
        if z[k] > 0.6 {
            v.push(TRAIT_HI[k].to_string());
        } else if z[k] < -0.6 {
            v.push(TRAIT_LO[k].to_string());
        }
    }
    if v.is_empty() {
        v.push("unremarkable".to_string());
    }
    v
}

fn losing(v: Value) -> &'static str {
    match v {
        Value::Survive => "get hurt",
        Value::Eat => "go hungry",
        Value::Wealth => "lose money",
        Value::Face => "lose face",
        Value::Bond => "let someone down",
        Value::Revenge => "let a wrong go",
        Value::Ease => "wear themselves out",
    }
}

/// "Would rather ... than ..." for the firmest leanings. Unordered statements about pairs, not a ranking.
pub fn leaning_words(t: &PairTable) -> Vec<String> {
    let mut idx: Vec<usize> = (0..21).filter(|i| t.rules[*i].firm).collect();
    idx.sort_by(|x, y| t.rules[*y].w.abs().total_cmp(&t.rules[*x].w.abs()).then(x.cmp(y)));
    idx.truncate(4);
    idx.sort();
    idx.into_iter()
        .map(|i| {
            let r = &t.rules[i];
            let (win, lose) = if r.w > 0.0 { (r.a, r.b) } else { (r.b, r.a) };
            format!("would rather {} than {}", losing(lose), losing(win))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_index_matches_contract_order() {
        for (i, (a, b)) in Value::pairs().into_iter().enumerate() {
            assert_eq!(pair_index(a, b), i);
            assert_eq!(pair_index(b, a), i);
        }
    }

    #[test]
    fn population_is_isotropic() {
        let mut rng = Rng::new(7);
        let pop = sample_population(22, Lang::En, &mut rng);
        let rows: Vec<[f32; 8]> = pop.iter().map(|p| p.latent).collect();
        let stat = sliced_epps_pulley(&rows, 64, &mut Rng::new(99));
        assert!(stat < EP_PASS * 1.4, "sliced Epps-Pulley {stat}");
        // Sample covariance is the identity.
        for i in 0..8 {
            for j in 0..8 {
                let c: f32 = rows.iter().map(|r| r[i] * r[j]).sum::<f32>() / rows.len() as f32;
                let want = if i == j { 1.0 } else { 0.0 };
                assert!((c - want).abs() < 0.02, "cov[{i}][{j}] = {c}");
            }
        }
        // A collapsed population must fail the same test.
        let flat: Vec<[f32; 8]> = rows.iter().map(|r| [r[0], r[0], r[0], r[0], r[0], r[0], r[0], r[0]]).collect();
        assert!(sliced_epps_pulley(&flat, 64, &mut Rng::new(99)) > EP_PASS * 3.0);
    }

    #[test]
    fn most_people_have_a_cycle() {
        let mut rng = Rng::new(11);
        let mut cyclic = 0;
        let mut flippable = 0;
        for _ in 0..300 {
            let t = PairTable::from_latent(&draw_latent(&mut rng));
            cyclic += t.has_cycle() as u32;
            flippable += t.rules.iter().filter(|r| !r.firm).count();
        }
        eprintln!("cyclic {cyclic}/300, flippable edges per person {:.1}", flippable as f32 / 300.0);
        assert!(cyclic > 180 && cyclic < 255, "cyclic personas: {cyclic}/300");
    }

    #[test]
    fn newcomer_is_deterministic() {
        let pop = sample_population(22, Lang::Zh, &mut Rng::new(3));
        let rows: Vec<[f32; 8]> = pop.iter().map(|p| p.latent).collect();
        let a = sample_newcomer(&rows, Lang::Zh, &mut Rng::new(5));
        let b = sample_newcomer(&rows, Lang::Zh, &mut Rng::new(5));
        assert_eq!(a, b);
    }
}
