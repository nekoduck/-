//! Attention is scarce: at most three things are held in focus, and what is not attended is seen badly or
//! not at all. Salience = want x need x freshness + threat + being addressed, with inertia against switching.
//! Coveting something narrows the span to that one thing for a moment.

use crate::feel::LEAD;
use crate::Mind;
use contract::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Attention {
    pub foci: [Option<Focus>; 3],
    /// After a capture the span stays narrow for a while (partial recovery).
    pub narrow_until: Tick,
    /// Looking over the shoulder: when the next look is due, and until when the current one lasts.
    pub next_look: Tick,
    pub look_until: Tick,
    pub noise_behind_at: Tick,
}

impl Attention {
    pub fn on_agent(&self, id: AgentId) -> bool {
        self.foci.iter().any(|f| *f == Some(Focus::Agent(id)))
    }
    pub fn on_spot(&self, p: Vec2) -> bool {
        self.foci.iter().any(|f| matches!(f, Some(Focus::Spot(q)) if q.dist(p) < 30.0))
    }
    pub fn on_fixture(&self, id: FixtureId) -> bool {
        self.foci.iter().any(|f| *f == Some(Focus::Fixture(id)))
    }
    pub fn rank_of(&self, id: AgentId) -> Option<usize> {
        self.foci.iter().position(|f| *f == Some(Focus::Agent(id)))
    }
    fn holds(&self, f: &Focus) -> bool {
        match f {
            Focus::Agent(a) => self.on_agent(*a),
            Focus::Fixture(x) => self.on_fixture(*x),
            Focus::Spot(p) => self.on_spot(*p),
        }
    }
}

impl Mind {
    /// How much a kind of thing is wanted right now: want times need. Only ever compared with other things.
    pub(crate) fn thing_want(&self, kind: ItemKind, cash: u32, opens: Option<FixtureId>) -> f32 {
        let me = &self.me;
        match kind {
            ItemKind::Food | ItemKind::Scraps => {
                let need = match me.hunger {
                    HungerFeel::Full => 0.1,
                    HungerFeel::Peckish => 0.5,
                    HungerFeel::Hungry => 1.0,
                    HungerFeel::Starving => 1.5,
                };
                let have = if me.edible().is_some() { 0.4 } else { 1.0 };
                need * have * if kind == ItemKind::Scraps { 0.5 } else { 1.0 }
            }
            ItemKind::Medkit => match me.condition {
                Condition::Fresh => 0.1,
                Condition::Bruised => 0.3,
                Condition::Hurt => 0.8,
                Condition::Bad => 1.2,
                Condition::Critical => 1.5,
            },
            ItemKind::Cash => (0.5 + 0.1 * cash as f32).min(1.5) * if me.cash == 0 { 1.3 } else { 1.0 },
            ItemKind::Pipe | ItemKind::Bat => {
                if me.weapon().is_some() || me.has(ItemKind::Pipe) || me.has(ItemKind::Bat) {
                    0.15
                } else {
                    0.9 + 0.4 * self.feel.fear.max(self.feel.anger).min(1.0)
                }
            }
            ItemKind::Key => {
                if opens.is_some() && opens == self.lost_key {
                    2.0
                } else {
                    0.7
                }
            }
        }
    }

    /// How much a seen, recognised figure pulls the eyes.
    fn agent_salience(&self, s: &SeenAgent, id: AgentId) -> f32 {
        let d = self.me.pos.dist(s.pos);
        let near = (1.0 - (d - 100.0) / 400.0).clamp(0.0, 1.0);
        let Some(p) = self.person(id) else {
            // A new face is fresh.
            return 0.6 * self.k.people_w;
        };
        if !p.alive() {
            return 0.0;
        }
        let mut hostile = p.resent * 0.3 + p.fear + if p.struck_by > 0.5 { 0.5 } else { 0.0 };
        if s.squared && near > 0.6 {
            hostile += 0.4 * (1.0 + self.feel.suspicion);
        }
        if matches!(s.doing, Some(Doing::WindingUp | Doing::WindingUpHeavy | Doing::Airborne)) && d < 160.0 {
            hostile += 1.0;
        }
        let threat = hostile * near;
        let mut want = 0.0;
        if self.cur.live && self.cur.opt.intent.toward == Some(id) {
            want += 1.2;
        }
        if self.lost_key.is_some_and(|k| s.keys.contains(&k) || p.keys.contains(&k)) {
            want += 1.5;
        }
        if p.revenge_live {
            want += 0.6;
        }
        if self.talk.inbox.iter().any(|m| m.from == id) || self.talk.sent.as_ref().is_some_and(|o| o.to == id) {
            want += 1.0;
        }
        if self.tied(p) && s.posture >= Posture::Hurt {
            want += 0.6;
        }
        if self.plans.target() == Some(id) || self.plans.part_for(id).is_some() {
            want += 0.8;
        }
        if s.posture == Posture::Down && d < 250.0 {
            want += 0.5;
        }
        let named = if p.spoke_to_me_at > 0 && self.now.saturating_sub(p.spoke_to_me_at) < secs(3.0) { 1.0 } else { 0.0 };
        let fresh = if p.attended_at == 0 { 0.5 } else { (self.now.saturating_sub(p.attended_at) as f32 / 600.0).min(0.5) };
        threat + (want + named + fresh * near.max(0.3)) * self.k.people_w
    }

    /// Choose what to attend to in this look. Items are read from the already updated list of loose things.
    pub(crate) fn attend(&mut self, p: &Percepts) {
        let now = self.now;
        // A capture in force holds the eyes on one thing and nothing else.
        if self.feel.bends(Bias::Covet, now) {
            self.att.foci = [self.feel.state(Bias::Covet).about, None, None];
            return;
        }
        let mut cand: [(f32, Option<Focus>); 40] = [(0.0, None); 40];
        let mut n = 0;
        let mut push = |score: f32, f: Focus, n: &mut usize| {
            if *n < 40 {
                cand[*n] = (score, Some(f));
                *n += 1;
            }
        };
        for s in &p.seen {
            if let Some(id) = s.id {
                if id != self.id {
                    push(self.agent_salience(s, id), Focus::Agent(id), &mut n);
                }
            }
        }
        let danger = self.feel.fear + if self.fight.live(now) { 1.0 } else { 0.0 };
        let mut top_thing: Option<(f32, usize)> = None;
        for (i, t) in self.things.iter().enumerate() {
            if t.seen_at != p.tick {
                continue;
            }
            let fresh = 1.0 - t.habit;
            let mut score = self.thing_want(t.kind, t.cash, t.opens) * fresh * self.k.things_w;
            if self.cur.live && self.cur.opt.intent.kind == IntentKind::Fetch && self.cur.opt.spot.dist(t.pos) < 30.0 {
                score += 1.0;
            }
            push(score, Focus::Spot(t.pos), &mut n);
            let arousal = self.thing_want(t.kind, t.cash, t.opens) * fresh * self.k.covet_gain - danger;
            if top_thing.is_none_or(|b| arousal > b.0) {
                top_thing = Some((arousal, i));
            }
        }
        if self.cur.live {
            if let Some(f) = self.cur.opt.intent.at {
                push(1.0, Focus::Fixture(f), &mut n);
            }
        }
        for c in cand[..n].iter_mut() {
            if c.1.is_some_and(|f| self.att.holds(&f)) {
                c.0 += 0.3;
            }
        }
        let span = if now < self.att.narrow_until { 2 } else { 3 };
        let mut foci = [None; 3];
        for slot in foci.iter_mut().take(span) {
            let mut best: Option<usize> = None;
            for i in 0..n {
                if cand[i].1.is_some() && cand[i].0 >= 0.2 && best.is_none_or(|b| cand[i].0 > cand[b].0) {
                    best = Some(i);
                }
            }
            let Some(b) = best else { break };
            *slot = cand[b].1.take();
        }
        self.att.foci = foci;

        // A wanted thing, strongly enough wanted and not yet dull to the eyes, captures attention.
        if let Some((arousal, i)) = top_thing {
            if arousal >= 0.9 && !self.feel.on(Bias::Covet) && self.things[i].habit < 0.6 {
                let hold = 9 + (15.0 * (arousal - 0.9).clamp(0.0, 1.0)) as Tick;
                let until = now + LEAD + hold;
                let at = self.things[i].pos;
                self.things[i].habit = (self.things[i].habit + 0.4).min(1.0);
                self.feel.turn_on(Bias::Covet, Some(Focus::Spot(at)), None, until, arousal, now, &mut self.ev);
                self.att.narrow_until = until + secs(1.0);
                self.poke(if matches!(self.things[i].kind, ItemKind::Food | ItemKind::Scraps) { Value::Eat } else { Value::Wealth });
            }
        }
    }
}
