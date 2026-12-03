//! sim — the clock that ties the street together (docs/DESIGN.md §5).
//!
//! One tick: every living person's mind is handed its own body's feel at once and its own looks only after
//! they have aged past that mind's reaction delay; the minds' actions and the player's one action go to the
//! world; the world's events feed the telemetry; answers from the fast and slow sources are routed back.
//! A mind never receives anything of the world except through `self_sense`, `felt` and `percepts_into`.

mod bots;
mod player;
mod telemetry;
mod view;
mod words;

pub use bots::BotKind;
pub use telemetry::{Telemetry, EVENT_NAMES, SOURCES};

use bots::Bot;
use contract::*;
use cortex::{CortexConfig, Sources};
use mind::{Mind, MindOutput};
use player::Player;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use truth::{EventKind, FxView, GameOver, LedgerEvent, PlayerInput, SimConfig, Snapshot, Stage};
use world::{World, WorldConfig};

/// What the player's body is: light, three coins, empty hands.
const PLAYER_BODY: BodyType = BodyType::Light;
const PLAYER_CASH: u32 = 3;
/// The fast source answers a handful of people a second: within this distance of the player a request
/// is moved up its queue, the nearer the further.
const S1_RANGE: f32 = 1000.0;
/// How long an effect stays in the picture.
const FX_TICKS: Tick = 30;
const SAVE_VERSION: u32 = 1;

/// One person's head and the looks still on their way to it.
struct Head {
    id: AgentId,
    mind: Mind,
    /// Looks taken and not yet old enough to be handed over, oldest first.
    line: VecDeque<Percepts>,
    /// The looks handed over this tick.
    due: Vec<Percepts>,
    /// Spare buffers, so a look costs no allocation.
    spare: Vec<Percepts>,
    out: MindOutput,
    /// False once the body is dead or gone: the mind is kept, and no longer runs.
    ticking: bool,
}

impl Head {
    fn new(mind: Mind) -> Head {
        Head { id: mind.id(), mind, line: VecDeque::new(), due: Vec::new(), spare: Vec::new(), out: MindOutput::default(), ticking: true }
    }
}

/// Something being said, for as long as its bubble shows.
#[derive(Clone, Debug)]
struct Speaking {
    by: AgentId,
    utterance: u64,
    speech: Speech,
    at: Tick,
}

pub struct Sim {
    cfg: SimConfig,
    /// The street's own seed (a loaded street keeps the one it was made with).
    seed: u64,
    name_salt: u64,
    world: World,
    /// Ascending id. Everyone who ever lived here except the body at the keyboard.
    heads: Vec<Head>,
    sources: Sources,
    /// Jobs handed to the slow source and not yet finally answered (kept so none is lost over a save or a change of source).
    in_flight: Vec<DeliberationJob>,
    player: Option<Player>,
    bot: Option<Bot>,
    telemetry: Telemetry,
    actions: Vec<(AgentId, Action)>,
    events: Vec<LedgerEvent>,
    speaking: Vec<Speaking>,
    fx: VecDeque<FxView>,
    /// Who handed something over lately, for the giving pose.
    gave_at: Vec<(AgentId, Tick)>,
    last_s1: Option<MindSource>,
    last_s2: Option<MindSource>,
    /// How many times the player has walked into this street.
    runs: u32,
    saved_at_end: bool,
}

/// The street before the player walks in: a fresh one living through its first days, or a saved one
/// living through the days between two runs. Always on offline sources.
pub struct Warmup {
    sim: Sim,
    from: Tick,
    until: Tick,
}

#[derive(Serialize)]
struct SaveOut<'a> {
    version: u32,
    seed: u64,
    name_salt: u64,
    runs: u32,
    world: &'a World,
    minds: Vec<SavedHeadRef<'a>>,
    in_flight: &'a [DeliberationJob],
}

#[derive(Serialize)]
struct SavedHeadRef<'a> {
    mind: &'a Mind,
    line: Vec<&'a Percepts>,
    ticking: bool,
}

#[derive(Deserialize)]
struct SaveIn {
    version: u32,
    seed: u64,
    name_salt: u64,
    runs: u32,
    world: World,
    minds: Vec<SavedHead>,
    in_flight: Vec<DeliberationJob>,
}

#[derive(Deserialize)]
struct SavedHead {
    mind: Mind,
    line: Vec<Percepts>,
    ticking: bool,
}

fn read_save(cfg: &SimConfig) -> Option<SaveIn> {
    let path = cfg.save_path.as_ref()?;
    let bytes = std::fs::read(path).ok()?;
    match serde_json::from_slice::<SaveIn>(&bytes) {
        Ok(s) if s.version == SAVE_VERSION && s.world.day_ticks() == cfg.day_ticks => Some(s),
        Ok(_) => {
            eprintln!("sim: the saved street at {path} does not fit this run; starting a fresh one");
            None
        }
        Err(e) => {
            eprintln!("sim: could not read the saved street at {path} ({e}); starting a fresh one");
            None
        }
    }
}

impl Sim {
    /// A saved street is loaded and lives through the interlude; otherwise a new one is made and warmed up.
    pub fn begin(cfg: SimConfig) -> Warmup {
        match read_save(&cfg) {
            Some(save) => Sim::resume(cfg, save),
            None => Sim::fresh(cfg),
        }
    }

    fn empty(cfg: SimConfig, seed: u64, name_salt: u64, world: World) -> Sim {
        let sources = cortex::build_offline(seed, cfg.lang);
        Sim {
            cfg,
            seed,
            name_salt,
            world,
            heads: Vec::new(),
            sources,
            in_flight: Vec::new(),
            player: None,
            bot: None,
            telemetry: Telemetry::default(),
            actions: Vec::new(),
            events: Vec::new(),
            speaking: Vec::new(),
            fx: VecDeque::new(),
            gave_at: Vec::new(),
            last_s1: None,
            last_s2: None,
            runs: 0,
            saved_at_end: false,
        }
    }

    fn fresh(cfg: SimConfig) -> Warmup {
        let world = World::generate(&WorldConfig::from(&cfg));
        let seed = cfg.seed;
        // Names are salted with something derived from the seed, never the seed itself.
        let name_salt = hash4(seed, 0x6E61, 0x6D65, 0);
        let mut sim = Sim::empty(cfg, seed, name_salt, world);
        let ids: Vec<AgentId> = sim.world.bodies().iter().map(|b| b.id).collect();
        let root = Rng::new(seed);
        let personas = mind::sample_population(ids.len(), sim.cfg.lang, &mut root.stream(Stream::Persona, 0));
        for (id, persona) in ids.into_iter().zip(personas) {
            let mind = Mind::new(id, persona, sim.mind_params(), root.stream(Stream::Mind, id.0));
            sim.heads.push(Head::new(mind));
        }
        let until = sim.cfg.warmup_days as Tick * sim.cfg.day_ticks;
        Warmup { sim, from: 0, until }
    }

    fn resume(cfg: SimConfig, save: SaveIn) -> Warmup {
        let mut sim = Sim::empty(cfg, save.seed, save.name_salt, save.world);
        sim.runs = save.runs;
        for h in save.minds {
            let mut head = Head::new(h.mind);
            head.line = h.line.into();
            head.ticking = h.ticking;
            sim.heads.push(head);
        }
        sim.heads.sort_by_key(|h| h.id);
        // A body left standing when the last run was put down walks off before the street goes on alone.
        if sim.world.body(PLAYER).is_some_and(|b| b.alive && !b.left) {
            sim.world.withdraw(PLAYER);
        }
        // Thinking that was under way when the street was saved is taken up again.
        let now = sim.world.tick();
        for job in save.in_flight {
            sim.sources.s2.submit(now, job.clone());
            sim.in_flight.push(job);
        }
        // The player walks in at a dawn, after the days between runs.
        let day = sim.cfg.day_ticks.max(1);
        let until = (now + sim.cfg.interlude_days as Tick * day).div_ceil(day) * day;
        Warmup { sim, from: now, until }
    }

    fn mind_params(&self) -> MindParams {
        MindParams { lang: self.cfg.lang, day_ticks: self.cfg.day_ticks, name_salt: self.name_salt }
    }

    /// Exactly one tick, steered by `input` (or by the scripted player, if one is set).
    pub fn step(&mut self, input: &PlayerInput) {
        match self.bot.take() {
            Some(mut bot) => {
                let scripted = bot.drive(self);
                self.bot = Some(bot);
                self.advance(Some(&scripted));
            }
            None => self.advance(Some(input)),
        }
    }

    pub fn tick(&self) -> Tick {
        self.world.tick()
    }
    pub fn world(&self) -> &World {
        &self.world
    }
    pub fn mind(&self, id: AgentId) -> Option<&Mind> {
        self.heads.binary_search_by_key(&id, |h| h.id).ok().map(|i| &self.heads[i].mind)
    }
    pub fn telemetry(&self) -> &Telemetry {
        &self.telemetry
    }
    /// A scripted player, for screenshots and short checks. It presses the same keys a person would.
    pub fn set_bot(&mut self, bot: Option<BotKind>) {
        self.bot = bot.map(|kind| Bot::new(kind, Rng::new(self.seed).stream(Stream::Bot, self.runs)));
    }
    /// Which control the scripted tour is exercising right now, if a tour is running.
    pub fn bot_stage(&self) -> Option<&'static str> {
        self.bot.as_ref().and_then(|b| b.stage())
    }
    /// The ledger events of the last tick.
    pub fn last_events(&self) -> &[LedgerEvent] {
        &self.events
    }
    /// How the player's run ended, once it has.
    pub fn game_over(&self) -> Option<GameOver> {
        self.player.as_ref().and_then(|p| p.over)
    }
    /// The street's name for someone (a pure function of the street and the id).
    pub fn street_name(&self, id: AgentId) -> String {
        agent_name(self.name_salt, id, self.cfg.lang)
    }

    /// Write the whole street (world and every mind) to `cfg.save_path`.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = self.cfg.save_path.as_ref() else { return Ok(()) };
        let out = SaveOut {
            version: SAVE_VERSION,
            seed: self.seed,
            name_salt: self.name_salt,
            runs: self.runs,
            world: &self.world,
            minds: self.heads.iter().map(|h| SavedHeadRef { mind: &h.mind, line: h.line.iter().collect(), ticking: h.ticking }).collect(),
            in_flight: &self.in_flight,
        };
        let bytes = serde_json::to_vec(&out).map_err(std::io::Error::other)?;
        let path = std::path::Path::new(path);
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        // Written beside the old save and moved over it, so a crash never leaves half a street.
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, path)
    }

    /// The player's body comes in at the west wall like anyone from outside, and the live sources (if any) take over.
    fn enter_player(&mut self) {
        let now = self.world.tick();
        if !self.cfg.offline {
            let cache_path = self.cfg.intuition_cache_path.as_ref().map(std::path::PathBuf::from);
            self.sources = cortex::build(&CortexConfig { offline: false, lang: self.cfg.lang, seed: self.seed, cache_path });
            for job in &self.in_flight {
                self.sources.s2.submit(now, job.clone());
            }
        }
        if !self.cfg.player_present {
            return;
        }
        self.world.spawn_body(PLAYER, PLAYER_BODY, PLAYER_CASH);
        self.runs += 1;
        let mut player = Player::new(now, self.world.fixtures().len());
        player.recount_street(self.heads.iter().filter(|h| h.ticking).map(|h| &h.mind), self.cfg.lang, self.name_salt);
        player.open_card(self.cfg.lang);
        self.player = Some(player);
        self.refresh_player();
    }

    /// One tick of the street. `input` is `None` while the player is not on it.
    fn advance(&mut self, input: Option<&PlayerInput>) {
        let now = self.world.tick();
        let on_street = self.world.body(PLAYER).is_some_and(|b| b.alive && !b.left) && self.player.is_some();
        let player_pos = if on_street { self.world.body(PLAYER).map(|b| b.pos) } else { None };
        let s1_live = self.sources.s1.live();
        self.actions.clear();

        // The body at the keyboard: its one action, by the same verbs as everyone else.
        if on_street {
            let lang = self.cfg.lang;
            let salt = self.name_salt;
            if let Some(p) = self.player.as_mut() {
                if now % SENSE_EVERY == 0 {
                    p.look(&self.world, lang, salt);
                }
                let idle = PlayerInput::default();
                let action = p.act(&self.world, input.unwrap_or(&idle));
                self.actions.push((PLAYER, action));
            }
        }

        // 1. Every living person, in ascending id: the body's own feel at once, looks only when old enough.
        for h in self.heads.iter_mut().filter(|h| h.ticking) {
            let me = self.world.self_sense(h.id);
            if (now + h.id.0 as Tick) % SENSE_EVERY == 0 {
                let mut look = h.spare.pop().unwrap_or_default();
                self.world.percepts_into(h.id, &mut look);
                h.line.push_back(look);
            }
            let delay = h.mind.perception_delay().clamp(MIN_REACTION_TICKS, MAX_REACTION_TICKS);
            while h.line.front().is_some_and(|p| now.saturating_sub(p.tick) >= delay) {
                let look = h.line.pop_front().expect("checked");
                self.telemetry.min_delay = self.telemetry.min_delay.min(now - look.tick);
                h.due.push(look);
            }
            let input = MindInput { now, me: &me, felt: self.world.felt(h.id), senses: &h.due, s1_live };
            h.mind.tick(&input, &mut h.out);
            h.spare.append(&mut h.due);
            self.actions.push((h.id, std::mem::replace(&mut h.out.action, Action::Idle)));

            // 2. What this mind asks of the fast and slow sources, and what it lets the telemetry see.
            if let Some(mut req) = h.out.ask_s1.take() {
                // Those nearest the player are answered first. The mind is told nothing of this: only the
                // request's place in the queue changes.
                if let Some(p) = player_pos {
                    req.salience += (1.0 - p.dist(me.pos) / S1_RANGE).max(0.0);
                }
                self.sources.s1.submit(req);
            }
            for job in h.out.ask_s2.drain(..) {
                self.in_flight.push(job.clone());
                self.sources.s2.submit(now, job);
            }
            for e in &h.out.events {
                self.telemetry.on_mind_event(e);
                match e {
                    MindEvent::Decided(t) => self.last_s1 = Some(t.source),
                    MindEvent::PlanSprung { .. } => {
                        if let (Some(p), Some(b)) = (self.player.as_ref(), self.world.body(h.id)) {
                            if on_street && p.sees_body(&self.world, h.id) {
                                self.fx.push_back(FxView { tick: now, pos: b.pos, fx: truth::Fx::Sprung { by: h.id } });
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        // 3. The world moves. Its events feed the counters, the picture, and the list of heads.
        self.events.clear();
        self.events.extend_from_slice(self.world.step(&self.actions));
        let steered = self.player.as_ref().map(|_| PLAYER);
        for i in 0..self.events.len() {
            let e = self.events[i].clone();
            self.telemetry.on_event(&e, &self.world, steered);
            self.on_event(&e, on_street);
        }
        self.telemetry.ticks += 1;
        self.telemetry.cash_ok &= self.world.census().balanced();

        // 4. Answers that have arrived, routed by agent in ascending id.
        let now = self.world.tick();
        let mut fast = self.sources.s1.poll(now);
        fast.sort_by_key(|r| (r.agent, r.req_id));
        for r in fast {
            if let Ok(i) = self.heads.binary_search_by_key(&r.agent, |h| h.id) {
                self.heads[i].mind.on_intuition(now, r);
            }
        }
        let mut slow = self.sources.s2.poll(now);
        slow.sort_by_key(|r| (r.agent, r.job_id, !r.provisional));
        for r in slow {
            if !r.provisional {
                self.in_flight.retain(|j| j.job_id() != r.job_id);
                self.telemetry.deliberations[telemetry::source_index(r.source)] += 1;
            }
            self.last_s2 = Some(r.source);
            if let Ok(i) = self.heads.binary_search_by_key(&r.agent, |h| h.id) {
                self.heads[i].mind.on_deliberation(now, r);
            }
        }

        while self.fx.front().is_some_and(|f| now.saturating_sub(f.tick) > FX_TICKS) {
            self.fx.pop_front();
        }
        self.speaking.retain(|s| now.saturating_sub(s.at) < view::BUBBLE_TICKS);
        self.gave_at.retain(|g| now.saturating_sub(g.1) < 12);
        if self.player.is_some() {
            self.refresh_player();
        }
        // The run is over: the street is kept as it stands.
        if self.game_over().is_some() && !self.saved_at_end {
            self.saved_at_end = true;
            if let Err(e) = self.save() {
                eprintln!("sim: could not save the street: {e}");
            }
        }
    }

    /// One ledger event, after the step that produced it.
    fn on_event(&mut self, e: &LedgerEvent, on_street: bool) {
        match &e.kind {
            EventKind::Spawned { who, .. } => {
                let steered = *who == PLAYER && self.cfg.player_present;
                if !steered && self.heads.binary_search_by_key(who, |h| h.id).is_err() {
                    self.add_newcomer(*who);
                }
            }
            EventKind::Died { who, .. } | EventKind::Left { who, .. } => {
                if let Ok(i) = self.heads.binary_search_by_key(who, |h| h.id) {
                    self.heads[i].ticking = false;
                    self.heads[i].line.clear();
                }
            }
            EventKind::Said { utterance, by, speech, .. } => {
                self.speaking.retain(|s| s.by != *by);
                self.speaking.push(Speaking { by: *by, utterance: *utterance, speech: speech.clone(), at: e.tick });
            }
            EventKind::Gave { by, .. } => self.gave_at.push((*by, e.tick)),
            _ => {}
        }
        if let Some(p) = self.player.as_mut() {
            p.on_event(e, &self.world, self.cfg.lang);
            if on_street {
                if let Some(fx) = p.fx_of(e, &self.world) {
                    self.fx.push_back(fx);
                }
            }
        }
    }

    /// Someone new has walked in: an empty head, with a character that fills a gap among those already here.
    fn add_newcomer(&mut self, id: AgentId) {
        let existing: Vec<[f32; 8]> = self.heads.iter().filter(|h| h.ticking).map(|h| h.mind.probe().latent).collect();
        let root = Rng::new(self.seed);
        let persona = mind::sample_newcomer(&existing, self.cfg.lang, &mut root.stream(Stream::Persona, id.0));
        let mind = Mind::new(id, persona, self.mind_params(), root.stream(Stream::Mind, id.0));
        let at = self.heads.partition_point(|h| h.id < id);
        self.heads.insert(at, Head::new(mind));
    }

    /// Keep the player's menu, hints and the slow-changing parts of the HUD up to date.
    fn refresh_player(&mut self) {
        let now = self.world.tick();
        let (lang, salt) = (self.cfg.lang, self.name_salt);
        let Some(p) = self.player.as_mut() else { return };
        if now % 30 == 0 || p.over.is_some() && p.epilogue_due {
            p.recount_street(self.heads.iter().filter(|h| h.ticking).map(|h| &h.mind), lang, salt);
        }
        p.refresh(&self.world, lang, salt);
    }
}

impl Warmup {
    /// Live through up to `max_ticks` more ticks. Returns how far along the wait is, 0..1.
    pub fn advance(&mut self, max_ticks: u32) -> f32 {
        for _ in 0..max_ticks {
            if self.sim.world.tick() >= self.until {
                break;
            }
            self.sim.advance(None);
        }
        self.progress()
    }
    pub fn progress(&self) -> f32 {
        let span = self.until.saturating_sub(self.from).max(1) as f32;
        (self.sim.world.tick().saturating_sub(self.from) as f32 / span).min(1.0)
    }
    pub fn world(&self) -> &World {
        &self.sim.world
    }
    pub fn telemetry(&self) -> &Telemetry {
        &self.sim.telemetry
    }
    /// A saved street living through the days between two runs, not a new one living its first days.
    pub fn resumed(&self) -> bool {
        self.from > 0
    }
    /// Live through whatever is left of the wait, then let the player in.
    pub fn finish(mut self) -> Sim {
        while self.sim.world.tick() < self.until {
            self.sim.advance(None);
        }
        self.sim.enter_player();
        self.sim
    }
}

impl Stage for Sim {
    fn step(&mut self, input: &PlayerInput) {
        Sim::step(self, input)
    }
    fn snapshot(&self) -> Snapshot {
        Sim::snapshot(self)
    }
    fn tick(&self) -> Tick {
        Sim::tick(self)
    }
}

#[cfg(test)]
mod tests;
