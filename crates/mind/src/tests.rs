//! Short end-to-end checks: a mind fed hand-built input, never a world.

use crate::*;
use contract::*;

fn persona(latent: [f32; 8]) -> Persona {
    Persona {
        latent,
        voice: Voice { talkative: 0.5, crude: 0.5, catchphrase: "listen".into(), tic: "eh".into(), manner: "blunt".into() },
    }
}

fn mind(id: u32, latent: [f32; 8]) -> Mind {
    let params = MindParams { lang: Lang::En, day_ticks: 9000, name_salt: 7 };
    Mind::new(AgentId(id), persona(latent), params, Rng::new(5).stream(Stream::Mind, id))
}

fn sense(id: u32, pos: Vec2) -> SelfSense {
    SelfSense {
        id: AgentId(id),
        pos,
        facing: 1.0,
        body: BodyType::Medium,
        condition: Condition::Fresh,
        wind: Wind::Fresh,
        hunger: HungerFeel::Full,
        held: None,
        pouch: Vec::new(),
        cash: 0,
        doing: Doing::Idle,
        in_doorway: None,
        free: true,
        squared: false,
        sight: SIGHT_DAY,
        rear_sense: REAR_SENSE,
        hearing: HEARING,
        refused: None,
    }
}

fn look(tick: Tick) -> Percepts {
    Percepts { tick, ambient: Ambient { phase: 0.3, ..Default::default() }, ..Default::default() }
}

fn seen(id: Option<u32>, blob: u32, pos: Vec2, facing: f32, body: BodyType) -> SeenAgent {
    SeenAgent {
        id: id.map(AgentId),
        blob,
        pos,
        facing,
        body,
        posture: Posture::Fine,
        doing: Some(Doing::Idle),
        hand: HandSeen::Empty,
        keys: Vec::new(),
        in_doorway: None,
        squared: false,
    }
}

fn machine(pos: Vec2) -> SeenFixture {
    SeenFixture { id: FixtureId(1), kind: FixtureKind::Vending, pos, gives: Some(ItemKind::Food), price: Some(1), stock: StockHint::Plenty, broken: false, tell: false }
}

/// A one-body stand-in for the world, just enough to walk to a machine, buy and eat.
struct Body {
    s: SelfSense,
    busy: Tick,
    pending: Option<Action>,
}

impl Body {
    fn step(&mut self, a: &Action, machine_at: Vec2) {
        self.s.refused = None;
        if self.busy > 0 {
            self.busy -= 1;
            if self.busy == 0 {
                match self.pending.take() {
                    Some(Action::Grab { .. }) => {
                        self.s.cash -= 1;
                        self.s.held = Some(CarriedItem { id: ItemId(9), kind: ItemKind::Food, opens: None, wear: Wear::Good });
                    }
                    Some(Action::Use { .. }) => {
                        self.s.held = None;
                        self.s.hunger = HungerFeel::Full;
                    }
                    _ => {}
                }
                self.s.free = true;
                self.s.doing = Doing::Idle;
            }
            return;
        }
        match a {
            Action::Move { dx, dy, .. } => {
                let v = Vec2::new(*dx, *dy);
                if v.len() >= 0.1 {
                    self.s.pos = self.s.pos.add(v.norm().scale(130.0 * DT));
                }
                if dx.abs() > 0.01 {
                    self.s.facing = dx.signum();
                }
            }
            Action::Grab { from: GrabFrom::Fixture(_) } => {
                if self.s.pos.dist(machine_at) <= GRAB_REACH && self.s.cash > 0 {
                    self.busy = 10;
                    self.s.free = false;
                    self.s.doing = Doing::Bending;
                    self.pending = Some(a.clone());
                } else {
                    self.s.refused = Some(Refusal::OutOfReach);
                }
            }
            Action::Use { .. } if self.s.held.is_some() => {
                self.busy = 20;
                self.s.free = false;
                self.s.doing = Doing::Eating;
                self.pending = Some(a.clone());
            }
            _ => {}
        }
    }
}

/// Run the buy-and-eat errand; returns the verbs issued and the values that carried each new intent.
fn errand(m: &mut Mind, ticks: Tick) -> (Vec<Verb>, Vec<(IntentKind, Value)>, bool) {
    let machine_at = Vec2::new(1200.0, 100.0);
    let mut s = sense(m.id().0, Vec2::new(1000.0, 90.0));
    s.hunger = HungerFeel::Hungry;
    s.cash = 2;
    let mut body = Body { s, busy: 0, pending: None };
    let mut out = MindOutput::default();
    let mut verbs = Vec::new();
    let mut decided = Vec::new();
    for now in 1..=ticks {
        let mut senses = Vec::new();
        if now % 3 == 0 && now > 9 {
            let mut p = look(now - 8);
            p.fixtures.push(machine(machine_at));
            senses.push(p);
        }
        m.tick(&MindInput { now, me: &body.s, felt: &[], senses: &senses, s1_live: false }, &mut out);
        for e in &out.events {
            if let MindEvent::Decided(t) = e {
                assert!(t.options.len() > t.chosen as usize);
                let it = &t.options[t.chosen as usize];
                assert_eq!(it.serves, Some(t.because));
                decided.push((it.kind, t.because));
            }
        }
        if verbs.last() != Some(&out.action.verb()) {
            verbs.push(out.action.verb());
        }
        body.step(&out.action, machine_at);
    }
    (verbs, decided, body.s.hunger == HungerFeel::Full)
}

#[test]
fn a_hungry_person_with_a_coin_buys_and_eats() {
    let mut m = mind(4, [0.1, 0.0, 0.2, -0.1, 0.0, 0.1, 0.0, 0.0]);
    let (verbs, decided, fed) = errand(&mut m, 400);
    assert!(decided.contains(&(IntentKind::Buy, Value::Eat)), "{decided:?}");
    assert!(decided.contains(&(IntentKind::Eat, Value::Eat)), "{decided:?}");
    let grab = verbs.iter().position(|v| *v == Verb::Grab).expect("a grab");
    let eat = verbs.iter().position(|v| *v == Verb::Use).expect("a use");
    assert!(verbs.contains(&Verb::Move) && grab < eat && fed, "{verbs:?}");
}

#[test]
fn same_history_same_choices_and_a_saved_mind_goes_on_the_same() {
    let latent = [0.4, -0.3, 0.2, 0.6, 0.1, 0.3, -0.2, 0.5];
    let (a, da, _) = errand(&mut mind(6, latent), 300);
    let (b, db, _) = errand(&mut mind(6, latent), 300);
    assert_eq!((a, da), (b, db));
    // Saving and loading a mind changes nothing about what it does next.
    let mut m = mind(6, latent);
    errand(&mut m, 40);
    let json = serde_json::to_string(&m).expect("serialises");
    let mut back: Mind = serde_json::from_str(&json).expect("deserialises");
    let me = sense(6, Vec2::new(500.0, 80.0));
    let (mut o1, mut o2) = (MindOutput::default(), MindOutput::default());
    for now in 41..120 {
        let inp = MindInput { now, me: &me, felt: &[], senses: &[], s1_live: false };
        m.tick(&inp, &mut o1);
        back.tick(&inp, &mut o2);
        assert_eq!(o1.action, o2.action);
    }
}

#[test]
fn a_wanted_thing_shows_on_the_face_before_the_back_is_bent() {
    // Greedy, unarmed; a pipe on the ground just ahead, an unrecognised figure behind.
    let mut m = mind(3, [0.0, 0.0, 0.0, 0.0, 0.0, 1.8, 0.0, 0.0]);
    let me = sense(3, Vec2::new(800.0, 100.0));
    let pipe = Vec2::new(826.0, 100.0);
    let mut out = MindOutput::default();
    let mut covet_on: Option<Tick> = None;
    let mut first_grab: Option<Tick> = None;
    let mut narrowed = false;
    for now in 1..120 {
        let mut senses = Vec::new();
        if now % 3 == 0 && now > 9 {
            let mut p = look(now - 8);
            p.items.push(SeenItem { id: Some(ItemId(5)), kind: ItemKind::Pipe, pos: pipe, cash: 0, opens: None, wear: Some(Wear::Good) });
            p.seen.push(seen(None, 77, Vec2::new(750.0, 100.0), 1.0, BodyType::Medium));
            senses.push(p);
        }
        m.tick(&MindInput { now, me: &me, felt: &[], senses: &senses, s1_live: false }, &mut out);
        for e in &out.events {
            if let MindEvent::BiasOn { bias: Bias::Covet, about } = e {
                covet_on.get_or_insert(now);
                assert!(matches!(about, Some(Focus::Spot(p)) if p.dist(pipe) < 1.0));
            }
        }
        if let Some(t0) = covet_on {
            if now < t0 + feel::STAY {
                let f = m.face();
                assert_eq!(f.expr, Some(Expression::Covet), "tick {now}");
                assert!(matches!(f.gaze, Some(Focus::Spot(p)) if p.dist(pipe) < 1.0));
            }
            if m.feel.bends(Bias::Covet, now) {
                // Captured: one focus only, and that is the thing.
                narrowed |= m.att.foci[1].is_none() && matches!(m.att.foci[0], Some(Focus::Spot(_)));
            }
        }
        if matches!(out.action, Action::Grab { .. }) && first_grab.is_none() {
            first_grab = Some(now);
        }
        // Never a look over the shoulder while the eyes are held.
        if m.feel.bends(Bias::Covet, now) {
            assert!(now >= m.att.look_until);
        }
    }
    let t0 = covet_on.expect("covet raised");
    let grab = first_grab.expect("bent for the pipe");
    assert!(grab >= t0 + feel::LEAD, "face at {t0}, bend at {grab}");
    assert!(narrowed);
}

/// A light person, watched by two figures, threatened at arm's length by a much bigger one they know.
fn standoff(latent: [f32; 8], ticks: Tick) -> (Mind, Vec<MindEvent>, Vec<(Tick, Action, Option<Expression>)>) {
    let mut m = mind(2, latent);
    let mut me = sense(2, Vec2::new(900.0, 100.0));
    me.body = BodyType::Light;
    let mut out = MindOutput::default();
    let mut events = Vec::new();
    let mut acts = Vec::new();
    for now in 1..=ticks {
        let mut senses = Vec::new();
        if now % 3 == 0 && now > 9 {
            let mut p = look(now - 8);
            let mut big = seen(Some(9), 1, Vec2::new(960.0, 100.0), -1.0, BodyType::Heavy);
            big.squared = true;
            p.seen.push(big);
            p.seen.push(seen(None, 2, Vec2::new(1040.0, 140.0), -1.0, BodyType::Medium));
            p.seen.push(seen(None, 3, Vec2::new(1060.0, 60.0), -1.0, BodyType::Medium));
            if now == 30 {
                p.heard.push(Heard {
                    utterance: 501,
                    speech: Speech { act: SpeechAct::Threaten, to: Some(AgentId(2)), loud: false, text: None },
                    from: Some(AgentId(9)),
                    pos: Vec2::new(960.0, 100.0),
                    addressed_to_me: true,
                });
            }
            senses.push(p);
        }
        m.tick(&MindInput { now, me: &me, felt: &[], senses: &senses, s1_live: false }, &mut out);
        events.extend(out.events.iter().cloned());
        acts.push((now, out.action.clone(), m.face().expr));
    }
    (m, events, acts)
}

#[test]
fn life_against_face_hesitates_resolves_and_leaves_a_debt() {
    // Proud enough for face to speak in front of two watchers.
    let (_, events, acts) = standoff([0.0, 0.0, 0.0, 0.0, 1.6, 0.0, 0.0, 0.0], 140);
    let torn: Vec<Tick> = acts.iter().filter(|a| a.2 == Some(Expression::Hesitate)).map(|a| a.0).collect();
    assert!(torn.len() >= 12, "hesitation shows on the face: {}", torn.len());
    // The look comes first; once frozen there is no blow and no step.
    let first = torn[0];
    for (now, a, _) in acts.iter().filter(|a| a.2 == Some(Expression::Hesitate) && a.0 >= first + feel::LEAD) {
        assert!(matches!(a, Action::Idle | Action::Guard) || matches!(a, Action::Move { dx, .. } if dx.abs() < 0.1), "tick {now}: {a:?}");
    }
    let trace = events
        .iter()
        .find_map(|e| match e {
            MindEvent::Decided(t) if t.dilemma.is_some() => Some(t.clone()),
            _ => None,
        })
        .expect("a decision that came out of a dilemma");
    let (a, b) = trace.dilemma.unwrap();
    assert!([a, b].contains(&Value::Survive) && [a, b].contains(&Value::Face), "{:?}", trace.dilemma);
    assert!(trace.resolved_by.is_some() && trace.watched);
    let loser = if trace.because == a { b } else { a };
    assert!(events.iter().any(|e| matches!(e, MindEvent::Unpaid { value } if *value == loser)));
    // Running and giving up were on the table the whole time.
    assert!(trace.options.iter().any(|o| o.kind == IntentKind::Flee) && trace.options.iter().any(|o| o.kind == IntentKind::Yield));
}

#[test]
fn briefs_are_wordy_bucketed_nameless_and_stable() {
    let (m, _, _) = standoff([0.0, 0.0, 0.0, 0.0, 1.6, 0.0, 0.0, 0.0], 60);
    let sc = m.scene();
    let opts = m.gen_options(&sc);
    let b1 = m.brief(&sc, &opts);
    let b2 = m.brief(&sc, &opts);
    assert_eq!(serde_json::to_string(&b1).unwrap(), serde_json::to_string(&b2).unwrap());
    let name = agent_name(7, AgentId(9), Lang::En);
    let mut text: Vec<&str> = vec![&b1.who];
    text.extend(b1.traits.iter().map(|s| s.as_str()));
    text.extend(b1.body.iter().flat_map(|(a, b)| [a.as_str(), b.as_str()]));
    text.extend(b1.feelings.iter().flat_map(|(a, b)| [a.as_str(), b.as_str()]));
    text.extend(b1.beliefs.iter().map(|s| s.as_str()));
    text.extend(b1.stakes.iter().map(|s| s.as_str()));
    text.extend(b1.audience.iter().map(|s| s.as_str()));
    text.extend(b1.concerns.iter().map(|c| c.text.as_str()));
    text.extend(b1.options.iter().flat_map(|o| [o.label.as_str(), o.desc.as_str()]));
    for t in &text {
        assert!(!t.chars().any(|c| c.is_ascii_digit()), "a number in: {t}");
        assert!(!t.contains(&name), "a name in: {t}");
    }
    let mut labels: Vec<&str> = b1.options.iter().map(|o| o.label.as_str()).collect();
    assert!(labels.contains(&"hit the big stranger"), "{labels:?}");
    labels.sort();
    labels.dedup();
    assert_eq!(labels.len(), b1.options.len());
    assert!(b1.options.iter().all(|o| o.key == o.intent.key()));
}

#[test]
fn an_answer_from_the_fast_source_is_weighed_by_the_same_arbitration() {
    let latent = [0.0, 0.0, 0.0, 0.0, -1.5, 0.0, 0.0, 0.0];
    let mut m = mind(2, latent);
    let mut me = sense(2, Vec2::new(900.0, 100.0));
    me.body = BodyType::Light;
    me.hunger = HungerFeel::Hungry;
    me.cash = 1;
    let mut out = MindOutput::default();
    let mut asked: Option<IntuitionRequest> = None;
    let mut rethought = false;
    for now in 1..90 {
        let mut senses = Vec::new();
        if now % 3 == 0 && now > 9 {
            let mut p = look(now - 8);
            p.fixtures.push(machine(Vec2::new(1300.0, 100.0)));
            let mut big = seen(Some(9), 1, Vec2::new(960.0, 100.0), -1.0, BodyType::Heavy);
            big.squared = true;
            p.seen.push(big);
            if now == 18 {
                p.heard.push(Heard {
                    utterance: 77,
                    speech: Speech { act: SpeechAct::Threaten, to: Some(AgentId(2)), loud: false, text: None },
                    from: Some(AgentId(9)),
                    pos: Vec2::new(960.0, 100.0),
                    addressed_to_me: true,
                });
            }
            senses.push(p);
        }
        m.tick(&MindInput { now, me: &me, felt: &[], senses: &senses, s1_live: true }, &mut out);
        if let Some(req) = out.ask_s1.take() {
            assert!(req.brief.options.len() >= 5 && req.brief.concerns.len() >= 2);
            asked.get_or_insert(req);
        }
        if let Some(req) = asked.as_ref().filter(|r| now == r.tick + 9) {
            // A third of a second later the source says: for staying alive, giving up helps most and
            // running hurts most.
            let key = |k: IntentKind| req.brief.options.iter().find(|o| o.intent.kind == k).map(|o| o.key.clone()).unwrap();
            m.on_intuition(
                now,
                IntuitionResponse {
                    req_id: req.req_id,
                    agent: AgentId(2),
                    asked_tick: req.tick,
                    helps: vec![Votes { value: Value::Survive, votes: vec![(key(IntentKind::Yield), 0.9)], none: 0.1 }],
                    harms: vec![Votes { value: Value::Survive, votes: vec![(key(IntentKind::Flee), 0.8)], none: 0.2 }],
                    fear: Some(0.9),
                    anger: None,
                    nouls: vec![],
                    source: MindSource::JevCache,
                    latency_ms: 300,
                },
            );
        }
        for e in &out.events {
            if let MindEvent::Decided(t) = e {
                if t.source == MindSource::JevCache {
                    rethought = true;
                    assert_eq!(t.options[t.chosen as usize].kind, IntentKind::Yield);
                    assert_eq!(t.because, Value::Survive);
                }
            }
        }
    }
    assert!(asked.is_some(), "a brief was sent");
    assert!(rethought, "the merged verdicts changed the choice");
}

#[test]
fn no_dice_on_the_path_from_belief_to_action() {
    for (name, src) in [
        ("arbitrate.rs", include_str!("arbitrate.rs")),
        ("appraise.rs", include_str!("appraise.rs")),
        ("options.rs", include_str!("options.rs")),
        ("reflex.rs", include_str!("reflex.rs")),
        ("attention.rs", include_str!("attention.rs")),
        ("talk.rs", include_str!("talk.rs")),
        ("plan.rs", include_str!("plan.rs")),
        ("learn.rs", include_str!("learn.rs")),
        ("brief.rs", include_str!("brief.rs")),
    ] {
        // The test module of arbitrate.rs builds people with a generator; the code above it may not touch one.
        let code = src.split("#[cfg(test)]").next().unwrap();
        for banned in ["chance(", "weighted(", ".below(", ".normal(", "rng.", "shuffle("] {
            assert!(!code.contains(banned), "{name} contains {banned}");
        }
    }
    // The whole mind draws from its generator in exactly one place: the slow mood.
    let all = [include_str!("intake.rs"), include_str!("lib.rs"), include_str!("feel.rs"), include_str!("belief.rs"), include_str!("pattern.rs"), include_str!("relation.rs")];
    let draws: usize = all.iter().map(|s| s.split("#[cfg(test)]").next().unwrap().matches("self.rng.").count()).sum();
    assert_eq!(draws, 1);
}

#[test]
fn no_word_for_an_institution_anywhere_in_the_mind() {
    let files = [
        include_str!("appraise.rs"),
        include_str!("arbitrate.rs"),
        include_str!("attention.rs"),
        include_str!("belief.rs"),
        include_str!("brief.rs"),
        include_str!("feel.rs"),
        include_str!("intake.rs"),
        include_str!("learn.rs"),
        include_str!("lib.rs"),
        include_str!("options.rs"),
        include_str!("pattern.rs"),
        include_str!("persona.rs"),
        include_str!("plan.rs"),
        include_str!("reflex.rs"),
        include_str!("relation.rs"),
        include_str!("talk.rs"),
    ];
    let banned = ["gang", "gangs", "boss", "bosses", "member", "members", "turf", "tribute", "protection", "leader", "minion", "underling", "shop", "betray", "betrayal"];
    for src in files {
        let lower = src.to_lowercase();
        for word in lower.split(|c: char| !c.is_alphabetic()) {
            assert!(!banned.contains(&word), "found \"{word}\"");
        }
        for zh in ["帮派", "老大", "小弟", "地盘", "保护费", "上供", "靠山"] {
            assert!(!src.contains(zh), "found {zh}");
        }
    }
}

/// A few bodies, one machine, and the least physics that lets them walk, buy, eat, talk, hand things over
/// and trade blows. Only there to feed minds believable input; it checks nothing about the real world.
struct Street {
    minds: Vec<Mind>,
    s: Vec<SelfSense>,
    busy: Vec<Tick>,
    pending: Vec<Option<Action>>,
    hunger: Vec<f32>,
    health: Vec<f32>,
    idle: Vec<Tick>,
    hits_taken: Vec<u32>,
    lines: Vec<std::collections::VecDeque<Percepts>>,
    felt: Vec<Vec<Felt>>,
    machine: Option<(Vec2, u32)>,
    day: Tick,
    restock: u32,
    metabolism: bool,
    utter: u64,
    said: Vec<(usize, SpeechKind, Option<String>)>,
    gave: Vec<(usize, Good)>,
    strikes: Vec<u32>,
    bought: u32,
    eaten: u32,
    looted: u32,
    decided: Vec<(usize, IntentKind, Value)>,
    learned: usize,
    dilemmas: u32,
    biases: std::collections::BTreeSet<Bias>,
    watch: Option<usize>,
}

impl Street {
    fn new(people: &[(BodyType, [f32; 8])], spacing: f32) -> Street {
        let n = people.len();
        let mut s = Vec::new();
        let mut minds = Vec::new();
        for (i, (body, latent)) in people.iter().enumerate() {
            let mut me = sense(i as u32 + 1, Vec2::new(1000.0 + spacing * i as f32, 100.0));
            me.body = *body;
            me.facing = if i % 2 == 0 { 1.0 } else { -1.0 };
            s.push(me);
            minds.push(mind(i as u32 + 1, *latent));
        }
        Street {
            minds,
            s,
            busy: vec![0; n],
            pending: vec![None; n],
            hunger: vec![0.0; n],
            health: vec![1.0; n],
            idle: vec![0; n],
            hits_taken: vec![0; n],
            lines: vec![Default::default(); n],
            felt: vec![Vec::new(); n],
            machine: None,
            day: 9000,
            restock: 0,
            metabolism: false,
            utter: 100,
            said: Vec::new(),
            gave: Vec::new(),
            strikes: vec![0; n],
            bought: 0,
            eaten: 0,
            looted: 0,
            decided: Vec::new(),
            learned: 0,
            dilemmas: 0,
            biases: Default::default(),
            watch: None,
        }
    }

    fn duo(a: (BodyType, [f32; 8]), b: (BodyType, [f32; 8])) -> Street {
        Street::new(&[a, b], 90.0)
    }

    fn see(&self, i: usize) -> SeenAgent {
        let s = &self.s[i];
        SeenAgent {
            id: Some(s.id),
            blob: 40 + i as u32,
            pos: s.pos,
            facing: s.facing,
            body: s.body,
            posture: if s.doing == Doing::Down { Posture::Down } else if self.health[i] < 0.5 { Posture::Hurt } else { Posture::Fine },
            doing: Some(s.doing),
            hand: s.held.map(|c| HandSeen::Holding(c.kind)).unwrap_or(HandSeen::Empty),
            keys: Vec::new(),
            in_doorway: None,
            squared: s.squared,
        }
    }

    fn run(&mut self, ticks: Tick, barks: bool) {
        let n = self.s.len();
        let mut out = MindOutput::default();
        for now in 1..=ticks {
            let phase = (now % self.day) as f32 / self.day as f32;
            if now % self.day == 1 {
                if let Some(m) = self.machine.as_mut() {
                    m.1 = self.restock;
                }
            }
            let mut events: Vec<Sighting> = Vec::new();
            let mut heard: Vec<(Vec2, Heard, Option<AgentId>)> = Vec::new();
            let mut acts: Vec<Action> = Vec::new();
            for i in 0..n {
                if self.metabolism {
                    self.hunger[i] = (self.hunger[i] + 1.08 / self.day as f32).min(1.2);
                    self.s[i].hunger = match self.hunger[i] {
                        h if h < 0.3 => HungerFeel::Full,
                        h if h < 0.55 => HungerFeel::Peckish,
                        h if h < 0.8 => HungerFeel::Hungry,
                        _ => HungerFeel::Starving,
                    };
                }
                let mut senses = Vec::new();
                while self.lines[i].front().is_some_and(|p| now >= p.tick + 8) {
                    senses.push(self.lines[i].pop_front().unwrap());
                }
                let felt = std::mem::take(&mut self.felt[i]);
                self.minds[i].tick(&MindInput { now, me: &self.s[i], felt: &felt, senses: &senses, s1_live: false }, &mut out);
                for e in &out.events {
                    match e {
                        MindEvent::Decided(t) => {
                            assert!(t.options.iter().any(|o| o.kind == IntentKind::Flee) && t.options.iter().any(|o| o.kind == IntentKind::Yield));
                            assert_eq!(t.options[t.chosen as usize].serves, Some(t.because));
                            self.dilemmas += t.dilemma.is_some() as u32;
                            self.decided.push((i, t.options[t.chosen as usize].kind, t.because));
                        }
                        MindEvent::Learned(_) => self.learned += 1,
                        MindEvent::BiasOn { bias, .. } => {
                            self.biases.insert(*bias);
                        }
                        _ => {}
                    }
                }
                if barks {
                    for job in out.ask_s2.drain(..) {
                        if let DeliberationJob::Barks { job_id, .. } = job {
                            let lines = BarkTag::ALL.iter().map(|t| (*t, format!("{{nick}}! {:?}", t))).collect();
                            self.minds[i].on_deliberation(now, DeliberationResult { job_id, agent: self.s[i].id, provisional: false, output: DeliberationOutput::Barks { lines }, source: MindSource::Template, latency_ms: 0 });
                        }
                    }
                }
                if self.watch == Some(i) && (now % 20 == 0 || !out.events.is_empty()) {
                    let m = &self.minds[i];
                    eprintln!("t{now} {:?} x{:.0} y{:.0} intent {:?} live {} free {} refused {:?} ev {}", out.action.verb(), self.s[i].pos.x, self.s[i].pos.y, m.cur.opt.intent.key(), m.cur.live, self.s[i].free, self.s[i].refused, out.events.len());
                }
                acts.push(out.action.clone());
            }
            for i in 0..n {
                self.s[i].refused = None;
                self.s[i].squared = self.strikes[i] > 0 && self.s[i].squared;
                let down = self.s[i].doing == Doing::Down;
                if self.busy[i] > 0 {
                    self.busy[i] -= 1;
                    if self.busy[i] == 0 {
                        match self.pending[i].take() {
                            Some(Action::Grab { .. }) => {
                                self.s[i].cash -= 1;
                                self.bought += 1;
                                let food = CarriedItem { id: ItemId(1000 + self.bought), kind: ItemKind::Food, opens: None, wear: Wear::Good };
                                if self.s[i].held.is_none() {
                                    self.s[i].held = Some(food);
                                } else {
                                    self.s[i].pouch.push(food);
                                }
                                events.push(Sighting { pos: self.s[i].pos, event: Witnessed::Took { by: Some(self.s[i].id), what: ItemKind::Food, from_fixture: Some(FixtureId(1)) } });
                            }
                            Some(Action::Use { what }) => {
                                let ate = match what {
                                    Carry::Hand => self.s[i].held.take().is_some(),
                                    Carry::Pouch(k) if (k as usize) < self.s[i].pouch.len() => {
                                        self.s[i].pouch.remove(k as usize);
                                        true
                                    }
                                    _ => false,
                                };
                                if ate {
                                    self.eaten += 1;
                                    self.hunger[i] = (self.hunger[i] - 0.36).max(0.0);
                                    if !self.metabolism {
                                        self.s[i].hunger = HungerFeel::Full;
                                    }
                                    events.push(Sighting { pos: self.s[i].pos, event: Witnessed::Ate { who: Some(self.s[i].id), what: ItemKind::Food } });
                                }
                            }
                            _ => {}
                        }
                        self.s[i].free = true;
                        self.s[i].doing = Doing::Idle;
                    }
                    if !(down && matches!(acts[i], Action::Say { .. } | Action::Give { .. })) {
                        continue;
                    }
                }
                let pi = self.s[i].pos;
                self.idle[i] = if matches!(acts[i], Action::Idle) { self.idle[i] + 1 } else { 0 };
                if self.idle[i] >= 60 && !down {
                    self.s[i].doing = Doing::Resting;
                    self.s[i].wind = Wind::Fresh;
                } else if self.s[i].doing == Doing::Resting {
                    self.s[i].doing = Doing::Idle;
                }
                match acts[i].clone() {
                    Action::Move { dx, dy, run } => {
                        let v = Vec2::new(dx, dy);
                        if v.len() >= 0.1 {
                            let to = pi.add(v.norm().scale(if run { 215.0 } else { 130.0 } * DT));
                            let blocked = (0..n).any(|j| j != i && to.dist(self.s[j].pos) < 2.0 * BODY_RADIUS && to.dist(self.s[j].pos) < pi.dist(self.s[j].pos));
                            if !blocked {
                                self.s[i].pos = Vec2::new(to.x.clamp(0.0, WORLD_W), to.y.clamp(0.0, WORLD_D));
                            }
                        }
                        if dx.abs() > 0.01 {
                            self.s[i].facing = dx.signum();
                        }
                    }
                    Action::Say { speech } => {
                        self.utter += 1;
                        self.said.push((i, speech.act.kind(), speech.text.clone()));
                        let to = speech.to;
                        heard.push((pi, Heard { utterance: self.utter, speech, from: Some(self.s[i].id), pos: pi, addressed_to_me: false }, to));
                        if !down {
                            self.busy[i] = SAY_TICKS;
                            self.s[i].free = false;
                            self.s[i].doing = Doing::Talking;
                        }
                    }
                    Action::Give { to, what } => {
                        let Some(j) = (0..n).find(|j| self.s[*j].id == to && self.s[*j].pos.dist(pi) <= GIVE_REACH) else {
                            self.s[i].refused = Some(Refusal::OutOfReach);
                            continue;
                        };
                        let good = match what {
                            Carry::Cash(k) => {
                                let k = k.min(self.s[i].cash);
                                self.s[i].cash -= k;
                                self.s[j].cash += k;
                                Good::Cash(k)
                            }
                            Carry::Hand => {
                                let Some(c) = self.s[i].held.take() else { continue };
                                if self.s[j].held.is_none() {
                                    self.s[j].held = Some(c);
                                } else {
                                    self.s[j].pouch.push(c);
                                }
                                Good::Items { kind: c.kind, n: 1 }
                            }
                            Carry::Pouch(k) => {
                                if (k as usize) >= self.s[i].pouch.len() {
                                    continue;
                                }
                                let c = self.s[i].pouch.remove(k as usize);
                                self.s[j].pouch.push(c);
                                Good::Items { kind: c.kind, n: 1 }
                            }
                        };
                        self.gave.push((i, good));
                        events.push(Sighting { pos: pi, event: Witnessed::Gave { by: Some(self.s[i].id), to: Some(to), what: good } });
                    }
                    Action::Strike { .. } => {
                        self.strikes[i] += 1;
                        self.busy[i] = 12;
                        self.s[i].free = false;
                        self.s[i].doing = Doing::Recovering;
                        self.s[i].squared = true;
                        self.s[i].wind = if self.strikes[i] % 12 == 11 { Wind::Winded } else { self.s[i].wind };
                        let reach = body_spec(self.s[i].body).reach;
                        let facing = self.s[i].facing;
                        let hit = (0..n)
                            .filter(|j| *j != i && self.s[*j].doing != Doing::Down)
                            .filter(|j| {
                                let pj = self.s[*j].pos;
                                (pj.x - pi.x).abs() <= reach && (pj.y - pi.y).abs() <= LANE_TOLERANCE && (pj.x - pi.x) * facing > 0.0
                            })
                            .min_by(|a, b| self.s[*a].pos.dist(pi).total_cmp(&self.s[*b].pos.dist(pi)));
                        let Some(j) = hit else {
                            events.push(Sighting { pos: pi, event: Witnessed::Whiff { by: Some(self.s[i].id) } });
                            continue;
                        };
                        let pj = self.s[j].pos;
                        let blocked = self.s[j].doing == Doing::Guarding && (pi.x - pj.x) * self.s[j].facing > 0.0;
                        let hurt = if blocked { 0.012 } else { 0.06 };
                        self.hits_taken[j] += !blocked as u32;
                        self.health[j] = (self.health[j] - hurt).max(0.0);
                        let down_now = !blocked && (self.hits_taken[j] % 4 == 0 || self.health[j] <= 0.0);
                        let behind = (pi.x - pj.x) * self.s[j].facing < 0.0;
                        self.felt[j].push(Felt { by: if behind { None } else { Some(self.s[i].id) }, hurt, from_behind: behind, knocked_down: down_now, blocked });
                        events.push(Sighting { pos: pj, event: Witnessed::Hit { by: Some(self.s[i].id), on: Some(self.s[j].id), heavy: false, with: None, blocked, from_behind: behind, on_was_bending: self.s[j].doing == Doing::Bending, airborne: false } });
                        self.s[j].condition = match self.health[j] {
                            h if h > 0.85 => Condition::Fresh,
                            h if h > 0.65 => Condition::Bruised,
                            h if h > 0.45 => Condition::Hurt,
                            h if h > 0.2 => Condition::Bad,
                            _ => Condition::Critical,
                        };
                        if down_now {
                            self.busy[j] = 75;
                            self.pending[j] = None;
                            self.s[j].free = false;
                            self.s[j].doing = Doing::Down;
                            events.push(Sighting { pos: pj, event: Witnessed::Downed { who: Some(self.s[j].id), by: Some(self.s[i].id) } });
                        }
                    }
                    Action::Grab { from: GrabFrom::Fixture(_) } => match self.machine {
                        Some((at, stock)) if at.dist(pi) <= GRAB_REACH => {
                            if self.s[i].cash == 0 {
                                self.s[i].refused = Some(Refusal::NoCoin);
                            } else if stock == 0 {
                                self.s[i].refused = Some(Refusal::Empty);
                            } else {
                                self.machine = Some((at, stock - 1));
                                self.busy[i] = 10;
                                self.s[i].free = false;
                                self.s[i].doing = Doing::Bending;
                                self.pending[i] = Some(acts[i].clone());
                            }
                        }
                        _ => self.s[i].refused = Some(Refusal::OutOfReach),
                    },
                    Action::Grab { from: GrabFrom::Body(who) } => {
                        let Some(j) = (0..n).find(|j| self.s[*j].id == who && self.s[*j].doing == Doing::Down && self.s[*j].pos.dist(pi) <= GRAB_REACH) else {
                            self.s[i].refused = Some(Refusal::OutOfReach);
                            continue;
                        };
                        let what = if let Some(c) = self.s[j].held.take() {
                            if self.s[i].held.is_none() {
                                self.s[i].held = Some(c);
                            } else {
                                self.s[i].pouch.push(c);
                            }
                            c.kind
                        } else if self.s[j].cash > 0 {
                            self.s[i].cash += self.s[j].cash;
                            self.s[j].cash = 0;
                            ItemKind::Cash
                        } else {
                            self.s[i].refused = Some(Refusal::Empty);
                            continue;
                        };
                        self.looted += 1;
                        events.push(Sighting { pos: pi, event: Witnessed::Looted { by: Some(self.s[i].id), from: Some(who), what } });
                    }
                    Action::Use { .. } => {
                        if self.s[i].held.is_some() || !self.s[i].pouch.is_empty() {
                            self.busy[i] = 20;
                            self.s[i].free = false;
                            self.s[i].doing = Doing::Eating;
                            self.pending[i] = Some(acts[i].clone());
                        } else {
                            self.s[i].refused = Some(Refusal::Nothing);
                        }
                    }
                    Action::Guard => {
                        self.s[i].doing = Doing::Guarding;
                        self.s[i].squared = true;
                    }
                    _ => {
                        if self.s[i].doing == Doing::Guarding {
                            self.s[i].doing = Doing::Idle;
                        }
                    }
                }
            }
            if now % 3 == 0 || !events.is_empty() || !heard.is_empty() {
                for i in 0..n {
                    let me = &self.s[i];
                    let resting = me.doing == Doing::Resting;
                    let sight = if resting { 0.35 } else { 1.0 } * if phase >= NIGHT_FROM { SIGHT_NIGHT } else { SIGHT_DAY };
                    let sees = |q: Vec2| q.dist(me.pos) < REAR_SENSE || ((q.x - me.pos.x) * me.facing > 0.0 && q.dist(me.pos) < sight);
                    let mut p = look(now);
                    p.ambient = Ambient { raining: false, night: phase >= NIGHT_FROM, dawn: phase < DAWN_UNTIL, day: (now / self.day) as u32, phase, block: block_of(me.pos.x) };
                    for j in 0..n {
                        if j != i && sees(self.s[j].pos) {
                            p.seen.push(self.see(j));
                        }
                    }
                    if let Some((at, stock)) = self.machine {
                        if sees(at) {
                            let hint = if at.dist(me.pos) > 150.0 { StockHint::Unknown } else if stock == 0 { StockHint::Empty } else if stock < 3 { StockHint::Low } else { StockHint::Plenty };
                            let mut f = machine(at);
                            f.stock = hint;
                            p.fixtures.push(f);
                        }
                    }
                    p.witnessed = events.iter().filter(|e| sees(e.pos) || matches!(&e.event, Witnessed::Hit { on, .. } if *on == Some(me.id))).cloned().collect();
                    let range = if resting { 0.35 } else { 1.0 } * HEARING;
                    p.heard = heard
                        .iter()
                        .filter(|(at, h, _)| h.from != Some(me.id) && at.dist(me.pos) < range)
                        .map(|(_, h, to)| Heard { addressed_to_me: *to == Some(me.id), ..h.clone() })
                        .collect();
                    self.lines[i].push_back(p);
                }
            }
        }
    }
}

const BULLY: [f32; 8] = [1.2, -0.5, 0.0, 0.8, 0.2, 1.0, -0.8, 0.6];
const MEEK: [f32; 8] = [-1.4, 0.6, 0.3, -0.6, -1.0, 0.0, 0.4, -0.5];
const PROUD: [f32; 8] = [0.6, 0.0, 0.2, 0.9, 1.6, 0.0, 0.0, 1.2];

#[test]
fn two_people_talk_hand_over_and_fight_without_a_script() {
    let food = CarriedItem { id: ItemId(3), kind: ItemKind::Food, opens: None, wear: Wear::Good };
    let mut demands = 0;
    let mut answers = 0;
    let mut blows = 0;
    let mut handed = 0;
    let mut lessons = 0;
    for (a, b) in [((BodyType::Heavy, BULLY), (BodyType::Light, MEEK)), ((BodyType::Heavy, BULLY), (BodyType::Medium, PROUD)), ((BodyType::Medium, PROUD), (BodyType::Medium, PROUD))] {
        let mut d = Street::duo(a, b);
        d.s[0].hunger = HungerFeel::Starving;
        d.s[1].held = Some(food);
        d.run(900, true);
        demands += d.said.iter().filter(|s| s.0 == 0 && s.1 == SpeechKind::Demand).count();
        answers += d.said.iter().filter(|s| s.0 == 1).count() + d.gave.iter().filter(|g| g.0 == 1).count();
        blows += d.strikes[0] + d.strikes[1];
        handed += d.gave.len();
        lessons += d.learned;
        // Every line spoken came out of the speaker's own bank with its slots filled.
        for (_, _, text) in &d.said {
            if let Some(t) = text {
                assert!(!t.contains('{'), "unfilled slot in {t}");
            }
        }
        // Each mind stays a bounded thing.
        for m in &d.minds {
            assert!(m.rules.rules.len() <= learn::MAX_RULES && m.people.len() <= 2 && m.expects.len() <= 8);
        }
    }
    assert!(demands >= 1, "someone starving asked the one holding food");
    assert!(answers >= 1, "and was answered in word or deed");
    assert!(blows >= 1, "at least one pairing came to blows");
    eprintln!("demands {demands} answers {answers} blows {blows} handed {handed} lessons {lessons}");
}

#[test]
fn a_plan_is_thought_up_put_to_people_taken_on_and_sprung_ahead_of_the_act() {
    let habit = Pattern { when: vec![CtxAtom::ItemInView(ItemKind::Pipe)], does: ActAtom::Does(Doing::Bending) };
    let door = SeenFixture { id: FixtureId(3), kind: FixtureKind::Doorway, pos: Vec2::new(1500.0, 20.0), gives: None, price: None, stock: StockHint::Unknown, broken: false, tell: false };

    // The planner: two people have done as asked before; someone resented is known to bend for pipes.
    let mut a = mind(1, [0.5, 0.5, 0.3, 0.0, 0.0, 0.3, 0.0, 1.5]);
    let me_a = sense(1, Vec2::new(1300.0, 100.0));
    for id in [5, 6] {
        let p = a.person_mut(AgentId(id));
        p.complied = 2.0;
        p.located = true;
        p.pos = Vec2::new(1360.0, 100.0);
        p.seed_power(BodyType::Medium, BodyType::Medium);
    }
    {
        let p = a.person_mut(AgentId(9));
        p.embitter(3.0);
        p.has_cash = true;
        p.hear_pattern(&habit, 1.0, 1);
        p.hear_pattern(&habit, 1.0, 1);
        p.hear_pattern(&habit, 1.0, 1);
        p.seed_power(BodyType::Medium, BodyType::Heavy);
    }
    let mut out = MindOutput::default();
    let mut plan_job = None;
    let mut asked: Option<Speech> = None;
    let mut made = false;
    for now in 1..400 {
        let mut senses = Vec::new();
        if now % 3 == 0 && now > 9 {
            let mut p = look(now - 8);
            p.seen.push(seen(Some(5), 5, Vec2::new(1360.0, 100.0), -1.0, BodyType::Medium));
            p.fixtures.push(door.clone());
            senses.push(p);
        }
        a.tick(&MindInput { now, me: &me_a, felt: &[], senses: &senses, s1_live: false }, &mut out);
        for job in out.ask_s2.drain(..) {
            if let DeliberationJob::Plan { job_id, target, patterns, roster, .. } = job {
                assert_eq!(target, AgentId(9));
                assert!(patterns.iter().any(|p| p.0 == habit) && roster.len() == 2);
                plan_job = Some((job_id, now));
            }
        }
        if let Some((job_id, at)) = plan_job {
            if now == at + 20 {
                let plan = Plan {
                    id: 77,
                    planner: AgentId(1),
                    target: AgentId(9),
                    exploits: Some(habit.clone()),
                    arm: Trigger::Expect(Doing::Bending),
                    assignments: vec![(AgentId(5), Role::WaitHidden { at: FixtureId(3), trigger: Trigger::Expect(Doing::Bending) }), (AgentId(6), Role::PlaceBait { item: ItemKind::Pipe, near: FixtureId(3) })],
                    line: "knew you could not walk past a pipe".into(),
                };
                a.on_deliberation(now, DeliberationResult { job_id, agent: AgentId(1), provisional: false, output: DeliberationOutput::Plan(plan), source: MindSource::Template, latency_ms: 0 });
            }
        }
        made |= out.events.iter().any(|e| matches!(e, MindEvent::PlanMade { source: MindSource::Template, .. }));
        if let Action::Say { speech } = &out.action {
            if matches!(speech.act, SpeechAct::Ask { plan: 77, target: AgentId(9), .. }) {
                assert_eq!(speech.to, Some(AgentId(5)));
                asked.get_or_insert(speech.clone());
            }
        }
    }
    assert!(plan_job.is_some(), "a plan was asked for");
    assert!(made, "and adopted");
    let ask = asked.expect("and put to the one in view, face to face");
    assert_eq!(a.face().expr, Some(Expression::Plotting));

    // The one asked: has had things from the asker and been stood up for by them.
    let mut b = mind(5, [0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 1.5, 0.0]);
    let me_b = sense(5, Vec2::new(1480.0, 30.0));
    {
        let p = b.person_mut(AgentId(1));
        p.trust = 0.8;
        p.got = 3.0;
        p.aided_by = 1.0;
        p.located = true;
        p.pos = Vec2::new(1440.0, 60.0);
    }
    let (mut joined, mut said_yes, mut sprung, mut struck) = (false, false, None, None);
    for now in 1..260 {
        let mut senses = Vec::new();
        if now % 3 == 0 && now > 9 {
            let mut p = look(now - 8);
            p.fixtures.push(door.clone());
            if now == 30 {
                p.heard.push(Heard { utterance: 900, speech: ask.clone(), from: Some(AgentId(1)), pos: Vec2::new(1440.0, 60.0), addressed_to_me: true });
            }
            if now > 120 {
                // The target walks up to a pipe lying near the doorway. It has not bent down, and never does.
                p.items.push(SeenItem { id: Some(ItemId(8)), kind: ItemKind::Pipe, pos: Vec2::new(1540.0, 40.0), cash: 0, opens: None, wear: None });
                let x = (1900.0 - (now - 120) as f32 * 4.0).max(1560.0);
                p.seen.push(seen(Some(9), 9, Vec2::new(x, 40.0), -1.0, BodyType::Heavy));
            }
            senses.push(p);
        }
        b.tick(&MindInput { now, me: &me_b, felt: &[], senses: &senses, s1_live: false }, &mut out);
        for e in &out.events {
            match e {
                MindEvent::PlanJoined { plan: 77, asked_by } => {
                    assert_eq!(*asked_by, AgentId(1));
                    joined = true;
                }
                MindEvent::PlanSprung { plan: 77 } => sprung = sprung.or(Some(now)),
                _ => {}
            }
        }
        match &out.action {
            Action::Say { speech } if matches!(speech.act, SpeechAct::Accept { re: 900 }) => said_yes = true,
            Action::Strike { at: Some(Target::Agent(AgentId(9))), .. } => struck = struck.or(Some(now)),
            _ => {}
        }
    }
    assert!(said_yes && joined, "the part was taken out loud");
    assert!(sprung.is_some(), "and sprung on the strength of the habit, with no bend ever seen");
    assert!(b.person(AgentId(9)).is_some_and(|p| p.doing != Doing::Bending));
    let _ = struck;
}

/// Eight people, one machine with too little in it, coins in most pockets, and a day and a half.
fn small_street() -> Street {
    let cast = [
        (BodyType::Heavy, BULLY),
        (BodyType::Light, MEEK),
        (BodyType::Medium, PROUD),
        (BodyType::Medium, [0.0, 1.0, 1.2, -0.5, 0.0, -0.5, 1.4, 0.0]),
        (BodyType::Light, [0.8, -1.0, -0.6, 1.2, 0.3, 1.4, -1.0, 0.2]),
        (BodyType::Medium, [-0.4, 0.3, 0.8, 0.2, -0.6, 0.4, 0.9, -0.8]),
        (BodyType::Heavy, [-0.9, 0.8, -1.0, -0.8, 0.5, -0.2, 0.2, 1.3]),
        (BodyType::Light, [0.3, -0.2, 1.5, 0.6, 1.1, 0.8, -0.3, 0.9]),
    ];
    let mut st = Street::new(&cast, 110.0);
    st.machine = Some((Vec2::new(1400.0, 100.0), 0));
    st.day = 3000;
    // Two thirds of what eight people need in a day, as on the real street.
    st.restock = 16;
    st.metabolism = true;
    for (i, s) in st.s.iter_mut().enumerate() {
        s.cash = [6, 5, 5, 4, 2, 5, 6, 4][i];
        st.hunger[i] = 0.35 + 0.05 * i as f32;
    }
    st
}

#[test]
fn a_small_street_lives_through_a_short_day_and_a_half() {
    let mut st = small_street();
    st.run(4500, true);
    let count = |k: IntentKind| st.decided.iter().filter(|d| d.1 == k).count();
    let said = |k: SpeechKind| st.said.iter().filter(|s| s.1 == k).count();
    eprintln!(
        "bought {} eaten {} gave {} looted {} strikes {:?} dilemmas {} learned {} biases {:?}\n decided: buy {} eat {} rest {} wander {} demand {} give {} attack {} flee {} yield {} tell {} offer {} threaten {} taunt {} loot {} smash {}\n said: demand {} offer {} accept {} refuse {} yield {} tell {} threaten {} taunt {} warn {} pledge {} bark {}",
        st.bought, st.eaten, st.gave.len(), st.looted, st.strikes, st.dilemmas, st.learned, st.biases,
        count(IntentKind::Buy), count(IntentKind::Eat), count(IntentKind::Rest), count(IntentKind::Wander), count(IntentKind::Demand), count(IntentKind::Give),
        count(IntentKind::Attack), count(IntentKind::Flee), count(IntentKind::Yield), count(IntentKind::Tell), count(IntentKind::Offer), count(IntentKind::Threaten),
        count(IntentKind::Taunt), count(IntentKind::Loot), count(IntentKind::Smash),
        said(SpeechKind::Demand), said(SpeechKind::Offer), said(SpeechKind::Accept), said(SpeechKind::Refuse), said(SpeechKind::Yield), said(SpeechKind::Tell),
        said(SpeechKind::Threaten), said(SpeechKind::Taunt), said(SpeechKind::Warn), said(SpeechKind::Pledge), said(SpeechKind::Bark),
    );
    // Everyday life works: the machine was found and used, food was eaten, people rested.
    assert!(st.bought >= 12 && st.eaten >= 12, "bought {} eaten {}", st.bought, st.eaten);
    assert!(count(IntentKind::Rest) >= 3);
    // Scarcity did its work without anyone being told to: somebody asked somebody for something.
    assert!(said(SpeechKind::Demand) + said(SpeechKind::Offer) >= 1);
    // Nobody thrashes: far fewer changes of mind than chances to change it.
    assert!(st.decided.len() < 8 * 4500 / 15 / 3, "{} changes of intent", st.decided.len());
    // The same street again is the same street.
    let mut again = small_street();
    again.run(4500, true);
    assert_eq!(st.decided, again.decided);
    assert_eq!(st.said, again.said);
}

#[test]
#[ignore]
fn dump_street() {
    let mut st = small_street();
    st.watch = std::env::var("WATCH").ok().and_then(|w| w.parse().ok());
    st.run(std::env::var("TICKS").ok().and_then(|w| w.parse().ok()).unwrap_or(4500), true);
    let mut by: std::collections::BTreeMap<String, u32> = Default::default();
    for d in &st.decided {
        *by.entry(format!("{:?}/{:?}", d.1, d.2)).or_default() += 1;
    }
    eprintln!("{by:?}");
    eprintln!("bought {} eaten {} machine {:?} gave {:?} strikes {:?}", st.bought, st.eaten, st.machine, st.gave.len(), st.strikes);
    for m in &st.minds {
        eprintln!("  places {:?} carrying {} food", m.places.iter().map(|p| (p.stock, p.empty_day, p.broken)).collect::<Vec<_>>(), m.me.count(ItemKind::Food));
    }
    eprintln!("first: {:?}", &st.decided[..st.decided.len().min(90)]);
    for (i, m) in st.minds.iter().enumerate() {
        let p = m.probe();
        eprintln!("#{} hp {:.2} hunger {:.2} cash {} biases {:?} active {:?} unpaid {:?} fear {:.2} anger {:.2} shame {:.2} tg {:.2} rules {} intent {:?}", i + 1, st.health[i], st.hunger[i], st.s[i].cash, p.biases, p.active, p.unpaid, p.fear, p.anger, p.shame, p.trust_general, p.rules.len(), p.intent.map(|i| i.key()));
    }
}

// With a live slow source a stand-in answer comes first and the real one after it, for the same job.
// Is a name or a lesson then taken exactly once, and does the stand-in still count if the real one fails?
#[test]
fn a_stand_in_name_or_lesson_is_replaced_by_the_real_one() {
    use crate::talk::JobTag;
    let rule = |strength: f32| LearnedRule { when: vec![], about: Some(AgentId(5)), option: IntentKind::Attack, value: Value::Survive, effect: Verdict::Forbids, strength, source: RuleSource::Reflection };
    let result = |job_id: u64, provisional: bool, output: DeliberationOutput| DeliberationResult {
        job_id,
        agent: AgentId(1),
        provisional,
        output,
        source: if provisional { MindSource::Template } else { MindSource::ClaudeLive },
        latency_ms: 0,
    };
    let mut m = mind(1, [0.0; 8]);
    m.talk.jobs.push((11, JobTag::Nick(AgentId(5))));
    m.talk.jobs.push((12, JobTag::Reflect));
    m.talk.jobs.push((13, JobTag::Reflect));
    m.on_deliberation(10, result(11, true, DeliberationOutput::Nickname { name: "Stand-in".into() }));
    m.on_deliberation(10, result(12, true, DeliberationOutput::Reflect { rule: rule(0.4), diary: "stand-in".into() }));
    m.on_deliberation(10, result(13, true, DeliberationOutput::Reflect { rule: rule(0.6), diary: "kept".into() }));
    assert!(m.name_for(AgentId(5)).is_none() && m.rules.rules.is_empty(), "a stand-in is not applied on arrival");
    m.on_deliberation(40, result(11, false, DeliberationOutput::Nickname { name: "Real".into() }));
    m.on_deliberation(40, result(12, false, DeliberationOutput::Reflect { rule: rule(0.9), diary: "real".into() }));
    assert_eq!(m.name_for(AgentId(5)).as_deref(), Some("Real"));
    assert_eq!(m.ev.iter().filter(|e| matches!(e, MindEvent::Named { .. })).count(), 1);
    assert_eq!(m.rules.rules.len(), 1);
    assert_eq!(m.rules.diary.as_deref(), Some("real"));
    // The real answer failed: the stand-in is what stays.
    m.on_deliberation(50, result(13, false, DeliberationOutput::Failed { why: "refused".into() }));
    assert_eq!(m.rules.diary.as_deref(), Some("kept"));
    assert!(m.talk.jobs.is_empty() && m.talk.held_back.is_empty());
}
