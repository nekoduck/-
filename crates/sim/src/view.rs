//! The picture handed to the frontend. In normal play it holds what the player's own body can perceive:
//! people out of view are flagged, things on the ground out of view are left out, and what is inside a
//! machine is what the player last saw there. Only the debug fields show more.

use crate::player::Player;
use crate::words::{speech_words, tx};
use crate::Sim;
use contract::*;
use truth::{AgentView, Anim, FixtureView, Hud, ItemView, Snapshot, SpeechView, TieKind, TieView};
use world::{BodyTruth, Place, Visibility};

/// How long a speech bubble stays up.
pub(crate) const BUBBLE_TICKS: Tick = SAY_TICKS + 36;
const GIVE_POSE_TICKS: Tick = 12;
const PALETTES: u64 = 6;

impl Sim {
    /// The moment as the player's body perceives it.
    pub fn snapshot(&self) -> Snapshot {
        let now = self.world.tick();
        let lang = self.cfg.lang;
        let phase = phase_of(now, self.cfg.day_ticks);
        // With nobody at the keyboard, or once the run is over, the whole street is shown.
        let player = self.player.as_ref().filter(|p| p.over.is_none() && self.world.body(PLAYER).is_some_and(|b| b.alive && !b.left));
        let me = player.map(|_| self.world.self_sense(PLAYER));
        let name = |id: AgentId| if id == PLAYER && self.player.is_some() { tx(lang, "你", "You") } else { self.street_name(id) };
        let crews = self.crews();

        let agents = self
            .world
            .bodies()
            .iter()
            .filter(|b| !b.left)
            .map(|b| {
                let steered = b.id == PLAYER && self.player.is_some();
                let vis = match (&me, steered) {
                    (Some(_), false) => self.world.visibility(PLAYER, b.id),
                    _ => Visibility::Recognised,
                };
                let dist = me.as_ref().map_or(0.0, |m| m.pos.dist(b.pos));
                let known = vis == Visibility::Recognised;
                let mind = self.mind(b.id);
                let speech = self
                    .speaking
                    .iter()
                    .find(|s| s.by == b.id)
                    .filter(|s| steered || player.is_none_or(|p| p.heard(s.utterance)))
                    .map(|s| {
                        let (good, want) = match &s.speech.act {
                            SpeechAct::Demand { what } => (Some(*what), None),
                            SpeechAct::Offer { give, want } => (Some(*give), Some(*want)),
                            _ => (None, None),
                        };
                        SpeechView {
                            utterance: s.utterance,
                            kind: s.speech.act.kind(),
                            to: s.speech.to,
                            good,
                            want,
                            loud: s.speech.loud,
                            text: s.speech.text.clone().or_else(|| Some(speech_words(&s.speech.act, &name, lang))),
                            ticks_left: (s.at + BUBBLE_TICKS).saturating_sub(now) as u32,
                        }
                    });
                let (anim, anim_t) = self.pose(b, now);
                let carried = |id: ItemId| self.world.items().iter().find(|it| it.id == id);
                AgentView {
                    id: b.id,
                    name: name(b.id),
                    is_player: steered,
                    body: b.body,
                    palette: if steered { 0 } else { (hash4(self.name_salt, b.id.0, 0x70, 0) % PALETTES) as u8 },
                    pos: b.pos,
                    z: b.z,
                    facing: b.facing,
                    anim,
                    anim_t,
                    posture: b.posture,
                    health: b.health,
                    // What is in a hand can be told from hand-reading distance, a key on a belt from closer still.
                    held: b.held.filter(|_| known && dist <= READ_HANDS).and_then(carried).map(|it| it.kind),
                    keys: b
                        .held
                        .iter()
                        .chain(b.pouch.iter().flatten())
                        .filter(|_| known && dist <= READ_MARK)
                        .filter_map(|id| carried(*id))
                        .filter(|it| it.kind == ItemKind::Key)
                        .filter_map(|it| it.opens)
                        .collect(),
                    squared: b.squared,
                    unseen: vis == Visibility::Unseen,
                    unrecognised: vis == Visibility::Unrecognised,
                    face: mind.filter(|_| known && b.alive).map(|m| m.face()).unwrap_or_default(),
                    speech,
                    since_hit: b.since_hit,
                    crew: crews.iter().find(|c| c.0 == b.id).map(|c| c.1),
                    believes_player_at: mind.and_then(|m| m.relation(PLAYER)).and_then(|r| r.believed_pos),
                    debug: mind.filter(|_| b.alive).map(debug_lines).unwrap_or_default(),
                }
            })
            .collect();

        let items = self
            .world
            .items()
            .iter()
            .filter_map(|it| match it.place {
                Place::Ground(pos) => Some((it, pos)),
                _ => None,
            })
            .filter(|(_, pos)| me.as_ref().is_none_or(|m| sees_item(m, *pos)))
            .map(|(it, pos)| ItemView { id: it.id, kind: it.kind, pos, cash: it.cash })
            .collect();

        let fixtures = self
            .world
            .fixtures()
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let truth_stock = f.stock + if f.kind == FixtureKind::Stash { f.cash } else { 0 };
                let (stock, broken, tell) = match player {
                    Some(p) => {
                        let (seen, broken, tell) = p.fixture_memory(i);
                        // Not looked into today: drawn as it would be on an ordinary morning.
                        let usual = match f.kind {
                            FixtureKind::Vending if !broken => 3,
                            FixtureKind::Dumpster => 1,
                            _ => 0,
                        };
                        (seen.unwrap_or(usual), broken, tell)
                    }
                    None => (truth_stock, f.broken, f.occupant.is_some()),
                };
                let has_key = me.as_ref().is_some_and(|m| m.held.iter().chain(m.pouch.iter()).any(|c| c.kind == ItemKind::Key && c.opens == Some(f.id)));
                FixtureView { id: f.id, kind: f.kind, pos: f.pos, stock, price: f.price, broken, tell, player_has_key: has_key }
            })
            .collect();

        let mut ties = self.player.as_ref().map(|p| p.ties()).unwrap_or_default();
        ties.extend(self.ties_in_heads());

        Snapshot {
            tick: now,
            raining: self.world.raining(),
            night: is_night(phase),
            phase,
            player_sight: me.as_ref().map_or(WORLD_W, |m| m.sight),
            agents,
            items,
            fixtures,
            fx: self.fx.iter().cloned().collect(),
            ties,
            hud: self.hud(now, phase, &name),
            last_s1: self.last_s1,
            last_s2: self.last_s2,
        }
    }

    fn hud(&self, now: Tick, phase: f32, name: &dyn Fn(AgentId) -> String) -> Hud {
        let alive_npcs = self.world.living().into_iter().filter(|id| *id != PLAYER || self.player.is_none()).count() as u32;
        let mut hud = Hud {
            toll: self.world.toll(),
            jev: self.sources.s1.status(),
            claude: self.sources.s2.status(),
            phase,
            alive_npcs,
            ..Hud::default()
        };
        let Some(p) = self.player.as_ref() else { return hud };
        if let Some(b) = self.world.body(PLAYER) {
            let kind = |id: ItemId| self.world.items().iter().find(|it| it.id == id).map(|it| it.kind);
            hud.health = if b.alive { b.health } else { 0.0 };
            hud.stamina = b.stamina;
            hud.hunger = b.hunger;
            hud.held = b.held.and_then(kind);
            hud.pouch = b.pouch.iter().flatten().filter_map(|id| kind(*id)).collect();
            hud.keys = b.held.iter().chain(b.pouch.iter().flatten()).filter(|id| kind(**id) == Some(ItemKind::Key)).count() as u32;
            hud.cash = b.cash;
        }
        hud.nickname = p.nickname.clone();
        hud.street_prices = p.prices.clone();
        hud.talk = p.talk.clone();
        hud.said_of_me = p.said_of_me.clone();
        hud.did_in_fact = p.did_in_fact.clone();
        hud.pending = p.propositions(now, name);
        hud.say_menu = p.say_options();
        hud.target = p.target;
        hud.grab_hint = p.grab_hint.clone();
        hud.prompts = p.prompts();
        hud.day = (now.saturating_sub(p.arrived) / self.cfg.day_ticks.max(1)) as u32;
        hud.game_over = p.over;
        hud.epilogue = p.epilogue.clone();
        hud
    }

    /// Which drawing a body is in, and how far through it.
    fn pose(&self, b: &BodyTruth, now: Tick) -> (Anim, f32) {
        if !b.alive {
            return (Anim::Dead, 1.0);
        }
        let cycle = |period: Tick| ((now + b.id.0 as Tick * 7) % period) as f32 / period as f32;
        if let Some(g) = self.gave_at.iter().find(|g| g.0 == b.id) {
            if matches!(b.doing, Doing::Idle | Doing::Walking | Doing::Resting | Doing::Talking) {
                return (Anim::Give, (now.saturating_sub(g.1) as f32 / GIVE_POSE_TICKS as f32).min(1.0));
            }
        }
        let swing = self.world.strike_in_progress(b.id);
        // The world reports one clock for the whole swing; each drawing wants its own stretch of it.
        let stretch = |from: Tick, len: Tick, total: Tick| ((b.doing_t * total as f32 - from as f32) / len.max(1) as f32).clamp(0.0, 1.0);
        let phases = swing.map(|s| {
            let weapon = b.held.and_then(|id| self.world.items().iter().find(|it| it.id == id)).map(|it| it.kind).filter(|k| k.is_weapon());
            let spec = if s.air { AIR_STRIKE } else { strike_spec(s.heavy, weapon) };
            let windup = if s.finishing.is_some() { FINISH_WINDUP } else { spec.windup };
            (windup, spec.active, spec.recover)
        });
        let (w, a, r) = phases.unwrap_or((1, 1, 1));
        let total = w + a + r;
        let air = swing.is_some_and(|s| s.air);
        match b.doing {
            Doing::Down => (Anim::Down, b.doing_t),
            Doing::Idle if b.squared => (Anim::Idle, cycle(60)),
            Doing::Idle => (Anim::AtEase, cycle(60)),
            Doing::Resting => (Anim::Rest, cycle(90)),
            Doing::Walking => (Anim::Walk, cycle(24)),
            Doing::Running => (Anim::Run, cycle(16)),
            Doing::WindingUp | Doing::WindingUpHeavy | Doing::Striking if air => (Anim::AirStrike, stretch(0, w + a, total)),
            Doing::WindingUp => (Anim::Windup, stretch(0, w, total)),
            Doing::WindingUpHeavy => (Anim::WindupHeavy, stretch(0, w, total)),
            Doing::Striking if swing.is_some_and(|s| s.heavy) => (Anim::StrikeHeavy, stretch(w, a, total)),
            Doing::Striking => (Anim::StrikeLight, stretch(w, a, total)),
            Doing::Recovering => (Anim::Recover, stretch(w + a, r, total)),
            Doing::Guarding => (Anim::Guard, cycle(60)),
            Doing::Bending => (Anim::Bend, b.doing_t),
            Doing::Airborne => (Anim::Jump, b.doing_t),
            Doing::Eating => (Anim::Eat, b.doing_t),
            Doing::Talking => (Anim::Talk, b.doing_t),
            Doing::Reeling => (Anim::Hurt, b.doing_t),
        }
    }

    /// Debug layer: who leans on whom, read straight out of heads. Two people who each count on the other
    /// are drawn in one colour; that is all "crew" means here.
    fn crews(&self) -> Vec<(AgentId, u8)> {
        let living: Vec<&crate::Head> = self.heads.iter().filter(|h| h.ticking).collect();
        let counts_on = |a: &crate::Head, b: AgentId| a.mind.relation(b).is_some_and(|r| r.counts_on);
        let mut group: Vec<usize> = (0..living.len()).collect();
        for i in 0..living.len() {
            for j in (i + 1)..living.len() {
                if counts_on(living[i], living[j].id) && counts_on(living[j], living[i].id) {
                    let (from, to) = (group[j].max(group[i]), group[j].min(group[i]));
                    for g in group.iter_mut().filter(|g| **g == from) {
                        *g = to;
                    }
                }
            }
        }
        let mut labels: Vec<usize> = Vec::new();
        let mut out = Vec::new();
        for (i, h) in living.iter().enumerate() {
            if group.iter().filter(|g| **g == group[i]).count() < 2 {
                continue;
            }
            let label = labels.iter().position(|l| *l == group[i]).unwrap_or_else(|| {
                labels.push(group[i]);
                labels.len() - 1
            });
            out.push((h.id, label as u8));
        }
        out
    }

    /// Debug layer: how each living person stands toward the others, as their own head has it.
    fn ties_in_heads(&self) -> Vec<TieView> {
        let mut v = Vec::new();
        for h in self.heads.iter().filter(|h| h.ticking) {
            for (to, r) in h.mind.relations() {
                let mut tie = |kind: TieKind, strength: f32| v.push(TieView { from: h.id, to, kind, strength: strength.clamp(0.0, 1.0), witnessed: false });
                if r.would_follow {
                    tie(TieKind::Backs, r.trust);
                }
                if r.gave >= 2 && r.gave > r.got {
                    tie(TieKind::GivesTo, r.gave as f32 / 6.0);
                }
                if r.fear >= 0.5 {
                    tie(TieKind::Fears, r.fear);
                }
                if r.resent >= 0.5 {
                    tie(TieKind::Resents, r.resent);
                }
            }
        }
        v
    }
}

/// Whether something lying on the ground is in the player's view: ahead and near enough to make out, or at the feet.
fn sees_item(me: &SelfSense, pos: Vec2) -> bool {
    let d = me.pos.dist(pos);
    d <= GRAB_REACH.max(me.rear_sense) || (Player::sees_spot(me, pos, false) && d <= world::ITEM_SIGHT)
}

fn debug_lines(m: &mind::Mind) -> Vec<String> {
    let p = m.probe();
    let mut lines = Vec::new();
    lines.push(match &p.intent {
        Some(i) => format!("intent {}", i.key()),
        None => "intent -".to_string(),
    });
    lines.push(format!("values {:?}", p.active));
    if !p.biases.is_empty() {
        lines.push(format!("biases {:?}", p.biases));
    }
    lines.push(format!("fear {:.2} anger {:.2} shame {:.2} floor {:.2}", p.fear, p.anger, p.shame, p.dread_floor));
    lines.push(format!("rules {} plan {:?}", p.rules.len(), p.plan));
    lines.extend(p.debug);
    lines
}
