//! Intake: late looks become beliefs, ledger entries, pattern counts and checked expectations; blows felt
//! on the body are taken in at once. Then the per-tick course of feeling.

use crate::belief::*;
use crate::feel::PendingRegret;
use crate::learn::EpKind;
use crate::Mind;
use contract::*;

impl Mind {
    /// The circumstances around some other person, as I can see them.
    pub(crate) fn ctx_of(&self, id: AgentId, pos: Vec2, hand: HandSeen) -> CtxSet {
        let mut c = ambient_ctx(&self.amb);
        if let Some(pl) = self.places.iter().find(|pl| pl.pos.dist(pos) < 90.0) {
            c.push(CtxAtom::NearFixture(pl.kind));
        }
        if let Some(t) = self.things.iter().find(|t| t.pos.dist(pos) < 140.0) {
            c.push(CtxAtom::ItemInView(t.kind));
        }
        match hand {
            HandSeen::Holding(k) => c.push(CtxAtom::Holding(k)),
            HandSeen::Empty => c.push(CtxAtom::EmptyHanded),
            HandSeen::Something => {}
        }
        let near = self.people.iter().filter(|p| p.id != id && p.in_view && p.pos.dist(pos) < 220.0).count()
            + self.figures.iter().filter(|f| f.pos.dist(pos) < 220.0).count();
        c.push(CtxAtom::Company(company_of(near)));
        if self.fight.live(self.now) && self.fight.with == Some(id) {
            c.push(CtxAtom::Tide(match self.fight.tide(self.now) {
                Tide::Winning => Tide::Losing,
                Tide::Losing => Tide::Winning,
                Tide::Opening => Tide::Opening,
            }));
            c.push(CtxAtom::OtherDoing(self.me.doing));
        } else if self.me.pos.dist(pos) < 160.0 {
            c.push(CtxAtom::Tide(Tide::Opening));
        }
        if self.talk.sent.as_ref().is_some_and(|o| o.to == id && o.kind == SpeechKind::Demand) {
            c.push(CtxAtom::Asked);
        }
        c
    }

    /// My own circumstances, with `other` as the other party in the scene.
    pub(crate) fn my_ctx(&self, other: Option<&Person>) -> CtxSet {
        let mut c = ambient_ctx(&self.amb);
        let pos = self.me.pos;
        if let Some(pl) = self.places.iter().find(|pl| pl.pos.dist(pos) < 120.0) {
            c.push(CtxAtom::NearFixture(pl.kind));
        }
        if let Some(t) = self.things.iter().find(|t| t.pos.dist(pos) < 220.0) {
            c.push(CtxAtom::ItemInView(t.kind));
        }
        match self.me.held {
            Some(h) => c.push(CtxAtom::Holding(h.kind)),
            None => c.push(CtxAtom::EmptyHanded),
        }
        let near = self.people.iter().filter(|p| p.in_view && p.pos.dist(pos) < 220.0).count() + self.figures.len();
        c.push(CtxAtom::Company(company_of(near)));
        if self.fight.live(self.now) {
            c.push(CtxAtom::Tide(self.fight.tide(self.now)));
        }
        if let Some(o) = other {
            c.push(CtxAtom::OtherPosture(o.posture));
            c.push(CtxAtom::OtherDoing(o.doing));
        }
        if !self.talk.inbox.is_empty() {
            c.push(CtxAtom::Asked);
        }
        c
    }

    /// One look, handed over after the reaction delay.
    pub(crate) fn intake(&mut self, p: &Percepts) {
        let now = self.now;
        let was_dawn = self.amb.dawn;
        self.amb = p.ambient;
        if p.ambient.dawn && !was_dawn {
            // Dawn: the machines are believed full again.
            for pl in self.places.iter_mut().filter(|pl| pl.kind == FixtureKind::Vending) {
                pl.stock = StockHint::Unknown;
                pl.broken = false;
                pl.empty_day = None;
            }
            self.poke(Value::Eat);
        }
        self.see_things(p);
        self.see_places(p);
        self.attend(p);
        self.see_agents(p);
        for s in &p.witnessed {
            self.witness(s);
        }
        for h in &p.heard {
            self.hear(h);
        }
        for nz in &p.noises {
            let d = nz.pos.dist(self.me.pos);
            let behind = (nz.pos.x - self.me.pos.x) * self.me.facing < 0.0;
            match nz.kind {
                NoiseKind::Blows | NoiseKind::Crash => {
                    if d < 260.0 {
                        // A fight close by breaks the spell of a wanted thing.
                        self.feel.turn_off(Bias::Covet, now, &mut self.ev);
                        self.feel.fear = (self.feel.fear + 0.02).min(1.0);
                        if behind {
                            self.att.noise_behind_at = now;
                        }
                    }
                }
                NoiseKind::Steps => {
                    if behind && d < 160.0 {
                        self.att.noise_behind_at = now;
                    }
                }
            }
        }
        self.after_look();
    }

    fn see_things(&mut self, p: &Percepts) {
        let now = self.now;
        for it in &p.items {
            let tol = 30.0 + 0.05 * it.pos.dist(self.me.pos);
            let found = self.things.iter().position(|t| {
                (it.id.is_some() && t.id == it.id) || (t.kind == it.kind && (t.id.is_none() || it.id.is_none()) && t.pos.dist(it.pos) < tol)
            });
            match found {
                Some(i) => {
                    let t = &mut self.things[i];
                    t.pos = it.pos;
                    t.seen_at = p.tick;
                    t.cash = it.cash;
                    t.id = it.id.or(t.id);
                    t.opens = it.opens.or(t.opens);
                }
                None => {
                    if self.things.len() >= 24 {
                        let oldest = (0..self.things.len()).min_by_key(|i| (self.things[*i].seen_at, *i)).unwrap_or(0);
                        self.things.swap_remove(oldest);
                    }
                    self.things.push(Thing {
                        id: it.id,
                        kind: it.kind,
                        pos: it.pos,
                        cash: it.cash,
                        opens: it.opens,
                        first_seen: now,
                        seen_at: p.tick,
                        habit: 0.0,
                        dropped_by: None,
                        suspect: false,
                    });
                    if it.kind.is_edible() && self.me.hunger >= HungerFeel::Hungry {
                        self.poke(Value::Eat);
                    }
                }
            }
        }
        // A thing believed to lie where the eyes now reach, and not there, has been taken.
        let me = self.me.pos;
        let (sight, facing, rear) = (self.me.sight, self.me.facing, self.me.rear);
        self.things.retain(|t| {
            let d = t.pos.dist(me);
            let visible = d < rear * 0.8 || ((t.pos.x - me.x) * facing > 0.0 && d < sight * 0.6);
            t.seen_at == p.tick || !visible
        });
    }

    fn see_places(&mut self, p: &Percepts) {
        let day = self.amb.day;
        for f in &p.fixtures {
            let i = match self.places.iter().position(|pl| pl.id == f.id) {
                Some(i) => i,
                None => {
                    self.places.push(Place {
                        id: f.id,
                        kind: f.kind,
                        pos: f.pos,
                        stock: StockHint::Unknown,
                        stock_at: 0,
                        broken: false,
                        tell: false,
                        seen_at: p.tick,
                        mine: false,
                        owner: None,
                        saved: 0,
                        empty_day: None,
                    });
                    self.places.len() - 1
                }
            };
            let pl = &mut self.places[i];
            pl.pos = f.pos;
            pl.seen_at = p.tick;
            pl.broken = f.broken;
            pl.tell = f.tell;
            pl.mine = self.my_boxes.contains(&f.id);
            if f.stock != StockHint::Unknown {
                pl.stock = f.stock;
                pl.stock_at = p.tick;
                pl.empty_day = if f.stock == StockHint::Empty { Some(day) } else { None };
            }
        }
    }

    fn see_agents(&mut self, p: &Percepts) {
        let now = self.now;
        for q in self.people.iter_mut() {
            q.in_view = false;
        }
        for s in &p.seen {
            match s.id {
                Some(id) if id == self.id => {}
                Some(id) if self.att.on_agent(id) => self.see_person(id, s, p.tick),
                _ => {
                    // Unattended or unrecognised: a figure, nothing more.
                    let armed = matches!(s.hand, HandSeen::Holding(k) if k.is_weapon());
                    if let Some(f) = self.figures.iter_mut().find(|f| f.blob == s.blob) {
                        f.prev = f.pos;
                        f.pos = s.pos;
                        f.facing = s.facing;
                        f.posture = s.posture;
                        f.squared = s.squared;
                        f.armed = armed;
                        f.seen_at = p.tick;
                    } else if self.figures.len() < 24 {
                        self.figures.push(Figure {
                            blob: s.blob,
                            pos: s.pos,
                            prev: s.pos,
                            facing: s.facing,
                            body: s.body,
                            posture: s.posture,
                            squared: s.squared,
                            armed,
                            first_seen: now,
                            seen_at: p.tick,
                        });
                    }
                }
            }
        }
        // Figures that should be in view and are not, are gone; so are attended people's old shadows.
        let me = self.me.clone();
        let visible = |q: Vec2| {
            let d = me.pos.dist(q);
            d < me.rear * 0.8 || ((q.x - me.pos.x) * me.facing > 0.0 && d < me.sight * 0.8)
        };
        self.figures.retain(|f| f.seen_at == p.tick || !visible(f.pos));
        // Out of sight is not gone: a believed position stands until I look there and find nobody.
        for i in 0..self.people.len() {
            let q = &self.people[i];
            if !q.located || q.in_view || q.seen_at >= p.tick || !visible(q.pos) {
                continue;
            }
            if q.in_doorway.is_some() && me.pos.dist(q.pos) > DOORWAY_REVEAL_DIST * 0.8 {
                continue;
            }
            let pos = q.pos;
            if self.figures.iter().any(|f| f.seen_at == p.tick && f.pos.dist(pos) < 70.0) {
                continue;
            }
            self.people[i].located = false;
            self.people[i].vel = Vec2::ZERO;
        }
    }

    fn see_person(&mut self, id: AgentId, s: &SeenAgent, look: Tick) {
        let now = self.now;
        let ctx = self.ctx_of(id, s.pos, s.hand);
        let my_body = self.me.body;
        let dist = self.me.pos.dist(s.pos);
        let toward_me = (self.me.pos.x - s.pos.x) * s.facing > 0.0;
        let p = self.person_mut(id);
        let absent = now.saturating_sub(p.seen_at) > secs(3.0);
        p.seed_power(my_body, s.body);
        let dt = look.saturating_sub(p.seen_at);
        p.vel = if p.located && dt > 0 && dt <= 9 {
            let v = s.pos.sub(p.pos).scale(1.0 / dt as f32);
            if v.len() > 9.0 {
                v.norm().scale(9.0)
            } else {
                v
            }
        } else {
            Vec2::ZERO
        };
        p.pos = s.pos;
        p.seen_at = look;
        p.located = true;
        p.in_view = true;
        p.gone = false;
        p.facing = s.facing;
        p.posture = s.posture;
        p.squared = s.squared;
        p.in_doorway = s.in_doorway;
        p.attended_at = now;
        p.familiar = (p.familiar + 0.002).min(1.0);
        if s.hand != HandSeen::Something {
            p.hand = s.hand;
        }
        if dist < READ_MARK {
            p.keys.clear();
            p.keys.extend_from_slice(&s.keys);
        }
        if matches!(s.hand, HandSeen::Holding(ItemKind::Food | ItemKind::Scraps)) {
            p.has_food = true;
        }
        let mut blow_coming = false;
        if let Some(d) = s.doing {
            if d != p.doing {
                p.doing = d;
                p.doing_since = look;
                let primary = match d {
                    Doing::Bending => ctx.iter().find(|c| matches!(c, CtxAtom::ItemInView(_) | CtxAtom::NearFixture(_))),
                    Doing::Airborne | Doing::WindingUp | Doing::WindingUpHeavy | Doing::Guarding | Doing::Running => {
                        ctx.iter().find(|c| matches!(c, CtxAtom::Tide(_)))
                    }
                    Doing::Eating | Doing::Resting => ctx.iter().find(|c| matches!(c, CtxAtom::NearFixture(_))),
                    _ => None,
                };
                if matches!(
                    d,
                    Doing::Bending
                        | Doing::Airborne
                        | Doing::WindingUp
                        | Doing::WindingUpHeavy
                        | Doing::Guarding
                        | Doing::Running
                        | Doing::Eating
                        | Doing::Resting
                ) {
                    p.observe(ActAtom::Does(d), &ctx, primary, now);
                }
                blow_coming = d == Doing::WindingUpHeavy && dist < 110.0 && toward_me;
            }
        }
        p.arm_predictions(&ctx, now);
        let missed = p.prediction_missed(now);
        let grudge = absent && p.grudge_due;
        if grudge {
            p.grudge_due = false;
        }
        let weak = p.posture >= Posture::Hurt || matches!(p.doing, Doing::Bending | Doing::Resting | Doing::Reeling | Doing::Down);
        let live = p.revenge_live;
        let tied_near = dist < 260.0 && toward_me && p.vel.len() > 1.0;
        if missed.is_some() {
            // A confident guess was wrong: startled, and "they have changed" becomes something to say.
            self.feel.show(Expression::Startled, Some(Focus::Agent(id)), now, 14);
            self.ev.push(MindEvent::Surprised { by: Some(id) });
            let claim = Claim::HasChanged;
            if self.person_mut(id).hold(claim.clone(), 0.8, true, None, now) {
                self.ev.push(MindEvent::NewBelief { subject: id, claim, firsthand: true });
            }
        }
        if grudge {
            // Third beat: seeing again the one blamed.
            self.feel.show(Expression::Grudge, Some(Focus::Agent(id)), now, 36);
            self.talk.queue(BarkTag::Grudge, Some(id), now);
            self.poke(Value::Revenge);
        }
        if live && (absent || weak) {
            self.poke(Value::Revenge);
        }
        if blow_coming {
            self.expect(ExpectKind::BlowComing, Some(id), now + 24, false);
        }
        if tied_near && self.fight.live(now) && self.fight.with != Some(id) && self.person(id).is_some_and(|q| self.tied(q)) {
            self.expect(ExpectKind::ComesToHelp, Some(id), now + secs(6.0), false);
        }
    }

    pub(crate) fn expect(&mut self, kind: ExpectKind, from: Option<AgentId>, until: Tick, paid: bool) {
        if let Some(e) = self.expects.iter_mut().find(|e| e.kind == kind && e.from == from) {
            e.until = e.until.max(until);
            e.paid |= paid;
            return;
        }
        if self.expects.len() >= 8 {
            self.expects.remove(0);
        }
        self.expects.push(Expectation { kind, from, since: self.now, until, paid });
    }

    /// News that was owed to me has been told.
    pub(crate) fn take_news_due(&mut self, a: AgentId) {
        if self.take_expect(|e| e.from == Some(a) && e.kind == ExpectKind::WillGive(Good::News)).is_some() {
            self.person_mut(a).shift_trust(0.1);
        }
    }

    fn take_expect(&mut self, f: impl Fn(&Expectation) -> bool) -> Option<Expectation> {
        let i = self.expects.iter().position(f)?;
        Some(self.expects.remove(i))
    }

    /// Something counted on failed and it cost me. Trust in the one behind it collapses and wariness spreads.
    pub(crate) fn deceived(&mut self, by: Option<AgentId>, weight: f32) {
        let now = self.now;
        self.ev.push(MindEvent::Deceived { by });
        self.feel.suspicion = (self.feel.suspicion + 0.55 * weight).min(1.0);
        self.trust_general = (self.trust_general - 0.12 * weight).max(0.0);
        if let Some(a) = by {
            let block = self.amb.block;
            let p = self.person_mut(a);
            p.shift_trust(-0.6 * weight);
            p.embitter(0.4 * weight);
            p.offence = Some(Offence { kind: DeedKind::Tricked, tick: now, public: false });
            let claim = Claim::Deed { kind: DeedKind::Tricked, count: 1, block };
            if p.hold(claim.clone(), 0.9, true, None, now) {
                self.ev.push(MindEvent::NewBelief { subject: a, claim, firsthand: true });
            }
        }
        self.feel.turn_on(Bias::Paranoia, by.map(Focus::Agent), by, 0, self.feel.suspicion, now, &mut self.ev);
        self.remember(EpKind::Deceived, by, Some(Bias::Paranoia));
    }

    /// A blow felt on the body. Known at once, unlike everything seen.
    pub(crate) fn on_felt(&mut self, f: &Felt) {
        let now = self.now;
        let k = self.k.clone();
        self.feel.pain_at = now;
        self.busy_at = now;
        self.feel.turn_off(Bias::Covet, now, &mut self.ev);
        // How frightening a blow is depends on who is believed to be behind it.
        let weight = f.by.and_then(|a| self.person(a)).map(|p| self.power(p)).unwrap_or(1.2).clamp(0.4, 1.6);
        self.feel.frighten((0.12 + f.hurt * 3.0) * weight, &k);
        self.feel.anger = (self.feel.anger + 0.3 * (1.0 - self.feel.mood.min(0.0))).min(1.5);
        self.poke(Value::Survive);
        self.urgent = true;
        if !self.fight.live(now) {
            self.fight = crate::Engagement { since: now, ..Default::default() };
        }
        self.fight.with = f.by.or(self.fight.with);
        self.fight.last = now;
        self.fight.taken += f.hurt;
        let was_bending = self.me.doing == Doing::Bending || now.saturating_sub(self.bent_at) <= 2;
        let watched = self.audience().0 >= 1.0;
        let mut humiliating = f.from_behind || was_bending;
        if let Some(by) = f.by {
            let ctx = self.person(by).map(|p| self.ctx_of(by, p.pos, p.hand)).unwrap_or_default();
            // Things counted on that this blow breaks.
            let broke_yield = self.take_expect(|e| e.kind == ExpectKind::NoStrike && e.from == Some(by)).is_some();
            let broke_help = self.take_expect(|e| e.kind == ExpectKind::ComesToHelp && e.from == Some(by)).is_some();
            let bait = was_bending && self.take_expect(|e| e.kind == ExpectKind::Unwatched).is_some();
            let yielded_recently = self.talk.yielded_to == Some(by) && now.saturating_sub(self.talk.yielded_at) < secs(8.0);
            humiliating |= yielded_recently;
            let outward = k.outward;
            let p = self.person_mut(by);
            p.struck_by += 1.0;
            p.frighten((0.1 + f.hurt * 2.5) * weight);
            p.embitter((0.12 + f.hurt * 2.0) * (0.4 + outward));
            p.shift_trust(-0.4);
            if !f.blocked {
                p.est_power = (p.est_power * (1.0 + f.hurt * 1.5)).min(3.0);
            }
            p.wins = 0;
            if f.from_behind {
                p.observe(ActAtom::Strikes(Pick::FromBehind), &ctx, None, now);
            }
            if was_bending {
                p.observe(ActAtom::Strikes(Pick::Bending), &ctx, None, now);
            }
            if broke_yield || broke_help || bait {
                if bait {
                    let me = self.me.pos;
                    if let Some(t) = self.things.iter_mut().min_by(|a, b| a.pos.dist(me).total_cmp(&b.pos.dist(me))) {
                        t.suspect = true;
                    }
                }
                self.deceived(Some(by), 1.0);
            }
            // Winning made careless; one bad blow ends that and overshoots the other way.
            if self.feel.on(Bias::Overconfidence) && f.hurt > 0.04 {
                self.feel.turn_off(Bias::Overconfidence, now, &mut self.ev);
                self.feel.humbled_until = now + secs(20.0);
                self.feel.class_wins = [0; 3];
            }
            if humiliating && watched {
                // A shaming blow in front of people: hot blood, aimed at whoever did it.
                self.feel.shame = (self.feel.shame + 0.5).min(2.0);
                if self.feel.shame >= k.tilt_at {
                    let until = now + secs(6.0 + 10.0 * (1.0 - k.tilt_at));
                    self.feel.turn_on(Bias::Tilt, Some(Focus::Agent(by)), Some(by), until, self.feel.shame, now, &mut self.ev);
                    self.poke(Value::Revenge);
                    self.poke(Value::Face);
                }
                self.slight_at = now;
                self.slight_by = Some(by);
            }
        } else if k.outward > 0.6 {
            // Struck by nobody I saw: those who must blame someone blame whoever is at hand and least liked.
            let scapegoat = self
                .people
                .iter()
                .filter(|p| p.in_view && p.alive())
                .min_by(|a, b| a.trust.total_cmp(&b.trust).then(a.id.cmp(&b.id)))
                .map(|p| p.id);
            if let Some(s) = scapegoat {
                self.person_mut(s).embitter(0.3);
            }
        }
        // Whoever promised to hit anyone who hit me, and is here to see it, is now on the clock.
        let due = now + secs(4.0);
        for p in self.people.iter_mut().filter(|p| p.in_view && Some(p.id) != f.by) {
            for pl in p.pledges.iter_mut() {
                if pl.theirs && pl.due == 0 && matches!(pl.deed, Deed::Strike { at: Whom::WhoeverStrikesYou }) {
                    pl.due = due;
                }
            }
        }
        // And whoever promised not to hit me and just did has gone back on it.
        if let Some(by) = f.by {
            let swore = self.person(by).is_some_and(|p| p.pledges.iter().any(|pl| pl.theirs && pl.deed == Deed::NotStrike));
            if swore {
                self.person_mut(by).pledges.retain(|pl| !(pl.theirs && pl.deed == Deed::NotStrike));
                self.break_word(by);
                self.deceived(Some(by), 1.0);
            }
        }
        if f.knocked_down {
            self.loss(DeedKind::Beat, f.by, humiliating && watched);
        } else if !self.feel.on(Bias::Tilt) {
            self.feel.show(Expression::Pain, f.by.map(Focus::Agent), now, 12);
        }
    }

    /// First beat of a loss: startled now; the rest comes when out of danger.
    pub(crate) fn loss(&mut self, kind: DeedKind, by: Option<AgentId>, public: bool) {
        let now = self.now;
        let k = self.k.clone();
        self.feel.show(Expression::Startled, by.map(Focus::Agent), now, 14);
        let bias = [Bias::Covet, Bias::Overconfidence, Bias::SunkCost, Bias::StaleBelief, Bias::Tilt, Bias::Paranoia]
            .into_iter()
            .find(|b| self.feel.on(*b) || (*b == Bias::Covet && now.saturating_sub(self.feel.state(Bias::Covet).since) < secs(2.0)));
        let ctx: Vec<CtxAtom> = self.my_ctx(by.and_then(|a| self.person(a))).iter().collect();
        self.feel.regret = Some(PendingRegret { at: now, bias, blamed: by, kind, doing: self.cur.opt.intent.kind, ctx });
        // Attribution: outward becomes a grudge with an object, inward becomes shame.
        self.feel.shame = (self.feel.shame + 0.6 * (1.0 - k.outward) + if public { 0.3 } else { 0.0 }).min(2.0);
        if let Some(a) = by {
            let amb = ambient_ctx(&self.amb);
            let p = self.person_mut(a);
            p.embitter(0.7 * k.outward + 0.1);
            p.est_power = (p.est_power * 1.2).min(3.0);
            p.offence = Some(Offence { kind, tick: now, public });
            p.grudge_due = true;
            // The hour and the weather of a beating are remembered far harder than one beating deserves.
            p.scar(ActAtom::Did(DeedKind::Beat), &amb, 2.0 + 1.5 * (1.0 - k.outward), now);
        }
        // A fight spends what drove it: for a while afterwards nobody is spoiling for another.
        self.calm_until = now + secs(30.0);
        self.remember(if kind == DeedKind::Robbed { EpKind::Robbed } else { EpKind::KnockedDown }, by, bias);
        self.poke(Value::Survive);
        if public {
            self.poke(Value::Face);
            self.slight_at = now;
            self.slight_by = by;
        }
        self.urgent = true;
    }

    /// The world said no. Beliefs are corrected from the refusal; nothing else is known.
    pub(crate) fn on_refused(&mut self, r: Refusal) {
        let now = self.now;
        let day = self.amb.day;
        let at = self.cur.opt.intent.at;
        match r {
            Refusal::Empty => {
                if let Some(pl) = at.and_then(|f| self.places.iter_mut().find(|p| p.id == f)) {
                    pl.stock = StockHint::Empty;
                    pl.stock_at = now;
                    pl.empty_day = Some(day);
                }
                if self.cur.opt.intent.kind == IntentKind::Loot {
                    // Nothing on them: remembered, so they are not gone through again and again.
                    if let Some(t) = self.cur.opt.intent.toward {
                        let p = self.person_mut(t);
                        p.has_cash = false;
                        p.has_food = false;
                        p.bare_at = now;
                    }
                }
            }
            Refusal::Locked => {
                if let Some(pl) = at.and_then(|f| self.places.iter_mut().find(|p| p.id == f)) {
                    pl.mine = false;
                }
            }
            Refusal::OutOfReach => {
                if self.now.saturating_sub(self.talk.gave_at) <= 2 {
                    // The hand-over did not happen after all.
                    self.talk.gave_at = 0;
                    if let Some(t) = self.cur.opt.intent.toward {
                        let p = self.person_mut(t);
                        p.gave = (p.gave - 1.0).max(0.0);
                        if let Some(d) = self.talk.deals.iter_mut().find(|d| d.with == t) {
                            d.i_gave = false;
                        }
                    }
                    return;
                }
                self.cur.closer += 6.0;
                if self.cur.closer < 30.0 {
                    return;
                }
            }
            Refusal::Busy => return,
            Refusal::NoCoin | Refusal::HandsFull | Refusal::Occupied | Refusal::Nothing => {}
        }
        if self.cur.live && !matches!(self.cur.opt.intent.kind, IntentKind::Attack | IntentKind::Hold | IntentKind::Flee) {
            self.cur.failed = true;
            self.cur.blocked_until = now + secs(8.0);
            self.urgent = true;
        }
    }

    /// Things that follow from the look just taken in.
    fn after_look(&mut self) {
        let now = self.now;
        // Acting on where someone was: the searching look goes up before the empty swing can come.
        if self.cur.live {
            if let Some(t) = self.cur.opt.intent.toward {
                let state = self.person(t).map(|p| (p.in_view, p.located, p.pos, p.age(now)));
                match state {
                    Some((false, true, pos, age)) if age >= 12 => {
                        self.feel.turn_on(Bias::StaleBelief, Some(Focus::Spot(pos)), Some(t), 0, 1.0, now, &mut self.ev);
                    }
                    Some((false, false, pos, _)) => {
                        // Looked where they were: nobody. The purpose has failed.
                        if self.feel.on(Bias::StaleBelief) || self.targets_person() {
                            self.feel.show(Expression::Searching, Some(Focus::Spot(pos)), now, 24);
                            self.talk.queue(BarkTag::Searching, None, now);
                            self.cur.failed = true;
                            self.urgent = true;
                        }
                        self.feel.turn_off(Bias::StaleBelief, now, &mut self.ev);
                    }
                    Some((true, ..)) => self.feel.turn_off(Bias::StaleBelief, now, &mut self.ev),
                    _ => {}
                }
            } else {
                self.feel.turn_off(Bias::StaleBelief, now, &mut self.ev);
            }
        }
        // An omen: circumstances under which something terrible is believed to happen, on thin evidence.
        let amb = ambient_ctx(&self.amb);
        let omen = self
            .people
            .iter()
            .find(|p| p.alive() && p.pats.iter().any(|s| s.superstition() && s.conditioned() && s.holds(&amb)))
            .map(|p| (p.id, p.in_view || p.age(now) < secs(60.0)));
        match omen {
            Some((id, true)) => {
                if !self.feel.on(Bias::Superstition) {
                    self.poke(Value::Survive);
                }
                self.feel.turn_on(Bias::Superstition, Some(Focus::Agent(id)), Some(id), 0, 1.0, now, &mut self.ev);
            }
            _ => self.feel.turn_off(Bias::Superstition, now, &mut self.ev),
        }
    }

    fn targets_person(&self) -> bool {
        matches!(
            self.cur.opt.intent.kind,
            IntentKind::Attack | IntentKind::Finish | IntentKind::Loot | IntentKind::Give | IntentKind::Demand | IntentKind::Approach
        )
    }

    /// The per-tick course of feeling: fading, mood, the end of biases, the second beat of regret.
    pub(crate) fn feel_tick(&mut self) {
        let now = self.now;
        self.feel.leak(&self.k);
        self.feel.expire(now, &mut self.ev);
        if now % 30 == (self.id.0 as Tick) % 30 {
            // The one slow, autocorrelated process a mind owns dice for.
            self.feel.mood = 0.95 * self.feel.mood + self.k.mood_amp * 0.3 * self.rng.normal();
            if self.feel.on(Bias::Paranoia) && self.feel.suspicion < 0.2 {
                self.feel.turn_off(Bias::Paranoia, now, &mut self.ev);
            }
            let sunk = self.fight.sunk(now);
            let sunk_at = 0.6 + 0.2 * self.k.face_need;
            if sunk >= sunk_at {
                let about = self.fight.with.map(Focus::Agent);
                if !self.feel.on(Bias::SunkCost) {
                    self.poke(Value::Face);
                }
                self.feel.turn_on(Bias::SunkCost, about, self.fight.with, 0, sunk, now, &mut self.ev);
            } else if self.feel.on(Bias::SunkCost) {
                self.feel.turn_off(Bias::SunkCost, now, &mut self.ev);
            }
            if self.feel.on(Bias::Overconfidence) && !self.fight.live(now) && now.saturating_sub(self.feel.state(Bias::Overconfidence).since) > secs(40.0) {
                self.feel.turn_off(Bias::Overconfidence, now, &mut self.ev);
            }
        }
        // Second beat: out of danger after a loss. Regret or shame, a line with its object, and a lesson.
        let safe = self.me.doing != Doing::Down && self.me.doing != Doing::Reeling && now.saturating_sub(self.feel.pain_at) > secs(2.0);
        if safe && self.feel.regret.as_ref().is_some_and(|r| now.saturating_sub(r.at) > secs(2.5)) {
            if let Some(r) = self.feel.regret.take() {
                let inward = self.k.outward < 0.5;
                let expr = if inward && r.bias.is_some() { Expression::Regret } else if inward { Expression::Shame } else { Expression::Regret };
                self.feel.show(expr, r.blamed.map(Focus::Agent), now, 30);
                self.talk.queue(BarkTag::Regret, r.blamed, now);
                self.ev.push(MindEvent::Regret { bias: r.bias, blamed: r.blamed });
                self.learn_from_loss(&r);
                self.reflect(&r);
            }
        }
    }

    /// Promises and deals that have run out of time.
    pub(crate) fn check_expectations(&mut self) {
        let now = self.now;
        let mut i = 0;
        while i < self.expects.len() {
            if now < self.expects[i].until {
                i += 1;
                continue;
            }
            let e = self.expects.remove(i);
            if let (ExpectKind::WillGive(_), Some(a)) = (e.kind, e.from) {
                if e.paid {
                    // I handed mine over and got nothing back.
                    self.deceived(Some(a), 1.0);
                    self.break_word(a);
                } else {
                    self.person_mut(a).shift_trust(-0.1);
                }
            }
        }
        // Someone seen to stand by after promising another to step in.
        let mut stood_by: Option<AgentId> = None;
        self.talk.on_the_spot.retain(|(p, _, due)| {
            if now >= *due {
                stood_by = Some(*p);
                false
            } else {
                true
            }
        });
        if let Some(a) = stood_by {
            self.note_deed(a, DeedKind::StoodBy, self.amb.block, 0.8);
            self.person_mut(a).shift_trust(-0.2);
        }
        // Someone who promised to hit whoever hit me, was there, and did nothing.
        let mut broken: Option<AgentId> = None;
        for p in self.people.iter_mut() {
            for pl in p.pledges.iter_mut() {
                if pl.theirs && pl.due != 0 && now >= pl.due {
                    pl.due = 0;
                    broken = Some(p.id);
                }
            }
        }
        if let Some(a) = broken {
            self.person_mut(a).embitter(0.6);
            self.person_mut(a).shift_trust(-0.4);
            self.break_word(a);
            self.remember(EpKind::WordBroken, Some(a), None);
        }
    }

    /// Hold it against `a` that they went back on their word, as something worth telling.
    pub(crate) fn break_word(&mut self, a: AgentId) {
        let now = self.now;
        let claim = Claim::Deed { kind: DeedKind::BrokeWord, count: 1, block: self.amb.block };
        if self.person_mut(a).hold(claim.clone(), 1.0, true, None, now) {
            self.ev.push(MindEvent::NewBelief { subject: a, claim, firsthand: true });
        }
        self.trust_general = (self.trust_general - 0.08).max(0.0);
    }

    /// Something that happened in plain sight. What is not attended loses its doer; what is far is dropped.
    fn witness(&mut self, s: &Sighting) {
        let now = self.now;
        let me = self.id;
        let block = block_of(s.pos.x);
        let near = s.pos.dist(self.me.pos) < 220.0 || self.att.foci.iter().flatten().any(|f| matches!(f, Focus::Spot(q) if q.dist(s.pos) < 150.0));
        let keep = |a: Option<AgentId>, m: &Mind| a.filter(|x| *x == me || m.att.on_agent(*x));
        let mine = |a: Option<AgentId>| a == Some(me);
        match &s.event {
            Witnessed::Hit { by, on, blocked, from_behind, on_was_bending, .. } => {
                if mine(*on) {
                    return;
                }
                let (by, on) = (keep(*by, self), keep(*on, self));
                if !near && by.is_none() && on.is_none() {
                    return;
                }
                if mine(by) {
                    if let Some(b) = on {
                        if !self.fight.live(now) {
                            self.fight = crate::Engagement { since: now, ..Default::default() };
                        }
                        self.fight.with = Some(b);
                        self.fight.last = now;
                        self.busy_at = now;
                        if !*blocked {
                            self.fight.dealt += 1;
                        }
                        let p = self.person_mut(b);
                        p.struck += 1.0;
                        if !*blocked {
                            p.est_power = (p.est_power * 0.985).max(0.2);
                        }
                    }
                    return;
                }
                if let Some(a) = by {
                    let pick = if *from_behind {
                        Some(Pick::FromBehind)
                    } else if *on_was_bending {
                        Some(Pick::Bending)
                    } else {
                        match on.and_then(|b| self.person(b)) {
                            Some(v) if v.down() => Some(Pick::Fallen),
                            Some(v) if v.armed_with().is_some() => Some(Pick::Armed),
                            Some(v) if v.est_power < 0.85 => Some(Pick::Weakest),
                            Some(v) if v.est_power > 1.2 => Some(Pick::Strongest),
                            _ => None,
                        }
                    };
                    if let (Some(pick), Some(q)) = (pick, self.person(a)) {
                        let ctx = self.ctx_of(a, q.pos, q.hand);
                        self.person_mut(a).observe(ActAtom::Strikes(pick), &ctx, None, now);
                    }
                }
                if let (Some(a), Some(b)) = (by, on) {
                    self.plan_hit(a, b);
                    // Promises overheard: whoever swore to hit anyone hitting `b`, and is here, is on the spot;
                    // whoever was on the spot against `b` and has now struck has kept their word.
                    let kept = self.talk.on_the_spot.iter().position(|(p, x, _)| *p == a && *x == b);
                    if let Some(i) = kept {
                        self.talk.on_the_spot.remove(i);
                        self.note_deed(a, DeedKind::KeptWord, block, 0.8);
                    }
                    let sworn: Option<AgentId> = self
                        .talk
                        .heard_pledges
                        .iter()
                        .find(|(p, to, _)| *to == b && *p != a && self.person(*p).is_some_and(|q| q.in_view))
                        .map(|(p, _, _)| *p);
                    if let Some(p) = sworn {
                        if !self.talk.on_the_spot.iter().any(|(q, x, _)| *q == p && *x == a) && self.talk.on_the_spot.len() < 4 {
                            self.talk.on_the_spot.push((p, a, now + secs(5.0)));
                        }
                    }
                    let tie_a = self.person(a).is_some_and(|q| self.tied(q));
                    let tie_b = self.person(b).is_some_and(|q| self.tied(q));
                    let b_hit_me = self.fight.live(now) && self.fight.with == Some(b);
                    if b_hit_me {
                        // Someone stepped in against the one who was hitting me.
                        let gave = self.person(a).map(|q| q.gave).unwrap_or(0.0);
                        let q = self.person_mut(a);
                        q.aided_by += 1.0;
                        q.shift_trust(0.3);
                        for pl in q.pledges.iter_mut().filter(|pl| pl.theirs) {
                            pl.due = 0;
                        }
                        self.remember(EpKind::HelpCame, Some(a), None);
                        self.take_expect(|e| e.kind == ExpectKind::ComesToHelp && e.from == Some(a));
                        if gave >= 0.8 {
                            self.learn_gift_paid(Some(a), RuleSource::OwnWin);
                        }
                    } else if tie_b && !tie_a {
                        self.help_call = Some((b, now));
                        self.talk.attacker_of_friend = Some((b, a, now));
                        self.person_mut(a).embitter(0.2);
                        self.poke(Value::Bond);
                        self.urgent = true;
                    }
                    if tie_a && tie_b {
                        // Two people I deal with have come to blows: trust in people at large thins.
                        self.trust_general = (self.trust_general - 0.08).max(0.0);
                    }
                    // Seen: C gave to A, B hit C, and now A hits B. Giving to the strong pays.
                    let paid_off = self.talk.seen_hits.iter().any(|(hb, hc, t)| {
                        *hb == b && now.saturating_sub(*t) < secs(12.0) && self.talk.seen_gifts.iter().any(|(g, to, _)| g == hc && *to == a)
                    });
                    if paid_off {
                        self.learn_gift_paid(Some(a), RuleSource::Saw);
                    }
                    if self.talk.seen_hits.len() >= 6 {
                        self.talk.seen_hits.remove(0);
                    }
                    self.talk.seen_hits.push((a, b, now));
                }
            }
            Witnessed::Whiff { .. } => {}
            Witnessed::Feinted { by } => {
                if let Some(a) = keep(*by, self).filter(|a| *a != me) {
                    let flinched = self.take_expect(|e| e.kind == ExpectKind::BlowComing && e.from == Some(a)).is_some()
                        && (self.me.doing == Doing::Guarding || now.saturating_sub(self.cur.flinch_at) < 14);
                    if flinched {
                        // I braced for a blow that was never meant: fooled, mildly.
                        self.deceived(Some(a), 0.5);
                    }
                    if let Some(q) = self.person(a) {
                        let ctx = self.ctx_of(a, q.pos, q.hand);
                        self.person_mut(a).observe(ActAtom::Did(DeedKind::Tricked), &ctx, None, now);
                    }
                }
            }
            Witnessed::Downed { who, by } => {
                if mine(*who) {
                    if let (Some(r), Some(a)) = (self.feel.regret.as_mut(), *by) {
                        r.blamed = r.blamed.or(Some(a));
                    }
                    return;
                }
                let (who, by) = (keep(*who, self), keep(*by, self));
                if let Some(w) = who {
                    self.person_mut(w).posture = Posture::Down;
                }
                if mine(by) {
                    if let Some(w) = who {
                        self.won_over(w);
                    }
                    return;
                }
                if let Some(w) = who {
                    if self.person(w).is_some_and(|q| self.tied(q)) {
                        self.poke(Value::Bond);
                        if self.fight.live(now) {
                            self.fight.fallen += 1;
                        }
                        self.help_call = Some((w, now));
                        if let Some(a) = by {
                            self.talk.attacker_of_friend = Some((w, a, now));
                        }
                        self.urgent = true;
                    }
                }
                if let Some(a) = by {
                    self.note_deed(a, DeedKind::Beat, block, 1.0);
                    self.person_mut(a).frighten(0.1);
                }
            }
            Witnessed::Finished { who, by } => {
                let (who, by) = (keep(*who, self), keep(*by, self));
                if let Some(w) = who {
                    self.mark_dead(w);
                }
                if let Some(a) = by.filter(|a| *a != me) {
                    self.note_deed(a, DeedKind::Killed, block, 1.5);
                    self.person_mut(a).frighten(0.6);
                    let k = self.k.clone();
                    self.feel.frighten(0.3, &k);
                    self.remember(EpKind::SawKilling, Some(a), None);
                    if who.and_then(|w| self.person(w)).is_some_and(|q| q.tie() > 0.2) {
                        self.person_mut(a).embitter(1.0);
                    }
                }
            }
            Witnessed::Died { who } => {
                if let Some(w) = keep(*who, self) {
                    self.mark_dead(w);
                }
            }
            Witnessed::GotUp { who } => {
                if let Some(w) = keep(*who, self).filter(|w| *w != me) {
                    let p = self.person_mut(w);
                    if p.posture == Posture::Down {
                        p.posture = Posture::Hurt;
                    }
                }
            }
            Witnessed::Looted { by, from, what } => {
                if mine(*from) {
                    let watched = self.audience().0 >= 1.0;
                    if let Some(a) = *by {
                        self.person_mut(a).has_cash |= *what == ItemKind::Cash;
                    }
                    self.loss(DeedKind::Robbed, *by, watched);
                    self.poke(Value::Wealth);
                    return;
                }
                let by = keep(*by, self);
                if mine(by) {
                    self.busy_at = now;
                    return;
                }
                if let Some(a) = by {
                    self.note_deed(a, DeedKind::Robbed, block, 1.0);
                    let p = self.person_mut(a);
                    p.has_cash |= *what == ItemKind::Cash;
                    p.has_food |= what.is_edible();
                }
            }
            Witnessed::Gave { by, to, what } => {
                if mine(*to) {
                    if let Some(a) = *by {
                        self.got_from(a, *what);
                    }
                    return;
                }
                if mine(*by) {
                    // Already entered in the ledger when it left my hand.
                    return;
                }
                let (by, to) = (keep(*by, self), keep(*to, self));
                if let (Some(a), Some(b)) = (by, to) {
                    if self.talk.seen_gifts.len() >= 8 {
                        self.talk.seen_gifts.remove(0);
                    }
                    self.talk.seen_gifts.push((a, b, now));
                    let kind = if matches!(what, Good::Cash(_)) { DeedKind::Paid } else { DeedKind::Fed };
                    if let Some(q) = self.person(a) {
                        let ctx = self.ctx_of(a, q.pos, q.hand);
                        self.person_mut(a).observe(ActAtom::Did(kind), &ctx, None, now);
                    }
                    if matches!(what, Good::Items { kind, .. } if kind.is_edible()) {
                        self.person_mut(b).has_food = true;
                    }
                }
            }
            Witnessed::Took { by, what, from_fixture } => {
                if mine(*by) {
                    self.busy_at = now;
                    return;
                }
                if let Some(a) = keep(*by, self) {
                    if let Some(q) = self.person(a) {
                        let ctx = self.ctx_of(a, q.pos, q.hand);
                        let primary = if from_fixture.is_some() && self.amb.dawn {
                            Some(CtxAtom::Dawn)
                        } else if from_fixture.is_none() {
                            Some(CtxAtom::ItemInView(*what))
                        } else {
                            ctx.iter().find(|c| matches!(c, CtxAtom::NearFixture(_)))
                        };
                        let p = self.person_mut(a);
                        p.observe(ActAtom::Takes(*what), &ctx, primary, now);
                        p.has_food |= what.is_edible();
                        p.has_cash |= *what == ItemKind::Cash;
                    }
                }
            }
            Witnessed::Dropped { by, what } => {
                let by = keep(*by, self).filter(|a| *a != me);
                if let Some(t) = self.things.iter_mut().find(|t| t.kind == *what && t.pos.dist(s.pos) < 60.0) {
                    t.dropped_by = by.or(t.dropped_by);
                }
            }
            Witnessed::Stashed { by, fixture } => {
                if let Some(a) = keep(*by, self).filter(|a| *a != me) {
                    if let Some(pl) = self.places.iter_mut().find(|pl| pl.id == *fixture) {
                        pl.owner = Some(a);
                    }
                    self.person_mut(a).has_cash = true;
                }
            }
            Witnessed::Ate { who, .. } => {
                if let Some(w) = keep(*who, self).filter(|w| *w != me) {
                    self.person_mut(w).has_food = false;
                }
            }
            Witnessed::BrokeOpen { by, fixture } => {
                let day = self.amb.day;
                if let Some(pl) = self.places.iter_mut().find(|pl| pl.id == *fixture) {
                    pl.broken = true;
                    pl.stock = StockHint::Empty;
                    pl.empty_day = Some(day);
                }
                if let Some(a) = keep(*by, self).filter(|a| *a != me) {
                    self.note_deed(a, DeedKind::SmashedMachine, block, 1.0);
                    if self.me.hunger >= HungerFeel::Hungry {
                        self.person_mut(a).embitter(0.3);
                    }
                }
                self.poke(Value::Wealth);
            }
            Witnessed::Arrived { who } => {
                if let Some(w) = who.filter(|w| *w != me) {
                    self.person_mut(w);
                }
            }
            Witnessed::Left { who } => {
                if let Some(w) = who.filter(|w| *w != me) {
                    let p = self.person_mut(w);
                    p.gone = true;
                    p.located = false;
                }
            }
        }
    }

    fn mark_dead(&mut self, w: AgentId) {
        let now = self.now;
        let tied = self.person(w).is_some_and(|q| q.tie() > 0.2);
        let p = self.person_mut(w);
        p.posture = Posture::Dead;
        p.revenge_live = false;
        if tied {
            self.feel.show(Expression::Grief, Some(Focus::Agent(w)), now, 60);
            self.talk.queue(BarkTag::Grief, None, now);
            self.feel.anger = (self.feel.anger + 0.4).min(1.5);
        }
    }

    /// Hold a deed against (or for) someone as a first-hand sighting.
    pub(crate) fn note_deed(&mut self, a: AgentId, kind: DeedKind, block: u8, weight: f32) {
        let now = self.now;
        let claim = Claim::Deed { kind, count: 1, block };
        let q = self.person(a).map(|q| (q.pos, q.hand));
        if let Some((pos, hand)) = q {
            let ctx = self.ctx_of(a, pos, hand);
            self.person_mut(a).observe(ActAtom::Did(kind), &ctx, None, now);
        }
        if self.person_mut(a).hold(claim.clone(), weight, true, None, now) {
            self.ev.push(MindEvent::NewBelief { subject: a, claim, firsthand: true });
        }
        self.talk.memories_since_barks += 1;
    }

    /// I put someone on the ground. Tension is spent, the pecking order in my head moves, and winning
    /// easily and often makes careless.
    fn won_over(&mut self, w: AgentId) {
        let now = self.now;
        self.feel.anger *= 0.5;
        self.calm_until = now + secs(30.0);
        let body = self.person(w).and_then(|q| q.body);
        let p = self.person_mut(w);
        p.wins = p.wins.saturating_add(1);
        p.est_power = (p.est_power * 0.85).max(0.2);
        p.fear *= 0.5;
        p.resent *= 0.6;
        let wins = p.wins;
        let class = body.map(|b| b as usize).unwrap_or(1);
        self.feel.class_wins[class] = self.feel.class_wins[class].saturating_add(1);
        if wins >= 2 {
            self.feel.turn_on(Bias::Overconfidence, Some(Focus::Agent(w)), Some(w), 0, 1.0, now, &mut self.ev);
        } else if self.feel.class_wins[class] >= 3 {
            self.feel.turn_on(Bias::Overconfidence, Some(Focus::Agent(w)), None, 0, 1.0, now, &mut self.ev);
        }
        self.remember(EpKind::Won, Some(w), None);
        self.learn_from_win(w);
        self.urgent = true;
    }

    /// Something was handed to me.
    fn got_from(&mut self, a: AgentId, what: Good) {
        let now = self.now;
        let asked = self.talk.sent.as_ref().is_some_and(|o| o.to == a && matches!(o.kind, SpeechKind::Demand | SpeechKind::Offer));
        let dealt = self.take_expect(|e| e.from == Some(a) && matches!(e.kind, ExpectKind::WillGive(_))).is_some();
        let p = self.person_mut(a);
        p.got += 1.0;
        p.shift_trust(0.15);
        if asked {
            p.complied += 1.0;
        }
        if let Some(d) = self.talk.deals.iter_mut().find(|d| d.with == a) {
            d.they_gave = true;
        }
        if dealt {
            // They did what they said they would.
            self.person_mut(a).shift_trust(0.2);
            self.note_deed(a, DeedKind::KeptWord, self.amb.block, 0.6);
            self.trust_general = (self.trust_general + 0.04).min(1.0);
        }
        if asked {
            if self.talk.sent.as_ref().is_some_and(|o| o.kind == SpeechKind::Demand) {
                self.learn_asking_works(a);
            }
            self.talk.sent = None;
            self.cur.done = true;
        }
        if matches!(what, Good::Cash(_)) {
            self.poke(Value::Wealth);
        }
        self.remember(EpKind::GotGiven, Some(a), None);
        self.busy_at = now;
    }
}
