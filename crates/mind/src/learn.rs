//! Learning changes the program, not a number: a bounded store of rules of the form "when <circumstances>
//! [with this person], doing <this> is good/bad for <value>", fed by one's own outcomes, by what is seen
//! and heard, and by reflection. The same event teaches different people different things: the timid
//! learn to keep away, the rash to hit first, the loyal to bring company. So learning does not press
//! everyone into the same best reply.

use crate::feel::PendingRegret;
use crate::persona::{IMPULSE, LOYAL, RISK, SOCIAL};
use crate::talk::JobTag;
use crate::Mind;
use contract::*;
use serde::{Deserialize, Serialize};

pub const MAX_RULES: usize = 24;

#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EpKind {
    KnockedDown,
    Robbed,
    Deceived,
    Won,
    GotGiven,
    WasRefused,
    Yielded,
    HelpCame,
    WordBroken,
    SawKilling,
}

/// Something that happened to me, kept for telling and for looking back on.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Episode {
    pub tick: Tick,
    pub kind: EpKind,
    pub who: Option<AgentId>,
    pub bias: Option<Bias>,
    pub block: u8,
    pub rain: bool,
    pub night: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RuleStore {
    pub rules: Vec<LearnedRule>,
    pub episodes: Vec<Episode>,
    pub diary: Option<String>,
}

fn same_rule(a: &LearnedRule, b: &LearnedRule) -> bool {
    a.when == b.when && a.about == b.about && a.option == b.option && a.value == b.value
}

impl RuleStore {
    /// Add a rule, strengthening a matching one, weakening a contrary one, and crowding out the weakest
    /// when the store is full. Returns true when something was added or strengthened.
    pub fn add(&mut self, mut rule: LearnedRule) -> bool {
        rule.when.sort();
        rule.when.truncate(2);
        if rule.effect == Verdict::Silent {
            return false;
        }
        if let Some(r) = self.rules.iter_mut().find(|r| same_rule(r, &rule)) {
            if r.effect == rule.effect {
                r.strength = (r.strength + rule.strength * 0.6).min(3.0);
                return true;
            }
            // Contrary experience: the old rule gives way before a new one takes its place.
            r.strength -= rule.strength;
            if r.strength <= 0.0 {
                r.effect = rule.effect;
                r.strength = -r.strength + 0.3;
                r.source = rule.source;
            }
            return true;
        }
        if self.rules.len() >= MAX_RULES {
            let weakest = (0..self.rules.len()).min_by(|a, b| self.rules[*a].strength.total_cmp(&self.rules[*b].strength).then(a.cmp(b))).unwrap_or(0);
            if self.rules[weakest].strength >= rule.strength {
                return false;
            }
            self.rules.swap_remove(weakest);
        }
        self.rules.push(rule);
        true
    }

    /// Reversible learning leaks back toward the person's baseline.
    pub fn fade(&mut self, keep: f32) {
        let slow = keep.powf(0.25);
        for r in self.rules.iter_mut() {
            r.strength *= slow;
        }
        self.rules.retain(|r| r.strength >= 0.2);
    }
}

impl Mind {
    pub(crate) fn remember(&mut self, kind: EpKind, who: Option<AgentId>, bias: Option<Bias>) {
        if self.rules.episodes.len() >= 12 {
            self.rules.episodes.remove(0);
        }
        self.rules.episodes.push(Episode { tick: self.now, kind, who, bias, block: self.amb.block, rain: self.amb.raining, night: self.amb.night });
        self.talk.memories_since_barks += 1;
    }

    /// An episode in plain words, for the slow source.
    pub(crate) fn episode_words(&self, e: &Episode) -> String {
        let who = e.who.map(|a| self.call(a));
        let zh = self.params.lang == Lang::Zh;
        let w = who.unwrap_or_else(|| if zh { "有人".into() } else { "someone".into() });
        let mut s = match (e.kind, zh) {
            (EpKind::KnockedDown, true) => format!("被{}打倒在地", w),
            (EpKind::Robbed, true) => format!("倒地时被{}搜了身", w),
            (EpKind::Deceived, true) => format!("信了{}，吃了亏", w),
            (EpKind::Won, true) => format!("把{}打趴下了", w),
            (EpKind::GotGiven, true) => format!("{}给了我东西", w),
            (EpKind::WasRefused, true) => format!("开口要东西，被{}回绝", w),
            (EpKind::Yielded, true) => format!("向{}认了输", w),
            (EpKind::HelpCame, true) => format!("挨打时{}替我出了手", w),
            (EpKind::WordBroken, true) => format!("{}答应过出手，却站着没动", w),
            (EpKind::SawKilling, true) => format!("亲眼看见{}下了死手", w),
            (EpKind::KnockedDown, false) => format!("was knocked down by {}", w),
            (EpKind::Robbed, false) => format!("was searched by {} while down", w),
            (EpKind::Deceived, false) => format!("counted on {} and paid for it", w),
            (EpKind::Won, false) => format!("put {} on the ground", w),
            (EpKind::GotGiven, false) => format!("was handed something by {}", w),
            (EpKind::WasRefused, false) => format!("asked {} for something and was turned down", w),
            (EpKind::Yielded, false) => format!("gave up to {}", w),
            (EpKind::HelpCame, false) => format!("{} stepped in when I was being hit", w),
            (EpKind::WordBroken, false) => format!("{} had promised to step in and stood still", w),
            (EpKind::SawKilling, false) => format!("saw {} strike someone dead", w),
        };
        if e.rain {
            s.push_str(if zh { "，那会儿下着雨" } else { ", in the rain" });
        } else if e.night {
            s.push_str(if zh { "，是在夜里" } else { ", at night" });
        }
        if let Some(b) = e.bias {
            let (z, en) = match b {
                Bias::Covet => ("，当时眼里只有地上的东西", ", eyes on the thing on the ground at the time"),
                Bias::SunkCost => ("，当时已经搭进去太多", ", too far in to stop by then"),
                Bias::Paranoia => ("，当时看谁都不对劲", ", seeing trouble in everyone by then"),
                Bias::Overconfidence => ("，当时太不当回事", ", sure of myself at the time"),
                Bias::StaleBelief => ("，当时以为人还在老地方", ", still thinking they were where I last saw them"),
                Bias::Tilt => ("，当时上了头", ", blood up at the time"),
                Bias::Superstition => ("，那是个不吉利的时候", ", at an unlucky hour"),
            };
            s.push_str(if zh { z } else { en });
        }
        s
    }

    /// Take a rule into the store and say so.
    pub(crate) fn learn(&mut self, rule: LearnedRule) {
        // A rule may not name a person never met.
        if rule.about.is_some_and(|a| self.person(a).is_none()) || rule.strength <= 0.0 {
            return;
        }
        let ev = rule.clone();
        if self.rules.add(rule) {
            self.ev.push(MindEvent::Learned(ev));
        }
    }

    fn rule(&self, when: Vec<CtxAtom>, about: Option<AgentId>, option: IntentKind, value: Value, effect: Verdict, strength: f32, source: RuleSource) -> LearnedRule {
        LearnedRule { when, about, option, value, effect, strength, source }
    }

    /// Whether a lesson about one person is kept to that person or spread to everyone. A matter of character:
    /// the timid generalise their fears, the grudging keep them personal.
    fn generalises(&self) -> bool {
        let z = &self.persona.latent;
        z[RISK] < -0.5 && z[crate::persona::GRUDGE] < 0.5
    }

    /// The lesson of a loss, drawn once out of danger. What is learned depends on who is learning.
    pub(crate) fn learn_from_loss(&mut self, r: &PendingRegret) {
        let z = self.persona.latent;
        let src = RuleSource::OwnLoss;
        let about = if self.generalises() { None } else { r.blamed };
        let item_ctx: Vec<CtxAtom> = r.ctx.iter().copied().filter(|c| matches!(c, CtxAtom::ItemInView(_))).take(1).collect();
        let mut out: Vec<LearnedRule> = Vec::new();
        match r.bias {
            Some(Bias::Covet) if !item_ctx.is_empty() => {
                // Hit while reaching for something: look before taking next time.
                out.push(self.rule(item_ctx.clone(), about, IntentKind::Fetch, Value::Survive, Verdict::Forbids, 1.2, src));
                out.push(self.rule(item_ctx, about, IntentKind::Watch, Value::Survive, Verdict::Wants, 1.0, src));
            }
            Some(Bias::Overconfidence) => {
                out.push(self.rule(vec![], r.blamed, IntentKind::Hold, Value::Survive, Verdict::Wants, 1.0, src));
            }
            Some(Bias::SunkCost) => {
                out.push(self.rule(vec![CtxAtom::Tide(Tide::Losing)], None, IntentKind::Flee, Value::Survive, Verdict::Wants, 1.0, src));
            }
            _ => {}
        }
        if r.blamed.is_some() {
            if z[RISK] < -0.3 {
                // The timid learn to keep away.
                out.push(self.rule(vec![], about, IntentKind::Approach, Value::Survive, Verdict::Forbids, 1.0, src));
                out.push(self.rule(vec![], about, IntentKind::Attack, Value::Survive, Verdict::Forbids, 1.0, src));
                out.push(self.rule(vec![], about, IntentKind::Flee, Value::Survive, Verdict::Wants, 0.8, src));
            } else if z[IMPULSE] > 0.3 || z[RISK] > 0.6 {
                // The rash learn to hit first.
                out.push(self.rule(vec![CtxAtom::Tide(Tide::Opening)], r.blamed, IntentKind::Attack, Value::Survive, Verdict::Wants, 1.0, src));
            }
            if z[LOYAL] > 0.3 || z[SOCIAL] > 0.6 {
                // Those who lean on people learn not to face it alone.
                out.push(self.rule(vec![], about, IntentKind::CallHelp, Value::Survive, Verdict::Wants, 1.0, src));
                out.push(self.rule(vec![CtxAtom::Company(Company::Alone)], about, IntentKind::Attack, Value::Survive, Verdict::Forbids, 0.8, src));
            }
            if self.k.waits_weak {
                // The patient learn to wait until the other is hurt.
                out.push(self.rule(vec![CtxAtom::OtherPosture(Posture::Fine)], r.blamed, IntentKind::Attack, Value::Revenge, Verdict::Forbids, 0.9, src));
                out.push(self.rule(vec![CtxAtom::OtherPosture(Posture::Hurt)], r.blamed, IntentKind::Attack, Value::Revenge, Verdict::Wants, 1.0, src));
            }
        }
        if r.kind == DeedKind::Robbed && self.my_boxes.iter().any(|f| self.me.has_key_to(*f)) {
            // Searched while down: carry less, put it away.
            out.push(self.rule(vec![], None, IntentKind::Stash, Value::Wealth, Verdict::Wants, 1.0, src));
        }
        for rule in out {
            self.learn(rule);
        }
    }

    /// The lesson of a win: what was being done, for the reason it was done, worked against this one.
    pub(crate) fn learn_from_win(&mut self, w: AgentId) {
        if !self.cur.live || self.cur.opt.intent.toward != Some(w) {
            return;
        }
        let Some(value) = self.cur.opt.intent.serves else { return };
        let ctx = self.person(w).map(|p| self.ctx_of(w, p.pos, p.hand)).unwrap_or_default();
        let when: Vec<CtxAtom> = ctx.iter().filter(|c| matches!(c, CtxAtom::Holding(_) | CtxAtom::EmptyHanded)).take(1).collect();
        let rule = self.rule(when, Some(w), IntentKind::Attack, value, Verdict::Wants, 0.7, RuleSource::OwnWin);
        self.learn(rule);
    }

    /// Asking this one for things gets them.
    pub(crate) fn learn_asking_works(&mut self, a: AgentId) {
        let value = if self.me.hunger >= HungerFeel::Hungry { Value::Eat } else { Value::Wealth };
        let rule = self.rule(vec![], Some(a), IntentKind::Demand, value, Verdict::Wants, 0.8, RuleSource::OwnWin);
        self.learn(rule);
    }

    /// Giving to someone was followed by that someone hitting whoever was hitting the giver.
    /// Learned as a fact about that particular someone, from one's own skin or from watching others.
    pub(crate) fn learn_gift_paid(&mut self, about: Option<AgentId>, source: RuleSource) {
        let strength = if source == RuleSource::Saw { 0.7 } else { 1.0 };
        let rule = self.rule(vec![], about, IntentKind::Give, Value::Survive, Verdict::Wants, strength, source);
        self.learn(rule);
    }

    /// A story heard becomes a rule about its subject, of a kind that depends on the story.
    pub(crate) fn learn_from_told(&mut self, subject: AgentId, kind: DeedKind, credit: f32) {
        if credit < 0.3 {
            return;
        }
        let src = RuleSource::Told;
        let s = Some(subject);
        let rule = match kind {
            DeedKind::Killed => self.rule(vec![], s, IntentKind::Approach, Value::Survive, Verdict::Forbids, credit, src),
            DeedKind::Beat if self.k.timid => self.rule(vec![], s, IntentKind::Attack, Value::Survive, Verdict::Forbids, credit, src),
            DeedKind::BrokeWord | DeedKind::Tricked => self.rule(vec![], s, IntentKind::Accept, Value::Wealth, Verdict::Forbids, credit, src),
            DeedKind::Fed | DeedKind::Paid => self.rule(vec![], s, IntentKind::Demand, Value::Eat, Verdict::Wants, credit * 0.8, src),
            DeedKind::Ran => self.rule(vec![], s, IntentKind::Threaten, Value::Face, Verdict::Wants, credit * 0.8, src),
            _ => return,
        };
        self.learn(rule);
    }

    /// Ask the slow source to look back over what just went wrong.
    pub(crate) fn reflect(&mut self, r: &PendingRegret) {
        if self.talk.jobs.iter().any(|(_, t)| *t == JobTag::Reflect) {
            return;
        }
        let job_id = self.next_id();
        self.talk.jobs.push((job_id, JobTag::Reflect));
        let episodes: Vec<String> = self.rules.episodes.iter().rev().take(4).map(|e| self.episode_words(e)).collect();
        self.jobs.push(DeliberationJob::Reflect { job_id, thinker: self.sheet(), episodes, blamed: r.blamed, bias: r.bias });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_is_bounded_and_the_weakest_goes() {
        let mut s = RuleStore::default();
        for i in 0..40u32 {
            s.add(LearnedRule {
                when: vec![],
                about: Some(AgentId(i)),
                option: IntentKind::Attack,
                value: Value::Survive,
                effect: Verdict::Forbids,
                strength: 0.5 + i as f32 * 0.01,
                source: RuleSource::OwnLoss,
            });
        }
        assert_eq!(s.rules.len(), MAX_RULES);
        assert!(s.rules.iter().all(|r| r.about.unwrap().0 >= 16));
    }
}
