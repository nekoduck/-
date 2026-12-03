//! The body at the keyboard. This turns `PlayerInput` into one ordinary `Action` per tick and keeps what
//! that body has seen and heard, for the HUD. The world is never told that this body is steered, and
//! neither is any mind: everything goes out through the same ten verbs and the same speech acts.

use crate::words::*;
use contract::*;
use mind::Mind;
use serde::{Deserialize, Serialize};
use truth::{EventKind, Fx, FxView, GameOver, LedgerEvent, PlayerInput, Press, Proposition, SayOption, TalkLine, TieKind, TieView};
use world::{Visibility, World};

/// How long something said to the player can still be answered (the asker stops waiting about then).
pub const PROPOSAL_TICKS: Tick = 240;
/// A key pressed while the body is busy is acted on if the body comes free within this long.
const BUFFER_TICKS: Tick = 12;
const NOTICE_TICKS: Tick = 75;
const PROMPT_TICKS: Tick = 270;
const TALK_LINES: usize = 14;
/// With no choice made, the ring sits on the nearest person in front within this distance.
const AUTO_TARGET_RANGE: f32 = 420.0;
/// A chosen target that slips out of view keeps the ring this long.
const RING_GRACE: Tick = 30;
const SAY_MENU_MAX: usize = 9;
/// A blow given or taken this recently makes the say menu lead with what a fight calls for.
const TENSE_TICKS: Tick = 150;

// First-time hints, one bit each.
const HINT_HUNGRY: u32 = 1;
const HINT_GRAB: u32 = 1 << 1;
const HINT_ASKED: u32 = 1 << 2;
const HINT_FALLEN: u32 = 1 << 3;
const HINT_MACHINE: u32 = 1 << 4;
const HINT_GATE: u32 = 1 << 5;
const HINT_REST: u32 = 1 << 6;
const HINT_BOX: u32 = 1 << 7;
const HINT_WEAPON: u32 = 1 << 8;
const HINT_START: u32 = 1 << 9;
const HINT_BACK: u32 = 1 << 10;

/// Something said to the player that can still be answered.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub utterance: u64,
    pub from: AgentId,
    pub kind: SpeechKind,
    /// What is demanded (a demand), or what they put up (an offer, or my own offer they agreed to).
    pub good: Option<Good>,
    /// What they want from me in return.
    pub want: Option<Good>,
    pub text: Option<String>,
    pub at: Tick,
}

impl Pending {
    /// What handing over would settle it.
    pub(crate) fn owed(&self) -> Option<Good> {
        match self.kind {
            SpeechKind::Demand => self.good,
            SpeechKind::Offer | SpeechKind::Accept => self.want,
            _ => None,
        }
    }
    pub(crate) fn answerable(&self) -> bool {
        matches!(self.kind, SpeechKind::Demand | SpeechKind::Offer | SpeechKind::Ask)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MenuEntry {
    pub kind: SpeechKind,
    pub label: String,
    pub speech: Speech,
}

/// Something the player's body heard or saw that it could pass on.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Story {
    rumor: Rumor,
    heard_in: Option<u64>,
    from: Option<AgentId>,
}

/// What the player's body has in fact done, from the ledger.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Deeds {
    hits: u32,
    from_behind: u32,
    on_bending: u32,
    downed: u32,
    killed: u32,
    robbed: u32,
    fed: u32,
    paid: u32,
    smashed: u32,
    taken: [u32; 7],
    said: [u32; 13],
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct FixtureMemory {
    /// What was last seen inside, today.
    stock: Option<u32>,
    broken: bool,
    /// As of the last look: a shadow in the doorway, or the box standing open.
    tell: bool,
}

enum Try {
    Do(Action),
    /// The body is busy: keep the key press for a moment.
    Wait,
    /// Nothing to do it with: forget the key press.
    Skip,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub arrived: Tick,
    /// The person the player put the ring on with Tab, and when they were last in view.
    ring: Option<(AgentId, Tick)>,
    pub target: Option<AgentId>,
    buffered: Option<(Press, Tick)>,
    said_at: Option<Tick>,
    scratch: Percepts,
    pub pending: Vec<Pending>,
    pub menu: Vec<MenuEntry>,
    pub grab_hint: Option<String>,
    pub talk: Vec<TalkLine>,
    /// Utterances the body heard lately (their bubbles may be drawn).
    heard_lately: Vec<(u64, Tick)>,
    stories: Vec<Story>,
    pub said_of_me: Vec<String>,
    pub did_in_fact: Vec<String>,
    /// The claims behind `said_of_me` heard this run, with the row each sits in.
    said_claims: Vec<(usize, Claim)>,
    deeds: Deeds,
    facts_stale: bool,
    offers_heard: Vec<(u64, Good, Good, Tick)>,
    pub prices: Vec<(String, String)>,
    /// (giver, receiver, times seen, last good, when)
    gifts_seen: Vec<(AgentId, AgentId, u32, Good, Tick)>,
    hits_seen: Vec<(AgentId, AgentId, Tick)>,
    backs_seen: Vec<(AgentId, AgentId, u32)>,
    fears_seen: Vec<(AgentId, AgentId, u32)>,
    hinted: u32,
    prompts: Vec<(String, Tick)>,
    /// Shown for as long as the body lies knocked out: why it cannot rise, and what it can still do.
    flat_note: Option<String>,
    my_offer: Option<(AgentId, Good, Good, Tick)>,
    pub(crate) hit_by: Option<(AgentId, Tick)>,
    struck: Vec<(AgentId, Tick)>,
    pub(crate) fight_at: Option<Tick>,
    plan_seq: u32,
    fixtures: Vec<FixtureMemory>,
    pub nickname: Option<String>,
    street_sayings: Vec<(String, u32)>,
    omen: Option<String>,
    pub over: Option<GameOver>,
    pub epilogue: Vec<String>,
    pub epilogue_due: bool,
}

fn you(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "你",
        Lang::En => "the newcomer",
    }
}

fn kind_index(k: ItemKind) -> usize {
    ItemKind::ALL.iter().position(|x| *x == k).unwrap_or(0)
}

fn speech_index(k: SpeechKind) -> usize {
    SpeechKind::ALL.iter().position(|x| *x == k).unwrap_or(0)
}

/// Two claims are the same saying when they say the same kind of thing (how many times is a detail).
fn same_saying(a: &Claim, b: &Claim) -> bool {
    match (a, b) {
        (Claim::Deed { kind: x, .. }, Claim::Deed { kind: y, .. }) => x == y,
        (x, y) => x == y,
    }
}

/// Whether hands are in the middle of something that stops them giving, dropping or using.
fn hands_busy(d: Doing) -> bool {
    matches!(d, Doing::WindingUp | Doing::WindingUpHeavy | Doing::Striking | Doing::Recovering | Doing::Bending | Doing::Eating | Doing::Reeling | Doing::Airborne)
}

impl Player {
    pub fn new(now: Tick, n_fixtures: usize) -> Player {
        Player {
            arrived: now,
            ring: None,
            target: None,
            buffered: None,
            said_at: None,
            scratch: Percepts::default(),
            pending: Vec::new(),
            menu: Vec::new(),
            grab_hint: None,
            talk: Vec::new(),
            heard_lately: Vec::new(),
            stories: Vec::new(),
            said_of_me: Vec::new(),
            did_in_fact: Vec::new(),
            said_claims: Vec::new(),
            deeds: Deeds::default(),
            facts_stale: false,
            offers_heard: Vec::new(),
            prices: Vec::new(),
            gifts_seen: Vec::new(),
            hits_seen: Vec::new(),
            backs_seen: Vec::new(),
            fears_seen: Vec::new(),
            hinted: 0,
            prompts: Vec::new(),
            flat_note: None,
            my_offer: None,
            hit_by: None,
            struck: Vec::new(),
            fight_at: None,
            plan_seq: 0,
            fixtures: vec![FixtureMemory::default(); n_fixtures],
            nickname: None,
            street_sayings: Vec::new(),
            omen: None,
            over: None,
            epilogue: Vec::new(),
            epilogue_due: false,
        }
    }

    /// What the street already says, for the card shown before the player walks in.
    pub fn open_card(&mut self, lang: Lang) {
        self.said_of_me = self.street_sayings.iter().take(3).map(|s| s.0.clone()).collect();
        self.did_in_fact = self.said_of_me.iter().map(|_| tx(lang, "（上一回留下的话）", "(left over from last time)")).collect();
        self.epilogue = self.omen.iter().cloned().collect();
    }

    // ---- what the body can see ----

    pub fn sees_body(&self, world: &World, id: AgentId) -> bool {
        id == PLAYER || world.visibility(PLAYER, id) != Visibility::Unseen
    }

    /// Whether a spot is in view: ahead and within sight, or close behind. `close` things need reading distance.
    pub fn sees_spot(me: &SelfSense, pos: Vec2, close: bool) -> bool {
        let d = me.pos.dist(pos);
        let ahead = (pos.x - me.pos.x) * me.facing >= 0.0 && d <= me.sight;
        if close {
            ahead && d <= READ_HANDS
        } else {
            ahead || d <= me.rear_sense
        }
    }

    /// People the ring can sit on: alive, in view and near enough to tell who they are. Nearest first.
    pub(crate) fn candidates(&self, world: &World, me: &SelfSense) -> Vec<(f32, AgentId)> {
        let mut v: Vec<(f32, AgentId)> = world
            .bodies()
            .iter()
            .filter(|b| b.id != PLAYER && b.alive && !b.left && world.visibility(PLAYER, b.id) == Visibility::Recognised)
            .map(|b| (me.pos.dist(b.pos), b.id))
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        v
    }

    fn resolve_target(&mut self, world: &World, me: &SelfSense) {
        let now = world.tick();
        let seen = self.candidates(world, me);
        if let Some((id, last)) = self.ring {
            let here = world.body(id).is_some_and(|b| b.alive && !b.left);
            if seen.iter().any(|c| c.1 == id) {
                self.ring = Some((id, now));
            } else if !here || now.saturating_sub(last) > RING_GRACE {
                self.ring = None;
            }
        }
        self.target = self.ring.map(|r| r.0).or_else(|| seen.first().filter(|c| c.0 <= AUTO_TARGET_RANGE).map(|c| c.1));
    }

    /// Tab: the ring moves to the next person in view, nearest first, and round again.
    fn cycle_target(&mut self, world: &World, me: &SelfSense) {
        let seen = self.candidates(world, me);
        let next = match self.target.and_then(|t| seen.iter().position(|c| c.1 == t)) {
            Some(i) => seen.get((i + 1) % seen.len()),
            None => seen.first(),
        };
        self.ring = next.map(|c| (c.1, world.tick()));
        self.target = self.ring.map(|r| r.0).or(self.target);
    }

    // ---- one action per tick ----

    /// Turn what the keyboard asks into this tick's action.
    pub fn act(&mut self, world: &World, input: &PlayerInput) -> Action {
        let now = world.tick();
        let me = world.self_sense(PLAYER);
        self.resolve_target(world, &me);
        let mut press = input.press;
        if press == Some(Press::CycleTarget) {
            self.cycle_target(world, &me);
            press = None;
        }
        match press {
            Some(_) => self.buffered = None,
            None => {
                self.buffered = self.buffered.filter(|b| now.saturating_sub(b.1) <= BUFFER_TICKS);
                press = self.buffered.map(|b| b.0);
            }
        }
        if let Some(p) = press {
            match self.try_press(p, world, &me) {
                Try::Do(action) => {
                    self.buffered = None;
                    return action;
                }
                Try::Wait => {
                    if self.buffered.is_none() {
                        self.buffered = Some((p, now));
                    }
                }
                Try::Skip => self.buffered = None,
            }
        }
        if input.guard {
            return Action::Guard;
        }
        if input.dir.len() > 0.1 {
            return Action::Move { dx: input.dir.x, dy: input.dir.y, run: input.run };
        }
        Action::Idle
    }

    fn try_press(&mut self, p: Press, world: &World, me: &SelfSense) -> Try {
        let now = world.tick();
        let busy = hands_busy(me.doing);
        match p {
            Press::Jump => {
                if me.free {
                    Try::Do(Action::Jump)
                } else {
                    Try::Wait
                }
            }
            Press::Light | Press::Heavy => {
                let heavy = p == Press::Heavy;
                if me.doing == Doing::Airborne {
                    // In the air any strike is the air strike.
                    return Try::Do(Action::Strike { heavy, at: None });
                }
                if !me.free {
                    return Try::Wait;
                }
                Try::Do(Action::Strike { heavy, at: self.aim(world, me, heavy) })
            }
            Press::Grab => {
                if !me.free {
                    Try::Wait
                } else if world.grab_preview(PLAYER).is_some() {
                    Try::Do(Action::Grab { from: GrabFrom::Nearest })
                } else {
                    Try::Skip
                }
            }
            Press::Drop => {
                if busy {
                    return Try::Wait;
                }
                let own_box = self.own_box_in_reach(world, me);
                match (me.held, own_box) {
                    (Some(c), Some(f)) if c.kind != ItemKind::Key => Try::Do(Action::Drop { what: Carry::Hand, into: Some(f) }),
                    (Some(_), _) => Try::Do(Action::Drop { what: Carry::Hand, into: None }),
                    (None, Some(f)) if me.cash > 0 => Try::Do(Action::Drop { what: Carry::Cash(me.cash), into: Some(f) }),
                    (None, _) if !me.pouch.is_empty() => Try::Do(Action::Drop { what: Carry::Pouch(0), into: None }),
                    _ => Try::Skip,
                }
            }
            Press::Use => {
                if busy {
                    return Try::Wait;
                }
                let slot = |k: ItemKind| {
                    if me.held.is_some_and(|c| c.kind == k) {
                        Some(Carry::Hand)
                    } else {
                        me.pouch.iter().position(|c| c.kind == k).map(|i| Carry::Pouch(i as u8))
                    }
                };
                let hurt = me.condition >= Condition::Hurt;
                let what = slot(ItemKind::Medkit)
                    .filter(|_| hurt)
                    .or_else(|| slot(ItemKind::Food))
                    .or_else(|| slot(ItemKind::Scraps))
                    .or_else(|| slot(ItemKind::Medkit).filter(|_| me.condition > Condition::Fresh));
                match what {
                    Some(what) => Try::Do(Action::Use { what }),
                    None => Try::Skip,
                }
            }
            Press::UseSlot(k) => {
                if busy {
                    Try::Wait
                } else if (k as usize) < me.pouch.len() {
                    Try::Do(Action::Use { what: Carry::Pouch(k) })
                } else {
                    Try::Skip
                }
            }
            Press::Give => {
                if busy {
                    return Try::Wait;
                }
                // What was asked for, newest first; else what is in the hand, to whoever the ring is on.
                let asked = self.pending.iter().rev().find_map(|p| p.owed().and_then(|g| carry_for(me, g)).map(|c| (p.from, c)));
                match (asked, self.target, me.held) {
                    (Some((to, what)), _, _) => Try::Do(Action::Give { to, what }),
                    (None, Some(to), Some(_)) => Try::Do(Action::Give { to, what: Carry::Hand }),
                    _ => Try::Skip,
                }
            }
            Press::GiveCoin => {
                if busy {
                    return Try::Wait;
                }
                match self.target {
                    Some(to) if me.cash > 0 => Try::Do(Action::Give { to, what: Carry::Cash(1) }),
                    _ => Try::Skip,
                }
            }
            Press::CycleTarget => Try::Skip,
            Press::Say(i) => {
                let Some(entry) = self.menu.get(i as usize) else { return Try::Skip };
                if self.said_at.is_some_and(|t| now < t + SAY_TICKS) {
                    return Try::Wait;
                }
                Try::Do(Action::Say { speech: entry.speech.clone() })
            }
        }
    }

    /// What a strike is aimed at. A heavy blow with nobody standing in its arc goes for a fallen body
    /// in reach, else for a machine in reach, by name; otherwise the ring decides among those in the arc.
    fn aim(&self, world: &World, me: &SelfSense, heavy: bool) -> Option<Target> {
        let weapon = me.held.filter(|c| c.kind.is_weapon()).map(|c| c.kind);
        let reach = body_spec(me.body).reach + strike_spec(heavy, weapon).reach_bonus;
        let in_arc = |p: Vec2| {
            let along = (p.x - me.pos.x) * me.facing;
            along >= -world::ARC_BACK && along <= reach && (p.y - me.pos.y).abs() <= LANE_TOLERANCE
        };
        let others = || world.bodies().iter().filter(|b| b.id != PLAYER && b.alive && !b.left && in_arc(b.pos));
        if heavy && !others().any(|b| b.posture != Posture::Down) {
            let nearest = |a: &&world::BodyTruth, b: &&world::BodyTruth| me.pos.dist(a.pos).total_cmp(&me.pos.dist(b.pos)).then(a.id.cmp(&b.id));
            if let Some(b) = others().filter(|b| b.posture == Posture::Down).min_by(nearest) {
                return Some(Target::Agent(b.id));
            }
            if let Some(f) = self.machine_in_reach(world, me, reach) {
                return Some(Target::Fixture(f));
            }
        }
        self.target.map(Target::Agent)
    }

    fn machine_in_reach(&self, world: &World, me: &SelfSense, reach: f32) -> Option<FixtureId> {
        world
            .fixtures()
            .iter()
            .filter(|f| matches!(f.kind, FixtureKind::Vending | FixtureKind::Dumpster | FixtureKind::ClinicBox))
            .map(|f| (me.pos.dist(f.pos), f.id))
            .filter(|c| c.0 <= reach + world::FIXTURE_PAD)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|c| c.1)
    }

    fn own_box_in_reach(&self, world: &World, me: &SelfSense) -> Option<FixtureId> {
        let keys: Vec<FixtureId> = me.held.iter().chain(me.pouch.iter()).filter(|c| c.kind == ItemKind::Key).filter_map(|c| c.opens).collect();
        world.fixtures().iter().find(|f| keys.contains(&f.id) && me.pos.dist(f.pos) <= GRAB_REACH).map(|f| f.id)
    }

    // ---- taking in the street ----

    /// One look around, on the same cadence as everyone's: what was said in earshot and done in plain sight.
    pub fn look(&mut self, world: &World, lang: Lang, salt: u64) {
        let mut look = std::mem::take(&mut self.scratch);
        world.percepts_into(PLAYER, &mut look);
        let now = look.tick;
        let name = |id: AgentId| if id == PLAYER { you(lang).to_string() } else { agent_name(salt, id, lang) };
        for h in &look.heard {
            if h.from == Some(PLAYER) {
                continue;
            }
            self.heard_lately.push((h.utterance, now));
            self.hear(h, now, &name, lang);
        }
        for s in &look.witnessed {
            self.witness(&s.event, s.pos, now, lang);
        }
        for mem in self.fixtures.iter_mut() {
            mem.tell = false;
        }
        for f in &look.fixtures {
            let (Some(mem), Some(truth)) = (self.fixtures.get_mut(f.id.0 as usize - 1), world.fixtures().get(f.id.0 as usize - 1)) else { continue };
            mem.broken = f.broken;
            mem.tell = f.tell;
            if f.stock != StockHint::Unknown {
                // Close enough to look inside: the count is plain to see.
                mem.stock = Some(truth.stock + if truth.kind == FixtureKind::Stash { truth.cash } else { 0 });
            }
        }
        self.scratch = look;
    }

    fn hear(&mut self, h: &Heard, now: Tick, name: &dyn Fn(AgentId) -> String, lang: Lang) {
        let act = &h.speech.act;
        let speaker = h.from.map(name).unwrap_or_else(|| tx(lang, "有人", "someone"));
        let about_me = matches!(act, SpeechAct::Tell { rumor, .. } if rumor.subject == PLAYER) || matches!(act, SpeechAct::Warn { about } if *about == PLAYER);
        let meaning = speech_words(act, name, lang);
        let text = match (act, &h.speech.text) {
            (SpeechAct::Bark, Some(line)) => Some(line.clone()),
            (SpeechAct::Bark, None) => None,
            (SpeechAct::Tell { .. }, _) => Some(meaning.clone()),
            (_, Some(line)) => Some(format!("{line}（{meaning}）")),
            (_, None) => Some(meaning.clone()),
        };
        if let Some(text) = text {
            if self.talk.len() >= TALK_LINES {
                self.talk.remove(0);
            }
            self.talk.push(TalkLine { tick: now, speaker, text, about_me, offscreen: h.from.is_none() });
        }
        match act {
            SpeechAct::Tell { rumor, .. } => {
                if rumor.subject == PLAYER {
                    self.note_said_of_me(&rumor.claim, lang);
                } else {
                    self.keep_story(Story { rumor: rumor.clone(), heard_in: Some(h.utterance), from: h.from });
                }
            }
            SpeechAct::Offer { give, want } => {
                self.offers_heard.retain(|o| now.saturating_sub(o.3) < 600);
                self.offers_heard.push((h.utterance, *give, *want, now));
            }
            SpeechAct::Accept { re } => {
                if let Some(o) = self.offers_heard.iter().find(|o| o.0 == *re).copied() {
                    self.note_price(o.1, o.2, lang);
                }
            }
            SpeechAct::Yield => {
                if let (Some(a), Some(b)) = (h.from, h.speech.to) {
                    bump(&mut self.fears_seen, a, b);
                }
            }
            _ => {}
        }
        let (Some(from), true) = (h.from, h.addressed_to_me) else { return };
        let mut push = |kind: SpeechKind, good: Option<Good>, want: Option<Good>, text: Option<String>| {
            self.pending.retain(|p| !(p.from == from && p.kind == kind));
            self.pending.push(Pending { utterance: h.utterance, from, kind, good, want, text, at: now });
        };
        match act {
            SpeechAct::Demand { what } => push(SpeechKind::Demand, Some(*what), None, h.speech.text.clone()),
            SpeechAct::Offer { give, want } => push(SpeechKind::Offer, Some(*give), Some(*want), h.speech.text.clone()),
            SpeechAct::Ask { .. } | SpeechAct::Pledge { .. } => push(act.kind(), None, None, Some(meaning)),
            SpeechAct::Accept { .. } => {
                // They agreed to what I put to them: my half is now due, and F hands it over.
                if let Some((_, give, want, _)) = self.my_offer.filter(|o| o.0 == from && now.saturating_sub(o.3) < 2 * PROPOSAL_TICKS) {
                    self.my_offer = None;
                    push(SpeechKind::Accept, Some(want), Some(give), Some(tx(lang, "答应了：该你给了", "agreed: your half is due")));
                }
            }
            _ => {}
        }
    }

    fn witness(&mut self, ev: &Witnessed, pos: Vec2, now: Tick, lang: Lang) {
        let block = block_of(pos.x);
        let deed = |kind: DeedKind| Claim::Deed { kind, count: 1, block };
        let seen = |subject: AgentId, claim: Claim| Story { rumor: Rumor { subject, claim, strength: 0.8, firsthand: true, said_to_come_from: None }, heard_in: None, from: None };
        match ev {
            Witnessed::Gave { by: Some(a), to: Some(b), what } => {
                // A hand-over answered by one coming back is a swap: that is all a going rate is.
                let back = self.gifts_seen.iter().find(|g| g.0 == *b && g.1 == *a && now.saturating_sub(g.4) < 600).map(|g| g.3);
                if let Some(back) = back {
                    self.note_price(back, *what, lang);
                }
                match self.gifts_seen.iter_mut().find(|g| g.0 == *a && g.1 == *b) {
                    Some(g) => *g = (*a, *b, g.2 + 1, *what, now),
                    None => self.gifts_seen.push((*a, *b, 1, *what, now)),
                }
                if *a != PLAYER {
                    let kind = if matches!(what, Good::Cash(_)) { DeedKind::Paid } else { DeedKind::Fed };
                    self.keep_story(seen(*a, deed(kind)));
                }
            }
            Witnessed::Hit { by: Some(c), on: Some(a), .. } => {
                self.hits_seen.retain(|h| now.saturating_sub(h.2) < TENSE_TICKS);
                // Someone hitting the one who just hit a third person has stepped in for that person.
                let helped = self.hits_seen.iter().find(|h| h.0 == *a && h.1 != *c).map(|h| h.1);
                let own_fight = self.hits_seen.iter().any(|h| (h.0 == *a && h.1 == *c) || (h.0 == *c && h.1 == *a));
                if let (Some(b), false) = (helped, own_fight) {
                    bump(&mut self.backs_seen, *c, b);
                }
                self.hits_seen.push((*c, *a, now));
                if *c != PLAYER {
                    self.keep_story(seen(*c, deed(DeedKind::Beat)));
                }
            }
            Witnessed::Finished { by: Some(c), .. } if *c != PLAYER => self.keep_story(seen(*c, deed(DeedKind::Killed))),
            Witnessed::Looted { by: Some(c), .. } if *c != PLAYER => self.keep_story(seen(*c, deed(DeedKind::Robbed))),
            Witnessed::BrokeOpen { by: Some(c), .. } if *c != PLAYER => self.keep_story(seen(*c, deed(DeedKind::SmashedMachine))),
            _ => {}
        }
    }

    fn keep_story(&mut self, s: Story) {
        if let Some(old) = self.stories.iter().position(|o| o.rumor.subject == s.rumor.subject && same_saying(&o.rumor.claim, &s.rumor.claim)) {
            let mut s = s;
            // Seen again: the tally grows.
            if let (Claim::Deed { count: new, .. }, Claim::Deed { count: before, .. }, true) = (&mut s.rumor.claim, &self.stories[old].rumor.claim, s.rumor.firsthand) {
                *new = before.saturating_add(1).min(9);
            }
            self.stories.remove(old);
            self.stories.push(s);
            return;
        }
        if self.stories.len() >= 12 {
            self.stories.remove(0);
        }
        self.stories.push(s);
    }

    fn note_price(&mut self, a: Good, b: Good, lang: Lang) {
        if matches!(a, Good::Nothing) || matches!(b, Good::Nothing) {
            return;
        }
        let pair = (good_words(a, lang), good_words(b, lang));
        self.prices.retain(|p| *p != pair);
        if self.prices.len() >= 4 {
            self.prices.remove(0);
        }
        self.prices.push(pair);
    }

    fn note_said_of_me(&mut self, claim: &Claim, lang: Lang) {
        let words = claim_words(you(lang), claim, lang);
        match self.said_claims.iter().position(|c| same_saying(&c.1, claim)) {
            Some(i) => {
                let row = self.said_claims[i].0;
                self.said_claims[i].1 = claim.clone();
                self.said_of_me[row] = words;
            }
            None => {
                self.said_claims.push((self.said_of_me.len(), claim.clone()));
                self.said_of_me.push(words);
                self.did_in_fact.push(String::new());
            }
        }
        self.facts_stale = true;
    }

    /// Beside each thing said of the player, what the ledger says the player did.
    fn fact_for(&self, claim: &Claim, world: &World, lang: Lang) -> String {
        let d = &self.deeds;
        let times = |n: u32, zh: &str, en: &str| match (n, lang) {
            (0, Lang::Zh) => format!("你没{zh}过"),
            (0, Lang::En) => format!("You never did {en}"),
            (n, Lang::Zh) => format!("你{zh}过 {n} 回"),
            (n, Lang::En) => format!("You did {en} {n} time(s)"),
        };
        let deed = |k: DeedKind| match k {
            DeedKind::Beat => times(d.hits, "打中人", "land a blow"),
            DeedKind::Killed => times(d.killed, "打死人", "strike someone dead"),
            DeedKind::Robbed => times(d.robbed, "搜倒地的人", "search the fallen"),
            DeedKind::Fed => times(d.fed, "给人东西", "hand someone a thing"),
            DeedKind::Paid => times(d.paid, "给人钱", "hand someone money"),
            DeedKind::SmashedMachine => times(d.smashed, "砸开机器", "break a machine open"),
            DeedKind::Ran => times(d.said[speech_index(SpeechKind::Yield)], "开口认输", "say you give up"),
            DeedKind::Warned => times(d.said[speech_index(SpeechKind::Warn)], "开口警告别人", "warn someone"),
            DeedKind::KeptWord | DeedKind::BrokeWord => times(d.said[speech_index(SpeechKind::Pledge)], "许诺", "make a promise"),
            DeedKind::Spared | DeedKind::Tricked | DeedKind::StoodBy => tx(lang, "账本上没有这一笔", "The ledger has no such entry"),
        };
        match claim {
            Claim::Deed { kind, .. } => deed(*kind),
            Claim::Does(p) => match p.does {
                ActAtom::Did(k) => deed(k),
                ActAtom::Said(k) => times(d.said[speech_index(k)], &format!("开口{}", speech_label(k, lang)), &format!("say a {}", speech_label(k, lang))),
                ActAtom::Takes(k) => times(d.taken[kind_index(k)], &format!("捡{}", item_name(k, lang)), &format!("pick up a {}", item_name(k, lang))),
                ActAtom::Strikes(Pick::FromBehind) => times(d.from_behind, "从背后打中人", "hit someone from behind"),
                ActAtom::Strikes(Pick::Bending) => times(d.on_bending, "趁人弯腰打中", "hit someone bending down"),
                ActAtom::Strikes(Pick::Fallen) => times(d.killed, "打死倒地的人", "strike a fallen body dead"),
                ActAtom::Strikes(_) => times(d.hits, "打中人", "land a blow"),
                ActAtom::Does(_) => tx(lang, "这是他们看出来的习惯", "A habit they think they have seen"),
            },
            Claim::Called(n) => match (&self.nickname, lang) {
                (Some(x), Lang::Zh) if x == n => "街上确实这么叫你".into(),
                (Some(x), Lang::En) if x == n => "The street does call you that".into(),
                (_, Lang::Zh) => "还没叫开".into(),
                (_, Lang::En) => "It has not caught on".into(),
            },
            Claim::IsWeak => {
                let health = world.body(PLAYER).map_or(0.0, |b| b.health);
                match lang {
                    Lang::Zh => format!("你的生命还有 {:.0}%", health * 100.0),
                    Lang::En => format!("Your health is at {:.0}%", health * 100.0),
                }
            }
            Claim::Carries(k) => {
                let me = world.self_sense(PLAYER);
                let has = if *k == ItemKind::Cash { me.cash > 0 } else { me.held.iter().chain(me.pouch.iter()).any(|c| c.kind == *k) };
                match (has, *k, lang) {
                    (_, ItemKind::Cash, Lang::Zh) => format!("你身上有 {} 枚硬币", me.cash),
                    (_, ItemKind::Cash, Lang::En) => format!("You carry {} coin(s)", me.cash),
                    (true, k, Lang::Zh) => format!("你身上确实有{}", item_name(k, lang)),
                    (true, k, Lang::En) => format!("You do carry a {}", item_name(k, lang)),
                    (false, k, Lang::Zh) => format!("你身上没有{}", item_name(k, lang)),
                    (false, k, Lang::En) => format!("You carry no {}", item_name(k, lang)),
                }
            }
            Claim::HasChanged => tx(lang, "这是他们的看法", "That is how it looks to them"),
        }
    }

    /// One ledger event: the player's own deeds, how its run ended, and why a key press did nothing.
    pub fn on_event(&mut self, e: &LedgerEvent, world: &World, lang: Lang) {
        match &e.kind {
            EventKind::Died { who, .. } if *who == PLAYER => self.end(GameOver::Died),
            EventKind::Left { who, .. } if *who == PLAYER => self.end(GameOver::ThroughTheGate),
            EventKind::Refused { by, verb, why } if *by == PLAYER => {
                let spent = world.self_sense(PLAYER).wind == Wind::Spent;
                if let Some(text) = refusal_notice(*verb, *why, spent, lang) {
                    self.prompts.retain(|p| p.0 != text);
                    self.prompts.push((text, e.tick + NOTICE_TICKS));
                }
            }
            EventKind::Said { by, speech, .. } if *by == PLAYER => {
                self.said_at = Some(e.tick);
                self.deeds.said[speech_index(speech.act.kind())] += 1;
                self.facts_stale = true;
                match (&speech.act, speech.to) {
                    (SpeechAct::Offer { give, want }, Some(to)) => self.my_offer = Some((to, *give, *want, e.tick)),
                    (SpeechAct::Refuse { re }, _) => self.pending.retain(|p| p.utterance != *re),
                    (SpeechAct::Accept { re }, _) => {
                        // Agreed to: nothing more to say about it. An offer agreed to stays, as a debt F pays.
                        self.pending.retain(|p| p.utterance != *re || p.owed().is_some());
                        for p in self.pending.iter_mut().filter(|p| p.utterance == *re) {
                            p.kind = SpeechKind::Accept;
                        }
                    }
                    (SpeechAct::Ask { .. }, _) => self.plan_seq += 1,
                    _ => {}
                }
            }
            EventKind::Gave { by, to, kind, .. } if *by == PLAYER => {
                if *kind == ItemKind::Cash {
                    self.deeds.paid += 1;
                } else {
                    self.deeds.fed += 1;
                }
                self.pending.retain(|p| !(p.from == *to && p.owed().is_some()));
                self.facts_stale = true;
            }
            EventKind::Hit { by, on, from_behind, target_was_bending, .. } => {
                if *by == PLAYER {
                    self.deeds.hits += 1;
                    self.deeds.from_behind += u32::from(*from_behind);
                    self.deeds.on_bending += u32::from(*target_was_bending);
                    self.struck.retain(|s| s.0 != *on);
                    self.struck.push((*on, e.tick));
                    self.fight_at = Some(e.tick);
                    self.facts_stale = true;
                } else if *on == PLAYER {
                    self.fight_at = Some(e.tick);
                    // Only someone the body saw do it can be named afterwards.
                    if self.sees_body(world, *by) {
                        self.hit_by = Some((*by, e.tick));
                    }
                }
            }
            EventKind::Downed { by: Some(by), .. } if *by == PLAYER => self.deeds.downed += 1,
            EventKind::Finished { by, .. } if *by == PLAYER => {
                self.deeds.killed += 1;
                self.facts_stale = true;
            }
            EventKind::Looted { by, .. } if *by == PLAYER => {
                self.deeds.robbed += 1;
                self.facts_stale = true;
            }
            EventKind::BrokeOpen { by, .. } if *by == PLAYER => {
                self.deeds.smashed += 1;
                self.facts_stale = true;
            }
            EventKind::Picked { by, kind, .. } if *by == PLAYER => {
                self.deeds.taken[kind_index(*kind)] += 1;
                self.facts_stale = true;
            }
            EventKind::DayBegan { .. } => {
                // A new delivery: what was seen inside yesterday says nothing about today.
                for f in self.fixtures.iter_mut() {
                    f.stock = None;
                }
            }
            _ => {}
        }
    }

    fn end(&mut self, how: GameOver) {
        if self.over.is_none() {
            self.over = Some(how);
            self.epilogue_due = true;
        }
    }

    /// The effect, if any, that a ledger event leaves in what the player's body can see or hear.
    pub fn fx_of(&self, e: &LedgerEvent, world: &World) -> Option<FxView> {
        let me = world.self_sense(PLAYER);
        let at = |id: AgentId| world.body(id).map(|b| b.pos);
        let sees = |id: AgentId| self.sees_body(world, id);
        let reads = |id: AgentId| id == PLAYER || (sees(id) && at(id).is_some_and(|p| Player::sees_spot(&me, p, true)));
        let fx = |pos: Vec2, fx: Fx| Some(FxView { tick: e.tick, pos, fx });
        let dull = if me.doing == Doing::Resting { REST_SENSE_FACTOR } else { 1.0 };
        match &e.kind {
            EventKind::Hit { by, on, heavy, blocked, from_behind, target_was_bending, .. } => {
                let pos = at(*on)?;
                if sees(*on) || sees(*by) {
                    fx(pos, Fx::Hit { on: *on, heavy: *heavy, blocked: *blocked, from_behind: *from_behind, caught_bending: *target_was_bending })
                } else if me.pos.dist(pos) <= world::BLOWS_HEARD * dull {
                    fx(pos, Fx::Noise { kind: NoiseKind::Blows })
                } else {
                    None
                }
            }
            EventKind::Whiff { by, at } if sees(*by) => fx(*at, Fx::Whiff),
            EventKind::Feinted { by } if sees(*by) => fx(at(*by)?, Fx::Feint { by: *by }),
            EventKind::Downed { who, .. } if sees(*who) => fx(at(*who)?, Fx::Downed { who: *who }),
            EventKind::Finished { who, .. } if sees(*who) => fx(at(*who)?, Fx::Finished { who: *who }),
            EventKind::Gave { by, to, kind, cash, .. } if reads(*by) || *to == PLAYER => {
                let what = if *kind == ItemKind::Cash { Good::Cash(*cash) } else { Good::Items { kind: *kind, n: 1 } };
                fx(at(*by)?, Fx::Gave { from: *by, to: *to, what })
            }
            EventKind::Looted { by, from, kind, .. } if reads(*by) || *from == PLAYER => fx(at(*by)?, Fx::Looted { by: *by, from: *from, what: *kind }),
            EventKind::Picked { by, kind, .. }
            | EventKind::Bought { by, kind, .. }
            | EventKind::Scavenged { by, kind, .. }
            | EventKind::Retrieved { by, kind, .. }
                if reads(*by) =>
            {
                fx(at(*by)?, Fx::Took { by: *by, what: *kind })
            }
            EventKind::Dropped { by, kind, pos, .. } if reads(*by) => fx(*pos, Fx::Dropped { by: *by, what: *kind }),
            EventKind::Consumed { by, .. } if reads(*by) => fx(at(*by)?, Fx::Ate { who: *by }),
            EventKind::BrokeOpen { fixture, .. } | EventKind::FixtureHit { fixture, .. } => {
                let pos = world.fixtures().get(fixture.0 as usize - 1)?.pos;
                let broke = matches!(e.kind, EventKind::BrokeOpen { .. });
                if broke && Player::sees_spot(&me, pos, false) {
                    fx(pos, Fx::BrokeOpen { fixture: *fixture })
                } else if !Player::sees_spot(&me, pos, false) && me.pos.dist(pos) <= world::CRASH_HEARD * dull {
                    fx(pos, Fx::Noise { kind: NoiseKind::Crash })
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    // ---- what the HUD says ----

    /// What the street calls the player, what it says of them and what it dreads: read from the heads
    /// of the living. Truth-side, for the HUD and the cards only.
    pub fn recount_street<'a>(&mut self, minds: impl Iterator<Item = &'a Mind>, lang: Lang, salt: u64) {
        let mut names: Vec<(String, u32)> = Vec::new();
        let mut sayings: Vec<(Claim, f32, u32)> = Vec::new();
        let mut omen: Option<(bool, String)> = None;
        for m in minds {
            if let Some(n) = m.name_for(PLAYER) {
                match names.iter_mut().find(|x| x.0 == n) {
                    Some(x) => x.1 += 1,
                    None => names.push((n, 1)),
                }
            }
            for b in m.beliefs_about(PLAYER).into_iter().filter(|b| b.weight >= 0.3) {
                let tall = |c: &Claim| if let Claim::Deed { count, .. } = c { *count } else { 0 };
                match sayings.iter_mut().find(|s| same_saying(&s.0, &b.claim)) {
                    Some(s) => {
                        // The tallest version of a story is the one that gets repeated.
                        if tall(&b.claim) > tall(&s.0) {
                            s.0 = b.claim.clone();
                        }
                        s.1 += b.weight;
                        s.2 += 1;
                    }
                    None => sayings.push((b.claim, b.weight, 1)),
                }
            }
            for (who, pattern) in m.superstitions() {
                let about_me = who == PLAYER;
                if omen.as_ref().is_none_or(|o| about_me && !o.0) {
                    let holder = agent_name(salt, m.id(), lang);
                    let subject = if about_me { you(lang).to_string() } else { agent_name(salt, who, lang) };
                    let line = match lang {
                        Lang::Zh => format!("{holder}信这个邪：{}", claim_words(&subject, &Claim::Does(pattern), lang)),
                        Lang::En => format!("{holder} swears by it: {}", claim_words(&subject, &Claim::Does(pattern), lang)),
                    };
                    omen = Some((about_me, line));
                }
            }
        }
        let named: u32 = names.iter().map(|n| n.1).sum();
        names.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        // A name is the street's once at least three people use it and they are a third of those who have
        // any name for the player: one person's coinage is not yet what the street says.
        self.nickname = names.first().filter(|n| n.1 >= 3 && n.1 * 3 >= named).map(|n| n.0.clone());
        sayings.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.total_cmp(&a.1)));
        self.street_sayings = sayings.iter().map(|s| (claim_words(you(lang), &s.0, lang), s.2)).collect();
        self.omen = omen.map(|o| o.1);
        if self.epilogue_due {
            self.epilogue_due = false;
            self.write_epilogue(lang);
        }
    }

    /// What the street will remember: its name for the player, the three things most repeated about them
    /// (true or not), and one thing somebody dreads.
    fn write_epilogue(&mut self, lang: Lang) {
        let mut lines = Vec::new();
        lines.push(match (&self.nickname, lang) {
            (Some(n), Lang::Zh) => format!("这条街管你叫「{n}」。"),
            (Some(n), Lang::En) => format!("This street calls you \"{n}\"."),
            (None, Lang::Zh) => "这条街到最后也没给你起名。".into(),
            (None, Lang::En) => "The street never did give you a name.".into(),
        });
        if self.street_sayings.is_empty() {
            lines.push(tx(lang, "没有人说起过你。", "Nobody ever spoke of you."));
        }
        for (words, n) in self.street_sayings.iter().take(3) {
            lines.push(match lang {
                Lang::Zh => format!("「{words}」——{n} 个人这么说"),
                Lang::En => format!("\"{words}\" - so say {n}"),
            });
        }
        lines.extend(self.omen.iter().cloned());
        self.epilogue = lines;
    }

    /// End of tick: let old things lapse, then work out the ring, the say menu, the grab hint and any first-time hint.
    pub fn refresh(&mut self, world: &World, lang: Lang, salt: u64) {
        let now = world.tick();
        self.pending.retain(|p| now.saturating_sub(p.at) < PROPOSAL_TICKS && world.body(p.from).is_some_and(|b| b.alive && !b.left));
        self.heard_lately.retain(|h| now.saturating_sub(h.1) < SAY_TICKS + 40);
        self.prompts.retain(|p| now < p.1);
        if self.facts_stale {
            self.facts_stale = false;
            for (row, claim) in self.said_claims.clone() {
                self.did_in_fact[row] = self.fact_for(&claim, world, lang);
            }
        }
        self.flat_note = None;
        if self.over.is_some() || !world.body(PLAYER).is_some_and(|b| b.alive && !b.left) {
            self.menu.clear();
            self.grab_hint = None;
            self.target = None;
            self.pending.clear();
            return;
        }
        self.flat_note = flat_note(world, lang);
        let me = world.self_sense(PLAYER);
        self.resolve_target(world, &me);
        let name = |id: AgentId| if id == PLAYER { you(lang).to_string() } else { agent_name(salt, id, lang) };
        self.build_menu(world, &me, &name, lang);
        self.grab_hint = self.hint_for_grab(world, &me, &name, lang);
        self.first_time_hints(world, &me, lang);
    }

    pub fn heard(&self, utterance: u64) -> bool {
        self.heard_lately.iter().any(|h| h.0 == utterance)
    }

    /// One-line hints, the most pressing last.
    pub fn prompts(&self) -> Vec<String> {
        self.prompts.iter().map(|p| p.0.clone()).chain(self.flat_note.iter().cloned()).collect()
    }

    pub fn propositions(&self, now: Tick, name: &dyn Fn(AgentId) -> String) -> Vec<Proposition> {
        self.pending
            .iter()
            .map(|p| Proposition {
                utterance: p.utterance,
                from: p.from,
                name: name(p.from),
                kind: p.kind,
                good: p.good,
                want: p.want,
                text: p.text.clone(),
                ticks_left: PROPOSAL_TICKS.saturating_sub(now.saturating_sub(p.at)) as u32,
            })
            .collect()
    }

    pub fn say_options(&self) -> Vec<SayOption> {
        self.menu.iter().map(|m| SayOption { kind: m.kind, label: m.label.clone() }).collect()
    }

    /// Ties the player has seen enough of to know: repeated one-way giving, stepping in, giving up.
    pub fn ties(&self) -> Vec<TieView> {
        let mut v = Vec::new();
        let level = |n: u32| (n as f32 / 4.0).min(1.0);
        for g in self.gifts_seen.iter().filter(|g| g.2 >= 2) {
            if !self.gifts_seen.iter().any(|r| r.0 == g.1 && r.1 == g.0) {
                v.push(TieView { from: g.0, to: g.1, kind: TieKind::GivesTo, strength: level(g.2), witnessed: true });
            }
        }
        for b in &self.backs_seen {
            v.push(TieView { from: b.0, to: b.1, kind: TieKind::Backs, strength: level(b.2 + 1), witnessed: true });
        }
        for f in &self.fears_seen {
            v.push(TieView { from: f.0, to: f.1, kind: TieKind::Fears, strength: level(f.2 + 1), witnessed: true });
        }
        v
    }

    /// What the player last knew of a fixture: (stock, broken, tell).
    pub fn fixture_memory(&self, index: usize) -> (Option<u32>, bool, bool) {
        self.fixtures.get(index).map_or((None, false, false), |f| (f.stock, f.broken, f.tell))
    }

    // ---- the say menu ----

    /// Up to nine things the player could say now, built from the situation with the same speech acts
    /// everyone uses. What comes first depends on what is going on: an answer when something was put to
    /// the player, giving up and threats in a fight, asking and offering when things are calm.
    fn build_menu(&mut self, world: &World, me: &SelfSense, name: &dyn Fn(AgentId) -> String, lang: Lang) {
        let now = world.tick();
        let mut acts: Vec<(SpeechAct, Option<AgentId>, bool)> = Vec::new();
        let answer = self.pending.iter().rev().find(|p| p.answerable());
        if let Some(p) = answer {
            acts.push((SpeechAct::Accept { re: p.utterance }, Some(p.from), false));
            acts.push((SpeechAct::Refuse { re: p.utterance }, Some(p.from), false));
        }
        let pressed = self.pending.iter().any(|p| p.kind == SpeechKind::Demand);
        let tense = pressed || self.fight_at.is_some_and(|t| now.saturating_sub(t) < TENSE_TICKS);
        let help = (SpeechAct::CallHelp, None, true);
        match self.target.and_then(|t| world.body(t).map(|b| (t, b))) {
            Some((t, body)) => {
                let far = me.pos.dist(body.pos) > HEARING;
                let third = self.third_party(world, me, t);
                let to = |act: SpeechAct| (act, Some(t), far);
                let demand = to(SpeechAct::Demand { what: self.what_to_ask(world, me, body) });
                let offer = self.what_to_offer(me).map(|(give, want)| to(SpeechAct::Offer { give, want }));
                let tell = self.story_for(t).map(|s| to(SpeechAct::Tell { rumor: s.rumor.clone(), retells: s.heard_in }));
                let ask = third.map(|x| to(SpeechAct::Ask { plan: make_id(PLAYER, self.plan_seq + 1), role: Role::Harass, target: x }));
                let warn = third.map(|x| to(SpeechAct::Warn { about: x }));
                let (deed, cond) = self.what_to_pledge(me, t, now);
                let pledge = to(SpeechAct::Pledge { deed, cond });
                let (yld, threat, taunt) = (to(SpeechAct::Yield), to(SpeechAct::Threaten), to(SpeechAct::Taunt));
                if tense {
                    acts.extend([yld, threat, taunt, help, demand]);
                    acts.extend(warn.into_iter().chain(ask));
                    acts.push(pledge);
                    acts.extend(offer.into_iter().chain(tell));
                } else {
                    acts.push(demand);
                    acts.extend(offer.into_iter().chain(tell).chain(ask));
                    acts.push(pledge);
                    acts.extend(warn);
                    acts.extend([threat, taunt, yld, help]);
                }
            }
            None => acts.push(help),
        }
        acts.truncate(SAY_MENU_MAX);
        if acts.len() < SAY_MENU_MAX {
            // A plain shout, when there is room for it.
            acts.push((SpeechAct::Bark, self.target, self.target.is_none()));
        }
        self.menu = acts
            .into_iter()
            .map(|(act, to, loud)| {
                let to_name = to.map(name);
                let label = menu_label(&act, to_name.as_deref(), name, lang);
                let text = match &act {
                    SpeechAct::Bark => tx(lang, "喂！", "Hey!"),
                    other => speech_words(other, name, lang),
                };
                MenuEntry { kind: act.kind(), label, speech: Speech { act, to, loud, text: Some(text) } }
            })
            .collect();
    }

    /// Someone other than the target to warn about or ask for help against: whoever last hit the player
    /// and was seen doing it, else the nearest other person in view.
    fn third_party(&self, world: &World, me: &SelfSense, target: AgentId) -> Option<AgentId> {
        let now = world.tick();
        let alive = |id: AgentId| world.body(id).is_some_and(|b| b.alive && !b.left);
        self.hit_by
            .filter(|h| h.0 != target && now.saturating_sub(h.1) < 1800 && alive(h.0))
            .map(|h| h.0)
            .or_else(|| self.candidates(world, me).into_iter().map(|c| c.1).find(|id| *id != target))
    }

    /// What to ask the target for: what they visibly hold that the player lacks, else money.
    fn what_to_ask(&self, world: &World, me: &SelfSense, target: &world::BodyTruth) -> Good {
        let near = me.pos.dist(target.pos) <= READ_HANDS;
        let held = target.held.filter(|_| near).and_then(|id| world.items().iter().find(|it| it.id == id)).map(|it| it.kind);
        let hungry = me.hunger >= HungerFeel::Hungry;
        let armed = me.held.is_some_and(|c| c.kind.is_weapon());
        match held {
            Some(k) if k.is_edible() && hungry => Good::Items { kind: k, n: 1 },
            Some(k) if k.is_weapon() && !armed => Good::Items { kind: k, n: 1 },
            _ if hungry && me.cash == 0 => Good::Items { kind: ItemKind::Food, n: 1 },
            _ => Good::Cash(0),
        }
    }

    /// A swap to put up: what the player can spare, for food when hungry or paying in coin, else for a coin.
    fn what_to_offer(&self, me: &SelfSense) -> Option<(Good, Good)> {
        let spare = me.held.iter().chain(me.pouch.iter()).find(|c| c.kind != ItemKind::Key).map(|c| Good::Items { kind: c.kind, n: 1 });
        let give = spare.or((me.cash > 0).then_some(Good::Cash(1)))?;
        let food = Good::Items { kind: ItemKind::Food, n: 1 };
        let edible = matches!(give, Good::Items { kind, .. } if kind.is_edible());
        let want = match give {
            Good::Cash(_) => food,
            _ if me.hunger >= HungerFeel::Hungry && !edible => food,
            _ => Good::Cash(1),
        };
        Some((give, want))
    }

    /// The newest thing heard or seen that the target is not in and did not tell.
    fn story_for(&self, target: AgentId) -> Option<&Story> {
        self.stories.iter().rev().find(|s| s.rumor.subject != target && s.from != Some(target))
    }

    /// What a promise to the target would be: no more blows after having hit them, a thing owed when
    /// they asked for something the player cannot hand over now, else to hit whoever hits them.
    fn what_to_pledge(&self, me: &SelfSense, target: AgentId, now: Tick) -> (Deed, Cond) {
        if self.struck.iter().any(|s| s.0 == target && now.saturating_sub(s.1) < 1800) {
            return (Deed::NotStrike, Cond::Always);
        }
        let short = self.pending.iter().find(|p| p.from == target && p.kind == SpeechKind::Demand).and_then(|p| p.good).filter(|g| carry_for(me, *g).is_none());
        match short {
            Some(what) => (Deed::Give { what }, Cond::Always),
            None => (Deed::Strike { at: Whom::WhoeverStrikesYou }, Cond::Always),
        }
    }

    // ---- hints ----

    /// What E would do right now, in words.
    fn hint_for_grab(&self, world: &World, me: &SelfSense, name: &dyn Fn(AgentId) -> String, lang: Lang) -> Option<String> {
        let (what, refusal) = world.grab_preview(PLAYER)?;
        let zh = lang == Lang::Zh;
        let s = match what {
            GrabFrom::Nearest => return None,
            GrabFrom::Item(id) => {
                let it = world.items().iter().find(|it| it.id == id)?;
                let thing = if it.kind == ItemKind::Cash { good_words(Good::Cash(it.cash.max(1)), lang) } else { item_name(it.kind, lang).to_string() };
                match (refusal, zh) {
                    (Some(Refusal::HandsFull), true) => format!("手和腰包都满了，拿不了{thing}（Q 放下一样）"),
                    (Some(Refusal::HandsFull), false) => format!("Hands and pouch full: cannot take the {thing} (Q drops)"),
                    (_, true) => format!("捡起{thing}"),
                    (_, false) => format!("Pick up the {thing}"),
                }
            }
            GrabFrom::Fixture(f) => {
                let fx = world.fixtures().get(f.0 as usize - 1)?;
                let what = fixture_name(fx.kind, lang);
                match (fx.kind, refusal, zh) {
                    (FixtureKind::Vending, None, true) => "投 1 枚硬币，买一份吃的".into(),
                    (FixtureKind::Vending, None, false) => "Put in 1 coin for food".into(),
                    (FixtureKind::Vending, Some(Refusal::Empty), true) if fx.broken => "售货机被砸开了，今天不出货".into(),
                    (FixtureKind::Vending, Some(Refusal::Empty), false) if fx.broken => "The machine is broken open: nothing more today".into(),
                    (FixtureKind::Dumpster, None, true) => "翻垃圾箱（残渣，不要钱）".into(),
                    (FixtureKind::Dumpster, None, false) => "Dig scraps out of the dumpster (free)".into(),
                    (FixtureKind::ClinicBox, None, true) => "从诊所箱里拿药".into(),
                    (FixtureKind::ClinicBox, None, false) => "Take the medkit from the clinic box".into(),
                    (FixtureKind::Stash, None, true) => "从储物箱里取东西（Q 存进去）".into(),
                    (FixtureKind::Stash, None, false) => "Take from the lockbox (Q puts in)".into(),
                    (FixtureKind::Stash, Some(Refusal::Empty), true) => "储物箱是空的（Q 把手里的东西或硬币存进去）".into(),
                    (FixtureKind::Stash, Some(Refusal::Empty), false) => "The lockbox is empty (Q puts in what you hold, or your coins)".into(),
                    (FixtureKind::Gate, None, true) => format!("付 {} 枚过闸钱，离开这条街", world.toll()),
                    (FixtureKind::Gate, None, false) => format!("Pay the toll of {} and leave the street", world.toll()),
                    (FixtureKind::Gate, Some(_), true) => format!("闸门：过闸钱 {} 枚，你有 {} 枚", world.toll(), me.cash),
                    (FixtureKind::Gate, Some(_), false) => format!("Gate: the toll is {}, you have {}", world.toll(), me.cash),
                    (_, Some(Refusal::NoCoin), true) => format!("{what}：你没有硬币"),
                    (_, Some(Refusal::NoCoin), false) => format!("{what}: you have no coin"),
                    (_, Some(Refusal::Empty), true) => format!("{what}是空的"),
                    (_, Some(Refusal::Empty), false) => format!("The {what} is empty"),
                    (_, Some(Refusal::Locked), true) => format!("{what}锁着：要带着它的钥匙"),
                    (_, Some(Refusal::Locked), false) => format!("The {what} is locked: you need its key"),
                    (_, Some(Refusal::HandsFull), true) => format!("{what}：手和腰包都满了（Q 放下一样）"),
                    (_, Some(Refusal::HandsFull), false) => format!("{what}: hands and pouch are full (Q drops)"),
                    (_, _, true) => what.to_string(),
                    (_, _, false) => what.to_string(),
                }
            }
            GrabFrom::Body(a) => match (refusal, zh) {
                (Some(Refusal::Empty), true) => format!("{}身上什么都没有", name(a)),
                (Some(Refusal::Empty), false) => format!("{} has nothing left on them", name(a)),
                (Some(Refusal::HandsFull), true) => format!("手满了，搜不了{}", name(a)),
                (Some(Refusal::HandsFull), false) => format!("Hands full: cannot search {}", name(a)),
                (_, true) => format!("搜{}的身", name(a)),
                (_, false) => format!("Search {}", name(a)),
            },
        };
        Some(s)
    }

    fn hint(&mut self, bit: u32, now: Tick, text: String) {
        if self.hinted & bit == 0 {
            self.hinted |= bit;
            self.prompts.push((text, now + PROMPT_TICKS));
        }
    }

    /// One line the first time something comes up.
    fn first_time_hints(&mut self, world: &World, me: &SelfSense, lang: Lang) {
        let now = world.tick();
        if now.saturating_sub(self.arrived) == 45 {
            self.hint(
                HINT_START,
                now,
                match lang {
                    Lang::Zh => format!("东头是闸门：过闸钱 {} 枚。你有 {} 枚，肚子会饿", world.toll(), me.cash),
                    Lang::En => format!("The gate is at the east end: its toll is {}. You have {}, and you will get hungry", world.toll(), me.cash),
                },
            );
        }
        if now.saturating_sub(self.arrived) == 150 {
            self.hint(HINT_BACK, now, tx(lang, "你只看得见脸朝的那一边：背后有没有人，转过身才知道", "You see only the side you face: turn round to learn who is behind you"));
        }
        if me.hunger >= HungerFeel::Hungry {
            self.hint(HINT_HUNGRY, now, tx(lang, "饿了：售货机一枚硬币一份吃的，拿到后按 R 吃", "Hungry: a machine gives food for one coin; R eats it"));
        }
        if me.doing == Doing::Resting {
            self.hint(HINT_REST, now, tx(lang, "站着不动就歇下来：回体力，可看不远也听不清", "Standing still is rest: wind comes back, but you see and hear little"));
        }
        if me.held.is_some_and(|c| c.kind.is_weapon()) {
            self.hint(HINT_WEAPON, now, tx(lang, "手里有家伙：J、K 打得更远更重，打多了会坏", "Armed: J and K reach further and hit harder, until it breaks"));
        }
        if self.pending.iter().any(|p| p.answerable()) {
            self.hint(HINT_ASKED, now, tx(lang, "有人冲你开口：F 给他要的，C 开口答应或拒绝，不理也行", "Someone wants something: F hands it over, C answers, or ignore it"));
        }
        match world.grab_preview(PLAYER).map(|g| g.0) {
            Some(GrabFrom::Item(_)) => self.hint(HINT_GRAB, now, tx(lang, "E 弯腰去拿：弯腰那一下挨打更疼", "E bends to take it: a blow hurts more while you bend")),
            Some(GrabFrom::Body(_)) => self.hint(HINT_FALLEN, now, tx(lang, "倒地的人：E 搜身；对着他按 K 是下死手", "Someone is down: E searches them; K over them strikes them dead")),
            Some(GrabFrom::Fixture(f)) => match world.fixtures().get(f.0 as usize - 1).map(|fx| fx.kind) {
                Some(FixtureKind::Vending) => self.hint(HINT_MACHINE, now, tx(lang, "售货机：E 投币买吃的；K 砸它，砸开了硬币洒一地，今天不再出货", "Machine: E buys food; K smashes it: coins spill, no more food today")),
                Some(FixtureKind::Gate) => self.hint(
                    HINT_GATE,
                    now,
                    match lang {
                        Lang::Zh => format!("闸门：凑够 {} 枚硬币，按 E 就出去了", world.toll()),
                        Lang::En => format!("The gate: with {} coins, E takes you out", world.toll()),
                    },
                ),
                Some(FixtureKind::Stash) => self.hint(HINT_BOX, now, tx(lang, "储物箱只认它的钥匙：带着钥匙，E 取、Q 存", "A lockbox opens only to its key: with it, E takes out and Q puts in")),
                _ => {}
            },
            _ => {}
        }
    }
}

/// For a body lying knocked out: how long until it can rise, or why it will not, and what it can do meanwhile.
fn flat_note(world: &World, lang: Lang) -> Option<String> {
    let b = world.body(PLAYER).filter(|_| world.knocked_out(PLAYER))?;
    if b.hunger >= world::REST_HEAL_MAX_HUNGER {
        return Some(tx(
            lang,
            "你被打趴下了，又饿得缓不过来：吃下东西（R）或用上药才起得来。躺着还能 C 开口、F / G 给东西",
            "You are knocked out and too hungry to mend: eat (R) or use a medkit to rise. Lying there you can still speak (C) and give (F / G)",
        ));
    }
    let ticks = (world::GETUP_HEALTH - b.health).max(0.0) / world::REST_HEAL_PER_DAY * world.day_ticks() as f32;
    let secs = (ticks * DT).ceil() as u32;
    Some(match lang {
        Lang::Zh => format!("你被打趴下了：躺着缓过来还要约 {secs} 秒。躺着还能 R 吃东西、C 开口、F / G 给东西"),
        Lang::En => format!("You are knocked out: about {secs} s until you can rise. Lying there you can still eat (R), speak (C) and give (F / G)"),
    })
}

/// Which carried thing would do as `g`, if any.
pub(crate) fn carry_for(me: &SelfSense, g: Good) -> Option<Carry> {
    match g {
        Good::Items { kind, .. } => {
            if me.held.is_some_and(|c| c.kind == kind) {
                Some(Carry::Hand)
            } else {
                me.pouch.iter().position(|c| c.kind == kind).map(|i| Carry::Pouch(i as u8))
            }
        }
        Good::Cash(n) => (me.cash > 0).then(|| Carry::Cash(n.clamp(1, me.cash))),
        Good::News | Good::Nothing => None,
    }
}

fn bump(list: &mut Vec<(AgentId, AgentId, u32)>, a: AgentId, b: AgentId) {
    match list.iter_mut().find(|x| x.0 == a && x.1 == b) {
        Some(x) => x.2 += 1,
        None => list.push((a, b, 1)),
    }
}
