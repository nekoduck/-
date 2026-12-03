//! Hearing and saying. Speech is the only way anything social moves between heads: demands, offers and
//! their answers, threats, giving up, warnings, calls for help, rumours (which change in the telling),
//! news as something that can be traded, promises, names. What an utterance means is decided here, by the
//! one who hears it.

use crate::belief::{ExpectKind, PledgeMem};
use crate::learn::EpKind;
use crate::persona::{FACE, IMPULSE, PATIENCE};
use crate::Mind;
use contract::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum InKind {
    Demand(Good),
    Offer { give: Good, want: Good },
    Ask { plan: u64, role: Role, target: AgentId },
}

/// Something said to me that still wants an answer.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Incoming {
    pub utt: u64,
    pub from: AgentId,
    pub kind: InKind,
    pub at: Tick,
}

/// Something I said that I am waiting to hear back about.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outgoing {
    pub to: AgentId,
    pub kind: SpeechKind,
    pub good: Good,
    pub want: Good,
    pub at: Tick,
}

/// An exchange agreed in words. Each side hands over, or does not; the gap between is all that credit is.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Deal {
    pub with: AgentId,
    pub mine: Good,
    pub theirs: Good,
    pub i_gave: bool,
    pub they_gave: bool,
    pub since: Tick,
}

/// What a pending job was for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum JobTag {
    Barks,
    Wording(AgentId),
    Nick(AgentId),
    Plan(AgentId),
    Reflect,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TalkState {
    pub inbox: Vec<Incoming>,
    pub sent: Option<Outgoing>,
    pub deals: Vec<Deal>,
    /// Lines in this person's own voice, by the kind of moment they are for.
    pub barks: Vec<(BarkTag, String)>,
    pub cursor: [u8; 25],
    pub memories_since_barks: u32,
    pub last_say: Tick,
    pub last_chatter: Tick,
    /// A remark waiting for the mouth to be free: (kind, who it is about or to, when it came up).
    pub queued: Option<(BarkTag, Option<AgentId>, Tick)>,
    /// Wording for the rumour about this subject, once it has come back.
    pub wording: Option<(AgentId, String)>,
    pub jobs: Vec<(u64, JobTag)>,
    pub yielded_to: Option<AgentId>,
    pub yielded_at: Tick,
    /// (someone I deal with, the one hitting them, when)
    pub attacker_of_friend: Option<(AgentId, AgentId, Tick)>,
    /// Recent blows and gifts between others, for learning from what is seen.
    pub seen_hits: Vec<(AgentId, AgentId, Tick)>,
    pub seen_gifts: Vec<(AgentId, AgentId, Tick)>,
    /// Exchanges seen or made: what went for what, and whether it was taken.
    pub trades: Vec<(Good, Good, bool)>,
    /// What I have lately said to whom; saying it again at once is not a fresh option.
    pub said: Vec<(IntentKind, AgentId, Tick)>,
    /// Who last turned me down or ignored me, and when.
    pub refused_by: Option<(AgentId, Tick)>,
    pub gave_at: Tick,
    /// Someone who agreed to my price for news and has not yet been told it.
    pub owed_news: Option<(AgentId, Tick)>,
    /// Promises overheard between others: (who promised to hit whoever hit whom, when).
    pub heard_pledges: Vec<(AgentId, AgentId, Tick)>,
    /// Someone seen to be on the spot to keep such a promise: (who, against whom, by when).
    pub on_the_spot: Vec<(AgentId, AgentId, Tick)>,
    /// Stand-in answers for a name or a lesson, kept aside until the real answer comes or fails.
    pub held_back: Vec<(u64, DeliberationOutput)>,
}

impl TalkState {
    pub fn queue(&mut self, tag: BarkTag, about: Option<AgentId>, now: Tick) {
        // The beats of regret are not talked over by small talk.
        let keep = self.queued.is_some_and(|(t, _, at)| matches!(t, BarkTag::Regret | BarkTag::Grudge | BarkTag::Sprung) && now.saturating_sub(at) < secs(4.0));
        if !keep {
            self.queued = Some((tag, about, now));
        }
    }
    pub fn expire(&mut self, now: Tick) {
        self.inbox.retain(|m| now.saturating_sub(m.at) < secs(8.0));
        self.deals.retain(|d| now.saturating_sub(d.since) < secs(30.0) && !(d.i_gave && d.they_gave));
        if self.sent.as_ref().is_some_and(|o| now.saturating_sub(o.at) > secs(10.0)) {
            self.sent = None;
        }
        if self.queued.is_some_and(|(_, _, at)| now.saturating_sub(at) > secs(6.0)) {
            self.queued = None;
        }
        if self.owed_news.is_some_and(|(_, at)| now.saturating_sub(at) > secs(15.0)) {
            self.owed_news = None;
        }
    }
    /// Whether this was said to this person too recently to be worth saying again.
    pub fn just_said(&self, kind: IntentKind, to: AgentId, now: Tick) -> bool {
        let quiet = match kind {
            IntentKind::Pledge | IntentKind::Warn | IntentKind::Offer | IntentKind::Ask => secs(30.0),
            IntentKind::Tell => secs(4.0),
            _ => secs(12.0),
        };
        self.said.iter().any(|(k, a, t)| *k == kind && *a == to && now.saturating_sub(*t) < quiet)
    }
    fn note_said(&mut self, kind: IntentKind, to: Option<AgentId>, now: Tick) {
        let Some(to) = to else { return };
        if self.said.len() >= 8 {
            self.said.remove(0);
        }
        self.said.push((kind, to, now));
    }
    pub fn note_trade(&mut self, give: Good, want: Good, taken: bool) {
        if self.trades.len() >= 8 {
            self.trades.remove(0);
        }
        self.trades.push((give, want, taken));
    }
}

fn tag_index(t: BarkTag) -> usize {
    BarkTag::ALL.iter().position(|x| *x == t).unwrap_or(0)
}

impl Mind {
    /// Ask for a bank of lines in this person's voice.
    pub(crate) fn request_barks(&mut self) {
        let job_id = self.next_id();
        self.talk.memories_since_barks = 0;
        self.talk.jobs.retain(|(_, t)| *t != JobTag::Barks);
        self.talk.jobs.push((job_id, JobTag::Barks));
        // Lines may refer to whoever weighs most on this mind.
        let about = self
            .people
            .iter()
            .filter(|p| p.alive())
            .max_by(|a, b| (a.fear + a.resent).total_cmp(&(b.fear + b.resent)).then(b.id.cmp(&a.id)))
            .filter(|p| p.fear + p.resent > 0.4)
            .map(|p| self.reputation(p.id));
        let recent_memories = self.rules.episodes.iter().rev().take(5).map(|e| self.episode_words(e)).collect();
        self.jobs.push(DeliberationJob::Barks { job_id, speaker: self.sheet(), tags: BarkTag::ALL.to_vec(), about, recent_memories });
    }

    pub(crate) fn reputation(&self, id: AgentId) -> Reputation {
        let lang = self.params.lang;
        let who = self.call(id);
        let sayings = self.person(id).map(|p| p.held.iter().filter(|h| h.weight >= 0.4).take(4).map(|h| claim_words(&who, &h.claim, lang)).collect()).unwrap_or_default();
        Reputation { known_as: self.name_for(id), sayings }
    }

    /// What I call someone out loud: the name I have heard most, else their street name.
    pub(crate) fn call(&self, id: AgentId) -> String {
        self.name_for(id).unwrap_or_else(|| agent_name(self.params.name_salt, id, self.params.lang))
    }

    /// A line for this kind of moment from my own bank, slots filled. `None` until the bank has arrived
    /// or when no line fits.
    pub(crate) fn line(&mut self, tag: BarkTag, about: Option<AgentId>, thing: Option<ItemKind>) -> Option<String> {
        let lang = self.params.lang;
        let n = self.talk.barks.iter().filter(|b| b.0 == tag).count();
        if n == 0 {
            return None;
        }
        let ti = tag_index(tag);
        let start = self.talk.cursor[ti] as usize;
        for step in 0..n {
            let pick = (start + step) % n;
            let Some(raw) = self.talk.barks.iter().filter(|b| b.0 == tag).nth(pick).map(|b| b.1.clone()) else { continue };
            let mut text = raw;
            if text.contains("{nick}") {
                let Some(a) = about else { continue };
                text = text.replace("{nick}", &self.call(a));
            }
            if text.contains("{habit}") {
                let habit = about.and_then(|a| self.person(a)).and_then(|p| {
                    p.best_pattern().map(|s| pattern_words(&s.pattern(), lang)).or_else(|| p.offence.map(|o| deed_words(o.kind, lang).to_string()))
                });
                let Some(h) = habit else { continue };
                text = text.replace("{habit}", &h);
            }
            if text.contains("{thing}") {
                let Some(k) = thing else { continue };
                text = text.replace("{thing}", item_name(k, lang));
            }
            self.talk.cursor[ti] = ((pick + 1) % n) as u8;
            return Some(text);
        }
        None
    }

    /// Say something. The text comes from this person's own bank; until that exists the act goes out bare.
    pub(crate) fn say(&mut self, act: SpeechAct, to: Option<AgentId>, loud: bool, tag: BarkTag, about: Option<AgentId>, thing: Option<ItemKind>) -> Action {
        self.talk.last_say = self.now;
        let text = self.line(tag, about.or(to), thing);
        Action::Say { speech: Speech { act, to, loud, text } }
    }

    /// Let out a remark that has been waiting: the visible second and third beats of regret, the
    /// "where did he go", and, for the talkative, how they feel.
    pub(crate) fn remark(&mut self) -> Option<Action> {
        let now = self.now;
        let (tag, about, at) = self.talk.queued?;
        if now.saturating_sub(self.talk.last_say) <= SAY_TICKS + 2 {
            return None;
        }
        if now.saturating_sub(at) > secs(6.0) {
            self.talk.queued = None;
            return None;
        }
        // Not while trading blows at arm's length.
        let busy = self.cur.live
            && matches!(self.cur.opt.intent.kind, IntentKind::Attack | IntentKind::Finish)
            && self.cur.opt.intent.toward.and_then(|a| self.person(a)).is_some_and(|p| p.pos.dist(self.me.pos) < 110.0);
        if busy && tag != BarkTag::Sprung {
            return None;
        }
        self.talk.queued = None;
        let beat = matches!(tag, BarkTag::Regret | BarkTag::Grudge | BarkTag::Searching | BarkTag::Sprung);
        let thing = self.cur.opt.intent.item;
        // A trap closing is announced with the plan's own line, naming the habit it was built on.
        let own = if tag == BarkTag::Sprung { self.plans.take_line(about) } else { None };
        let text = own.or_else(|| self.line(tag, about, thing));
        if text.is_none() && !beat {
            return None;
        }
        self.talk.last_say = now;
        self.talk.last_chatter = now;
        Some(Action::Say { speech: Speech { act: SpeechAct::Bark, to: about, loud: tag == BarkTag::Sprung, text } })
    }

    /// Small talk, at the rate this person's sociability and voice allow.
    pub(crate) fn chatter(&mut self) {
        let now = self.now;
        let gap = (self.k.talk_gap as f32 * (1.6 - self.persona.voice.talkative)) as Tick;
        if self.talk.queued.is_some() || now.saturating_sub(self.talk.last_chatter) < gap {
            return;
        }
        let tag = if self.feel.on(Bias::Covet) {
            BarkTag::Greed
        } else if self.feel.on(Bias::Paranoia) {
            BarkTag::Suspicion
        } else if self.feel.fear > 0.5 {
            BarkTag::Fear
        } else if now.saturating_sub(self.feel.pain_at) < secs(3.0) && self.feel.pain_at > 0 {
            BarkTag::Pain
        } else if self.me.hunger >= HungerFeel::Hungry {
            BarkTag::Hungry
        } else if now.saturating_sub(self.busy_at) > secs(25.0) {
            BarkTag::Bored
        } else {
            return;
        };
        self.talk.last_chatter = now;
        self.talk.queue(tag, None, now);
    }

    /// The most tellable thing I hold that `listener` has not had from me: (who it is about, index of the claim).
    /// Being surer of a story does not make it a better one: what it is about counts for more.
    pub(crate) fn news_for(&self, listener: AgentId) -> Option<(AgentId, usize)> {
        let now = self.now;
        let mut best: Option<(f32, AgentId, usize)> = None;
        for p in &self.people {
            if p.id == listener {
                continue;
            }
            for (i, h) in p.held.iter().enumerate() {
                // Half-believed is enough to pass on: a stranger's story never weighs more than that at first hearing.
                if h.weight < 0.2 || h.from == Some(listener) || h.told_to.contains(&listener) {
                    continue;
                }
                let fresh = 1.0 / (1.0 + now.saturating_sub(h.at) as f32 / secs(120.0) as f32);
                let score = h.weight.min(1.0) * fresh * grip(&h.claim) + if p.revenge_live { 0.5 } else { 0.0 };
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, p.id, i));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// A story as this person tells it. The teller's character bends it: the proud inflate, the impatient
    /// move it to where they stand, the hot-headed turn "once" into "always". No dice: the same teller
    /// distorts the same way every time.
    fn retell(&self, subject: AgentId, idx: usize) -> Option<Rumor> {
        let z = &self.persona.latent;
        let h = self.person(subject)?.held.get(idx)?;
        let mut claim = h.claim.clone();
        match &mut claim {
            Claim::Deed { kind, count, block } => {
                if z[FACE] > 0.3 || z[IMPULSE] > 0.6 {
                    *count = count.saturating_add(1 + (z[FACE] > 1.0) as u8);
                }
                if z[PATIENCE] < -0.4 && !h.firsthand {
                    *block = self.amb.block;
                }
                if z[IMPULSE] > 0.5 && *count >= 2 {
                    claim = Claim::Does(Pattern { when: Vec::new(), does: ActAtom::Did(*kind) });
                }
            }
            Claim::Does(p) => {
                if z[IMPULSE] > 0.4 && !p.when.is_empty() {
                    p.when.pop();
                }
            }
            _ => {}
        }
        let strength = (0.2 + 0.5 * h.weight + 0.2 * self.persona.voice.talkative + if z[FACE] > 0.5 { 0.15 } else { 0.0 }).min(1.0);
        Some(Rumor {
            subject,
            claim,
            strength,
            // The proud will say they saw it themselves.
            firsthand: h.firsthand || z[FACE] > 1.2,
            said_to_come_from: if h.firsthand { None } else { h.from.or(Some(HEARSAY)) },
        })
    }

    /// Speak the line that goes with the current spoken intent.
    pub(crate) fn speak_now(&mut self, loud: bool) -> Action {
        use IntentKind::*;
        let now = self.now;
        let o = self.cur.opt.clone();
        let to = o.intent.toward;
        let watched = self.audience().0 >= 1.0;
        self.cur.said_at = now;
        self.busy_at = now;
        self.talk.note_said(o.intent.kind, to, now);
        let face = Value::Face.index();
        let bond = Value::Bond.index();
        match o.intent.kind {
            Demand => {
                let Some(t) = to else { return Action::Idle };
                self.talk.sent = Some(Outgoing { to: t, kind: SpeechKind::Demand, good: o.good, want: Good::Nothing, at: now });
                self.say(SpeechAct::Demand { what: o.good }, to, loud, BarkTag::Demand, to, o.intent.item)
            }
            Offer => {
                let Some(t) = to else { return Action::Idle };
                self.talk.sent = Some(Outgoing { to: t, kind: SpeechKind::Offer, good: o.good, want: o.want, at: now });
                self.say(SpeechAct::Offer { give: o.good, want: o.want }, to, loud, BarkTag::Offer, to, o.intent.item)
            }
            Accept => {
                let Some(t) = to else { return Action::Idle };
                self.talk.inbox.retain(|m| m.utt != o.re);
                // I said yes: my half is now owed, and theirs is counted on.
                if !self.talk.deals.iter().any(|d| d.with == t) && self.talk.deals.len() < 3 {
                    self.talk.deals.push(Deal { with: t, mine: o.good, theirs: o.want, i_gave: o.good == Good::Nothing || o.good == Good::News, they_gave: false, since: now });
                }
                if o.want != Good::Nothing {
                    self.expect(ExpectKind::WillGive(o.want), Some(t), now + secs(15.0), false);
                }
                self.talk.note_trade(o.good, o.want, true);
                self.cur.done = true;
                self.say(SpeechAct::Accept { re: o.re }, to, loud, BarkTag::Accept, to, None)
            }
            Refuse => {
                self.talk.inbox.retain(|m| m.utt != o.re);
                self.unpaid[face] = (self.unpaid[face] - 0.5).max(0.0);
                self.cur.done = true;
                self.say(SpeechAct::Refuse { re: o.re }, to, loud, BarkTag::Refuse, to, None)
            }
            Threaten | Taunt => {
                if watched && self.fight.live(now) {
                    self.fight.boasts += 1;
                }
                // Said in front of people, it pays back part of what face is owed, and answers the slight.
                self.unpaid[face] = (self.unpaid[face] - 0.5).max(0.0);
                self.feel.shame *= 0.7;
                if self.slight_by == to {
                    self.slight_at = 0;
                }
                self.cur.done = true;
                if o.intent.kind == Threaten {
                    self.say(SpeechAct::Threaten, to, loud, BarkTag::Threat, to, None)
                } else {
                    self.say(SpeechAct::Taunt, to, loud, BarkTag::Taunt, to, None)
                }
            }
            Yield => {
                self.talk.yielded_to = to;
                self.talk.yielded_at = now;
                // Giving up is remembered by the one who did it.
                self.feel.shame = (self.feel.shame + 0.3).min(2.0);
                if let Some(t) = to {
                    self.person_mut(t).embitter(0.2);
                }
                self.cur.done = true;
                self.remember(EpKind::Yielded, to, None);
                self.say(SpeechAct::Yield, to, loud, BarkTag::Yield, to, None)
            }
            Warn => {
                let Some(about) = o.about else { return Action::Idle };
                self.unpaid[bond] = (self.unpaid[bond] - 0.5).max(0.0);
                self.cur.done = true;
                self.say(SpeechAct::Warn { about }, to, loud, BarkTag::Warning, Some(about), None)
            }
            CallHelp => {
                self.cur.done = true;
                self.say(SpeechAct::CallHelp, to, true, BarkTag::Fear, to, None)
            }
            Tell => {
                let Some(t) = to else { return Action::Idle };
                self.cur.done = true;
                let Some((subject, idx)) = self.news_for(t).filter(|n| Some(n.0) == o.about).or_else(|| self.news_for(t)) else { return Action::Idle };
                let Some(rumor) = self.retell(subject, idx) else { return Action::Idle };
                // For the ledger only: the utterance this story was heard in (nobody on the street hears this part).
                let retells = self.person(subject).and_then(|p| p.held.get(idx)).filter(|h| !h.firsthand).and_then(|h| h.heard_in);
                if self.talk.owed_news.is_some_and(|(a, _)| a == t) {
                    // My half of the bargain is done; theirs is now a debt.
                    self.talk.owed_news = None;
                    for e in self.expects.iter_mut().filter(|e| e.from == Some(t) && matches!(e.kind, ExpectKind::WillGive(_))) {
                        e.paid = true;
                    }
                }
                if let Some(h) = self.person_mut(subject).held.get_mut(idx) {
                    if h.told_to.len() < 8 {
                        h.told_to.push(t);
                    }
                }
                self.person_mut(t).told_at = now;
                if self.person(subject).is_some_and(|p| p.revenge_live) {
                    let rv = Value::Revenge.index();
                    self.unpaid[rv] = (self.unpaid[rv] - 0.3).max(0.0);
                }
                // Wording asked for earlier, if it has come back; and ask for the next one.
                let worded = self.talk.wording.take().filter(|w| w.0 == subject).map(|w| w.1);
                self.request_wording(&rumor);
                self.talk.last_say = now;
                let text = worded.or_else(|| self.line(BarkTag::Gossip, Some(subject), None));
                Action::Say { speech: Speech { act: SpeechAct::Tell { rumor, retells }, to, loud, text } }
            }
            Ask => {
                let (Some(t), Some(role), Some(target)) = (to, o.role.clone(), o.about) else { return Action::Idle };
                self.talk.sent = Some(Outgoing { to: t, kind: SpeechKind::Ask, good: Good::Nothing, want: Good::Nothing, at: now });
                self.plan_asked(t);
                self.say(SpeechAct::Ask { plan: o.plan, role, target }, to, loud, BarkTag::Ask, Some(target), None)
            }
            Pledge => {
                let (Some(t), Some((deed, cond))) = (to, o.deed) else { return Action::Idle };
                let p = self.person_mut(t);
                if p.pledges.len() < 4 {
                    p.pledges.push(PledgeMem { theirs: false, deed, cond, at: now, due: 0 });
                }
                self.unpaid[bond] = (self.unpaid[bond] - 0.5).max(0.0);
                self.cur.done = true;
                self.say(SpeechAct::Pledge { deed, cond }, to, loud, BarkTag::Pledge, to, None)
            }
            _ => Action::Idle,
        }
    }

    fn request_wording(&mut self, rumor: &Rumor) {
        if self.talk.jobs.iter().any(|(_, t)| matches!(t, JobTag::Wording(_))) {
            return;
        }
        let job_id = self.next_id();
        self.talk.jobs.push((job_id, JobTag::Wording(rumor.subject)));
        let subject_known_as = self.name_for(rumor.subject);
        self.jobs.push(DeliberationJob::RumorWording { job_id, teller: self.sheet(), rumor: rumor.clone(), subject_known_as });
    }

    /// Coin a name for someone much talked about who has none yet.
    pub(crate) fn maybe_coin_name(&mut self) {
        let lang = self.params.lang;
        let Some(id) = self
            .people
            .iter()
            .find(|p| !p.nick_asked && p.names.is_empty() && p.alive() && p.held.iter().map(|h| h.weight).sum::<f32>() >= 2.5)
            .map(|p| p.id)
        else {
            return;
        };
        let who = agent_name(self.params.name_salt, id, lang);
        let deeds: Vec<String> = self.person(id).map(|p| p.held.iter().take(5).map(|h| claim_words(&who, &h.claim, lang)).collect()).unwrap_or_default();
        self.person_mut(id).nick_asked = true;
        let job_id = self.next_id();
        self.talk.jobs.push((job_id, JobTag::Nick(id)));
        self.jobs.push(DeliberationJob::Nickname { job_id, coiner: self.sheet(), subject: id, deeds });
    }

    /// Results from the slow source.
    pub(crate) fn take_deliberation(&mut self, r: DeliberationResult) {
        let Some(pos) = self.talk.jobs.iter().position(|(id, _)| *id == r.job_id) else { return };
        let tag = self.talk.jobs[pos].1.clone();
        // A name or a lesson is taken once. The stand-in that comes ahead of the real answer is kept aside
        // and used only if the real one fails.
        let once = matches!(tag, JobTag::Nick(_) | JobTag::Reflect);
        if r.provisional && once {
            self.talk.held_back.retain(|h| h.0 != r.job_id);
            self.talk.held_back.push((r.job_id, r.output));
            return;
        }
        let mut output = r.output;
        if !r.provisional {
            self.talk.jobs.remove(pos);
            let kept = self.talk.held_back.iter().position(|h| h.0 == r.job_id).map(|i| self.talk.held_back.remove(i).1);
            if let (DeliberationOutput::Failed { .. }, Some(stand_in)) = (&output, kept) {
                output = stand_in;
            }
        }
        match (tag, output) {
            (JobTag::Barks, DeliberationOutput::Barks { lines }) => {
                if !lines.is_empty() {
                    self.talk.barks = lines;
                    self.talk.cursor = [0; 25];
                }
            }
            (JobTag::Wording(subject), DeliberationOutput::RumorWording { text }) => {
                self.talk.wording = Some((subject, text));
            }
            (JobTag::Nick(subject), DeliberationOutput::Nickname { name }) => {
                if !name.is_empty() {
                    let now = self.now;
                    let p = self.person_mut(subject);
                    p.names.retain(|n| n.1 >= 1.0);
                    p.hear_name(&name, 1.0);
                    // A name is itself something to pass on.
                    p.hold(Claim::Called(name.clone()), 0.8, true, None, now);
                    self.ev.push(MindEvent::Named { subject, name });
                }
            }
            (JobTag::Plan(target), DeliberationOutput::Plan(plan)) => self.adopt_plan(target, plan, r.source, r.provisional),
            (JobTag::Reflect, DeliberationOutput::Reflect { rule, diary }) => {
                self.rules.diary = Some(diary);
                self.learn(rule);
            }
            (JobTag::Plan(_), DeliberationOutput::Failed { .. }) => self.plans.job = None,
            _ => {}
        }
    }

    /// How far a story from `from` is believed: trust in the teller times how hard they put it.
    fn credit(&self, from: Option<AgentId>, r: &Rumor) -> f32 {
        let trust = from.and_then(|a| self.person(a)).map(|p| p.trust).unwrap_or(0.0);
        ((0.3 + trust).clamp(0.0, 1.0) * r.strength * if r.firsthand { 1.0 } else { 0.7 }).clamp(0.0, 1.0)
    }

    /// Take in a story about someone.
    fn believe(&mut self, r: &Rumor, from: Option<AgentId>) {
        let now = self.now;
        if r.subject == self.id {
            return;
        }
        let credit = self.credit(from, r);
        if credit < 0.05 {
            return;
        }
        let k = self.k.clone();
        let mut fresh = false;
        match &r.claim {
            Claim::Does(pat) => {
                // Counted toward what they are expected to do, and kept as a saying with its teller.
                let p = self.person_mut(r.subject);
                p.hear_pattern(pat, credit, now);
                fresh = p.hold(r.claim.clone(), credit, false, from, now);
            }
            Claim::Deed { kind, count, .. } => {
                let p = self.person_mut(r.subject);
                fresh = p.hold(r.claim.clone(), credit, false, from, now);
                match kind {
                    DeedKind::Killed | DeedKind::Beat => {
                        // Fear by hearsay: strongest in those who have never seen the person be ordinary.
                        let unfamiliar = 1.0 - 0.7 * p.familiar;
                        p.frighten(credit * (0.25 + 0.1 * (*count).min(5) as f32) * unfamiliar * if *kind == DeedKind::Killed { 1.6 } else { 1.0 });
                        self.feel.frighten(0.05 * credit, &k);
                    }
                    DeedKind::BrokeWord | DeedKind::Tricked | DeedKind::Robbed | DeedKind::Ran | DeedKind::StoodBy => p.shift_trust(-0.3 * credit),
                    DeedKind::Fed | DeedKind::Paid | DeedKind::KeptWord | DeedKind::Spared | DeedKind::Warned => p.shift_trust(0.15 * credit),
                    DeedKind::SmashedMachine => {}
                }
                if fresh {
                    self.learn_from_told(r.subject, *kind, credit);
                }
                // A falling-out between two people I both deal with thins trust in everyone.
                if matches!(kind, DeedKind::BrokeWord | DeedKind::Tricked) && self.person(r.subject).is_some_and(|p| p.tie() > 0.1) {
                    self.trust_general = (self.trust_general - 0.06 * credit).max(0.0);
                }
            }
            Claim::Called(name) => {
                let before = self.name_for(r.subject);
                let p = self.person_mut(r.subject);
                p.hear_name(name, credit.max(0.2));
                p.hold(r.claim.clone(), credit, false, from, now);
                if self.name_for(r.subject) != before {
                    self.ev.push(MindEvent::Named { subject: r.subject, name: name.clone() });
                }
            }
            Claim::IsWeak => {
                let p = self.person_mut(r.subject);
                if !p.in_view && credit > 0.3 && p.posture < Posture::Hurt {
                    p.posture = Posture::Hurt;
                }
                fresh = p.hold(Claim::IsWeak, credit, false, from, now);
                if p.revenge_live {
                    self.poke(Value::Revenge);
                }
            }
            Claim::Carries(kind) => {
                let p = self.person_mut(r.subject);
                match kind {
                    ItemKind::Cash => p.has_cash = true,
                    ItemKind::Food | ItemKind::Scraps => p.has_food = true,
                    _ => {}
                }
                fresh = p.hold(r.claim.clone(), credit, false, from, now);
            }
            Claim::HasChanged => {
                let p = self.person_mut(r.subject);
                for s in p.pats.iter_mut() {
                    s.hits *= 1.0 - 0.3 * credit;
                }
                fresh = p.hold(Claim::HasChanged, credit, false, from, now);
            }
        }
        if fresh {
            self.ev.push(MindEvent::NewBelief { subject: r.subject, claim: r.claim.clone(), firsthand: false });
            self.talk.memories_since_barks += 1;
        }
        if let Some(a) = from {
            // Being told things is a small gift.
            self.person_mut(a).shift_trust(0.03);
        }
    }

    /// Something heard. Words not addressed to me are only taken in from someone I am attending to, or close by.
    pub(crate) fn hear(&mut self, h: &Heard) {
        let now = self.now;
        let from = h.from.filter(|a| *a != self.id);
        if h.from == Some(self.id) {
            return;
        }
        let to_me = h.addressed_to_me;
        let attended = from.is_some_and(|a| self.att.on_agent(a)) || h.pos.dist(self.me.pos) < 200.0;
        if !to_me && !attended {
            return;
        }
        let watched = self.audience().0 >= 1.0;
        let kind = h.speech.act.kind();
        if let Some(a) = from {
            if to_me {
                let p = self.person_mut(a);
                p.spoke_to_me_at = now;
                if !p.in_view {
                    // A voice gives a rough place to turn to.
                    p.pos = h.pos;
                    p.located = true;
                    p.seen_at = now;
                }
                self.busy_at = now;
            }
            if matches!(kind, SpeechKind::Demand | SpeechKind::Threaten | SpeechKind::Yield | SpeechKind::Taunt | SpeechKind::Offer) {
                if let Some(q) = self.person(a) {
                    let ctx = self.ctx_of(a, q.pos, q.hand);
                    self.person_mut(a).observe(ActAtom::Said(kind), &ctx, None, now);
                }
            }
            // Anything shouted by the one who asked me to wait for a call is the call.
            if h.speech.loud && self.plans.role.as_ref().is_some_and(|r| r.asked_by == a) {
                self.plans.signal_at = now;
            }
        }
        match &h.speech.act {
            SpeechAct::Bark => {}
            SpeechAct::Demand { what } => {
                let (Some(a), true) = (from, to_me) else { return };
                self.push_inbox(Incoming { utt: h.utterance, from: a, kind: InKind::Demand(*what), at: now });
                self.person_mut(a).menace_at = now;
                self.poke(Value::Wealth);
                self.poke(Value::Survive);
                if watched {
                    self.poke(Value::Face);
                    self.slight_at = now;
                    self.slight_by = Some(a);
                }
                self.urgent = true;
            }
            SpeechAct::Offer { give, want } => {
                let (Some(a), true) = (from, to_me) else {
                    self.talk.note_trade(*give, *want, false);
                    return;
                };
                self.push_inbox(Incoming { utt: h.utterance, from: a, kind: InKind::Offer { give: *give, want: *want }, at: now });
                self.urgent = true;
            }
            SpeechAct::Accept { .. } => {
                let (Some(a), true) = (from, to_me) else { return };
                let Some(o) = self.talk.sent.take().filter(|o| o.to == a) else { return };
                self.person_mut(a).complied += 0.5;
                match o.kind {
                    SpeechKind::Offer => {
                        if self.talk.deals.len() < 3 {
                            self.talk.deals.push(Deal { with: a, mine: o.good, theirs: o.want, i_gave: o.good == Good::News, they_gave: false, since: now });
                        }
                        self.talk.note_trade(o.good, o.want, true);
                        self.expect(ExpectKind::WillGive(o.want), Some(a), now + secs(15.0), false);
                        self.poke(Value::Bond);
                        if o.good == Good::News {
                            // The news was what I was selling: it is now owed.
                            self.talk.owed_news = Some((a, now));
                        }
                    }
                    SpeechKind::Demand => self.expect(ExpectKind::WillGive(o.good), Some(a), now + secs(8.0), false),
                    SpeechKind::Ask => self.plan_answer(a, true),
                    _ => {}
                }
                self.cur.done = true;
                self.urgent = true;
            }
            SpeechAct::Refuse { .. } => {
                let (Some(a), true) = (from, to_me) else { return };
                let Some(o) = self.talk.sent.take().filter(|o| o.to == a) else { return };
                let p = self.person_mut(a);
                p.refused += 1.0;
                p.shift_trust(-0.05);
                self.talk.refused_by = Some((a, now));
                if o.kind == SpeechKind::Offer {
                    self.talk.note_trade(o.good, o.want, false);
                }
                if o.kind == SpeechKind::Ask {
                    self.plan_answer(a, false);
                }
                if watched {
                    // Turned down in front of people.
                    self.slight_at = now;
                    self.slight_by = Some(a);
                    self.feel.shame = (self.feel.shame + 0.1).min(2.0);
                    self.poke(Value::Face);
                }
                self.remember(EpKind::WasRefused, Some(a), None);
                self.cur.done = true;
                self.urgent = true;
            }
            SpeechAct::Threaten => {
                let (Some(a), true) = (from, to_me) else { return };
                let k = self.k.clone();
                let pw = self.person(a).map(|p| self.power(p)).unwrap_or(1.0);
                let p = self.person_mut(a);
                p.menace_at = now;
                p.frighten(0.15 * pw.min(2.0));
                self.feel.frighten(0.1 * pw.min(2.0), &k);
                self.poke(Value::Survive);
                let retort = self.talk.just_said(IntentKind::Taunt, a, now) || self.talk.just_said(IntentKind::Threaten, a, now);
                if watched && !retort {
                    self.slight_at = now;
                    self.slight_by = Some(a);
                    self.poke(Value::Face);
                }
                self.urgent = true;
            }
            SpeechAct::Yield => {
                let Some(a) = from else { return };
                let mine = to_me || (self.cur.live && self.cur.opt.intent.toward == Some(a));
                let p = self.person_mut(a);
                p.est_power = (p.est_power * 0.92).max(0.2);
                if mine {
                    p.yielded_at = now;
                    p.complied += 0.5;
                    // Their giving up reopens whatever I asked of them before.
                    self.talk.said.retain(|(k, to, _)| !(*k == IntentKind::Demand && *to == a));
                    // They gave up: they are not expected to strike again.
                    self.expect(ExpectKind::NoStrike, Some(a), now + secs(20.0), false);
                    self.feel.anger *= 0.6;
                    self.urgent = true;
                }
            }
            SpeechAct::Taunt => {
                let (Some(a), true) = (from, to_me) else { return };
                // A retort to something I just said to them is the end of an exchange, not the start of one.
                let retort = self.talk.just_said(IntentKind::Taunt, a, now) || self.talk.just_said(IntentKind::Threaten, a, now);
                self.feel.shame = (self.feel.shame + if retort { 0.05 } else if watched { 0.25 } else { 0.12 }).min(2.0);
                self.feel.anger = (self.feel.anger + 0.1).min(1.5);
                self.person_mut(a).embitter(0.08);
                if !retort {
                    self.slight_at = now;
                    self.slight_by = Some(a);
                    self.poke(Value::Face);
                    self.urgent = true;
                }
            }
            SpeechAct::Warn { about } => {
                if *about == self.id {
                    return;
                }
                let trust = from.and_then(|a| self.person(a)).map(|p| p.trust).unwrap_or(0.0);
                let credit = (0.4 + trust).clamp(0.0, 1.0);
                self.person_mut(*about).frighten(0.2 * credit);
                self.feel.suspicion = (self.feel.suspicion + 0.1 * credit).min(1.0);
                if let (Some(a), true) = (from, to_me) {
                    let p = self.person_mut(a);
                    p.shift_trust(0.05);
                    p.got += 0.3;
                }
            }
            SpeechAct::CallHelp => {
                let Some(a) = from else { return };
                if self.person(a).is_some_and(|p| self.tied(p)) || to_me {
                    self.help_call = Some((a, now));
                    self.poke(Value::Bond);
                    self.urgent = true;
                }
            }
            SpeechAct::Tell { rumor, .. } => {
                self.believe(rumor, from);
                if rumor.subject != self.id {
                    self.person_mut(rumor.subject).heard_in(&rumor.claim, h.utterance);
                }
                if let (Some(a), true) = (from, to_me) {
                    // News I agreed to pay for has been delivered.
                    if let Some(d) = self.talk.deals.iter_mut().find(|d| d.with == a && d.theirs == Good::News) {
                        d.they_gave = true;
                    }
                    self.take_news_due(a);
                }
            }
            SpeechAct::Ask { plan, role, target } => {
                let (Some(a), true) = (from, to_me) else { return };
                if *target == self.id {
                    return;
                }
                self.push_inbox(Incoming { utt: h.utterance, from: a, kind: InKind::Ask { plan: *plan, role: role.clone(), target: *target }, at: now });
                self.poke(Value::Bond);
                self.urgent = true;
            }
            SpeechAct::Pledge { deed, cond } => {
                if let (Some(a), false, Some(b), Deed::Strike { at: Whom::WhoeverStrikesYou }) = (from, to_me, h.speech.to, deed) {
                    // A promise made in front of me is remembered by me too.
                    if self.talk.heard_pledges.len() >= 4 {
                        self.talk.heard_pledges.remove(0);
                    }
                    self.talk.heard_pledges.push((a, b, now));
                }
                let (Some(a), true) = (from, to_me) else { return };
                let p = self.person_mut(a);
                if p.pledges.len() < 4 {
                    p.pledges.push(PledgeMem { theirs: true, deed: *deed, cond: *cond, at: now, due: 0 });
                }
                p.shift_trust(0.05);
            }
        }
    }

    fn push_inbox(&mut self, m: Incoming) {
        self.talk.inbox.retain(|x| x.from != m.from);
        if self.talk.inbox.len() >= 3 {
            self.talk.inbox.remove(0);
        }
        self.talk.inbox.push(m);
    }
}

/// How much a statement is worth telling, apart from how sure the teller is of it.
fn grip(c: &Claim) -> f32 {
    match c {
        Claim::Deed { kind: DeedKind::Killed, .. } => 3.0,
        Claim::Deed { kind: DeedKind::Beat | DeedKind::Robbed | DeedKind::Tricked | DeedKind::BrokeWord | DeedKind::SmashedMachine, .. } => 1.6,
        _ => 1.0,
    }
}
