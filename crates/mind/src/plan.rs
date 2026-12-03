//! Plans. Anyone may think one up: a person who believes at least two others would do as asked, and whose
//! picture of someone has materially changed, puts the question to the slow source. A plan is nothing but
//! parts handed out by asking, face to face; each one asked decides through their own arbitration. A part
//! taken is a standing intent that waits for its moment, judged ahead of time from where the target is
//! believed to be and what they are known to do.

use crate::talk::JobTag;
use crate::Mind;
use contract::*;
use serde::{Deserialize, Serialize};

/// A part I have agreed to take.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Standing {
    pub plan: u64,
    pub role: Role,
    pub target: AgentId,
    pub asked_by: AgentId,
    pub since: Tick,
    pub expires: Tick,
    /// The value that carried the yes.
    pub serves: Value,
    pub sprung: bool,
    pub phase: u8,
}

/// A plan of my own making.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MyPlan {
    pub plan: Plan,
    pub made: Tick,
    /// (who, when asked or 0, what they said)
    pub asked: Vec<(AgentId, Tick, Option<bool>)>,
    pub sprung: bool,
    pub line_said: bool,
    pub expires: Tick,
    pub provisional: bool,
    /// The value this plan was thought up for.
    pub motive: Value,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PlanState {
    pub mine: Option<MyPlan>,
    /// A plan being thought about: (job, target).
    pub job: Option<(u64, AgentId)>,
    pub role: Option<Standing>,
    pub history: Vec<(AgentId, PlanMemory)>,
    /// What my picture of each person looked like when I last planned around it.
    pub views: Vec<(AgentId, u64)>,
    pub signal_at: Tick,
    pub last_try: Tick,
}

impl PlanState {
    pub fn target(&self) -> Option<AgentId> {
        self.mine.as_ref().map(|m| m.plan.target).or(self.role.as_ref().map(|r| r.target))
    }

    /// The part I still have to put to `id`, if any: (plan, role, target).
    pub fn part_for(&self, id: AgentId) -> Option<(u64, Role, AgentId)> {
        let m = self.mine.as_ref()?;
        let open = m.asked.iter().any(|(a, at, ans)| *a == id && *at == 0 && ans.is_none());
        if !open {
            return None;
        }
        let role = m.plan.assignments.iter().find(|(a, _)| *a == id).map(|(_, r)| r.clone())?;
        Some((m.plan.id, role, m.plan.target))
    }

    /// The plan's own line, said once as it closes on its target.
    pub fn take_line(&mut self, about: Option<AgentId>) -> Option<String> {
        let m = self.mine.as_mut()?;
        if m.line_said || Some(m.plan.target) != about || m.plan.line.is_empty() {
            return None;
        }
        m.line_said = true;
        Some(m.plan.line.clone())
    }
}

fn mix(h: u64, x: u64) -> u64 {
    (h ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(23)
}

impl Mind {
    /// A fingerprint of what I believe about someone that a plan could be built on.
    fn view_of(&self, id: AgentId) -> (u64, bool) {
        let Some(p) = self.person(id) else { return (0, false) };
        let mut h = 0u64;
        let mut material = false;
        if let Some(s) = p.best_pattern().filter(|s| s.conditioned()) {
            let pat = s.pattern();
            h = mix(h, format!("{:?}", pat).bytes().fold(7u64, |a, b| mix(a, b as u64)));
            material = true;
        }
        if p.has_cash {
            h = mix(h, 0xCA5);
            material = true;
        }
        if self.lost_key.is_some_and(|k| p.keys.contains(&k)) {
            h = mix(h, 0x4E7);
            material = true;
        }
        (h, material)
    }

    /// Slow bookkeeping for plans: endings, and whether there is now something worth planning.
    pub(crate) fn check_plans(&mut self) {
        let now = self.now;
        if self.plans.role.as_ref().is_some_and(|r| now >= r.expires || (r.sprung && now.saturating_sub(r.since) > secs(20.0) && self.person(r.target).is_none_or(|p| p.down() || !p.alive() || !p.located))) {
            self.plans.role = None;
        }
        if let Some(m) = &self.plans.mine {
            let over = now >= m.expires || self.person(m.plan.target).is_none_or(|p| !p.alive()) || (m.sprung && now.saturating_sub(m.made) > secs(30.0));
            if over {
                let zh = self.params.lang == Lang::Zh;
                let fell = self.person(m.plan.target).is_some_and(|p| p.down() || !p.alive());
                let went = match (m.sprung, fell, zh) {
                    (true, true, true) => "收了网，人倒了",
                    (true, false, true) => "收了网，人没倒",
                    (false, _, true) => "没等到机会",
                    (true, true, false) => "it was sprung and the target went down",
                    (true, false, false) => "it was sprung and the target stayed up",
                    (false, _, false) => "the moment never came",
                };
                let mem = PlanMemory { roles: m.plan.assignments.iter().map(|(_, r)| r.kind()).collect(), exploited: m.plan.exploits.clone(), went: went.to_string() };
                let target = m.plan.target;
                if self.plans.history.len() >= 6 {
                    self.plans.history.remove(0);
                }
                self.plans.history.push((target, mem));
                self.plans.mine = None;
            }
        }
        let lately = self.plans.last_try != 0 && now.saturating_sub(self.plans.last_try) < secs(20.0);
        if self.plans.mine.is_some() || self.plans.job.is_some() || lately {
            return;
        }
        // Would at least two people do as I ask? Judged from my own ledger only.
        let followers = self.people.iter().filter(|p| p.would_follow()).count();
        if followers < 2 {
            return;
        }
        // Someone my picture of whom has changed in a way a plan could use.
        let mut pick: Option<(f32, AgentId, u64)> = None;
        for p in &self.people {
            if !p.alive() || self.tied(p) || p.would_follow() {
                continue;
            }
            let holds_key = self.lost_key.is_some_and(|k| p.keys.contains(&k));
            let weight = p.resent + p.fear + if holds_key { 2.0 } else { 0.0 } + if p.has_cash { 0.5 } else { 0.0 };
            if weight < 0.6 {
                continue;
            }
            let (sig, material) = self.view_of(p.id);
            let seen = self.plans.views.iter().find(|v| v.0 == p.id).map(|v| v.1);
            if material && seen != Some(sig) && pick.is_none_or(|b| weight > b.0) {
                pick = Some((weight, p.id, sig));
            }
        }
        let Some((_, target, sig)) = pick else { return };
        self.plans.last_try = now;
        self.plans.views.retain(|v| v.0 != target);
        self.plans.views.push((target, sig));
        let job_id = self.next_id();
        self.plans.job = Some((job_id, target));
        self.talk.jobs.push((job_id, JobTag::Plan(target)));
        let job = self.plan_job(job_id, target);
        self.jobs.push(job);
    }

    fn plan_job(&self, job_id: u64, target: AgentId) -> DeliberationJob {
        let lang = self.params.lang;
        let zh = lang == Lang::Zh;
        let who = self.call(target);
        let mut dossier = Vec::new();
        let mut patterns = Vec::new();
        if let Some(p) = self.person(target) {
            for h in p.held.iter().filter(|h| h.weight >= 0.3) {
                let said = claim_words(&who, &h.claim, lang);
                // Hearsay is filed under whoever it was had from, so the plan's line can name them.
                dossier.push(match h.from.filter(|a| !h.firsthand && *a != HEARSAY) {
                    Some(a) if zh => format!("听{}说，{}", self.call(a), said),
                    Some(a) => format!("heard from {} that {}", self.call(a), said),
                    None => said,
                });
            }
            let pw = self.power(p);
            dossier.push(
                match (pw > 1.2, pw < 0.8, zh) {
                    (true, _, true) => "比我能打",
                    (_, true, true) => "打不过我",
                    (_, _, true) => "跟我差不多",
                    (true, _, false) => "stronger than me",
                    (_, true, false) => "weaker than me",
                    (_, _, false) => "about my match",
                }
                .to_string(),
            );
            if p.has_cash {
                dossier.push(claim_words(&who, &Claim::Carries(ItemKind::Cash), lang));
            }
            if self.lost_key.is_some_and(|k| p.keys.contains(&k)) {
                dossier.push(if zh { "我的钥匙在他身上".to_string() } else { "is wearing my key".to_string() });
            }
            let mut ps: Vec<(Pattern, f32)> = p.pats.iter().filter(|s| s.confident() && s.n + s.grip >= 2.0).map(|s| (s.pattern(), s.conf())).collect();
            ps.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            ps.truncate(5);
            patterns = ps;
        }
        let roster = self
            .people
            .iter()
            .filter(|p| p.would_follow() && p.id != target)
            .take(5)
            .map(|p| {
                let note = match (p.body, p.armed_with().is_some(), zh) {
                    (Some(BodyType::Heavy), _, true) => "大个子",
                    (_, true, true) => "手里有家伙",
                    (Some(BodyType::Light), _, true) => "腿快",
                    (_, _, true) => "靠得住",
                    (Some(BodyType::Heavy), _, false) => "big",
                    (_, true, false) => "armed",
                    (Some(BodyType::Light), _, false) => "quick on their feet",
                    (_, _, false) => "has done as I asked before",
                };
                RosterEntry { agent: p.id, name: self.call(p.id), note: note.to_string() }
            })
            .collect();
        let around = self.person(target).filter(|p| p.located).map(|p| p.pos).unwrap_or(self.me.pos);
        let mut places: Vec<&crate::belief::Place> = self.places.iter().filter(|pl| pl.kind != FixtureKind::Gate && pl.kind != FixtureKind::Stash).collect();
        places.sort_by(|a, b| a.pos.dist(around).total_cmp(&b.pos.dist(around)).then(a.id.cmp(&b.id)));
        let terrain = places
            .into_iter()
            .take(8)
            .map(|pl| TerrainNote { fixture: pl.id, what: format!("{} ({})", fixture_name(pl.kind, lang), ctx_words(CtxAtom::Block(block_of(pl.pos.x)), lang)) })
            .collect();
        let history = self.plans.history.iter().filter(|h| h.0 == target).map(|h| h.1.clone()).collect();
        DeliberationJob::Plan { job_id, planner: self.sheet(), target, dossier, patterns, roster, terrain, history }
    }

    /// A plan came back. It is kept only if it concerns the person asked about and people I actually know.
    pub(crate) fn adopt_plan(&mut self, target: AgentId, mut plan: Plan, source: MindSource, provisional: bool) {
        let now = self.now;
        if !provisional {
            self.plans.job = None;
        }
        // A later, better version replaces a stand-in only while nobody has been asked yet.
        if self.plans.mine.as_ref().is_some_and(|m| !m.provisional || m.asked.iter().any(|a| a.1 != 0)) {
            return;
        }
        plan.target = target;
        plan.planner = self.id;
        plan.assignments.retain(|(a, _)| *a == self.id || (*a != target && self.person(*a).is_some_and(|p| p.alive())));
        if plan.assignments.is_empty() {
            return;
        }
        let expires = now + self.params.day_ticks / 2;
        if let Some((_, role)) = plan.assignments.iter().find(|(a, _)| *a == self.id) {
            self.plans.role = Some(Standing { plan: plan.id, role: role.clone(), target, asked_by: self.id, since: now, expires, serves: Value::Revenge, sprung: false, phase: 0 });
        }
        let asked = plan.assignments.iter().filter(|(a, _)| *a != self.id).map(|(a, _)| (*a, 0, None)).collect();
        self.ev.push(MindEvent::PlanMade { plan: plan.clone(), source });
        let motive = match self.person(target) {
            Some(p) if p.revenge_live || p.resent >= self.k.revenge_off => Value::Revenge,
            Some(p) if p.has_cash || self.lost_key.is_some_and(|k| p.keys.contains(&k)) => Value::Wealth,
            _ => Value::Survive,
        };
        self.plans.mine = Some(MyPlan { plan, made: now, asked, sprung: false, line_said: false, expires, provisional, motive });
        self.urgent = true;
    }

    pub(crate) fn plan_asked(&mut self, t: AgentId) {
        let now = self.now;
        if let Some(m) = self.plans.mine.as_mut() {
            for a in m.asked.iter_mut().filter(|a| a.0 == t) {
                a.1 = now;
            }
        }
    }

    pub(crate) fn plan_answer(&mut self, a: AgentId, yes: bool) {
        if let Some(m) = self.plans.mine.as_mut() {
            for x in m.asked.iter_mut().filter(|x| x.0 == a && x.1 != 0) {
                x.2 = Some(yes);
            }
        }
    }

    /// One of those I asked has struck the target: the plan is closing. Say its line.
    pub(crate) fn plan_hit(&mut self, by: AgentId, on: AgentId) {
        let now = self.now;
        let Some(m) = self.plans.mine.as_mut() else { return };
        if m.sprung || m.plan.target != on || !m.plan.assignments.iter().any(|(a, _)| *a == by) {
            return;
        }
        m.sprung = true;
        let plan = m.plan.id;
        self.ev.push(MindEvent::PlanSprung { plan });
        self.talk.queue(BarkTag::Sprung, Some(on), now);
    }
}
