//! A scripted stand-in street: a dozen puppets that walk every drawing path of the frontend.
//! Nothing here thinks or decides. It exists so the picture can be checked before the simulation is linked,
//! and it never claims a live source: everything is marked `Local` / `Template`.

use contract::*;
use std::f32::consts::PI;
use truth::*;

/// Where the show is set: the last block, so that the gate is on screen.
const CX: f32 = 5250.0;
/// A short day, so that dawn, rain and night all pass within a minute.
const DAY: Tick = 360;
/// Every this many ticks the stage shows an ending card for a while.
const CYCLE: Tick = 480;

const ANIMS: [Anim; 20] = [
    Anim::Idle,
    Anim::AtEase,
    Anim::Rest,
    Anim::Walk,
    Anim::Run,
    Anim::Windup,
    Anim::WindupHeavy,
    Anim::StrikeLight,
    Anim::StrikeHeavy,
    Anim::Recover,
    Anim::Jump,
    Anim::AirStrike,
    Anim::Guard,
    Anim::Hurt,
    Anim::Bend,
    Anim::Down,
    Anim::Dead,
    Anim::Eat,
    Anim::Talk,
    Anim::Give,
];

const VENDING: FixtureId = FixtureId(0);
const DOOR_A: FixtureId = FixtureId(3);

const FIGHT_A: AgentId = AgentId(4);
const FIGHT_B: AgentId = AgentId(5);
const GIVER: AgentId = AgentId(6);
const TAKER: AgentId = AgentId(7);
const WALKER: AgentId = AgentId(8);
const LURKER: AgentId = AgentId(9);
const FALLEN: AgentId = AgentId(11);

/// The player's puppet: it answers the keyboard so the input mapping can be tried by hand.
#[derive(Clone)]
struct Hero {
    pos: Vec2,
    z: f32,
    facing: f32,
    /// Scripted poses still to play; the first is the current one.
    queue: Vec<(Anim, u32)>,
    spent: u32,
    stride: f32,
    moving: Option<bool>,
    guard: bool,
    held: Option<ItemKind>,
    speech: Option<SpeechView>,
}

#[derive(Clone)]
pub struct FakeStage {
    tick: Tick,
    lang: Lang,
    salt: u64,
    hero: Hero,
    fx: Vec<FxView>,
    talk: Vec<TalkLine>,
    target: u32,
    /// The hero follows a fixed routine instead of the keyboard.
    piloted: bool,
}

/// What the scripted hero is asked to do on tick `t`: a loop through walking, both strikes, guard, jump,
/// taking, eating, giving, speaking and a run back.
fn pilot(t: Tick) -> PlayerInput {
    let c = t % 300;
    let press = match c {
        60 => Some(Press::Light),
        80 => Some(Press::Heavy),
        112 => Some(Press::Jump),
        150 => Some(Press::Grab),
        172 => Some(Press::Use),
        200 => Some(Press::Give),
        226 => Some(Press::Say(2)),
        282 => Some(Press::Drop),
        _ => None,
    };
    let dir = match c {
        0..=49 => Vec2::new(1.0, 0.3),
        240..=269 => Vec2::new(-1.0, -0.5),
        _ => Vec2::ZERO,
    };
    PlayerInput { dir, run: c >= 240, guard: (92..106).contains(&c), press }
}

/// The pose at `c` within a list of (end tick, pose) segments, with progress through it.
fn seg(c: Tick, parts: &[(Tick, Anim)]) -> (Anim, f32) {
    let mut start = 0;
    for &(end, anim) in parts {
        if c < end {
            return (anim, (c - start) as f32 / (end - start).max(1) as f32);
        }
        start = end;
    }
    (Anim::Idle, (c % 30) as f32 / 30.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

impl FakeStage {
    pub fn new(seed: u64, lang: Lang, piloted: bool) -> FakeStage {
        FakeStage {
            tick: 0,
            lang,
            salt: seed,
            hero: Hero {
                pos: Vec2::new(CX, 112.0),
                z: 0.0,
                facing: 1.0,
                queue: Vec::new(),
                spent: 0,
                stride: 0.0,
                moving: None,
                guard: false,
                held: Some(ItemKind::Bat),
                speech: None,
            },
            fx: Vec::new(),
            talk: Vec::new(),
            target: FIGHT_A.0,
            piloted,
        }
    }

    fn tx(&self, zh: &str, en: &str) -> String {
        match self.lang {
            Lang::Zh => zh.to_string(),
            Lang::En => en.to_string(),
        }
    }

    fn name(&self, id: AgentId) -> String {
        agent_name(self.salt, id, self.lang)
    }

    fn emit(&mut self, pos: Vec2, fx: Fx) {
        self.fx.push(FxView { tick: self.tick, pos, fx });
    }

    fn say_menu(&self) -> Vec<SayOption> {
        let page: [SpeechKind; 9] = if (self.tick / 240) % 2 == 0 {
            [
                SpeechKind::Accept,
                SpeechKind::Refuse,
                SpeechKind::Demand,
                SpeechKind::Offer,
                SpeechKind::Threaten,
                SpeechKind::Yield,
                SpeechKind::Taunt,
                SpeechKind::Warn,
                SpeechKind::CallHelp,
            ]
        } else {
            [
                SpeechKind::Tell,
                SpeechKind::Ask,
                SpeechKind::Pledge,
                SpeechKind::Bark,
                SpeechKind::Demand,
                SpeechKind::Offer,
                SpeechKind::Yield,
                SpeechKind::Taunt,
                SpeechKind::Warn,
            ]
        };
        page.iter().map(|&kind| SayOption { kind, label: speech_label(kind, self.lang).to_string() }).collect()
    }

    fn hero_step(&mut self, input: &PlayerInput) {
        let free = self.hero.queue.is_empty();
        self.hero.guard = input.guard && free;
        self.hero.moving = None;
        if free && !input.guard && input.dir.len() > 0.1 {
            let spec = body_spec(BodyType::Light);
            let speed = if input.run { spec.run } else { spec.walk } * DT;
            let d = input.dir.norm();
            self.hero.pos.x = (self.hero.pos.x + d.x * speed).clamp(20.0, WORLD_W - 20.0);
            self.hero.pos.y = (self.hero.pos.y + d.y * speed * 0.6).clamp(0.0, WORLD_D);
            if d.x.abs() > 0.05 {
                self.hero.facing = d.x.signum();
            }
            self.hero.stride = (self.hero.stride + if input.run { 1.6 } else { 1.0 } / 24.0).fract();
            self.hero.moving = Some(input.run);
        }
        if let Some((anim, len)) = self.hero.queue.first().copied() {
            self.hero.spent += 1;
            self.hero.z = if anim == Anim::Jump { 70.0 * (PI * self.hero.spent as f32 / len as f32).sin() } else { 0.0 };
            if self.hero.spent >= len {
                self.hero.queue.remove(0);
                self.hero.spent = 0;
                self.hero.z = 0.0;
            }
        }
        if let Some(s) = self.hero.speech.as_mut() {
            s.ticks_left = s.ticks_left.saturating_sub(1);
            if s.ticks_left == 0 {
                self.hero.speech = None;
            }
        }
        let Some(press) = input.press else { return };
        let here = self.hero.pos;
        let target = AgentId(self.target);
        match press {
            Press::CycleTarget => self.target = if self.target >= 12 { 1 } else { self.target + 1 },
            Press::Say(i) => {
                if let Some(opt) = self.say_menu().get(i as usize) {
                    self.hero.speech = Some(SpeechView {
                        utterance: make_id(PLAYER, self.tick as u32),
                        kind: opt.kind,
                        to: Some(target),
                        good: matches!(opt.kind, SpeechKind::Demand | SpeechKind::Offer).then_some(Good::Items { kind: ItemKind::Food, n: 1 }),
                        want: (opt.kind == SpeechKind::Offer).then_some(Good::Cash(1)),
                        loud: opt.kind == SpeechKind::CallHelp,
                        text: Some(opt.label.clone()),
                        ticks_left: 45,
                    });
                }
            }
            _ if !self.hero.queue.is_empty() => {}
            Press::Jump => self.hero.queue = vec![(Anim::Jump, 18)],
            Press::Light => {
                let s = strike_spec(false, self.hero.held);
                self.hero.queue = vec![(Anim::Windup, s.windup as u32), (Anim::StrikeLight, s.active as u32), (Anim::Recover, s.recover as u32)];
            }
            Press::Heavy => {
                let s = strike_spec(true, self.hero.held);
                self.hero.queue = vec![(Anim::WindupHeavy, s.windup as u32), (Anim::StrikeHeavy, s.active as u32), (Anim::Recover, s.recover as u32)];
            }
            Press::Grab => {
                self.hero.queue = vec![(Anim::Bend, 10)];
                let next = match self.hero.held {
                    None => ItemKind::Food,
                    Some(k) => ItemKind::ALL[(ItemKind::ALL.iter().position(|x| *x == k).unwrap_or(0) + 1) % ItemKind::ALL.len()],
                };
                self.hero.held = Some(next);
                self.emit(here, Fx::Took { by: PLAYER, what: next });
            }
            Press::Drop => {
                if let Some(what) = self.hero.held.take() {
                    self.emit(here, Fx::Dropped { by: PLAYER, what });
                }
            }
            Press::Use | Press::UseSlot(_) => {
                self.hero.queue = vec![(Anim::Eat, 20)];
                self.emit(here, Fx::Ate { who: PLAYER });
            }
            Press::Give | Press::GiveCoin => {
                self.hero.queue = vec![(Anim::Give, 12)];
                let what = match (press, self.hero.held) {
                    (Press::Give, Some(kind)) => Good::Items { kind, n: 1 },
                    _ => Good::Cash(1),
                };
                self.emit(here, Fx::Gave { from: PLAYER, to: target, what });
            }
        }
    }

    /// The events the puppets' scripts call for on this tick.
    fn script_events(&mut self) {
        let t = self.tick;
        let a = Vec2::new(CX + 60.0, 130.0);
        let b = Vec2::new(CX + 112.0, 130.0);
        let hit = |on, heavy, blocked, from_behind| Fx::Hit { on, heavy, blocked, from_behind, caught_bending: false };
        match t % 150 {
            24 => self.emit(b, hit(FIGHT_B, false, false, false)),
            51 => self.emit(a, hit(FIGHT_A, true, true, false)),
            74 => self.emit(a, Fx::Feint { by: FIGHT_A }),
            96 => {
                self.emit(b, hit(FIGHT_B, true, false, true));
                self.emit(b, Fx::Downed { who: FIGHT_B });
            }
            120 => self.emit(Vec2::new(b.x - 10.0, b.y), Fx::Whiff),
            _ => {}
        }
        let giver = Vec2::new(CX - 70.0, 172.0);
        let taker = Vec2::new(CX - 15.0, 174.0);
        match t % 120 {
            10 => self.emit(giver, Fx::Gave { from: GIVER, to: TAKER, what: Good::Items { kind: ItemKind::Food, n: 1 } }),
            38 => self.emit(taker, Fx::Ate { who: TAKER }),
            58 => self.emit(Vec2::new(taker.x + 18.0, taker.y), Fx::Took { by: TAKER, what: ItemKind::Scraps }),
            75 => self.emit(Vec2::new(taker.x + 18.0, taker.y), Fx::Dropped { by: TAKER, what: ItemKind::Scraps }),
            100 => self.emit(taker, Fx::Gave { from: TAKER, to: GIVER, what: Good::Cash(1) }),
            _ => {}
        }
        let fallen = Vec2::new(CX + 255.0, 165.0);
        match t % 300 {
            150 => self.emit(fallen, Fx::Finished { who: FALLEN }),
            200 => {
                self.emit(fallen, Fx::Looted { by: WALKER, from: FALLEN, what: ItemKind::Key });
                self.emit(Vec2::new(CX - 100.0, 6.0), Fx::Sprung { by: LURKER });
            }
            250 => self.emit(Vec2::new(CX + 20.0, 100.0), Fx::BrokeOpen { fixture: VENDING }),
            _ => {}
        }
        if t % 120 == 60 {
            let kind = [NoiseKind::Blows, NoiseKind::Crash, NoiseKind::Steps][((t / 120) % 3) as usize];
            let pos = if (t / 120) % 2 == 0 { Vec2::new(CX - 700.0, 100.0) } else { Vec2::new(CX + 240.0, 40.0) };
            self.emit(pos, Fx::Noise { kind });
        }
        if t % 50 == 25 {
            let lines: [(u32, &str, &str, bool, bool); 8] = [
                (3, "那个新来的身上有三块钱。", "The new one is carrying three coins.", true, false),
                (8, "售货机天亮才上货。", "The machine fills up at dawn.", false, false),
                (6, "新来的昨晚砸了机器。", "The new one smashed the machine last night.", true, true),
                (4, "别在雨里跟他动手。", "Never fight him in the rain.", false, false),
                (7, "他给过我一口吃的。", "He gave me a bite once.", true, false),
                (2, "门洞里有人。", "Somebody is in the doorway.", false, true),
                (5, "新来的从背后打人。", "The new one hits from behind.", true, true),
                (12, "闸门要十二块。", "The gate takes twelve.", false, false),
            ];
            let (who, zh, en, about_me, offscreen) = lines[((t / 50) % 8) as usize];
            let line = TalkLine { tick: t, speaker: self.name(AgentId(who)), text: self.tx(zh, en), about_me, offscreen };
            self.talk.push(line);
            if self.talk.len() > 12 {
                self.talk.remove(0);
            }
        }
    }

    fn base(&self, id: AgentId, body: BodyType, palette: u8, pos: Vec2, facing: f32) -> AgentView {
        let t = self.tick;
        let p = self.hero.pos;
        let drift = Vec2::new(40.0 * ((t as f32 + id.0 as f32 * 37.0) / 50.0).sin(), 12.0 * ((t as f32) / 70.0 + id.0 as f32).cos());
        AgentView {
            id,
            name: self.name(id),
            is_player: false,
            body,
            palette,
            pos,
            z: 0.0,
            facing,
            anim: Anim::AtEase,
            anim_t: (t % 30) as f32 / 30.0,
            posture: Posture::Fine,
            health: 0.3 + 0.07 * (id.0 % 10) as f32,
            held: None,
            keys: Vec::new(),
            squared: false,
            unseen: false,
            unrecognised: false,
            face: Face::default(),
            speech: None,
            since_hit: 9999,
            crew: Some((id.0 % 3) as u8),
            believes_player_at: Some(p.add(drift)),
            debug: vec![format!("intent: watch:a0 ({})", id.0), "bias: none".to_string()],
        }
    }

    fn hero_view(&self) -> AgentView {
        let h = &self.hero;
        let (anim, anim_t) = match (h.queue.first(), h.guard, h.moving) {
            (Some(&(anim, len)), _, _) => (anim, h.spent as f32 / len as f32),
            (None, true, _) => (Anim::Guard, 0.0),
            (None, false, Some(run)) => (if run { Anim::Run } else { Anim::Walk }, h.stride),
            (None, false, None) if h.speech.is_some() => (Anim::Talk, (self.tick % 30) as f32 / 30.0),
            (None, false, None) => (Anim::Idle, (self.tick % 30) as f32 / 30.0),
        };
        AgentView {
            id: PLAYER,
            name: self.tx("你", "You"),
            is_player: true,
            anim,
            anim_t,
            z: h.z,
            held: h.held,
            keys: vec![FixtureId(5)],
            squared: true,
            speech: h.speech.clone(),
            health: 0.55 + 0.4 * (self.tick as f32 / 90.0).cos(),
            crew: None,
            believes_player_at: None,
            debug: Vec::new(),
            ..self.base(PLAYER, BodyType::Light, 0, h.pos, h.facing)
        }
    }

    fn puppets(&self) -> Vec<AgentView> {
        let t = self.tick;
        let tf = t as f32;
        let mut out = Vec::new();

        // 1: every pose in turn.
        let anim = ANIMS[((t / 40) % 20) as usize];
        let at = (t % 40) as f32 / 40.0;
        let mut v = self.base(AgentId(1), BodyType::Light, 1, Vec2::new(CX - 255.0, 70.0), 1.0);
        v.anim = anim;
        v.anim_t = at;
        v.z = if matches!(anim, Anim::Jump | Anim::AirStrike) { 60.0 * (PI * at).sin() } else { 0.0 };
        v.posture = match anim {
            Anim::Down => Posture::Down,
            Anim::Dead => Posture::Dead,
            Anim::Hurt => Posture::Hurt,
            _ => Posture::Fine,
        };
        v.held = Some(ItemKind::Pipe);
        v.squared = !matches!(anim, Anim::AtEase | Anim::Rest | Anim::Eat | Anim::Talk | Anim::Give);
        v.debug = vec![format!("pose: {anim:?}")];
        out.push(v);

        // 2: every face in turn.
        let k = ((t / 30) % 20) as usize;
        let mut v = self.base(AgentId(2), BodyType::Medium, 1, Vec2::new(CX - 150.0, 155.0), 1.0);
        v.face = Face {
            expr: Some(Expression::ALL[k]),
            about: Some(match k % 3 {
                0 => Focus::Agent(PLAYER),
                1 => Focus::Fixture(VENDING),
                _ => Focus::Spot(Vec2::new(CX - 40.0, 120.0)),
            }),
            mood: Some(Expression::ALL[(k + 7) % 20]),
            gaze: Some(Focus::Agent(AgentId(3))),
        };
        v.keys = vec![FixtureId(6)];
        out.push(v);

        // 3: every kind of speech in turn.
        let kind = SpeechKind::ALL[((t / 60) % 13) as usize];
        let mut v = self.base(AgentId(3), BodyType::Heavy, 1, Vec2::new(CX + 165.0, 62.0), -1.0);
        if t % 60 < 48 {
            let food = Good::Items { kind: ItemKind::Food, n: 1 };
            let (good, want, zh, en) = match kind {
                SpeechKind::Bark => (None, None, "喂！", "Hey!"),
                SpeechKind::Demand => (Some(Good::Cash(0)), None, "把钱拿出来。", "Hand over your money."),
                SpeechKind::Offer => (Some(Good::Items { kind: ItemKind::Pipe, n: 1 }), Some(Good::Items { kind: ItemKind::Food, n: 3 }), "铁管换三份吃的。", "A pipe for three meals."),
                SpeechKind::Accept => (None, None, "行。", "Fine."),
                SpeechKind::Refuse => (None, None, "不行。", "No."),
                SpeechKind::Threaten => (None, None, "再过来试试。", "Come closer and see."),
                SpeechKind::Yield => (None, None, "我认了。", "I give up."),
                SpeechKind::Taunt => (None, None, "就这点本事？", "Is that all you have?"),
                SpeechKind::Warn => (None, None, "当心门洞。", "Mind the doorway."),
                SpeechKind::CallHelp => (None, None, "来人！", "Somebody!"),
                SpeechKind::Tell => (Some(Good::News), None, "听说他砸了机器。", "They say he broke the machine."),
                SpeechKind::Ask => (None, None, "你去堵他后路。", "You cut off his way back."),
                SpeechKind::Pledge => (Some(food), None, "你给我吃的，我不动你。", "Feed me and I leave you be."),
            };
            v.anim = Anim::Talk;
            v.speech = Some(SpeechView {
                utterance: t / 60,
                kind,
                to: Some(if (t / 60) % 2 == 0 { PLAYER } else { AgentId(2) }),
                good,
                want,
                loud: matches!(kind, SpeechKind::Bark | SpeechKind::CallHelp | SpeechKind::Warn),
                text: Some(self.tx(zh, en)),
                ticks_left: (48 - t % 60) as u32,
            });
        }
        v.face.expr = Some(Expression::Smug);
        v.face.about = Some(Focus::Agent(PLAYER));
        out.push(v);

        // 4 and 5: a fight, with a blocked blow, a feint, a knock-down and a miss.
        let c = t % 150;
        let (anim, at) = seg(
            c,
            &[
                (20, Anim::Idle),
                (24, Anim::Windup),
                (27, Anim::StrikeLight),
                (34, Anim::Recover),
                (44, Anim::Idle),
                (60, Anim::Guard),
                (70, Anim::Idle),
                (74, Anim::WindupHeavy),
                (82, Anim::Guard),
                (85, Anim::Idle),
                (96, Anim::WindupHeavy),
                (99, Anim::StrikeHeavy),
                (113, Anim::Recover),
                (116, Anim::Idle),
                (120, Anim::Windup),
                (123, Anim::StrikeLight),
                (130, Anim::Recover),
            ],
        );
        let mut v = self.base(FIGHT_A, BodyType::Medium, 2, Vec2::new(CX + 60.0, 130.0), 1.0);
        v.anim = anim;
        v.anim_t = at;
        v.squared = true;
        v.held = Some(ItemKind::Pipe);
        v.since_hit = if c >= 51 { (c - 51) as u32 } else { 9999 };
        v.face.expr = Some(if c >= 96 { Expression::Smug } else { Expression::Rage });
        v.face.about = Some(Focus::Agent(FIGHT_B));
        out.push(v);

        let (anim, at) = seg(
            c,
            &[
                (24, Anim::Idle),
                (32, Anim::Hurt),
                (40, Anim::Idle),
                (51, Anim::WindupHeavy),
                (54, Anim::StrikeHeavy),
                (68, Anim::Recover),
                (96, Anim::Idle),
                (140, Anim::Down),
            ],
        );
        let mut v = self.base(FIGHT_B, BodyType::Light, 2, Vec2::new(CX + 112.0, 130.0), -1.0);
        v.anim = anim;
        v.anim_t = at;
        v.squared = true;
        v.posture = match c {
            0..=23 => Posture::Fine,
            24..=67 => Posture::Hurt,
            68..=95 => Posture::Staggering,
            96..=139 => Posture::Down,
            _ => Posture::Hurt,
        };
        v.since_hit = if c >= 96 { (c - 96) as u32 } else if c >= 24 { (c - 24) as u32 } else { 9999 };
        v.face.expr = Some(if c >= 96 { Expression::Pain } else if c >= 68 { Expression::Fear } else { Expression::Stubborn });
        v.face.about = Some(Focus::Agent(FIGHT_A));
        out.push(v);

        // 6 and 7: handing over, eating, picking up, putting down, paying back.
        let c = t % 120;
        let mut v = self.base(GIVER, BodyType::Heavy, 2, Vec2::new(CX - 70.0, 172.0), 1.0);
        if c < 20 {
            v.anim = Anim::Give;
            v.anim_t = c as f32 / 20.0;
            v.held = Some(ItemKind::Food);
        }
        out.push(v);
        let (anim, at) = seg(c, &[(20, Anim::AtEase), (40, Anim::Eat), (50, Anim::AtEase), (60, Anim::Bend), (90, Anim::AtEase), (110, Anim::Give)]);
        let mut v = self.base(TAKER, BodyType::Light, 3, Vec2::new(CX - 15.0, 174.0), -1.0);
        v.anim = if anim == Anim::Idle { Anim::AtEase } else { anim };
        v.anim_t = at;
        v.held = (20..40).contains(&c).then_some(ItemKind::Food);
        v.face.expr = Some(Expression::Hungry);
        out.push(v);

        // 8: a walk out, hurt and then reeling, and a run back.
        let c = t % 400;
        let mut v = self.base(WALKER, BodyType::Medium, 3, Vec2::new(CX, 100.0), 1.0);
        if c < 200 {
            v.pos.x = lerp(CX - 330.0, CX + 330.0, c as f32 / 200.0);
            v.anim = Anim::Walk;
            v.anim_t = (c % 24) as f32 / 24.0;
            v.posture = if c < 100 { Posture::Hurt } else if c < 140 { Posture::Staggering } else { Posture::Fine };
        } else if c < 320 {
            v.pos.x = lerp(CX + 330.0, CX - 330.0, (c - 200) as f32 / 120.0);
            v.facing = -1.0;
            v.anim = Anim::Run;
            v.anim_t = (c % 15) as f32 / 15.0;
        } else {
            v.pos.x = CX - 330.0;
        }
        v.face.mood = Some(Expression::Alert);
        out.push(v);

        // 9: in a doorway where the player cannot see, then out of it.
        let c = t % 300;
        let mut v = self.base(LURKER, BodyType::Light, 4, Vec2::new(CX - 100.0, 6.0), 1.0);
        v.unseen = c < 200;
        v.squared = true;
        v.anim = Anim::Idle;
        if c >= 200 {
            v.pos.y = 6.0 + ((c - 200) as f32 * 2.0).min(50.0);
            if c < 225 {
                v.anim = Anim::Walk;
                v.anim_t = (c % 24) as f32 / 24.0;
            }
        }
        v.face.expr = Some(Expression::Plotting);
        v.face.about = Some(Focus::Agent(PLAYER));
        out.push(v);

        // 10: too far to tell who.
        let mut v = self.base(AgentId(10), BodyType::Heavy, 3, Vec2::new(CX - 385.0 + 20.0 * (tf / 60.0).sin(), 50.0), (tf / 60.0).cos().signum());
        v.unrecognised = true;
        v.anim = Anim::Walk;
        v.anim_t = (t % 32) as f32 / 32.0;
        out.push(v);

        // 11: on the ground, giving up; then finished and searched.
        let c = t % 300;
        let mut v = self.base(FALLEN, BodyType::Medium, 4, Vec2::new(CX + 255.0, 165.0), -1.0);
        if c < 150 {
            v.anim = Anim::Down;
            v.anim_t = c as f32 / 150.0;
            v.posture = Posture::Down;
            v.face.expr = Some(Expression::Fear);
            if (30..75).contains(&c) {
                v.speech = Some(SpeechView {
                    utterance: 9000 + t / 300,
                    kind: SpeechKind::Yield,
                    to: Some(WALKER),
                    good: None,
                    want: None,
                    loud: false,
                    text: Some(self.tx("别打了。", "Enough.")),
                    ticks_left: (75 - c) as u32,
                });
            }
        } else {
            v.anim = Anim::Dead;
            v.posture = Posture::Dead;
        }
        out.push(v);

        // 12: settled and resting.
        let mut v = self.base(AgentId(12), BodyType::Heavy, 4, Vec2::new(CX + 335.0, 45.0), -1.0);
        v.anim = Anim::Rest;
        v.anim_t = (t % 60) as f32 / 60.0;
        v.face.expr = Some(Expression::Bored);
        out.push(v);
        out
    }

    fn hud(&self) -> Hud {
        let t = self.tick;
        let tf = t as f32;
        let talker = AgentId(3);
        let mut pending = Vec::new();
        let c = t % 240;
        if (60..200).contains(&c) {
            let (kind, good, want, zh, en) = match (t / 240) % 4 {
                0 => (SpeechKind::Demand, Some(Good::Cash(2)), None, "两块钱，现在。", "Two coins. Now."),
                1 => (SpeechKind::Offer, Some(Good::Items { kind: ItemKind::Medkit, n: 1 }), Some(Good::Cash(2)), "药换两块钱。", "A medkit for two coins."),
                2 => (SpeechKind::Ask, None, None, "帮我盯着门洞。", "Watch the doorway for me."),
                _ => (SpeechKind::Threaten, None, None, "别碰那台机器。", "Leave that machine alone."),
            };
            pending.push(Proposition {
                utterance: 100 + t / 240,
                from: talker,
                name: self.name(talker),
                kind,
                good,
                want,
                text: Some(self.tx(zh, en)),
                ticks_left: (200 - c) as u32,
            });
        }
        if (120..200).contains(&c) {
            pending.push(Proposition {
                utterance: 500 + t / 240,
                from: TAKER,
                name: self.name(TAKER),
                kind: SpeechKind::Demand,
                good: Some(Good::Items { kind: ItemKind::Food, n: 1 }),
                want: None,
                text: Some(self.tx("给口吃的吧。", "Spare a bite.")),
                ticks_left: (200 - c) as u32,
            });
        }
        let hints = [
            self.tx("拿起地上的吃的", "pick up the food"),
            self.tx("向售货机买一份（1 枚硬币）", "buy from the machine (1 coin)"),
            self.tx("搜倒地的人", "search the fallen body"),
        ];
        let prompts = [
            self.tx("你饿了：R 吃手里的东西。", "You are hungry: R eats what you hold."),
            self.tx("有人向你要东西：F 给，C 开口答复。", "Someone wants something: F gives, C answers."),
            self.tx("对着倒地的人长按 K 就是补刀。", "Hold K at a fallen body to finish it."),
            self.tx("售货机收一枚硬币；长按 K 可以砸它。", "The machine takes a coin; hold K to smash it."),
        ];
        let over = (t % CYCLE >= 410).then_some(if (t / CYCLE) % 2 == 0 { GameOver::ThroughTheGate } else { GameOver::Died });
        Hud {
            health: 0.55 + 0.4 * (tf / 90.0).cos(),
            stamina: (tf / 40.0).sin().abs(),
            hunger: (t % 600) as f32 / 600.0,
            held: self.hero.held,
            pouch: vec![ItemKind::Food, ItemKind::Medkit],
            keys: 1,
            cash: 3 + ((t / 100) % 6) as u32,
            toll: 12,
            nickname: (t >= 150).then(|| self.tx("快手", "Quickhands")),
            street_prices: vec![
                (self.tx("铁管", "pipe"), self.tx("3 份吃的", "3 food")),
                (self.tx("药", "medkit"), self.tx("2 块钱", "2 coins")),
            ],
            talk: self.talk.clone(),
            said_of_me: vec![
                self.tx("新来的昨晚砸了机器。", "The new one smashed the machine last night."),
                self.tx("新来的从背后打人。", "The new one hits from behind."),
                self.tx("他给过我一口吃的。", "He gave me a bite once."),
            ],
            did_in_fact: vec![
                self.tx("你只踢了机器一脚，没砸开。", "You kicked the machine once; it held."),
                self.tx("你从正面打了一个举着防的人。", "You struck a guarding man from the front."),
                self.tx("你给了他一份吃的。", "You gave him one meal."),
            ],
            pending,
            say_menu: self.say_menu(),
            target: Some(AgentId(self.target)),
            grab_hint: ((t / 90) % 4 != 3).then(|| hints[((t / 90) % 4) as usize].clone()),
            prompts: vec![prompts[((t / 150) % 4) as usize].clone()],
            jev: SourceStatus { live: false, calls: 0, cache_hits: t / 9, errors: 0, avg_latency_ms: 0 },
            claude: SourceStatus { live: false, calls: 0, cache_hits: 0, errors: 0, avg_latency_ms: 0 },
            day: (t / DAY) as u32,
            phase: (t % DAY) as f32 / DAY as f32,
            alive_npcs: if t % 300 < 150 { 12 } else { 11 },
            game_over: over,
            epilogue: if over.is_some() {
                vec![
                    self.tx("你攒够了十二块钱，是从三个人的饭钱里来的。", "You raised twelve coins, out of three people's meals."),
                    self.tx("这条街会记得：新来的砸过机器（这不是真的）。", "The street will remember: the new one broke the machine (untrue)."),
                    self.tx("有人从此不在雨天靠近闸门。", "Someone will never go near the gate in rain again."),
                    self.tx("你给过吃的那个人，替你说过一句话。", "The one you fed spoke up for you once."),
                ]
            } else {
                vec![self.tx("迷信：雨天别靠近闸门。", "Superstition: keep away from the gate in rain.")]
            },
        }
    }
}

impl Stage for FakeStage {
    fn step(&mut self, input: &PlayerInput) {
        self.tick += 1;
        let t = self.tick;
        self.fx.retain(|f| f.tick + 30 > t);
        if self.piloted {
            self.hero_step(&pilot(t));
        } else {
            self.hero_step(input);
        }
        self.script_events();
    }

    fn snapshot(&self) -> Snapshot {
        let t = self.tick;
        let phase = (t % DAY) as f32 / DAY as f32;
        let night = is_night(phase);
        let raining = (150..400).contains(&(t % 720));
        let mut agents = vec![self.hero_view()];
        agents.extend(self.puppets());
        let broken = t % 300 >= 250;
        let fix = |id: u32, kind, x: f32, y: f32| FixtureView {
            id: FixtureId(id),
            kind,
            pos: Vec2::new(x, y),
            stock: 0,
            price: None,
            broken: false,
            tell: false,
            player_has_key: false,
        };
        let fixtures = vec![
            FixtureView { stock: if broken { 0 } else { 3 }, price: Some(COIN_PRICE), broken, ..fix(VENDING.0, FixtureKind::Vending, CX + 20.0, 100.0) },
            FixtureView { stock: 2, ..fix(1, FixtureKind::Dumpster, CX - 300.0, 16.0) },
            FixtureView { stock: 1, ..fix(2, FixtureKind::ClinicBox, CX + 300.0, 10.0) },
            FixtureView { tell: t % 300 < 200, ..fix(DOOR_A.0, FixtureKind::Doorway, CX - 100.0, 4.0) },
            fix(4, FixtureKind::Doorway, CX + 215.0, 4.0),
            FixtureView { player_has_key: true, ..fix(5, FixtureKind::Stash, CX - 200.0, 12.0) },
            FixtureView { tell: true, stock: 2, ..fix(6, FixtureKind::Stash, CX + 95.0, 12.0) },
            FixtureView { price: Some(12), ..fix(7, FixtureKind::Gate, WORLD_W - 30.0, 100.0) },
        ];
        let item = |id: u32, kind, x: f32, y: f32, cash| ItemView { id: ItemId(id), kind, pos: Vec2::new(x, y), cash };
        let items = vec![
            item(0, ItemKind::Food, CX - 40.0, 120.0, 0),
            item(1, ItemKind::Scraps, CX - 280.0, 40.0, 0),
            item(2, ItemKind::Medkit, CX + 285.0, 34.0, 0),
            item(3, ItemKind::Cash, CX + 180.0, 150.0, 2),
            item(4, ItemKind::Pipe, CX - 180.0, 110.0, 0),
            item(5, ItemKind::Bat, CX + 130.0, 185.0, 0),
            item(6, ItemKind::Key, CX + 30.0, 160.0, 0),
        ];
        let tie = |from: AgentId, to: AgentId, kind, strength, witnessed| TieView { from, to, kind, strength, witnessed };
        let ties = vec![
            tie(GIVER, TAKER, TieKind::GivesTo, 0.7, true),
            tie(WALKER, FALLEN, TieKind::Backs, if t % 300 > 100 { 0.8 } else { 0.3 }, true),
            tie(FIGHT_A, FIGHT_B, TieKind::Resents, 0.9, false),
            tie(LURKER, PLAYER, TieKind::Fears, 0.5, false),
            tie(AgentId(2), AgentId(3), TieKind::Backs, 0.4, false),
        ];
        Snapshot {
            tick: t,
            raining,
            night,
            phase,
            player_sight: if night { SIGHT_NIGHT } else { SIGHT_DAY } * if raining { SIGHT_RAIN_FACTOR } else { 1.0 },
            agents,
            items,
            fixtures,
            fx: self.fx.clone(),
            ties,
            hud: self.hud(),
            last_s1: Some(MindSource::Local),
            last_s2: Some(MindSource::Template),
        }
    }

    fn tick(&self) -> Tick {
        self.tick
    }
}
