//! What one person believes about the street: people, loose things, places, and what they expect to happen.
//! Everything here is built from late, attention-filtered looks; none of it is ever checked against truth.

use crate::pattern::PatStat;
use contract::*;
use serde::{Deserialize, Serialize};

/// The body's own feel, copied each tick.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Me {
    pub pos: Vec2,
    pub facing: f32,
    pub body: BodyType,
    pub condition: Condition,
    pub wind: Wind,
    pub hunger: HungerFeel,
    pub held: Option<CarriedItem>,
    pub pouch: [Option<CarriedItem>; 3],
    pub cash: u32,
    pub doing: Doing,
    pub in_doorway: Option<FixtureId>,
    pub free: bool,
    pub squared: bool,
    pub sight: f32,
    pub rear: f32,
    pub hearing: f32,
    pub refused: Option<Refusal>,
}

impl Default for Me {
    fn default() -> Self {
        Me {
            pos: Vec2::ZERO,
            facing: 1.0,
            body: BodyType::Medium,
            condition: Condition::Fresh,
            wind: Wind::Fresh,
            hunger: HungerFeel::Full,
            held: None,
            pouch: [None; 3],
            cash: 0,
            doing: Doing::Idle,
            in_doorway: None,
            free: true,
            squared: false,
            sight: SIGHT_DAY,
            rear: REAR_SENSE,
            hearing: HEARING,
            refused: None,
        }
    }
}

impl Me {
    pub fn take(&mut self, s: &SelfSense) {
        self.pos = s.pos;
        self.facing = s.facing;
        self.body = s.body;
        self.condition = s.condition;
        self.wind = s.wind;
        self.hunger = s.hunger;
        self.held = s.held;
        for (i, slot) in self.pouch.iter_mut().enumerate() {
            *slot = s.pouch.get(i).copied();
        }
        self.cash = s.cash;
        self.doing = s.doing;
        self.in_doorway = s.in_doorway;
        self.free = s.free;
        self.squared = s.squared;
        self.sight = s.sight;
        self.rear = s.rear_sense;
        self.hearing = s.hearing;
        self.refused = s.refused;
    }
    /// Where a carried item matching `f` is.
    pub fn find(&self, f: impl Fn(&CarriedItem) -> bool) -> Option<Carry> {
        if self.held.as_ref().is_some_and(&f) {
            return Some(Carry::Hand);
        }
        self.pouch.iter().position(|c| c.as_ref().is_some_and(&f)).map(|i| Carry::Pouch(i as u8))
    }
    pub fn has(&self, k: ItemKind) -> bool {
        self.find(|c| c.kind == k).is_some()
    }
    pub fn edible(&self) -> Option<Carry> {
        self.find(|c| c.kind == ItemKind::Food).or_else(|| self.find(|c| c.kind == ItemKind::Scraps))
    }
    pub fn weapon(&self) -> Option<ItemKind> {
        self.held.filter(|c| c.kind.is_weapon()).map(|c| c.kind)
    }
    pub fn has_key_to(&self, f: FixtureId) -> bool {
        self.find(|c| c.kind == ItemKind::Key && c.opens == Some(f)).is_some()
    }
    pub fn free_slots(&self) -> usize {
        self.held.is_none() as usize + self.pouch.iter().filter(|c| c.is_none()).count()
    }
    pub fn count(&self, k: ItemKind) -> usize {
        self.held.iter().chain(self.pouch.iter().flatten()).filter(|c| c.kind == k).count()
    }
    pub fn carried(&self) -> usize {
        4 - self.free_slots()
    }
    /// How far a strike of mine reaches along the street.
    pub fn reach(&self, heavy: bool) -> f32 {
        body_spec(self.body).reach + strike_spec(heavy, self.weapon()).reach_bonus
    }
}

/// Rough fighting weight of a build, relative to a medium one.
pub fn body_power(b: BodyType) -> f32 {
    let s = body_spec(b);
    (s.max_health * s.strength / 100.0).sqrt()
}

/// A statement held about someone, with how much it is believed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Held {
    pub claim: Claim,
    pub weight: f32,
    pub firsthand: bool,
    /// Who it was heard from.
    pub from: Option<AgentId>,
    pub at: Tick,
    /// Already passed on to these people (bounded).
    pub told_to: Vec<AgentId>,
    /// The utterance it was last heard in, if it was heard.
    pub heard_in: Option<u64>,
}

/// A promise remembered.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PledgeMem {
    /// True when they promised me; false when I promised them.
    pub theirs: bool,
    pub deed: Deed,
    pub cond: Cond,
    pub at: Tick,
    /// For a promise of theirs under test: when their time to act runs out.
    pub due: Tick,
}

/// What was done to me that I hold against someone.
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct Offence {
    pub kind: DeedKind,
    pub tick: Tick,
    pub public: bool,
}

/// Everything believed about, and owed to or by, one other person. There is no other social structure.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Person {
    pub id: AgentId,
    // Believed state.
    pub pos: Vec2,
    pub vel: Vec2,
    pub seen_at: Tick,
    /// False until first seen, and after looking at the believed spot and finding nobody.
    pub located: bool,
    /// Seen, attended, in the latest look.
    pub in_view: bool,
    pub facing: f32,
    pub body: Option<BodyType>,
    pub posture: Posture,
    pub doing: Doing,
    pub doing_since: Tick,
    pub hand: HandSeen,
    pub keys: Vec<FixtureId>,
    pub squared: bool,
    pub in_doorway: Option<FixtureId>,
    /// Believed to be carrying food / a lot of money (from watching or hearsay).
    pub has_food: bool,
    pub has_cash: bool,
    pub gone: bool,
    // The ledger: leaky sums, nothing else.
    pub trust: f32,
    pub fear: f32,
    pub fear_peak: f32,
    pub resent: f32,
    pub resent_peak: f32,
    pub gave: f32,
    pub got: f32,
    pub struck: f32,
    pub struck_by: f32,
    pub aided_by: f32,
    /// They did what I asked / they turned me down.
    pub complied: f32,
    pub refused: f32,
    pub est_power: f32,
    /// My unbroken run of getting the better of them.
    pub wins: u8,
    pub yielded_at: Tick,
    pub familiar: f32,
    pub offence: Option<Offence>,
    /// Show the grudge the next time they come into view.
    pub grudge_due: bool,
    pub revenge_live: bool,
    // Hearsay, names, habits, promises.
    pub held: Vec<Held>,
    pub names: Vec<(String, f32)>,
    pub pats: Vec<PatStat>,
    /// Bit per pattern: its circumstances held at the last look (for edge-triggered predictions).
    pub armed: u32,
    /// A confident prediction in flight: (pattern index, deadline).
    pub expect: Option<(u8, Tick)>,
    pub pledges: Vec<PledgeMem>,
    pub told_at: Tick,
    pub attended_at: Tick,
    pub spoke_to_me_at: Tick,
    /// When they last threatened me or told me to hand something over.
    pub menace_at: Tick,
    /// When they were last searched and found to have nothing on them.
    pub bare_at: Tick,
    pub nick_asked: bool,
}

impl Person {
    pub fn new(id: AgentId, now: Tick, trust: f32) -> Person {
        Person {
            id,
            pos: Vec2::ZERO,
            vel: Vec2::ZERO,
            seen_at: 0,
            located: false,
            in_view: false,
            facing: 1.0,
            body: None,
            posture: Posture::Fine,
            doing: Doing::Idle,
            doing_since: now,
            hand: HandSeen::Empty,
            keys: Vec::new(),
            squared: false,
            in_doorway: None,
            has_food: false,
            has_cash: false,
            gone: false,
            trust,
            fear: 0.0,
            fear_peak: 0.0,
            resent: 0.0,
            resent_peak: 0.0,
            gave: 0.0,
            got: 0.0,
            struck: 0.0,
            struck_by: 0.0,
            aided_by: 0.0,
            complied: 0.0,
            refused: 0.0,
            est_power: 1.0,
            wins: 0,
            yielded_at: 0,
            familiar: 0.0,
            offence: None,
            grudge_due: false,
            revenge_live: false,
            held: Vec::new(),
            names: Vec::new(),
            pats: Vec::new(),
            armed: 0,
            expect: None,
            pledges: Vec::new(),
            told_at: 0,
            attended_at: 0,
            spoke_to_me_at: 0,
            menace_at: 0,
            bare_at: 0,
            nick_asked: false,
        }
    }
    pub fn alive(&self) -> bool {
        self.posture != Posture::Dead && !self.gone
    }
    pub fn down(&self) -> bool {
        self.posture == Posture::Down
    }
    /// Where they are believed to be now: last seen place carried a little way along their last heading.
    pub fn guess(&self, now: Tick) -> Vec2 {
        let age = now.saturating_sub(self.seen_at).min(20) as f32;
        self.pos.add(self.vel.scale(age))
    }
    pub fn age(&self, now: Tick) -> Tick {
        now.saturating_sub(self.seen_at)
    }
    pub fn armed_with(&self) -> Option<ItemKind> {
        match self.hand {
            HandSeen::Holding(k) if k.is_weapon() => Some(k),
            _ => None,
        }
    }
    /// Whether their back is to a point.
    pub fn back_to(&self, p: Vec2) -> bool {
        (p.x - self.pos.x) * self.facing < -8.0
    }
    /// Add or strengthen a held statement. Returns true when it is new.
    pub fn hold(&mut self, claim: Claim, weight: f32, firsthand: bool, from: Option<AgentId>, now: Tick) -> bool {
        for h in self.held.iter_mut() {
            let same = match (&h.claim, &claim) {
                (Claim::Deed { kind: a, .. }, Claim::Deed { kind: b, .. }) => a == b,
                (x, y) => x == y,
            };
            if same {
                if let (Claim::Deed { count: old, block: ob, .. }, Claim::Deed { count: new, block: nb, .. }) = (&mut h.claim, &claim) {
                    // First-hand sightings add up; hearsay only ever raises the tally to what was said.
                    *old = if firsthand { old.saturating_add(*new) } else { (*old).max(*new) };
                    *ob = *nb;
                }
                h.weight = (h.weight + weight * (1.0 - h.weight * 0.5)).min(2.0);
                h.firsthand |= firsthand;
                h.at = now;
                if firsthand {
                    h.told_to.clear();
                }
                return false;
            }
        }
        if self.held.len() >= 8 {
            // The weakest statement is crowded out.
            if let Some(i) = (0..self.held.len()).min_by(|a, b| self.held[*a].weight.total_cmp(&self.held[*b].weight).then(a.cmp(b))) {
                if self.held[i].weight >= weight {
                    return false;
                }
                self.held.swap_remove(i);
            }
        }
        self.held.push(Held { claim, weight, firsthand, from, at: now, told_to: Vec::new(), heard_in: None });
        true
    }
    /// Note which utterance a held statement was last heard in.
    pub fn heard_in(&mut self, claim: &Claim, utterance: u64) {
        let same = |h: &Held| match (&h.claim, claim) {
            (Claim::Deed { kind: a, .. }, Claim::Deed { kind: b, .. }) => a == b,
            (x, y) => x == y,
        };
        if let Some(h) = self.held.iter_mut().find(|h| same(h)) {
            h.heard_in = Some(utterance);
        }
    }
    pub fn deed_count(&self, k: DeedKind) -> u8 {
        self.held.iter().find_map(|h| match h.claim {
            Claim::Deed { kind, count, .. } if kind == k => Some(count),
            _ => None,
        }).unwrap_or(0)
    }
    /// The name heard most for them.
    pub fn name(&self) -> Option<&str> {
        let mut best: Option<&(String, f32)> = None;
        for n in &self.names {
            if best.is_none_or(|b| n.1 > b.1) {
                best = Some(n);
            }
        }
        best.map(|n| n.0.as_str())
    }
    pub fn hear_name(&mut self, name: &str, w: f32) {
        if let Some(n) = self.names.iter_mut().find(|n| n.0 == name) {
            n.1 += w;
        } else if self.names.len() < 4 {
            self.names.push((name.to_string(), w));
        }
    }
}

/// A figure seen but not attended to or not recognised: no name, no reading of what it is doing.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Figure {
    pub blob: u32,
    pub pos: Vec2,
    pub prev: Vec2,
    pub facing: f32,
    pub body: BodyType,
    pub posture: Posture,
    pub squared: bool,
    pub armed: bool,
    pub first_seen: Tick,
    pub seen_at: Tick,
}

/// Something lying loose.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Thing {
    pub id: Option<ItemId>,
    pub kind: ItemKind,
    pub pos: Vec2,
    pub cash: u32,
    pub opens: Option<FixtureId>,
    pub first_seen: Tick,
    pub seen_at: Tick,
    /// How used the eyes are to it (0 fresh .. 1 dull).
    pub habit: f32,
    pub dropped_by: Option<AgentId>,
    /// Believed to be put there to draw someone in.
    pub suspect: bool,
}

/// A fixture as remembered.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    pub id: FixtureId,
    pub kind: FixtureKind,
    pub pos: Vec2,
    pub stock: StockHint,
    pub stock_at: Tick,
    pub broken: bool,
    pub tell: bool,
    pub seen_at: Tick,
    /// I have carried its key.
    pub mine: bool,
    pub owner: Option<AgentId>,
    /// What I remember putting in.
    pub saved: u32,
    /// Day on which it was last found to give nothing.
    pub empty_day: Option<u32>,
}

/// Something counted on. If it fails and it cost something, the one who caused it deceived me.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ExpectKind {
    /// They gave up: they will not strike again.
    NoStrike,
    /// We agreed: they will hand this over.
    WillGive(Good),
    /// A thing lying unwatched is safe to take.
    Unwatched,
    /// Someone I deal with is coming over: it is to help.
    ComesToHelp,
    /// A wind-up means a blow is coming.
    BlowComing,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Expectation {
    pub kind: ExpectKind,
    pub from: Option<AgentId>,
    pub since: Tick,
    pub until: Tick,
    /// I have already put something in on the strength of it.
    pub paid: bool,
}

/// How many people are about, from a head count.
pub fn company_of(n: usize) -> Company {
    match n {
        0 => Company::Alone,
        1..=3 => Company::Few,
        _ => Company::Crowd,
    }
}

/// A small set of circumstances, without allocation.
#[derive(Copy, Clone, Debug, Default)]
pub struct CtxSet {
    pub n: usize,
    pub a: [Option<CtxAtom>; 10],
}

impl CtxSet {
    pub fn push(&mut self, c: CtxAtom) {
        if self.n < self.a.len() && !self.has(c) {
            self.a[self.n] = Some(c);
            self.n += 1;
        }
    }
    pub fn has(&self, c: CtxAtom) -> bool {
        self.a[..self.n].iter().any(|x| *x == Some(c))
    }
    pub fn holds(&self, when: &[CtxAtom]) -> bool {
        when.iter().all(|c| self.has(*c))
    }
    pub fn iter(&self) -> impl Iterator<Item = CtxAtom> + '_ {
        self.a[..self.n].iter().flatten().copied()
    }
    /// The first weather or time-of-day atom, if any: the kind of thing omens get made of.
    pub fn ambient(&self) -> Option<CtxAtom> {
        self.iter().find(|c| matches!(c, CtxAtom::Rain | CtxAtom::Night | CtxAtom::Dawn))
    }
}

pub fn ambient_ctx(amb: &Ambient) -> CtxSet {
    let mut c = CtxSet::default();
    if amb.raining {
        c.push(CtxAtom::Rain);
    }
    if amb.night {
        c.push(CtxAtom::Night);
    }
    if amb.dawn {
        c.push(CtxAtom::Dawn);
    }
    c.push(CtxAtom::Block(amb.block));
    c
}
