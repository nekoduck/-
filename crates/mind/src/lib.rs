//! mind — one person's whole psychology (DESIGN §3). Depends on `contract` only: a mind is handed
//! `MindInput` and nothing else, so it cannot read the truth even by accident.
//!
//! Per tick: intake (looks that have aged past the reaction delay, filtered by attention, become beliefs,
//! ledger entries, pattern counts and checked expectations) -> feel (integrators, biases, face) -> decide
//! (about twice a second, or at once on a blow, a word addressed to me, or a purpose met or failed) ->
//! reflex (the current intent becomes one `Action`).
//!
//! There is no dice roll anywhere on the path from belief to action. The generator held by a mind feeds one
//! thing only: a slow, autocorrelated mood.

pub mod appraise;
pub mod arbitrate;
pub mod attention;
pub mod belief;
pub mod brief;
pub mod feel;
pub mod intake;
pub mod learn;
pub mod options;
pub mod pattern;
pub mod persona;
pub mod plan;
pub mod reflex;
pub mod relation;
pub mod talk;
#[cfg(test)]
mod tests;

use arbitrate::Precedent;
use belief::{Expectation, Figure, Me, Person, Place, Thing};
use contract::*;
use feel::Feel;
use persona::{Knobs, PairTable};
use serde::{Deserialize, Serialize};

pub use persona::{sample_newcomer, sample_population, sliced_epps_pulley, Persona};

/// How often a mind reconsiders when nothing forces it to.
pub const DECIDE_EVERY: Tick = 15;

/// What a mind hands back each tick.
#[derive(Clone, Debug)]
pub struct MindOutput {
    pub action: Action,
    pub ask_s1: Option<IntuitionRequest>,
    pub ask_s2: Vec<DeliberationJob>,
    pub events: Vec<MindEvent>,
}

impl Default for MindOutput {
    fn default() -> Self {
        MindOutput { action: Action::Idle, ask_s1: None, ask_s2: Vec::new(), events: Vec::new() }
    }
}

/// Whether one value currently has something to say. Decided by its own state alone, with hysteresis.
#[derive(Copy, Clone, Debug, Default, Serialize, Deserialize)]
pub struct ClaimState {
    pub active: bool,
    /// When the thing that set it off last happened.
    pub trigger: Tick,
    /// A fingerprint of what set it off, to notice when that changes.
    pub sig: u32,
    /// When it last fell silent.
    pub off_at: Tick,
}

/// One running fight, as its cost to me. What has been sunk into it is what makes it hard to leave.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Engagement {
    pub with: Option<AgentId>,
    pub since: Tick,
    pub last: Tick,
    pub taken: f32,
    pub dealt: u32,
    pub swings: u32,
    /// Things said in front of people that are hard to take back.
    pub boasts: u32,
    /// People I deal with who went down in it.
    pub fallen: u32,
    /// Weapons worn out or lost in it.
    pub broke: u32,
}

impl Engagement {
    pub fn live(&self, now: Tick) -> bool {
        self.with.is_some() && now.saturating_sub(self.last) < secs(6.0)
    }
    pub fn sunk(&self, now: Tick) -> f32 {
        if !self.live(now) {
            return 0.0;
        }
        self.taken * 2.0
            + self.swings as f32 * 0.02
            + now.saturating_sub(self.since) as f32 / 1800.0
            + self.broke as f32 * 0.3
            + self.fallen as f32 * 0.5
            + self.boasts as f32 * 0.25
    }
    pub fn material(&self) -> bool {
        self.broke > 0
    }
    /// How it is going, from my side.
    pub fn tide(&self, now: Tick) -> Tide {
        if now.saturating_sub(self.since) < secs(2.0) {
            Tide::Opening
        } else if self.dealt as f32 * 0.07 >= self.taken {
            Tide::Winning
        } else {
            Tide::Losing
        }
    }
}

/// Frozen between two claims that veto each other.
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct Hesitation {
    /// When the torn look went up. The freeze itself starts a moment later, so the look always leads it.
    pub since: Tick,
    pub until: Tick,
    pub pair: (Value, Value),
}

/// A brief sent to the fast source and not yet answered.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PendingBrief {
    pub req_id: u64,
    pub asked: Tick,
    pub keys: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Mind {
    pub(crate) id: AgentId,
    pub(crate) persona: Persona,
    pub(crate) params: MindParams,
    /// Feeds the mood process and nothing else.
    pub(crate) rng: Rng,
    pub(crate) k: Knobs,
    pub(crate) pairs: PairTable,
    pub(crate) now: Tick,
    pub(crate) born: Tick,
    pub(crate) me: Me,
    pub(crate) amb: Ambient,
    pub(crate) people: Vec<Person>,
    pub(crate) figures: Vec<Figure>,
    pub(crate) things: Vec<Thing>,
    pub(crate) places: Vec<Place>,
    pub(crate) expects: Vec<Expectation>,
    pub(crate) att: attention::Attention,
    pub(crate) feel: Feel,
    pub(crate) claims: [ClaimState; 7],
    pub(crate) unpaid: [f32; 7],
    pub(crate) unpaid_mask: u8,
    pub(crate) precedents: [Precedent; 21],
    pub(crate) rules: learn::RuleStore,
    pub(crate) cur: reflex::Current,
    pub(crate) gates: reflex::Gates,
    pub(crate) talk: talk::TalkState,
    pub(crate) plans: plan::PlanState,
    pub(crate) fight: Engagement,
    pub(crate) hes: Option<Hesitation>,
    pub(crate) last_dilemma: Option<((Value, Value), Tick)>,
    pub(crate) pending_brief: Option<PendingBrief>,
    pub(crate) s1_answer: Option<IntuitionResponse>,
    pub(crate) seq: u32,
    pub(crate) next_decide: Tick,
    pub(crate) urgent: bool,
    pub(crate) trust_general: f32,
    /// Boxes whose key I have carried, and the first of them whose key I no longer have.
    pub(crate) my_boxes: Vec<FixtureId>,
    pub(crate) lost_key: Option<FixtureId>,
    pub(crate) bent_at: Tick,
    pub(crate) busy_at: Tick,
    pub(crate) slight_at: Tick,
    pub(crate) slight_by: Option<AgentId>,
    pub(crate) help_call: Option<(AgentId, Tick)>,
    pub(crate) hunger_at: Tick,
    /// After a fight has run its course there is a spell in which only being hit starts another.
    pub(crate) calm_until: Tick,
    pub(crate) idle_run: u16,
    pub(crate) last_active: Vec<Value>,
    pub(crate) ev: Vec<MindEvent>,
    pub(crate) jobs: Vec<DeliberationJob>,
}

impl Mind {
    pub fn new(id: AgentId, persona: Persona, params: MindParams, rng: Rng) -> Mind {
        let k = Knobs::from_latent(&persona.latent);
        let pairs = PairTable::from_latent(&persona.latent);
        let trust_general = k.trust_base;
        Mind {
            id,
            persona,
            params,
            rng,
            k,
            pairs,
            now: 0,
            born: 0,
            me: Me::default(),
            amb: Ambient::default(),
            people: Vec::new(),
            figures: Vec::new(),
            things: Vec::new(),
            places: Vec::new(),
            expects: Vec::new(),
            att: attention::Attention::default(),
            feel: Feel::default(),
            claims: [ClaimState::default(); 7],
            unpaid: [0.0; 7],
            unpaid_mask: 0,
            precedents: [Precedent::default(); 21],
            rules: learn::RuleStore::default(),
            cur: reflex::Current::default(),
            gates: reflex::Gates::default(),
            talk: talk::TalkState::default(),
            plans: plan::PlanState::default(),
            fight: Engagement::default(),
            hes: None,
            last_dilemma: None,
            pending_brief: None,
            s1_answer: None,
            seq: 0,
            next_decide: (id.0 as Tick) % DECIDE_EVERY,
            urgent: false,
            trust_general,
            my_boxes: Vec::new(),
            lost_key: None,
            bent_at: 0,
            busy_at: 0,
            slight_at: 0,
            slight_by: None,
            help_call: None,
            hunger_at: 0,
            calm_until: 0,
            idle_run: 0,
            last_active: Vec::new(),
            ev: Vec::new(),
            jobs: Vec::new(),
        }
    }

    pub fn id(&self) -> AgentId {
        self.id
    }

    /// Personal reaction delay in ticks: longer when afraid or worn out. The caller clamps it to [6, 14].
    pub fn perception_delay(&self) -> Tick {
        let mut d = self.k.react as f32 + self.feel.fear * 3.0;
        d += match self.me.wind {
            Wind::Fresh => 0.0,
            Wind::Winded => 1.0,
            Wind::Spent => 2.5,
        };
        if self.me.condition >= Condition::Bad {
            d += 1.0;
        }
        (d.round() as Tick).clamp(MIN_REACTION_TICKS, MAX_REACTION_TICKS)
    }

    /// One tick. Never blocks; clears and refills `out`.
    pub fn tick(&mut self, input: &MindInput<'_>, out: &mut MindOutput) {
        out.ask_s1 = None;
        out.ask_s2.clear();
        out.events.clear();
        self.now = input.now;
        let was_free = self.me.free;
        self.me.take(input.me);
        if self.me.free && !was_free {
            // The body is its own again: time to think about what next.
            self.urgent = true;
        }
        if self.born == 0 {
            self.birth();
        }
        self.track_carry();
        for f in input.felt {
            self.on_felt(f);
        }
        if let Some(r) = self.me.refused {
            self.on_refused(r);
        }
        for p in input.senses {
            self.intake(p);
        }
        self.feel_tick();
        if (self.now + self.id.0 as Tick) % 30 == 0 {
            self.slow_tick();
        }
        self.check_purpose();
        if self.hes.is_some_and(|h| self.now >= h.until) {
            self.urgent = true;
        }
        if self.s1_answer.is_some() {
            self.reconsider();
        }
        // A body in the middle of something cannot change course, so there is nothing to decide until it
        // is free or something forces the question (a blow, a word, a purpose met).
        let can_act = self.me.free || self.me.doing == Doing::Down;
        if self.urgent || (self.now >= self.next_decide && can_act) {
            self.decide(input.s1_live, out);
        }
        out.action = self.reflex();
        // Standing idle for long settles a body into rest, which dulls sight and hearing. Only someone who
        // means to rest lets that happen; anyone else shifts their feet now and then.
        let resting = self.cur.live && self.cur.opt.intent.kind == IntentKind::Rest;
        if matches!(out.action, Action::Idle) && self.me.free && !resting {
            self.idle_run += 1;
            if self.idle_run >= REST_AFTER as u16 - 15 {
                self.idle_run = 0;
                out.action = Action::Move { dx: self.me.facing * 0.05, dy: 0.0, run: false };
            }
        } else {
            self.idle_run = 0;
        }
        if self.me.doing == Doing::Bending {
            self.bent_at = self.now;
        }
        out.events.append(&mut self.ev);
        out.ask_s2.append(&mut self.jobs);
    }

    /// An answer from the fast source. It is weighed at the next tick, and only if the options still match.
    pub fn on_intuition(&mut self, now: Tick, r: IntuitionResponse) {
        if self.pending_brief.as_ref().is_some_and(|p| p.req_id == r.req_id) && now.saturating_sub(r.asked_tick) <= 30 {
            self.s1_answer = Some(r);
        } else {
            self.ev.push(MindEvent::Reconsidered { source: r.source, fate: AnswerFate::Dropped });
        }
    }

    pub fn on_deliberation(&mut self, now: Tick, r: DeliberationResult) {
        self.now = self.now.max(now);
        self.take_deliberation(r);
    }

    pub fn face(&self) -> Face {
        let gaze = self.att.foci[0].or_else(|| self.cur.opt.intent.toward.map(Focus::Agent));
        let hungry = self.me.hunger >= HungerFeel::Hungry;
        let idle = matches!(self.cur.opt.intent.kind, IntentKind::Rest | IntentKind::Watch | IntentKind::Wander)
            && self.now.saturating_sub(self.busy_at) > secs(20.0);
        let plotting = self.plans.mine.as_ref().is_some_and(|p| !p.sprung) || self.plans.role.as_ref().is_some_and(|r| !r.sprung);
        let mut f = self.feel.face(self.now, gaze, hungry, idle, plotting);
        if self.hes.is_some() && !Bias::ALL.iter().any(|b| self.feel.on(*b) && self.now < self.feel.state(*b).since + feel::STAY) {
            f.expr = Some(Expression::Hesitate);
        }
        f
    }

    pub fn probe(&self) -> MindProbe {
        let mut debug = Vec::new();
        debug.push(format!("foci {:?}", self.att.foci));
        if let Some(h) = self.hes {
            debug.push(format!("torn {:?} until {}", h.pair, h.until));
        }
        MindProbe {
            agent: self.id,
            latent: self.persona.latent,
            biases: self.feel.active_biases(),
            active: Value::ALL.into_iter().filter(|v| self.claims[v.index()].active).collect(),
            unpaid: Value::ALL.into_iter().filter(|v| self.unpaid[v.index()] >= 0.5).collect(),
            intent: if self.cur.live { Some(self.cur.opt.intent.clone()) } else { None },
            fear: self.feel.fear,
            anger: self.feel.anger,
            shame: self.feel.shame,
            suspicion: self.feel.suspicion,
            dread_floor: self.feel.dread_floor,
            trust_general: self.trust_general,
            rules: self.rules.rules.clone(),
            plan: self.plans.mine.as_ref().map(|p| p.plan.id).or(self.plans.role.as_ref().map(|r| r.plan)),
            debug,
        }
    }

    fn relation_of(&self, p: &Person) -> RelationProbe {
        RelationProbe {
            trust: p.trust,
            fear: p.fear,
            resent: p.resent,
            gave: p.gave.round() as u32,
            got: p.got.round() as u32,
            struck: p.struck.round() as u32,
            struck_by: p.struck_by.round() as u32,
            aided_by: p.aided_by.round() as u32,
            est_power: self.power(p),
            believed_pos: if p.located { Some(p.pos) } else { None },
            last_seen: if p.seen_at > 0 { Some(p.seen_at) } else { None },
            believed_posture: if p.seen_at > 0 { Some(p.posture) } else { None },
            counts_on: p.counts_on(),
            would_follow: p.would_follow(),
        }
    }

    pub fn relation(&self, other: AgentId) -> Option<RelationProbe> {
        self.person(other).map(|p| self.relation_of(p))
    }

    pub fn relations(&self) -> Vec<(AgentId, RelationProbe)> {
        self.people.iter().map(|p| (p.id, self.relation_of(p))).collect()
    }

    pub fn beliefs_about(&self, subject: AgentId) -> Vec<HeldBelief> {
        let Some(p) = self.person(subject) else { return Vec::new() };
        let mut v: Vec<HeldBelief> =
            p.held.iter().map(|h| HeldBelief { claim: h.claim.clone(), weight: h.weight, firsthand: h.firsthand }).collect();
        for s in &p.pats {
            if s.conf() >= 0.5 && s.n + s.grip >= 1.5 {
                v.push(HeldBelief { claim: Claim::Does(s.pattern()), weight: s.conf(), firsthand: s.firsthand });
            }
        }
        v
    }

    /// What this person calls `subject`: the name they have heard most.
    pub fn name_for(&self, subject: AgentId) -> Option<String> {
        self.person(subject).and_then(|p| p.name()).map(|s| s.to_string())
    }

    /// Omens this person holds: circumstances under which they dread someone, believed hard on thin evidence.
    pub fn superstitions(&self) -> Vec<(AgentId, Pattern)> {
        let omen = |s: &&pattern::PatStat| s.superstition() && s.conditioned();
        self.people.iter().flat_map(|p| p.pats.iter().filter(omen).map(|s| (p.id, s.pattern()))).collect()
    }

    pub fn sheet(&self) -> PersonaSheet {
        PersonaSheet {
            agent: self.id,
            name: agent_name(self.params.name_salt, self.id, self.params.lang),
            body: self.me.body,
            traits: persona::trait_words(&self.persona.latent),
            leanings: persona::leaning_words(&self.pairs),
            voice: self.persona.voice.clone(),
        }
    }

    // ---- shared helpers ----

    pub(crate) fn person_idx(&self, id: AgentId) -> Option<usize> {
        self.people.binary_search_by(|p| p.id.cmp(&id)).ok()
    }
    pub(crate) fn person(&self, id: AgentId) -> Option<&Person> {
        self.person_idx(id).map(|i| &self.people[i])
    }
    /// The ledger for `id`, opened on first contact.
    pub(crate) fn person_mut(&mut self, id: AgentId) -> &mut Person {
        let i = match self.people.binary_search_by(|p| p.id.cmp(&id)) {
            Ok(i) => i,
            Err(i) => {
                let rest = (self.trust_general - 0.5) * 0.4;
                self.people.insert(i, Person::new(id, self.now, rest));
                i
            }
        };
        &mut self.people[i]
    }
    pub(crate) fn place(&self, id: FixtureId) -> Option<&Place> {
        self.places.iter().find(|p| p.id == id)
    }
    pub(crate) fn next_id(&mut self) -> u64 {
        self.seq = self.seq.wrapping_add(1);
        make_id(self.id, self.seq)
    }
    /// Something just happened that this value answers to.
    pub(crate) fn poke(&mut self, v: Value) {
        self.claims[v.index()].trigger = self.now;
    }

    /// Believed power ratio of `p` against me right now, as bent by a winning streak or a recent humbling.
    pub(crate) fn power(&self, p: &Person) -> f32 {
        let mut x = p.power_now(&self.me);
        let oc = self.feel.state(Bias::Overconfidence);
        if self.feel.bends(Bias::Overconfidence, self.now) && (oc.who == Some(p.id) || oc.who.is_none()) {
            x *= 0.7;
        }
        if self.now < self.feel.humbled_until {
            x *= 1.25;
        }
        x
    }

    /// How much there is between me and `p`, thinned when trust in people at large has fallen.
    pub(crate) fn tie(&self, p: &Person) -> f32 {
        p.tie() * (0.5 + self.trust_general).min(1.2)
    }
    pub(crate) fn tied(&self, p: &Person) -> bool {
        self.tie(p) >= self.k.bond_at
    }

    fn birth(&mut self) {
        self.born = self.now.max(1);
        self.busy_at = self.now;
        self.hunger_at = self.now;
        self.request_barks();
    }

    /// Keys are savings: remember every box whose key I have carried, and notice when one is gone.
    fn track_carry(&mut self) {
        for c in self.me.held.iter().chain(self.me.pouch.iter().flatten()) {
            if let (ItemKind::Key, Some(f)) = (c.kind, c.opens) {
                if !self.my_boxes.contains(&f) {
                    self.my_boxes.push(f);
                }
            }
        }
        let lost = self.my_boxes.iter().copied().find(|f| !self.me.has_key_to(*f));
        if lost != self.lost_key {
            self.lost_key = lost;
            if lost.is_some() {
                self.poke(Value::Wealth);
                self.urgent = true;
            }
        }
    }

    /// The slow clock: forgetting, expiry, and the cheap bookkeeping that need not run every tick.
    fn slow_tick(&mut self) {
        let k = self.k.clone();
        let rest = (self.trust_general - 0.5) * 0.4;
        for p in self.people.iter_mut() {
            p.leak(&k, 30.0, rest);
        }
        let mid = k.keep.powf(10.0);
        self.trust_general = k.trust_base + (self.trust_general - k.trust_base) * mid;
        for u in self.unpaid.iter_mut() {
            *u *= mid;
        }
        for t in self.things.iter_mut() {
            t.habit *= 0.97;
        }
        // Things not seen for a long while are no longer counted on.
        let now = self.now;
        self.things.retain(|t| now.saturating_sub(t.seen_at) < secs(90.0));
        self.figures.retain(|f| now.saturating_sub(f.seen_at) < secs(4.0));
        self.rules.fade(mid);
        self.talk.expire(now);
        self.check_expectations();
        self.check_plans();
        self.maybe_coin_name();
        self.chatter();
        if self.talk.memories_since_barks >= 8 {
            self.request_barks();
        }
    }
}
