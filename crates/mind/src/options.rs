//! Candidate options: every verb-on-object the person believes is physically possible right now, trimmed
//! by attention. No option exists only for some kind of relationship: striking, asking and searching are
//! candidates against anyone in focus, whoever they are. Running and giving up are always on the list.

use crate::appraise::Scene;
use crate::talk::InKind;
use crate::Mind;
use contract::*;
use serde::{Deserialize, Serialize};

/// Real options offered to arbitration at once.
pub const MAX_REAL: usize = 14;

/// One candidate, with everything needed to carry it out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opt {
    pub intent: Intent,
    /// The loose thing meant, when its identity is known.
    pub thing: Option<ItemId>,
    /// Where to go (a thing, a post, a way out).
    pub spot: Vec2,
    /// What is asked for, handed over or offered.
    pub good: Good,
    /// What is wanted back (offers).
    pub want: Good,
    /// The utterance answered.
    pub re: u64,
    /// The plan concerned.
    pub plan: u64,
    pub role: Option<Role>,
    pub deed: Option<(Deed, Cond)>,
    /// A third person concerned (warned about, told about).
    pub about: Option<AgentId>,
    pub effort: bool,
    /// Carrying out part of an agreed exchange.
    pub deal: bool,
    /// Trimming class: lower is kept first. Depends on how fresh the affordance is, never on who it concerns.
    pub prio: u8,
}

impl Default for Opt {
    fn default() -> Self {
        Opt::new(IntentKind::Watch)
    }
}

impl Opt {
    pub fn new(kind: IntentKind) -> Opt {
        Opt {
            intent: Intent::new(kind),
            thing: None,
            spot: Vec2::ZERO,
            good: Good::Nothing,
            want: Good::Nothing,
            re: 0,
            plan: 0,
            role: None,
            deed: None,
            about: None,
            effort: false,
            deal: false,
            prio: 2,
        }
    }
    pub fn toward(mut self, a: AgentId) -> Opt {
        self.intent.toward = Some(a);
        self
    }
    pub fn at(mut self, f: FixtureId, pos: Vec2) -> Opt {
        self.intent.at = Some(f);
        self.spot = pos;
        self
    }
    pub fn item(mut self, k: ItemKind) -> Opt {
        self.intent.item = Some(k);
        self
    }
    pub fn prio(mut self, p: u8) -> Opt {
        self.prio = p;
        self
    }
    pub fn effort(mut self) -> Opt {
        self.effort = true;
        self
    }
    pub fn same(&self, other: &Intent) -> bool {
        same_intent(&self.intent, other)
    }
}

/// Two intents are the same undertaking when kind and objects match (the purpose may differ).
pub fn same_intent(a: &Intent, b: &Intent) -> bool {
    a.kind == b.kind && a.toward == b.toward && a.at == b.at && a.item == b.item
}

fn good_kind(g: Good) -> Option<ItemKind> {
    match g {
        Good::Items { kind, .. } => Some(kind),
        Good::Cash(_) => Some(ItemKind::Cash),
        _ => None,
    }
}

impl Mind {
    /// What I could hand over as `g`, if anything.
    pub(crate) fn carry_for(&self, g: Good) -> Option<Carry> {
        match g {
            Good::Items { kind, .. } => self.me.find(|c| c.kind == kind),
            Good::Cash(n) => (self.me.cash > 0).then(|| Carry::Cash(n.clamp(1, self.me.cash))),
            Good::News | Good::Nothing => None,
        }
    }

    /// The most giveable thing I carry that is not a key: food first, then a spare weapon, then a coin.
    fn spare(&self) -> Option<Good> {
        if self.me.edible().is_some() {
            let k = if self.me.has(ItemKind::Food) { ItemKind::Food } else { ItemKind::Scraps };
            return Some(Good::Items { kind: k, n: 1 });
        }
        if let Some(c) = self.me.pouch.iter().flatten().find(|c| c.kind.is_weapon() || c.kind == ItemKind::Medkit) {
            return Some(Good::Items { kind: c.kind, n: 1 });
        }
        if self.me.cash > 0 {
            return Some(Good::Cash(1));
        }
        self.me.held.filter(|c| c.kind != ItemKind::Key).map(|c| Good::Items { kind: c.kind, n: 1 })
    }

    /// What I would ask `p` for: my key if they wear it, else what I lack that they are believed to carry.
    fn ask_good(&self, p: &crate::belief::Person) -> Good {
        if self.lost_key.is_some_and(|k| p.keys.contains(&k)) {
            return Good::Items { kind: ItemKind::Key, n: 1 };
        }
        if self.me.hunger >= HungerFeel::Hungry && (p.has_food || matches!(p.hand, HandSeen::Holding(k) if k.is_edible())) {
            return Good::Items { kind: ItemKind::Food, n: 1 };
        }
        if let HandSeen::Holding(k) = p.hand {
            if k.is_weapon() && self.me.weapon().is_none() {
                return Good::Items { kind: k, n: 1 };
            }
        }
        if self.me.hunger >= HungerFeel::Hungry && self.me.cash == 0 {
            return Good::Items { kind: ItemKind::Food, n: 1 };
        }
        Good::Cash(0)
    }

    /// Everything believed possible now, trimmed to what attention can hold.
    pub(crate) fn gen_options(&self, sc: &Scene) -> Vec<Opt> {
        let now = self.now;
        let me = &self.me;
        let mut v: Vec<Opt> = Vec::with_capacity(24);
        let blocked = |o: &Opt, m: &Mind| m.cur.failed_key.as_ref().is_some_and(|k| now < m.cur.blocked_until && o.same(k));

        // Always there: stand by, rest, run, give up.
        v.push(Opt::new(IntentKind::Watch).prio(0));
        let mut rest = Opt::new(IntentKind::Rest).prio(0);
        if let Some(i) = sc.friend_awake {
            rest = rest.toward(self.people[i].id);
        }
        v.push(rest);
        let mut flee = Opt::new(IntentKind::Flee).prio(0).effort();
        let mut yld = Opt::new(IntentKind::Yield).prio(0);
        if let Some(i) = sc.threat {
            flee = flee.toward(self.people[i].id);
            yld = yld.toward(self.people[i].id);
        }
        v.push(flee);
        v.push(yld);

        // Oneself.
        if me.edible().is_some() && me.hunger >= HungerFeel::Peckish {
            v.push(Opt::new(IntentKind::Eat).prio(1));
        }
        if me.has(ItemKind::Medkit) && me.condition >= Condition::Bruised {
            v.push(Opt::new(IntentKind::Heal).prio(1));
        } else if let (Some(i), true) = (sc.clinic, me.condition >= Condition::Hurt && me.free_slots() > 0) {
            v.push(Opt::new(IntentKind::Heal).at(self.places[i].id, self.places[i].pos).prio(2));
        }

        // What has just been said to me.
        for m in &self.talk.inbox {
            match &m.kind {
                InKind::Demand(g) => {
                    if let Some(k) = good_kind(*g).filter(|_| self.carry_for(*g).is_some()) {
                        let mut o = Opt::new(IntentKind::Give).toward(m.from).item(k).prio(0);
                        o.good = *g;
                        o.re = m.utt;
                        v.push(o);
                    }
                    let mut o = Opt::new(IntentKind::Refuse).toward(m.from).prio(0);
                    o.re = m.utt;
                    v.push(o);
                }
                InKind::Offer { give, want } => {
                    if *want == Good::Nothing || *want == Good::News || self.carry_for(*want).is_some() {
                        let mut o = Opt::new(IntentKind::Accept).toward(m.from).prio(0);
                        o.good = *want;
                        o.want = *give;
                        o.re = m.utt;
                        v.push(o);
                    }
                    let mut o = Opt::new(IntentKind::Refuse).toward(m.from).prio(0);
                    o.re = m.utt;
                    v.push(o);
                }
                InKind::Ask { plan, role, target } => {
                    // Taking the part asked for; the answer is spoken first.
                    let mut o = Opt::new(IntentKind::TakePart).toward(*target).prio(0).effort();
                    o.re = m.utt;
                    o.plan = *plan;
                    o.role = Some(role.clone());
                    o.about = Some(m.from);
                    v.push(o);
                    let mut no = Opt::new(IntentKind::Refuse).toward(m.from).prio(0);
                    no.re = m.utt;
                    v.push(no);
                }
            }
        }
        // My half of an exchange already agreed.
        for d in &self.talk.deals {
            if !d.i_gave && self.carry_for(d.mine).is_some() {
                if let Some(k) = good_kind(d.mine) {
                    let mut o = Opt::new(IntentKind::Give).toward(d.with).item(k).prio(0);
                    o.good = d.mine;
                    o.deal = true;
                    v.push(o);
                }
            }
        }
        // A part I agreed to take.
        if let Some(r) = &self.plans.role {
            let mut o = Opt::new(IntentKind::TakePart).toward(r.target).prio(1).effort();
            o.role = Some(r.role.clone());
            o.plan = r.plan;
            o.about = Some(r.asked_by);
            v.push(o);
        }

        // Fixtures.
        if let Some(i) = sc.machine {
            let pl = &self.places[i];
            if me.cash >= COIN_PRICE && me.free_slots() > 0 {
                v.push(Opt::new(IntentKind::Buy).at(pl.id, pl.pos).item(ItemKind::Food).prio(1));
            }
        }
        if let (Some(i), true) = (sc.any_machine, sc.machine.is_none() || me.cash < COIN_PRICE) {
            // Go and wait where the food will be.
            let pl = &self.places[i];
            if me.pos.dist(pl.pos) > 90.0 {
                v.push(Opt::new(IntentKind::Approach).at(pl.id, pl.pos).prio(2));
            }
        }
        if let Some(i) = sc.dumpster {
            let pl = &self.places[i];
            if me.free_slots() > 0 {
                v.push(Opt::new(IntentKind::Scavenge).at(pl.id, pl.pos).item(ItemKind::Scraps).prio(2));
            }
        }
        if let Some(i) = sc.my_box {
            let pl = &self.places[i];
            if me.has_key_to(pl.id) {
                if me.cash >= 2 {
                    let mut o = Opt::new(IntentKind::Stash).at(pl.id, pl.pos).item(ItemKind::Cash).prio(2);
                    o.good = Good::Cash(me.cash - 1);
                    v.push(o);
                }
                if (pl.saved > 0 || me.cash == 0) && me.free_slots() > 0 {
                    v.push(Opt::new(IntentKind::Retrieve).at(pl.id, pl.pos).prio(2));
                }
            }
        }

        // Loose things in focus, most wanted first.
        let mut things: [(f32, usize); 3] = [(0.0, usize::MAX); 3];
        for (i, t) in self.things.iter().enumerate() {
            if now.saturating_sub(t.seen_at) > secs(20.0) {
                continue;
            }
            let w = self.thing_want(t.kind, t.cash, t.opens) + if self.att.on_spot(t.pos) { 0.5 } else { 0.0 };
            let slot = (0..3).min_by(|a, b| things[*a].0.total_cmp(&things[*b].0)).unwrap_or(0);
            if w > things[slot].0 {
                things[slot] = (w, i);
            }
        }
        things.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (w, i) in things.into_iter().take(2) {
            if i == usize::MAX || w < 0.25 || (me.free_slots() == 0 && self.things[i].kind != ItemKind::Cash) {
                continue;
            }
            let t = &self.things[i];
            let mut o = Opt::new(IntentKind::Fetch).item(t.kind).prio(if self.att.on_spot(t.pos) { 1 } else { 2 });
            o.thing = t.id;
            o.spot = t.pos;
            o.effort = me.pos.dist(t.pos) > 500.0;
            v.push(o);
        }

        // People in focus. The same verbs for everyone.
        for (rank, f) in self.att.foci.iter().enumerate() {
            let Some(Focus::Agent(id)) = f else { continue };
            let Some(p) = self.person(*id) else { continue };
            if !p.alive() || !p.located {
                continue;
            }
            let id = *id;
            let lead = rank == 0 || sc.threat.is_some_and(|i| self.people[i].id == id);
            let base = if lead { 2 } else { 3 };
            let d = me.pos.dist(p.pos);
            if p.down() {
                let bare = p.bare_at > 0 && now.saturating_sub(p.bare_at) < secs(60.0);
                if me.free_slots() > 0 && !bare {
                    v.push(Opt::new(IntentKind::Loot).toward(id).prio(1));
                }
                v.push(Opt::new(IntentKind::Finish).toward(id).prio(base).effort());
            } else {
                v.push(Opt::new(IntentKind::Attack).toward(id).prio(base).effort());
                let mut dm = Opt::new(IntentKind::Demand).toward(id).prio(base);
                dm.good = self.ask_good(p);
                dm.intent.item = good_kind(dm.good);
                v.push(dm);
            }
            if let Some(g) = self.spare() {
                if !self.talk.inbox.iter().any(|m| m.from == id) && !self.talk.deals.iter().any(|x| x.with == id) {
                    let mut gv = Opt::new(IntentKind::Give).toward(id).prio(base + 1);
                    gv.good = g;
                    gv.intent.item = good_kind(g);
                    v.push(gv);
                    // Offer what I can spare for what I lack.
                    let want = if me.hunger >= HungerFeel::Hungry && !matches!(g, Good::Items { kind, .. } if kind.is_edible()) {
                        Some(Good::Items { kind: ItemKind::Food, n: 1 })
                    } else if matches!(g, Good::Items { .. }) {
                        Some(Good::Cash(1))
                    } else {
                        None
                    };
                    if let (Some(w), false) = (want, p.down()) {
                        let (g, w) = self.concede(g, w);
                        let mut of = Opt::new(IntentKind::Offer).toward(id).prio(base + 1);
                        of.good = g;
                        of.want = w;
                        of.intent.item = good_kind(g);
                        v.push(of);
                    }
                }
            }
            if !p.down() {
                if lead {
                    v.push(Opt::new(IntentKind::Threaten).toward(id).prio(base + 1));
                    v.push(Opt::new(IntentKind::Taunt).toward(id).prio(base + 1));
                    let (deed, cond) = self.pledge_for(p);
                    let mut pg = Opt::new(IntentKind::Pledge).toward(id).prio(base + 2);
                    pg.deed = Some((deed, cond));
                    v.push(pg);
                }
                // Something worth telling them, that they have not had from me.
                if let Some((subject, _)) = self.news_for(id) {
                    let sold = self.talk.owed_news.is_some_and(|(a, _)| a == id);
                    let mut tl = Opt::new(IntentKind::Tell).toward(id).prio(if sold { 0 } else { base + 1 });
                    tl.about = Some(subject);
                    tl.deal = sold;
                    v.push(tl.clone());
                    if lead && !self.tied(p) && !sold {
                        // The same news, for a price.
                        let mut of = Opt::new(IntentKind::Offer).toward(id).prio(base + 2);
                        of.good = Good::News;
                        of.want = if me.hunger >= HungerFeel::Hungry { Good::Items { kind: ItemKind::Food, n: 1 } } else { Good::Cash(1) };
                        of.about = Some(subject);
                        v.push(of);
                    }
                }
                // Someone else here that they might be warned about.
                if let Some(t) = sc.threat.map(|i| self.people[i].id).filter(|t| *t != id) {
                    let mut w = Opt::new(IntentKind::Warn).toward(id).prio(base + 1);
                    w.about = Some(t);
                    v.push(w);
                }
                if sc.threat.is_some_and(|i| self.people[i].id != id) && now.saturating_sub(self.feel.pain_at) < secs(5.0) {
                    v.push(Opt::new(IntentKind::CallHelp).toward(id).prio(1));
                }
                if let Some((plan, role, target)) = self.plans.part_for(id) {
                    let mut a = Opt::new(IntentKind::Ask).toward(id).prio(1);
                    a.plan = plan;
                    a.role = Some(role);
                    a.about = Some(target);
                    v.push(a);
                }
                if d > 220.0 {
                    v.push(Opt::new(IntentKind::Approach).toward(id).prio(base + 2));
                }
            }
        }
        // An unrecognised figure taken for a danger can be struck at too.
        if sc.unknown_threat.is_some() && sc.threat.is_none() {
            let mut a = Opt::new(IntentKind::Attack).prio(2).effort();
            a.spot = sc.unknown_threat.unwrap_or(me.pos);
            v.push(a);
        }

        // The rest of what a street affords.
        v.push(Opt::new(IntentKind::Hold).prio(if sc.threat.is_some() { 1 } else { 4 }));
        if let Some(i) = sc.doorway {
            let pl = &self.places[i];
            v.push(Opt::new(IntentKind::Hide).at(pl.id, pl.pos).prio(3));
        }
        if let Some(i) = sc.any_machine {
            let pl = &self.places[i];
            if !pl.broken && me.pos.dist(pl.pos) < 400.0 {
                v.push(Opt::new(IntentKind::Smash).at(pl.id, pl.pos).prio(4).effort());
            }
        }
        v.push(Opt::new(IntentKind::Wander).prio(4));

        // Options that just failed are left out for a while, and so is repeating what was only just said;
        // then trim to what attention can hold.
        // Running and giving up are never taken off the list, whatever else happens to it.
        let always = |o: &Opt| matches!(o.intent.kind, IntentKind::Flee | IntentKind::Yield | IntentKind::Watch | IntentKind::Rest);
        v.retain(|o| always(o) || !blocked(o, self));
        v.retain(|o| {
            let spoken = matches!(
                o.intent.kind,
                IntentKind::Demand | IntentKind::Offer | IntentKind::Threaten | IntentKind::Taunt | IntentKind::Warn | IntentKind::Tell | IntentKind::Ask | IntentKind::Pledge | IntentKind::CallHelp
            );
            let same_now = self.cur.live && o.same(&self.cur.opt.intent);
            same_now || !spoken || !o.intent.toward.is_some_and(|a| self.talk.just_said(o.intent.kind, a, now))
        });
        let mut seen: Vec<Opt> = Vec::with_capacity(v.len());
        for o in v {
            if !seen.iter().any(|s| s.same(&o.intent)) {
                seen.push(o);
            }
        }
        if seen.len() > MAX_REAL {
            // What is being done now is never trimmed away from under the person doing it.
            for o in seen.iter_mut() {
                if self.cur.live && o.same(&self.cur.opt.intent) {
                    o.prio = 0;
                }
            }
            let mut idx: Vec<usize> = (0..seen.len()).collect();
            idx.sort_by_key(|i| (seen[*i].prio, *i));
            idx.truncate(MAX_REAL);
            idx.sort();
            seen = idx.into_iter().map(|i| seen[i].clone()).collect();
        }
        seen
    }

    /// Going rates are only what has been seen to be taken or turned down. Having had this swap refused,
    /// and being hungry enough, settle for less or put up more: a step down, never a sum.
    fn concede(&self, give: Good, want: Good) -> (Good, Good) {
        let refused = self.talk.trades.iter().any(|(g, w, taken)| !*taken && *g == give && *w == want);
        if !refused || self.me.hunger < HungerFeel::Hungry {
            return (give, want);
        }
        match (give, want) {
            (_, Good::Items { kind: ItemKind::Food, n }) => (give, Good::Items { kind: ItemKind::Scraps, n }),
            (Good::Cash(1), _) if self.me.cash >= 2 => (Good::Cash(2), want),
            _ => (give, want),
        }
    }

    /// What a promise to `p` would be, given how we stand physically.
    fn pledge_for(&self, p: &crate::belief::Person) -> (Deed, Cond) {
        let pw = self.power(p);
        if pw > 1.15 {
            if p.struck > 0.5 {
                (Deed::NotStrike, Cond::Always)
            } else {
                let what = if self.me.edible().is_some() { Good::Items { kind: ItemKind::Food, n: 1 } } else { Good::Cash(1) };
                (Deed::Give { what }, Cond::Always)
            }
        } else if pw < 0.85 {
            (Deed::Strike { at: Whom::WhoeverStrikesYou }, Cond::WhileYouGive)
        } else {
            (Deed::Strike { at: Whom::WhoeverStrikesYou }, Cond::Always)
        }
    }
}
