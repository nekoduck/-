//! Appraisal: each value that currently has something to say looks at the options through its own concern
//! only and answers Wants / Forbids / Silent, from beliefs about consequences and from learned rules.
//! Nothing here compares one value with another; that happens in `arbitrate`, pair by pair.
//!
//! Verdicts from a remote source are merged in before the bias operators and the person-specific learned
//! rules are applied, so the choice is made by the same code whether or not anything remote answered.

use crate::arbitrate::{admissible, arbitrate, ClaimIn, Ctx, Outcome, Precedent, Table, MAX_OPTS};
use crate::belief::{CtxSet, Person};
use crate::feel::PANIC;
use crate::options::{same_intent, Opt};
use crate::persona::pair_index;
use crate::reflex::{Current, Gates};
use crate::{Hesitation, Mind, MindOutput, PendingBrief, DECIDE_EVERY};
use contract::*;

/// The situation as believed, summarised once per decision.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    /// Index of the most dangerous person taken for hostile.
    pub threat: Option<usize>,
    pub threat_power: f32,
    pub threat_dist: f32,
    /// An unrecognised figure taken for hostile.
    pub unknown_threat: Option<Vec2>,
    pub audience: f32,
    pub watched: bool,
    pub cornered: bool,
    pub flee_blocked: bool,
    pub strangers_near: bool,
    /// Someone trusted, near and awake.
    pub friend_awake: Option<usize>,
    /// (the one I deal with, the one hitting them)
    pub friend_hit: Option<(AgentId, AgentId)>,
    pub key_holder: Option<usize>,
    pub foe: Option<usize>,
    pub machine: Option<usize>,
    pub any_machine: Option<usize>,
    pub dumpster: Option<usize>,
    pub clinic: Option<usize>,
    pub doorway: Option<usize>,
    pub my_box: Option<usize>,
    pub ctx: CtxSet,
    pub moments: u8,
}

/// What is believed about the person an option concerns.
#[derive(Clone, Copy, Debug, Default)]
struct Facts {
    known: bool,
    pw: f32,
    tied: bool,
    in_trouble: bool,
    owed: f32,
    is_threat: bool,
    is_foe: bool,
    resent: f32,
    holds_key: bool,
    friend_attacker: bool,
    slighter: bool,
    weak: bool,
    fear: f32,
    has_cash: bool,
    has_food: bool,
    tilt: bool,
    omen: bool,
    menaced: bool,
    /// I gave up to them a moment ago.
    yielded: bool,
    /// They turned me down a moment ago.
    refused: bool,
    trust: f32,
    /// In an agreed exchange with them: they have handed over their half / I trust them enough to go first.
    deal_got: bool,
    deal_ready: bool,
    near: bool,
    /// They gave up to me a moment ago.
    gave_in: bool,
}

const W: fn(u8) -> (Verdict, u8) = |p| (Verdict::Wants, p);
const F: (Verdict, u8) = (Verdict::Forbids, 0);
const S: (Verdict, u8) = (Verdict::Silent, 0);

fn bit(v: Value) -> u8 {
    1 << v.index()
}

fn frontal(r: &Option<Role>) -> bool {
    matches!(
        r.as_ref().map(|r| r.kind()),
        Some(RoleKind::Harass | RoleKind::Brace | RoleKind::Flank | RoleKind::Screen | RoleKind::HoldGround | RoleKind::Parley)
    )
}

fn edible(g: Good) -> bool {
    matches!(g, Good::Items { kind, .. } if kind.is_edible())
}

impl Mind {
    /// How much I am being watched by people other than the one I am dealing with: (weight, anyone at all).
    pub(crate) fn audience(&self) -> (f32, bool) {
        let me = self.me.pos;
        let busy_with = if self.cur.live { self.cur.opt.intent.toward } else { None };
        let mut w = 0.0;
        for p in &self.people {
            if !p.in_view || !p.alive() || p.down() || Some(p.id) == busy_with || p.doing == Doing::Resting {
                continue;
            }
            if p.pos.dist(me) < 260.0 && (me.x - p.pos.x) * p.facing >= 0.0 {
                w += if p.trust.abs() > 0.3 || p.fear > 0.3 || p.tie() > 0.1 { 1.5 } else { 1.0 };
            }
        }
        for f in &self.figures {
            if f.posture < Posture::Down && f.pos.dist(me) < 260.0 && (me.x - f.pos.x) * f.facing >= 0.0 {
                w += 1.0;
            }
        }
        (w, w > 0.0)
    }

    fn nearest_place(&self, f: impl Fn(&crate::belief::Place) -> bool) -> Option<usize> {
        let me = self.me.pos;
        (0..self.places.len()).filter(|i| f(&self.places[*i])).min_by(|a, b| self.places[*a].pos.dist(me).total_cmp(&self.places[*b].pos.dist(me)).then(a.cmp(b)))
    }

    /// Whether `p` is read as meaning me harm. Suspicion lowers the bar; it never decides what to do about it.
    fn reads_hostile(&self, p: &Person, d: f32) -> bool {
        let now = self.now;
        let faces_me = (self.me.pos.x - p.pos.x) * p.facing > 0.0;
        if self.fight.live(now) && self.fight.with == Some(p.id) {
            return true;
        }
        if p.menace_at > 0 && now.saturating_sub(p.menace_at) < secs(6.0) {
            return true;
        }
        // A blow being wound up my way, or someone squared up and closing on me. A raised guard somewhere
        // nearby is not by itself aimed at anyone.
        let closing = (self.me.pos.x - p.pos.x) * p.vel.x > 0.5;
        let winding = matches!(p.doing, Doing::WindingUp | Doing::WindingUpHeavy | Doing::Airborne);
        if faces_me && p.trust < 0.5 && ((winding && d < 150.0) || (p.squared && closing && d < 130.0)) {
            return true;
        }
        // Someone feared is a danger when they are near and turned or coming this way.
        if p.fear >= 0.35 && d < 240.0 && (faces_me || (self.me.pos.x - p.pos.x) * p.vel.x > 0.5) {
            return true;
        }
        if self.feel.bends(Bias::Tilt, now) && self.feel.state(Bias::Tilt).who == Some(p.id) {
            return true;
        }
        if self.feel.bends(Bias::Paranoia, now) {
            let s = self.feel.suspicion;
            let behind = (p.pos.x - self.me.pos.x) * self.me.facing < 0.0;
            let closing = (self.me.pos.x - p.pos.x) * p.vel.x > 0.5;
            if p.armed_with().is_some() && d < 220.0 {
                return true;
            }
            if d < 120.0 && closing && (behind || p.trust < s) {
                return true;
            }
            if d < 90.0 && matches!(p.doing, Doing::WindingUp | Doing::WindingUpHeavy) {
                return true;
            }
        }
        false
    }

    pub(crate) fn scene(&self) -> Scene {
        let now = self.now;
        let me = &self.me;
        let mut sc = Scene { threat_dist: f32::MAX, ..Default::default() };
        let mut best = 0.0f32;
        let (mut west, mut east) = (false, false);
        for (i, p) in self.people.iter().enumerate() {
            if !p.located || !p.alive() {
                continue;
            }
            let pos = p.guess(now);
            let d = me.pos.dist(pos);
            let recent = p.in_view || p.age(now) < secs(5.0);
            if recent && !p.down() && d < 420.0 && self.reads_hostile(p, d) {
                let pw = self.power(p);
                let score = pw * (1.2 - d / 420.0);
                if score > best {
                    best = score;
                    sc.threat = Some(i);
                    sc.threat_power = pw;
                    sc.threat_dist = d;
                }
                if d < 220.0 {
                    if pos.x < me.pos.x {
                        west = true;
                    } else {
                        east = true;
                    }
                }
            }
            if recent && d < 300.0 && p.doing != Doing::Resting && !p.down() && (self.tied(p) || p.trust > 0.35) {
                let closer = sc.friend_awake.is_none_or(|j| d < me.pos.dist(self.people[j].pos));
                if closer {
                    sc.friend_awake = Some(i);
                }
            }
            if self.lost_key.is_some_and(|k| p.keys.contains(&k)) {
                sc.key_holder = Some(i);
            }
            if p.revenge_live && (p.in_view || p.age(now) < secs(40.0)) && sc.foe.is_none_or(|j| p.resent > self.people[j].resent) {
                sc.foe = Some(i);
            }
            if recent && d < 260.0 && p.trust < 0.2 && p.tie() < 0.1 {
                sc.strangers_near = true;
            }
        }
        let paranoid = self.feel.bends(Bias::Paranoia, now);
        for f in &self.figures {
            let d = me.pos.dist(f.pos);
            let closing = d + 2.0 < me.pos.dist(f.prev);
            if d < 260.0 {
                sc.strangers_near = true;
            }
            let hostile = (f.squared && closing && d < 130.0) || (paranoid && ((closing && d < 160.0) || (f.armed && d < 200.0)));
            if hostile && f.posture < Posture::Down && sc.unknown_threat.is_none_or(|q| d < me.pos.dist(q)) {
                sc.unknown_threat = Some(f.pos);
            }
        }
        if let Some(i) = sc.threat {
            let tx = self.people[i].pos.x;
            sc.cornered = (me.pos.x < 130.0 && tx > me.pos.x) || (me.pos.x > WORLD_W - 130.0 && tx < me.pos.x) || (west && east);
            let faster = self.people[i].body.is_some_and(|b| body_spec(b).run >= body_spec(me.body).run * 1.1);
            sc.flee_blocked = sc.cornered || me.wind == Wind::Spent || (faster && sc.threat_dist < 120.0 && me.wind != Wind::Fresh);
        }
        let (aud, _) = self.audience();
        sc.audience = aud;
        sc.watched = aud >= 1.0;
        if let Some((friend, attacker, t)) = self.talk.attacker_of_friend {
            if now.saturating_sub(t) < secs(6.0) && self.person(attacker).is_some_and(|a| a.alive() && !a.down()) {
                sc.friend_hit = Some((friend, attacker));
            }
        }
        let day = self.amb.day;
        let stocked = |pl: &crate::belief::Place| pl.empty_day != Some(day) && pl.stock != StockHint::Empty;
        sc.machine = self.nearest_place(|pl| pl.kind == FixtureKind::Vending && !pl.broken && stocked(pl));
        sc.any_machine = self.nearest_place(|pl| pl.kind == FixtureKind::Vending);
        sc.dumpster = self.nearest_place(|pl| pl.kind == FixtureKind::Dumpster && stocked(pl));
        sc.clinic = self.nearest_place(|pl| pl.kind == FixtureKind::ClinicBox && stocked(pl));
        sc.doorway = self.nearest_place(|pl| pl.kind == FixtureKind::Doorway && (!pl.tell || me.in_doorway == Some(pl.id)) && pl.pos.dist(me.pos) < 700.0);
        sc.my_box = self.nearest_place(|pl| pl.kind == FixtureKind::Stash && self.my_boxes.contains(&pl.id));
        let other = sc.threat.map(|i| &self.people[i]).or_else(|| self.cur.opt.intent.toward.and_then(|a| self.person(a)));
        sc.ctx = self.my_ctx(other);
        sc
    }

    fn claim(&mut self, v: Value, on: bool, sig: u32) {
        let now = self.now;
        let c = &mut self.claims[v.index()];
        // Coming on after a real silence, or over something new, is a fresh trigger; a flicker is not.
        let fresh = (!c.active && now.saturating_sub(c.off_at) > secs(3.0)) || (c.active && c.sig != sig);
        if on && fresh && now.saturating_sub(c.trigger) > 3 {
            c.trigger = now;
        }
        if c.active && !on {
            c.off_at = now;
        }
        c.active = on;
        c.sig = sig;
    }

    /// Which values have something to say, each by its own state alone.
    pub(crate) fn update_claims(&mut self, sc: &Scene) {
        let now = self.now;
        let me = self.me.clone();
        let k = self.k.clone();
        // Getting even: on above a personal level of resentment, and it stays on until well below it.
        for p in self.people.iter_mut() {
            if p.resent >= k.revenge_on && p.alive() {
                p.revenge_live = true;
            } else if p.resent < k.revenge_off {
                p.revenge_live = false;
            }
        }
        let foe = self.people.iter().filter(|p| p.revenge_live && (p.in_view || p.age(now) < secs(40.0)) && p.located).max_by(|a, b| a.resent.total_cmp(&b.resent));
        let tilt = self.feel.on(Bias::Tilt);
        let foe_sig = foe.map(|p| p.id.0 + 1).unwrap_or(0);
        self.claim(Value::Revenge, foe_sig != 0 || tilt, foe_sig);

        let was = self.claims[Value::Survive.index()].active;
        let threatened = sc.threat.is_some() && (sc.threat_power > k.dare * 0.8 || self.fight.live(now));
        let afraid = self.feel.fear > if was { 0.3 } else { 0.45 };
        // At night, among strangers, with nobody trusted awake nearby: closing one's eyes is a risk.
        let exposed = self.amb.night && sc.strangers_near && sc.friend_awake.is_none();
        let on = me.condition >= Condition::Hurt || threatened || afraid || exposed || sc.unknown_threat.is_some() || self.feel.on(Bias::Superstition);
        let sig = sc.threat.map(|i| self.people[i].id.0 + 1).unwrap_or(0) + 100_000 * me.condition as u32;
        self.claim(Value::Survive, on, sig);

        // Hungry now, or (at dawn, when the day's food arrives and goes) not carrying enough to see the day out.
        let have = me.edible().is_some();
        let short = me.count(ItemKind::Food) < 2 && self.amb.dawn && me.cash >= COIN_PRICE && sc.machine.is_some();
        let on = me.hunger >= HungerFeel::Hungry || (me.hunger == HungerFeel::Peckish && (self.amb.dawn || have)) || short;
        self.claim(Value::Eat, on, me.hunger as u32 * 2 + self.amb.dawn as u32);
        // Hunger does not announce itself once and fall silent: the pangs come back, faster as it worsens.
        let pang = match me.hunger {
            HungerFeel::Starving => secs(4.0),
            HungerFeel::Hungry => secs(12.0),
            _ => Tick::MAX,
        };
        if on && now.saturating_sub(self.claims[Value::Eat.index()].trigger) >= pang {
            self.claims[Value::Eat.index()].trigger = now;
        }

        // Money: something to gain or to lose is in sight.
        let mut opp = (0.0f32, 0u32);
        let mut note = |x: f32, code: u32| {
            if x > opp.0 {
                opp = (x, code);
            }
        };
        if sc.key_holder.is_some() {
            note(2.0, 1);
        } else if self.lost_key.is_some() {
            note(0.9, 2);
        }
        if let Some(m) = self.talk.inbox.iter().find(|m| matches!(m.kind, crate::talk::InKind::Demand(_))) {
            note(0.8, 300 + m.from.0);
        }
        // Someone is offering money or goods for something of mine.
        if let Some(m) = self.talk.inbox.iter().find(|m| matches!(m.kind, crate::talk::InKind::Offer { give, .. } if !matches!(give, Good::News | Good::Nothing))) {
            note(0.8, 400 + m.from.0);
        }
        for t in self.things.iter().filter(|t| now.saturating_sub(t.seen_at) < secs(15.0)) {
            match t.kind {
                ItemKind::Cash => note(0.4 + 0.2 * t.cash as f32, 4),
                ItemKind::Key => note(0.8, 5),
                ItemKind::Pipe | ItemKind::Bat if me.weapon().is_none() => note(0.6, 6),
                ItemKind::Medkit => note(0.5, 7),
                _ => {}
            }
        }
        for p in self.people.iter().filter(|p| p.in_view && p.alive()) {
            let bare = p.bare_at > 0 && now.saturating_sub(p.bare_at) < secs(60.0);
            if p.down() && !self.tied(p) && !bare {
                note(0.7 + if p.has_cash { 0.4 } else { 0.0 }, 1000 + p.id.0);
            } else if p.has_cash && self.power(p) < 0.8 {
                note(0.5, 2000 + p.id.0);
            }
        }
        if me.cash >= 3 && sc.my_box.is_some_and(|i| me.has_key_to(self.places[i].id)) {
            note(0.3 + 0.1 * me.cash as f32, 8);
        }
        if me.cash == 0 {
            note(0.6, 9);
        }
        if self.feel.on(Bias::SunkCost) && self.fight.material() {
            note(1.0, 10);
        }
        self.claim(Value::Wealth, opp.0 >= k.wealth_at, opp.1);

        let slighted = self.slight_at > 0 && now.saturating_sub(self.slight_at) < secs(10.0);
        let confront = sc.threat.is_some() || slighted || self.fight.live(now) || self.talk.inbox.iter().any(|m| matches!(m.kind, crate::talk::InKind::Demand(_)));
        let on = (sc.audience >= k.face_need && confront)
            || self.feel.shame >= 0.5
            || (self.unpaid[Value::Face.index()] >= 0.5 && sc.watched)
            || self.feel.on(Bias::SunkCost);
        self.claim(Value::Face, on, self.slight_by.map(|a| a.0 + 1).unwrap_or(0));

        let called = self.help_call.filter(|(a, t)| now.saturating_sub(*t) < secs(8.0) && self.person(*a).is_some_and(|p| self.tied(p)));
        let owing = self.people.iter().find(|p| p.in_view && p.alive() && ((p.owed() >= 1.0 && k.debt_unease > 0.5) || (self.tied(p) && p.posture >= Posture::Hurt)));
        let asked_by_tied = self.talk.inbox.iter().any(|m| self.person(m.from).is_some_and(|p| self.tied(p)));
        // Something seen that someone I get on with has not heard, and the mouth has been shut a while.
        let gossip = now.saturating_sub(self.talk.last_say) > k.talk_gap
            && self.att.foci.iter().flatten().any(|f| match f {
                Focus::Agent(a) => self.person(*a).is_some_and(|p| p.in_view && p.trust > 0.05 && !p.down()) && self.news_for(*a).is_some(),
                _ => false,
            });
        let on = sc.friend_hit.is_some()
            || called.is_some()
            || owing.is_some()
            || asked_by_tied
            || gossip
            || !self.talk.deals.is_empty()
            || self.talk.owed_news.is_some()
            || (self.unpaid[Value::Bond.index()] >= 0.5 && sc.friend_awake.is_some());
        let sig = sc.friend_hit.map(|(f, _)| f.0 + 1).or(called.map(|(a, _)| a.0 + 1)).or(owing.map(|p| p.id.0 + 1)).unwrap_or(0);
        self.claim(Value::Bond, on, sig);

        let idle = now.saturating_sub(self.busy_at) >= k.idle_before_rest;
        let on = me.wind != Wind::Fresh || idle || self.amb.night || me.condition >= Condition::Hurt;
        self.claim(Value::Ease, on, me.wind as u32 + 4 * self.amb.night as u32 + 8 * idle as u32);

        // A part taken, or a plan of my own still to be put to people, is a standing matter for the value
        // that took it up.
        if let Some(v) = self.plans.role.as_ref().map(|r| r.serves) {
            self.claims[v.index()].active = true;
        }
        if let Some(m) = self.plans.mine.as_ref().filter(|m| m.asked.iter().any(|a| a.1 == 0)) {
            self.claims[m.motive.index()].active = true;
        }
    }

    fn facts(&self, sc: &Scene, o: &Opt) -> Facts {
        let now = self.now;
        let Some(p) = o.intent.toward.and_then(|a| self.person(a)) else { return Facts { pw: 1.0, ..Default::default() } };
        let tilt = self.feel.bends(Bias::Tilt, now) && self.feel.state(Bias::Tilt).who == Some(p.id);
        let omen = self.feel.bends(Bias::Superstition, now) && self.feel.state(Bias::Superstition).who == Some(p.id);
        Facts {
            known: true,
            pw: self.power(p),
            tied: self.tied(p),
            in_trouble: p.posture >= Posture::Hurt,
            owed: p.owed(),
            is_threat: sc.threat.is_some_and(|i| self.people[i].id == p.id),
            is_foe: p.revenge_live,
            resent: p.resent,
            holds_key: self.lost_key.is_some_and(|k| p.keys.contains(&k)),
            friend_attacker: sc.friend_hit.is_some_and(|(_, a)| a == p.id),
            slighter: self.slight_by == Some(p.id) && now.saturating_sub(self.slight_at) < secs(20.0),
            weak: p.posture >= Posture::Hurt || matches!(p.doing, Doing::Bending | Doing::Resting | Doing::Reeling | Doing::Eating) || p.back_to(self.me.pos),
            fear: p.fear,
            has_cash: p.has_cash,
            has_food: p.has_food,
            tilt,
            omen,
            menaced: p.menace_at > 0 && now.saturating_sub(p.menace_at) < secs(8.0),
            yielded: self.talk.yielded_to == Some(p.id) && now.saturating_sub(self.talk.yielded_at) < secs(12.0),
            refused: self.talk.refused_by.is_some_and(|(a, t)| a == p.id && now.saturating_sub(t) < secs(15.0)),
            trust: p.trust,
            deal_got: self.talk.deals.iter().any(|d| d.with == p.id && d.they_gave),
            deal_ready: self.talk.deals.iter().any(|d| d.with == p.id && (d.they_gave || p.trust >= 0.1)),
            near: p.pos.dist(self.me.pos) < 130.0,
            gave_in: p.yielded_at > 0 && now.saturating_sub(p.yielded_at) < secs(10.0),
        }
    }

    fn v_survive(&self, sc: &Scene, o: &Opt, f: &Facts) -> (Verdict, u8) {
        use IntentKind::*;
        let k = &self.k;
        let hurt = self.me.condition >= Condition::Hurt;
        let danger = sc.threat.is_some() || sc.unknown_threat.is_some();
        let strong = sc.threat_power > k.dare || (sc.threat.is_none() && sc.unknown_threat.is_some());
        let close = sc.threat_dist < 170.0 || sc.unknown_threat.is_some();
        let bend_unsafe = danger && close && (sc.threat_power > k.dare * 0.8 || sc.threat.is_none());
        match o.intent.kind {
            Attack | Finish => {
                if !f.known {
                    return if sc.cornered || self.feel.bends(Bias::Paranoia, self.now) { W(2) } else { S };
                }
                if f.tilt {
                    S
                } else if f.omen || f.pw > k.dare {
                    F
                } else if f.pw > k.dare * 0.8 {
                    // Could go either way: the timid read that as no, the gambler lets it pass.
                    if k.timid { F } else if f.is_threat && sc.flee_blocked && !f.yielded { W(2) } else { S }
                } else if f.is_threat && !f.yielded && (sc.flee_blocked || self.fight.with == o.intent.toward && self.fight.live(self.now)) {
                    // Being hit by someone I can take: the safest thing is to stop them.
                    W(1)
                } else if f.is_threat && f.near && self.feel.bends(Bias::Paranoia, self.now) {
                    // Seeing a blow coming in everyone who steps close: get it in first.
                    W(1)
                } else {
                    S
                }
            }
            Demand | Threaten | Taunt | Refuse => {
                if f.tilt {
                    S
                } else if f.omen || f.pw > k.ask_power {
                    F
                } else {
                    S
                }
            }
            Loot => if bend_unsafe && !f.is_threat { F } else { S },
            Fetch | Buy | Scavenge | Retrieve | Stash => {
                // Known to be a lure; or, for the wary, simply put down by someone who is still hanging about.
                let suspect = o.intent.kind == Fetch
                    && self.things.iter().any(|t| {
                        t.pos.dist(o.spot) < 30.0
                            && (t.suspect
                                || ((k.timid || self.feel.suspicion > 0.3)
                                    && t.dropped_by.and_then(|a| self.person(a)).is_some_and(|p| p.alive() && p.located && p.pos.dist(t.pos) < 320.0)))
                    });
                if bend_unsafe || suspect { F } else { S }
            }
            Heal => {
                if !hurt {
                    S
                } else if o.intent.at.is_some() && bend_unsafe {
                    F
                } else {
                    W(0)
                }
            }
            Flee => {
                if danger || self.feel.fear >= PANIC {
                    // Told to hand something over that I do have: paying is the surer way out than running.
                    let can_pay = sc.threat.is_some_and(|i| {
                        let id = self.people[i].id;
                        self.talk.inbox.iter().any(|m| m.from == id && matches!(m.kind, crate::talk::InKind::Demand(g) if self.carry_for(g).is_some()))
                    });
                    if sc.flee_blocked {
                        F
                    } else if strong {
                        W(if can_pay { 1 } else { 0 })
                    } else if sc.threat.is_some() && sc.threat_power <= k.dare * 0.8 {
                        W(3)
                    } else {
                        W(if k.timid { 0 } else { 2 })
                    }
                } else {
                    S
                }
            }
            Yield => {
                let pressed = close || sc.cornered || self.now.saturating_sub(self.feel.pain_at) < secs(3.0);
                // Having only just said it, saying it again adds nothing.
                let said = self.talk.yielded_at > 0 && self.now.saturating_sub(self.talk.yielded_at) < secs(12.0) && self.talk.yielded_to == o.intent.toward;
                if sc.threat.is_some() && strong && pressed && !said {
                    W(if sc.flee_blocked { 0 } else { 1 })
                } else {
                    S
                }
            }
            Hide => if (danger && !close) || self.feel.on(Bias::Superstition) { W(2) } else { S },
            Hold => {
                let gave_up = self.talk.yielded_to.is_some() && self.now.saturating_sub(self.talk.yielded_at) < secs(12.0);
                if !danger {
                    S
                } else if gave_up {
                    W(0)
                } else if strong && close && !sc.flee_blocked {
                    // Standing inside the reach of someone stronger is not safety.
                    F
                } else {
                    W(2)
                }
            }
            CallHelp => if danger { W(1) } else { S },
            Give | Accept => {
                let worried = self.feel.fear > 0.3 || self.people.iter().any(|p| p.fear >= 0.35 && p.alive());
                if f.is_threat && f.pw > k.dare && (o.re != 0 || f.menaced) {
                    W(if o.re != 0 { 0 } else { 1 })
                } else if o.intent.kind == Accept && o.want == Good::News && worried {
                    // What is known about someone feared is worth paying for.
                    W(2)
                } else {
                    S
                }
            }
            Pledge => if f.is_threat && f.pw > k.dare { W(2) } else { S },
            Rest => {
                let exposed = sc.strangers_near && sc.friend_awake.is_none() && (self.feel.fear > 0.25 || self.amb.night);
                if (danger && close) || exposed {
                    F
                } else if hurt {
                    W(2)
                } else {
                    S
                }
            }
            Approach => if f.omen { F } else { S },
            TakePart => if f.omen || (frontal(&o.role) && f.fear > 0.5) { F } else { S },
            // Too afraid to face them alone: getting others in on it is still open.
            Ask => if o.about.and_then(|a| self.person(a)).is_some_and(|p| p.fear >= 0.35) { W(2) } else { S },
            _ => S,
        }
    }

    fn v_eat(&self, sc: &Scene, o: &Opt, f: &Facts) -> (Verdict, u8) {
        use IntentKind::*;
        let me = &self.me;
        let hungry = me.hunger >= HungerFeel::Hungry;
        let have = me.edible().is_some();
        match o.intent.kind {
            Eat => W(0),
            // Food keeps a day: a second piece is worth buying, a third is not.
            Buy => if me.count(ItemKind::Food) < 2 { W(1) } else { S },
            Threaten => if hungry && !have && f.refused && f.pw <= self.k.ask_power { W(5) } else { S },
            Fetch => match o.intent.item {
                Some(ItemKind::Food) => W(1),
                Some(ItemKind::Scraps) => W(2),
                Some(ItemKind::Cash) if me.cash == 0 => W(3),
                _ => S,
            },
            Retrieve => if me.cash == 0 && !have { W(3) } else { S },
            Scavenge => if hungry && !have { W(3) } else { S },
            Loot => if hungry && !have && (f.has_food || me.cash == 0) { W(3) } else { S },
            Demand => {
                let useful = edible(o.good) || (matches!(o.good, Good::Cash(_)) && me.cash == 0);
                if hungry && !have && useful { W(if f.gave_in { 0 } else { 4 }) } else { S }
            }
            Offer => if hungry && !have && edible(o.want) { W(4) } else { S },
            Accept => {
                if edible(o.want) {
                    W(2)
                } else if edible(o.good) && hungry {
                    F
                } else {
                    S
                }
            }
            // Toward dawn, be standing where the food will arrive.
            Approach => if o.intent.at.is_some() && !have && (self.amb.phase >= 0.8 || self.amb.dawn) { W(5) } else { S },
            Attack => if me.hunger == HungerFeel::Starving && !have && f.has_food && f.pw < 1.0 && !f.gave_in { W(6) } else { S },
            Smash => {
                // Breaking a machine that still holds food cuts off the whole block for the day: a loss to
                // anyone who could still buy there. To someone without a coin its food is out of reach
                // anyway, and the coins inside would buy food at another machine.
                let holds = o.intent.at.and_then(|x| self.place(x)).is_some_and(|pl| pl.empty_day != Some(self.amb.day) && pl.stock != StockHint::Empty);
                if me.cash >= COIN_PRICE {
                    if holds { F } else { S }
                } else if hungry && !have {
                    W(5)
                } else {
                    S
                }
            }
            // With nothing in hand that will last to dawn, hiding and waiting are not allowed; and with no
            // source of food known at all, the thing to do is to go and look for one.
            Wander if hungry && !have && sc.machine.is_none() => W(6),
            Rest | Hide | Watch | Wander => if hungry && !have { F } else { S },
            // Food is not given away; a starving person may not even hand over the half they agreed to.
            Give => if edible(o.good) && (!o.deal || (f.deal_got && me.hunger == HungerFeel::Starving)) { F } else { S },
            Refuse => {
                let my_food = self.talk.inbox.iter().any(|m| m.utt == o.re && matches!(m.kind, crate::talk::InKind::Demand(g) if edible(g)));
                if my_food && me.hunger >= HungerFeel::Peckish { W(2) } else { S }
            }
            _ => S,
        }
    }

    fn v_wealth(&self, sc: &Scene, o: &Opt, f: &Facts) -> (Verdict, u8) {
        use IntentKind::*;
        let me = &self.me;
        let k = &self.k;
        match o.intent.kind {
            Fetch => match o.intent.item {
                Some(ItemKind::Cash) => W(0),
                Some(ItemKind::Key) => W(1),
                Some(ItemKind::Pipe | ItemKind::Bat) if me.weapon().is_none() => W(2),
                Some(ItemKind::Medkit) => W(2),
                _ => S,
            },
            Loot => W(1),
            Demand => {
                if f.holds_key {
                    W(0)
                } else if f.pw <= k.ask_power && !matches!(o.good, Good::News | Good::Nothing) {
                    W(if f.gave_in { 0 } else { 3 })
                } else {
                    S
                }
            }
            Attack => {
                if f.gave_in {
                    S
                } else if f.holds_key {
                    W(1)
                } else if f.has_cash && f.pw < k.dare * 0.8 && k.wealth_at < 0.6 {
                    W(4)
                } else {
                    S
                }
            }
            Stash => W(2),
            Threaten => if f.refused && f.pw <= k.ask_power { W(4) } else { S },
            // Told to hand something over: saying no keeps it.
            Refuse => if self.talk.inbox.iter().any(|m| m.utt == o.re && matches!(m.kind, crate::talk::InKind::Demand(_))) { W(1) } else { S },
            // News agreed to be sold is told; that is what brings the payment.
            Tell => if o.deal { W(1) } else { S },
            Retrieve => if me.cash == 0 { W(2) } else { S },
            Smash => {
                // Once the food is gone a machine is only a box of everybody's coins.
                let emptied = o.intent.at.and_then(|x| self.place(x)).is_some_and(|pl| pl.empty_day == Some(self.amb.day) || pl.stock == StockHint::Empty);
                if me.cash == 0 && emptied { W(5) } else { S }
            }
            Offer => if matches!(o.want, Good::Cash(_)) { W(3) } else { S },
            Accept => {
                if matches!(o.want, Good::Cash(_)) || (matches!(o.want, Good::Items { kind, .. } if !kind.is_edible()) && matches!(o.good, Good::Items { kind, .. } if kind.is_edible()) && me.hunger == HungerFeel::Full) {
                    // Coins, or a tool for food I do not need right now.
                    W(2)
                } else if o.want == Good::Nothing && o.good != Good::Nothing {
                    F
                } else {
                    S
                }
            }
            // Nothing for nothing; and for the grasping, once theirs is in hand, why pay?
            Give => if !o.deal || (f.deal_got && k.wealth_at < 0.6) { F } else { S },
            Pledge => match o.deed {
                Some((Deed::Give { .. }, _)) => F,
                Some((Deed::Strike { .. }, Cond::WhileYouGive)) => W(3),
                _ => S,
            },
            // My key is on someone else: walking away from it is walking away from everything saved.
            Flee | Wander | Rest | Hide if sc.key_holder.is_some() => F,
            // The key is gone and nobody in sight has it: go and look.
            Wander => if self.lost_key.is_some() { W(5) } else { S },
            TakePart => if f.has_cash || f.holds_key { W(3) } else { S },
            Ask => {
                let worth = o.about.and_then(|a| self.person(a)).is_some_and(|p| p.has_cash || self.lost_key.is_some_and(|x| p.keys.contains(&x)));
                if worth { W(2) } else { S }
            }
            _ => S,
        }
    }

    fn v_face(&self, sc: &Scene, o: &Opt, f: &Facts) -> (Verdict, u8) {
        use IntentKind::*;
        let danger = sc.threat.is_some();
        let owed_face = self.unpaid[Value::Face.index()] >= 0.5;
        let lesser = f.known && f.pw < 0.8;
        match o.intent.kind {
            Yield => F,
            Flee => if danger { F } else { S },
            // Doing as one is told, or buying someone off, in front of people.
            Give => {
                if o.deal {
                    // Keeping one's word where people can see.
                    if sc.watched { W(2) } else { S }
                } else if o.re != 0 || f.menaced {
                    F
                } else {
                    S
                }
            }
            Pledge => if f.is_threat || f.slighter { F } else { S },
            CallHelp => if sc.watched { F } else { S },
            Attack => {
                let hitting_me = self.fight.with == o.intent.toward && self.fight.live(self.now) && self.fight.taken > 0.0;
                let calm = self.now < self.calm_until;
                if f.is_threat && hitting_me {
                    // Hit back.
                    W(0)
                } else if calm {
                    S
                } else if (f.slighter || (f.is_threat && f.menaced)) && self.feel.shame >= self.k.tilt_at + 0.4 {
                    // Words alone are answered with words, until enough of them have piled up.
                    W(2)
                } else if owed_face && lesser {
                    W(3)
                } else {
                    S
                }
            }
            Refuse => W(0),
            Taunt | Threaten => {
                if f.slighter || f.is_threat {
                    W(1)
                } else if owed_face && lesser {
                    W(2)
                } else {
                    S
                }
            }
            Demand => if owed_face && lesser { W(3) } else { S },
            Hold => if danger { W(2) } else { S },
            _ => S,
        }
    }

    fn v_bond(&self, sc: &Scene, o: &Opt, f: &Facts) -> (Verdict, u8) {
        use IntentKind::*;
        match o.intent.kind {
            Attack => {
                if f.tied {
                    F
                } else if f.friend_attacker {
                    W(0)
                } else {
                    S
                }
            }
            Finish | Loot | Demand | Threaten | Taunt => if f.tied { F } else { S },
            Warn => if f.tied { W(1) } else { S },
            Give => {
                if o.deal {
                    // My word was given. Who goes first is a matter of trust; the gap is the credit.
                    if f.deal_ready { W(1) } else { S }
                } else if f.tied && (o.re != 0 || f.owed >= 1.0 || f.in_trouble || self.unpaid[Value::Bond.index()] >= 0.5) {
                    W(1)
                } else if f.owed >= 1.0 && self.k.debt_unease > 0.5 {
                    W(2)
                } else {
                    S
                }
            }
            Accept => if f.tied { W(1) } else { S },
            TakePart => if o.about.and_then(|a| self.person(a)).is_some_and(|p| self.tied(p)) { W(1) } else { S },
            Flee => if sc.friend_hit.is_some() { F } else { S },
            Approach => if f.tied && f.in_trouble { W(2) } else { S },
            // Passing on what one has seen: to those one deals with, and, for the sociable, to anyone not disliked.
            Tell => {
                if o.deal {
                    W(1)
                } else if f.tied || f.owed >= 1.0 || (f.trust > 0.05 && self.k.people_w > 0.95) {
                    W(3)
                } else {
                    S
                }
            }
            Pledge => if f.tied { W(3) } else { S },
            Refuse => if f.tied { F } else { S },
            _ => S,
        }
    }

    fn v_revenge(&self, _sc: &Scene, o: &Opt, f: &Facts) -> (Verdict, u8) {
        use IntentKind::*;
        let about_foe = o.about.and_then(|a| self.person(a)).is_some_and(|p| p.revenge_live);
        let on = f.is_foe || f.tilt;
        match o.intent.kind {
            // Someone who has just given up is let be, unless the grudge runs too deep for that.
            Attack if on && f.gave_in && f.resent < 1.5 * self.k.revenge_on && !f.tilt => S,
            // Just out of a fight: the grudge keeps, the fists rest.
            Attack | Finish if self.now < self.calm_until && !f.tilt => S,
            Attack => if on { W(if f.weak { 0 } else { 1 }) } else { S },
            Finish => if f.is_foe && f.resent >= 2.5 * self.k.revenge_on { W(1) } else { S },
            Loot => if on { W(0) } else { S },
            Tell | Warn => if about_foe { W(2) } else { S },
            Taunt | Demand => if on { W(3) } else { S },
            Ask => if about_foe { W(1) } else { S },
            TakePart => if on { W(1) } else { S },
            Give | Accept | Yield | Pledge => if on { F } else { S },
            _ => S,
        }
    }

    fn v_ease(&self, _sc: &Scene, o: &Opt, _f: &Facts) -> (Verdict, u8) {
        use IntentKind::*;
        let tired = self.me.wind != Wind::Fresh;
        // With nothing pressing and nothing wrong, part of the time goes to strolling, the rest to sitting.
        let stroll = !tired && !self.amb.night && self.me.condition < Condition::Hurt && (self.now / self.k.idle_before_rest.max(1)) % 3 == (self.id.0 as Tick) % 3;
        match o.intent.kind {
            Rest => W(if o.intent.toward.is_some() { 1 } else { 2 }),
            Watch => W(3),
            Wander => if stroll { W(0) } else { S },
            _ => if o.effort && tired { F } else { S },
        }
    }

    /// Learned rules whose circumstances hold. General rules speak with the local verdicts; rules about a
    /// particular person are applied after any remote verdicts were merged.
    ///
    /// A learned "this is bad for X" is something X has to say whenever it applies, so it switches X on.
    /// A learned "this is good for X" only adds a means for an X that already has a need.
    fn apply_rules(&self, sc: &Scene, opts: &[Opt], t: &mut Table, personal: bool, active: &mut u8) {
        for r in &self.rules.rules {
            if r.strength < 0.5 || r.about.is_some() != personal || !sc.ctx.holds(&r.when) {
                continue;
            }
            if let Some(a) = r.about {
                if !self.person(a).is_some_and(|p| p.in_view || p.age(self.now) < secs(8.0)) {
                    continue;
                }
            }
            for (i, o) in opts.iter().enumerate() {
                if o.intent.kind != r.option {
                    continue;
                }
                if r.about.is_some() && o.intent.toward != r.about && o.about != r.about && o.intent.toward.is_some() {
                    continue;
                }
                match r.effect {
                    Verdict::Wants => {
                        // Giving that has paid is kept up, not poured out: once the ledger shows a recent
                        // gift to them, the rule has nothing more to ask for until that fades.
                        let topped_up = r.option == IntentKind::Give && o.intent.toward.and_then(|a| self.person(a)).is_some_and(|p| p.gave >= 1.0);
                        if *active & bit(r.value) != 0 && !topped_up {
                            t.want(r.value, i, 1);
                        }
                    }
                    Verdict::Forbids => {
                        t.forbid(r.value, i);
                        *active |= bit(r.value);
                    }
                    Verdict::Silent => {}
                }
            }
        }
    }

    /// Votes from the fast source become verdicts for the values it was asked about, one value at a time.
    fn merge_remote(&self, opts: &[Opt], r: &IntuitionResponse, t: &mut Table) {
        let n = opts.len().max(1) as f32;
        let thr = (1.5 / n).max(0.25);
        let keys: Vec<String> = opts.iter().map(|o| o.intent.key()).collect();
        let mut apply = |votes: &Votes, wants: bool| {
            if !self.claims[votes.value.index()].active {
                return;
            }
            let top = votes.votes.iter().map(|v| v.1).fold(0.0f32, f32::max);
            if votes.none >= top {
                return;
            }
            let mut ranked: Vec<(usize, f32)> =
                votes.votes.iter().filter(|v| v.1 >= thr).filter_map(|v| keys.iter().position(|k| *k == v.0).map(|i| (i, v.1))).collect();
            ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            for (rank, (i, _)) in ranked.into_iter().enumerate() {
                if wants {
                    t.want(votes.value, i, rank as u8);
                } else {
                    t.forbid(votes.value, i);
                }
            }
        };
        for v in &r.helps {
            apply(v, true);
        }
        for v in &r.harms {
            apply(v, false);
        }
    }

    /// The bias operators. Each edits what one value says; none of them picks an option.
    fn bias_ops(&self, opts: &[Opt], t: &mut Table, active: &mut u8, trigger: &mut [Tick; 7]) {
        let now = self.now;
        if self.feel.bends(Bias::SunkCost, now) {
            // Too much already put in: stopping is marked as a loss of face (and of money, if things were spent).
            let since = self.feel.state(Bias::SunkCost).since;
            *active |= bit(Value::Face);
            trigger[Value::Face.index()] = trigger[Value::Face.index()].max(since);
            for (i, o) in opts.iter().enumerate() {
                if matches!(o.intent.kind, IntentKind::Yield | IntentKind::Flee | IntentKind::Rest | IntentKind::Hide) {
                    t.forbid(Value::Face, i);
                    if self.fight.material() && *active & bit(Value::Wealth) != 0 {
                        t.forbid(Value::Wealth, i);
                    }
                }
            }
        }
        if self.feel.bends(Bias::Tilt, now) {
            // Hot blood: getting even with the one who did it becomes the freshest thing on the mind.
            let who = self.feel.state(Bias::Tilt).who;
            *active |= bit(Value::Revenge);
            trigger[Value::Revenge.index()] = now;
            for (i, o) in opts.iter().enumerate() {
                if o.intent.toward == who && o.intent.kind == IntentKind::Attack && t.get(Value::Revenge, i) != Verdict::Wants {
                    t.want(Value::Revenge, i, 0);
                }
            }
        }
    }

    /// Build the verdict table and settle it. Pure in the mind's state: same history in, same choice out.
    fn weigh(&self, sc: &Scene, opts: &[Opt], remote: Option<&IntuitionResponse>) -> (Outcome, Table, Vec<ClaimIn>, u8) {
        let mut t = Table::default();
        let mut active = 0u8;
        let mut trigger = [0 as Tick; 7];
        for v in Value::ALL {
            if self.claims[v.index()].active {
                active |= bit(v);
                trigger[v.index()] = self.claims[v.index()].trigger;
            }
        }
        for (i, o) in opts.iter().enumerate() {
            let f = self.facts(sc, o);
            for v in Value::ALL {
                if active & bit(v) == 0 {
                    continue;
                }
                let (verdict, pref) = match v {
                    Value::Survive => self.v_survive(sc, o, &f),
                    Value::Eat => self.v_eat(sc, o, &f),
                    Value::Wealth => self.v_wealth(sc, o, &f),
                    Value::Face => self.v_face(sc, o, &f),
                    Value::Bond => self.v_bond(sc, o, &f),
                    Value::Revenge => self.v_revenge(sc, o, &f),
                    Value::Ease => self.v_ease(sc, o, &f),
                };
                match verdict {
                    Verdict::Wants => t.want(v, i, pref),
                    Verdict::Forbids => t.forbid(v, i),
                    Verdict::Silent => {}
                }
            }
        }
        for (i, o) in opts.iter().enumerate() {
            // What was taken on is still wanted by the value that took it on.
            if let (IntentKind::TakePart, 0, Some(r)) = (o.intent.kind, o.re, &self.plans.role) {
                if active & bit(r.serves) != 0 && t.get(r.serves, i) == Verdict::Silent {
                    t.want(r.serves, i, 1);
                }
            }
            if let (IntentKind::Ask, Some(m)) = (o.intent.kind, &self.plans.mine) {
                if active & bit(m.motive) != 0 && t.get(m.motive, i) == Verdict::Silent {
                    t.want(m.motive, i, 1);
                }
            }
        }
        self.apply_rules(sc, opts, &mut t, false, &mut active);
        if let Some(r) = remote {
            self.merge_remote(opts, r, &mut t);
        }
        self.bias_ops(opts, &mut t, &mut active, &mut trigger);
        self.apply_rules(sc, opts, &mut t, true, &mut active);
        // A value with nothing switched on says nothing, whatever a rule wrote into its row.
        let mood_up = self.feel.mood > 0.0;
        let claims: Vec<ClaimIn> = Value::ALL
            .into_iter()
            .filter(|v| active & bit(*v) != 0)
            .map(|v| {
                let bright = matches!(v, Value::Wealth | Value::Bond | Value::Ease | Value::Eat);
                ClaimIn { value: v, trigger: trigger[v.index()], mood: (bright == mood_up) as i8 }
            })
            .collect();
        let moments = self.moments(sc);
        let ctx = Ctx { pairs: &self.pairs, moments, precedents: &self.precedents };
        let current = if self.cur.live && !self.cur.failed { opts.iter().position(|o| o.same(&self.cur.opt.intent)) } else { None };
        let fallback = opts.iter().position(|o| o.intent.kind == IntentKind::Watch).unwrap_or(0);
        let out = arbitrate(&t, &claims, &ctx, opts.len(), current, fallback);
        (out, t, claims, moments)
    }

    /// What about this moment speaks for each value. Used only to turn soft leanings, edge by edge.
    fn moments(&self, sc: &Scene) -> u8 {
        let me = &self.me;
        let mut m = 0;
        if sc.cornered || me.condition == Condition::Critical {
            m |= bit(Value::Survive);
        }
        if me.hunger == HungerFeel::Starving {
            m |= bit(Value::Eat);
        }
        if sc.key_holder.is_some() || self.fight.material() {
            m |= bit(Value::Wealth);
        }
        if sc.watched {
            m |= bit(Value::Face);
        }
        if sc.friend_hit.is_some() || !self.talk.deals.is_empty() || self.people.iter().any(|p| p.in_view && p.owed() >= 2.0) {
            m |= bit(Value::Bond);
        }
        if sc.foe.is_some_and(|i| {
            let p = &self.people[i];
            p.posture >= Posture::Hurt || matches!(p.doing, Doing::Bending | Doing::Resting | Doing::Reeling)
        }) {
            m |= bit(Value::Revenge);
        }
        if me.wind == Wind::Spent {
            m |= bit(Value::Ease);
        }
        m
    }

    fn trace(&self, sc: &Scene, opts: &[Opt], t: &Table, claims: &[ClaimIn], out: &Outcome, source: MindSource) -> DecisionTrace {
        let mut verdicts = Vec::new();
        for c in claims {
            for i in 0..opts.len() {
                let v = t.get(c.value, i);
                if v != Verdict::Silent {
                    verdicts.push((c.value, i as u8, v));
                }
            }
        }
        DecisionTrace {
            options: opts.iter().map(|o| o.intent.clone()).collect(),
            active: claims.iter().map(|c| c.value).collect(),
            verdicts,
            chosen: out.chosen as u8,
            because: out.because,
            runner_up: out.runner_up.map(|r| r as u8),
            dilemma: out.dilemma,
            resolved_by: out.resolved_by,
            biases: self.feel.active_biases(),
            source,
            watched: sc.watched,
        }
    }

    /// How the fighting micro-options come out for this target: the same table, the same pair rules.
    fn gates(&self, sc: &Scene, t: &mut Table, claims: &[ClaimIn], moments: u8, because: Value, target: Option<AgentId>, base: usize) -> Gates {
        let Some(p) = target.and_then(|a| self.person(a)) else { return Gates::default() };
        if base + 5 > MAX_OPTS {
            return Gates::default();
        }
        let k = &self.k;
        let pw = self.power(p);
        let tied = self.tied(p);
        let proud = k.face_need < 1.6;
        let tired = self.me.wind != Wind::Fresh;
        let (behind, bending, pile_on, chase, relent) = (base, base + 1, base + 2, base + 3, base + 4);
        for o in [behind, bending, pile_on] {
            t.want(because, o, 0);
        }
        if k.timid || p.fear > 0.4 {
            // Fear changes the form of the collision: the frightened take what openings they can get.
            t.want(Value::Survive, behind, 0);
            t.want(Value::Survive, bending, 0);
            t.want(Value::Survive, pile_on, 0);
        }
        if sc.watched && proud {
            t.forbid(Value::Face, behind);
            t.forbid(Value::Face, bending);
            if pw < 1.0 {
                t.forbid(Value::Face, pile_on);
            }
        }
        if tied {
            t.forbid(Value::Bond, behind);
            t.forbid(Value::Bond, chase);
        }
        if p.revenge_live {
            t.want(Value::Revenge, chase, 0);
            if p.resent >= 1.5 * k.revenge_on {
                t.forbid(Value::Revenge, relent);
            }
        }
        if p.has_cash || self.lost_key.is_some_and(|x| p.keys.contains(&x)) {
            t.want(Value::Wealth, chase, 0);
        }
        if tired {
            t.forbid(Value::Ease, chase);
        }
        if pw > k.dare * 0.8 {
            t.forbid(Value::Survive, chase);
            t.want(Value::Survive, relent, 0);
        }
        t.want(Value::Ease, relent, 0);
        if tied {
            t.want(Value::Bond, relent, 0);
        }
        if self.feel.bends(Bias::SunkCost, self.now) {
            t.forbid(Value::Face, relent);
        }
        let ctx = Ctx { pairs: &self.pairs, moments, precedents: &self.precedents };
        let wanted = |o: usize| claims.iter().any(|c| t.get(c.value, o) == Verdict::Wants);
        let ok = |o: usize| admissible(t, claims, &ctx, o);
        Gates {
            behind: wanted(behind) && ok(behind),
            bending: wanted(bending) && ok(bending),
            pile_on: wanted(pile_on) && ok(pile_on),
            chase: wanted(chase) && ok(chase),
            relent: ok(relent),
            // Winning too easily: no guard kept up.
            guard: !(self.feel.bends(Bias::Overconfidence, self.now)),
            // A lesson to stand guard against this one (or in these circumstances) reaches into the reflexes.
            wary: self.rules.rules.iter().any(|r| {
                r.option == IntentKind::Hold && r.effect == Verdict::Wants && r.strength >= 0.5 && (r.about.is_none() || r.about == Some(p.id)) && sc.ctx.holds(&r.when)
            }),
        }
    }

    /// Reconsider. Runs about twice a second, and at once after anything salient.
    pub(crate) fn decide(&mut self, s1_live: bool, out: &mut MindOutput) {
        let now = self.now;
        self.urgent = false;
        self.next_decide = now + DECIDE_EVERY;
        if self.hes.is_some_and(|h| now < h.until) {
            return;
        }
        let sc = self.scene();
        self.update_claims(&sc);
        // Purposes that are judged from the whole scene.
        if self.cur.live {
            let met = match self.cur.opt.intent.until {
                StopCond::Safe => sc.threat.is_none() && sc.unknown_threat.is_none() && now.saturating_sub(self.feel.pain_at) > secs(2.0),
                StopCond::NobodyWatching => !sc.watched,
                _ => false,
            };
            if met {
                self.cur.live = false;
            }
        }
        let opts = self.gen_options(&sc);
        let (outcome, table, claims, moments) = self.weigh(&sc, &opts, None);
        self.settle(&sc, opts.clone(), table, claims, moments, outcome, MindSource::Local);
        if s1_live && self.pending_brief.as_ref().is_none_or(|p| now.saturating_sub(p.asked) > 30) {
            let active = self.claims.iter().filter(|c| c.active).count();
            if active >= 2 && opts.len() >= 5 {
                let req_id = self.next_id();
                let brief = self.brief(&sc, &opts);
                let salience = self.feel.fear.max(self.feel.anger).max(self.feel.shame).min(1.0) + if self.fight.live(now) { 0.5 } else { 0.0 };
                self.pending_brief = Some(PendingBrief { req_id, asked: now, keys: opts.iter().map(|o| o.intent.key()).collect() });
                out.ask_s1 = Some(IntuitionRequest { req_id, agent: self.id, tick: now, salience, brief });
            }
        }
    }

    /// The fast source answered. If the options are still the ones it was asked about, arbitrate again with
    /// its verdicts merged in: the moment of coming to one's senses.
    pub(crate) fn reconsider(&mut self) {
        let (Some(r), Some(pb)) = (self.s1_answer.take(), self.pending_brief.take()) else { return };
        let source = r.source;
        if self.hes.is_some() || r.req_id != pb.req_id {
            self.ev.push(MindEvent::Reconsidered { source, fate: AnswerFate::Dropped });
            return;
        }
        let sc = self.scene();
        let opts = self.gen_options(&sc);
        if opts.len() != pb.keys.len() || opts.iter().zip(pb.keys.iter()).any(|(o, k)| o.intent.key() != *k) {
            self.ev.push(MindEvent::Reconsidered { source, fate: AnswerFate::Dropped });
            return;
        }
        // A bounded nudge to feeling; never a replacement for it.
        if let Some(f) = r.fear {
            self.feel.fear = (self.feel.fear + ((f - self.feel.fear) * 0.25).clamp(-0.1, 0.1)).clamp(self.feel.dread_floor, 1.0);
        }
        if let Some(a) = r.anger {
            self.feel.anger = (self.feel.anger + ((a - self.feel.anger) * 0.25).clamp(-0.1, 0.1)).max(0.0);
        }
        for (key, p) in &r.nouls {
            if key == "bait" && *p > 0.6 {
                let me = self.me.pos;
                if let Some(t) = self.things.iter_mut().min_by(|a, b| a.pos.dist(me).total_cmp(&b.pos.dist(me))) {
                    t.suspect = true;
                }
            }
        }
        let (outcome, table, claims, moments) = self.weigh(&sc, &opts, Some(&r));
        let before = self.ev.len();
        self.settle(&sc, opts, table, claims, moments, outcome, source);
        let changed = self.ev[before..].iter().any(|e| matches!(e, MindEvent::Decided(_)));
        self.ev.push(MindEvent::Reconsidered { source, fate: if changed { AnswerFate::Changed } else { AnswerFate::Upheld } });
    }

    #[allow(clippy::too_many_arguments)]
    fn settle(&mut self, sc: &Scene, opts: Vec<Opt>, mut table: Table, claims: Vec<ClaimIn>, moments: u8, out: Outcome, source: MindSource) {
        let now = self.now;
        if opts.is_empty() {
            return;
        }
        // A fresh dilemma freezes the person for a moment, visibly, before it is settled.
        if let Some(pair) = out.dilemma {
            let seen_before = self.last_dilemma.is_some_and(|(p, t)| p == pair && now.saturating_sub(t) < secs(5.0));
            if seen_before {
                // Still the same bind as a moment ago: it has been through its hesitation already.
                self.last_dilemma = Some((pair, now));
            }
            if self.hes.is_none() && !seen_before {
                let until = now + crate::feel::LEAD + self.k.hesitate;
                self.hes = Some(Hesitation { since: now, until, pair });
                self.last_dilemma = Some((pair, now));
                let about = opts[out.chosen].intent.toward.map(Focus::Agent);
                self.feel.show(Expression::Hesitate, about, now, until - now);
                self.next_decide = until;
                return;
            }
        }
        let settled = self.hes.take().is_some();
        if let (Some(pair), true) = (out.dilemma, settled) {
            // What was chosen in front of people becomes harder to turn next time.
            self.precedents[pair_index(pair.0, pair.1)] = Precedent { winner: Some(out.because), public: sc.watched, tick: now };
            self.last_dilemma = Some((pair, now));
        }
        // Claims that lost: owed, inside their own value only.
        let newly = out.unpaid & !self.unpaid_mask;
        self.unpaid_mask = out.unpaid;
        for v in Value::ALL {
            if newly & bit(v) != 0 {
                self.unpaid[v.index()] += 1.0;
                self.ev.push(MindEvent::Unpaid { value: v });
                match v {
                    Value::Face => self.feel.shame = (self.feel.shame + 0.3).min(2.0),
                    Value::Revenge => {
                        if let Some(i) = sc.foe {
                            self.people[i].embitter(0.2);
                        }
                    }
                    _ => {}
                }
            }
        }
        let chosen = &opts[out.chosen];
        let target = chosen.intent.toward;
        let fighting = matches!(chosen.intent.kind, IntentKind::Attack | IntentKind::Finish | IntentKind::TakePart | IntentKind::Hold);
        self.gates = if fighting {
            self.gates(sc, &mut table, &claims, moments, out.because, target.or(sc.threat.map(|i| self.people[i].id)), opts.len())
        } else {
            Gates::default()
        };
        self.last_active = claims.iter().map(|c| c.value).collect();
        // A dilemma just settled is a decision made, and is reported as one even if it comes out as "carry on".
        let fresh_verdict = settled && out.dilemma.is_some();
        if self.cur.live && !self.cur.failed && !fresh_verdict && same_intent(&self.cur.opt.intent, &chosen.intent) {
            // Going on with the same thing: no new intent, but the details may have moved.
            let serves = self.cur.opt.intent.serves;
            let until = self.cur.opt.intent.until;
            let keep_good = self.cur.said_at != 0;
            if !keep_good {
                self.cur.opt = chosen.clone();
            } else {
                self.cur.opt.spot = chosen.spot;
            }
            self.cur.opt.intent.serves = serves;
            self.cur.opt.intent.until = until;
            return;
        }
        if out.carried_on && !self.cur.live && self.cur.opt.intent.kind == chosen.intent.kind && chosen.intent.kind == IntentKind::Watch {
            // Standing by, as before: nothing has changed.
            self.cur.live = true;
            return;
        }
        // A new intent, with the value that carried it and the point at which it will have done its job.
        let mut opt = chosen.clone();
        opt.intent.serves = Some(out.because);
        opt.intent.until = self.until_for(&opt, out.because);
        let mut tr = self.trace(sc, &opts, &table, &claims, &out, source);
        tr.options[out.chosen] = opt.intent.clone();
        // Someone overriding their own fear to get even has the look of having nothing left to lose.
        if out.because == Value::Revenge && out.unpaid & bit(Value::Survive) != 0 {
            self.feel.show(Expression::Snapped, target.map(Focus::Agent), now, 30);
        }
        self.start(opt);
        self.ev.push(MindEvent::Decided(tr));
    }

    fn until_for(&self, o: &Opt, because: Value) -> StopCond {
        use IntentKind::*;
        match o.intent.kind {
            Attack => match because {
                Value::Revenge => StopCond::TheyFall,
                Value::Survive => StopCond::Safe,
                Value::Bond => StopCond::TheyLeave,
                _ => StopCond::TheyYield,
            },
            Finish => StopCond::TheyFall,
            Fetch | Buy | Scavenge | Retrieve | Loot => StopCond::GotIt,
            Flee | Hide => StopCond::Safe,
            Hold => if because == Value::Face { StopCond::NobodyWatching } else { StopCond::Safe },
            _ => StopCond::Done,
        }
    }

    fn start(&mut self, opt: Opt) {
        let now = self.now;
        let failed_key = self.cur.failed_key.take();
        let blocked_until = self.cur.blocked_until;
        let wander = self.cur.wander;
        if !matches!(opt.intent.kind, IntentKind::Rest | IntentKind::Watch | IntentKind::Wander) {
            self.busy_at = now;
        }
        self.cur = Current {
            live: true,
            opt,
            since: now,
            carried0: self.me.carried() as u8,
            cash0: self.me.cash,
            failed_key,
            blocked_until,
            wander,
            ..Default::default()
        };
    }

    /// Stop when the purpose is met; give up when it cannot be.
    pub(crate) fn check_purpose(&mut self) {
        if !self.cur.live {
            return;
        }
        let now = self.now;
        let it = &self.cur.opt.intent;
        let mut done = self.cur.done;
        let mut failed = self.cur.failed;
        let target = it.toward.and_then(|a| self.person(a));
        if let Some(p) = target {
            if !p.alive() {
                failed = true;
            }
            match it.until {
                StopCond::TheyYield => done |= p.down() || (p.yielded_at >= self.cur.since && p.yielded_at > 0 && self.gates.relent),
                StopCond::TheyFall => done |= p.down() && it.kind != IntentKind::Finish,
                StopCond::TheyLeave => done |= p.down() || !p.located || self.me.pos.dist(p.pos) > 360.0,
                _ => {}
            }
            if it.kind == IntentKind::Attack && p.yielded_at >= self.cur.since && p.yielded_at > 0 && self.gates.relent {
                done = true;
            }
            if it.kind == IntentKind::Attack && !self.gates.chase && p.doing == Doing::Running && self.me.pos.dist(p.pos) > 200.0 {
                done = true;
            }
        }
        if it.until == StopCond::GotIt && (self.me.carried() as u8 > self.cur.carried0 || self.me.cash > self.cur.cash0) {
            done = true;
        }
        if now.saturating_sub(self.cur.since) > secs(45.0)
            && !matches!(it.kind, IntentKind::Rest | IntentKind::Watch | IntentKind::TakePart | IntentKind::Hide | IntentKind::Wander | IntentKind::Hold | IntentKind::Flee)
        {
            // Nothing is pursued forever.
            failed = true;
        }
        if done && !failed && !self.me.free && self.me.doing != Doing::Down {
            // The act is still playing out in the body; what comes next is settled when it is over.
            self.cur.done = true;
            return;
        }
        if done || failed {
            if failed {
                self.cur.failed_key = Some(self.cur.opt.intent.clone());
                self.cur.blocked_until = now + secs(8.0);
            }
            self.cur.live = false;
            self.cur.done = false;
            self.cur.failed = false;
            self.urgent = true;
        }
    }
}
