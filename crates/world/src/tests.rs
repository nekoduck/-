//! Short checks, each answering one question about the rules.

use crate::state::*;
use crate::tune::*;
use crate::*;
use std::collections::BTreeSet;
use truth::EventKind;

fn cfg(n: u32) -> WorldConfig {
    WorldConfig { seed: 7, n_npcs: n, pop_cap: n, day_ticks: 9000, scarcity: 1.0, gravity_wells: true }
}

fn put(w: &mut World, id: u32, body: BodyType, x: f32, y: f32, facing: f32) {
    w.spawn_body(AgentId(id), body, 5);
    let i = w.bi(AgentId(id)).unwrap();
    w.bodies[i].pos = Vec2::new(x, y);
    w.bodies[i].facing = facing;
}

/// An otherwise empty street with bodies standing exactly where a check needs them: (id, build, x, y, facing).
fn stage(bodies: &[(u32, BodyType, f32, f32, f32)]) -> World {
    let mut w = World::generate(&cfg(0));
    for &(id, body, x, y, facing) in bodies {
        put(&mut w, id, body, x, y, facing);
    }
    w.step(&[]);
    w
}

fn look(w: &World, id: u32) -> Percepts {
    let mut p = Percepts::default();
    w.percepts_into(AgentId(id), &mut p);
    p
}

fn bark() -> Speech {
    Speech { act: SpeechAct::Bark, to: None, loud: false, text: None }
}

/// Anything at all, sensible or not: the rules must hold up either way.
fn random_action(w: &World, id: AgentId, rng: &mut Rng) -> Action {
    let i = w.bi(id).unwrap();
    let me = &w.bodies[i];
    let dist = |p: Vec2| p.dist(me.pos);
    // Where this body is headed for the next few seconds: mostly its own lockbox if it wears a key, else some fixture nearby.
    let turn = hash4(5, id.0, 0, w.tick() / 120) as usize;
    let own = w.fixtures.iter().find(|f| w.holds_key(i, f.id));
    let near: Vec<&FixtureTruth> = w.fixtures.iter().filter(|f| (f.pos.x - me.pos.x).abs() < 900.0).collect();
    let goal = own.filter(|_| turn % 4 != 0).unwrap_or(near[turn % near.len()]).pos;
    let here = w.fixtures.iter().min_by(|a, b| dist(a.pos).total_cmp(&dist(b.pos))).unwrap().id;
    let beside = w.bodies.iter().filter(|b| b.id != id).min_by(|a, b| dist(a.pos).total_cmp(&dist(b.pos))).map(|b| b.id);
    let other = beside.filter(|_| rng.chance(0.6)).unwrap_or(AgentId(rng.below(w.next_agent as usize + 2) as u32));
    let fixture = if rng.chance(0.7) { here } else { FixtureId(rng.below(w.fixtures.len() + 3) as u32) };
    let item = ItemId(rng.below(w.next_item as usize + 3) as u32);
    let carry = match rng.below(5) {
        0 => Carry::Hand,
        1 => Carry::Pouch(rng.below(4) as u8),
        _ => Carry::Cash(rng.below(4) as u32),
    };
    match rng.below(22) {
        0..=7 => Action::Move { dx: goal.x - me.pos.x, dy: goal.y - me.pos.y, run: rng.chance(0.3) },
        8 | 9 => Action::Grab { from: GrabFrom::Nearest },
        10 => Action::Grab { from: [GrabFrom::Item(item), GrabFrom::Fixture(fixture), GrabFrom::Body(other)][rng.below(3)] },
        11 | 12 => Action::Strike { heavy: rng.chance(0.5), at: [None, Some(Target::Agent(other)), Some(Target::Fixture(fixture))][rng.below(3)] },
        13 => Action::Guard,
        14 => Action::Drop { what: carry, into: rng.chance(0.4).then_some(fixture) },
        15 => Action::Give { to: other, what: carry },
        16 => Action::Use { what: carry },
        17 => Action::Jump,
        18 => Action::Say { speech: bark() },
        _ => Action::Idle,
    }
}

#[test]
fn cash_is_conserved_whatever_bodies_do() {
    let mut seen = BTreeSet::new();
    for (wells, ticks) in [(true, 3200), (false, 1600)] {
        let mut w = World::generate(&WorldConfig { seed: 3, n_npcs: 22, pop_cap: 22, day_ticks: 700, scarcity: 1.0, gravity_wells: wells });
        w.spawn_body(AgentId(0), BodyType::Light, 3);
        assert!(w.census().balanced());
        assert_eq!(w.toll() > 0, wells);
        let mut rng = Rng::new(99).stream(Stream::Audit, 0);
        for _ in 0..ticks {
            let actions: Vec<(AgentId, Action)> = w.living().into_iter().map(|id| (id, random_action(&w, id, &mut rng))).collect();
            seen.extend(w.step(&actions).iter().map(|e| e.kind.name()));
            let c = w.census();
            assert!(c.balanced(), "tick {}: {c:?}", w.tick());
        }
    }
    // The run must actually have moved cash about in every way there is.
    for must in ["Bought", "Gave", "Dropped", "Picked", "Looted", "Stashed", "Retrieved", "Died", "Spawned", "Refused"] {
        assert!(seen.contains(must), "never happened: {must}; saw {seen:?}");
    }
}

#[test]
fn the_gate_takes_its_toll_and_lets_that_one_body_out() {
    let mut w = World::generate(&cfg(22));
    w.spawn_body(AgentId(0), BodyType::Light, 3);
    let gate = w.fixtures.last().unwrap().clone();
    assert_eq!((gate.kind, gate.price), (FixtureKind::Gate, Some(w.toll())));
    w.bodies[0].pos = Vec2::new(gate.pos.x - 20.0, gate.pos.y);
    let grab = [(AgentId(0), Action::Grab { from: GrabFrom::Fixture(gate.id) })];
    let poor = w.step(&grab).iter().any(|e| matches!(e.kind, EventKind::Refused { why: Refusal::NoCoin, .. }));
    assert!(poor && w.self_sense(AgentId(0)).refused == Some(Refusal::NoCoin));
    // Pool the whole street's pocket money onto this one body; the total does not change.
    let pooled: u32 = w.bodies.iter_mut().skip(1).map(|b| std::mem::take(&mut b.cash)).sum();
    w.bodies[0].cash += pooled;
    let had = w.bodies[0].cash;
    assert!(had >= w.toll() && w.toll() > 0);
    let mut names: Vec<&str> = w.step(&grab).iter().map(|e| e.kind.name()).collect();
    for _ in 0..BEND_TICKS {
        names.extend(w.step(&[]).iter().map(|e| e.kind.name()));
    }
    assert!(names.ends_with(&["PaidToll", "Left"]), "{names:?}");
    let c = w.census();
    assert!(c.balanced(), "{c:?}");
    assert_eq!((c.cash_left, w.fixtures.last().unwrap().cash), ((had - w.toll()) as u64, w.toll()));
    assert!(!w.living().contains(&AgentId(0)) && w.body(AgentId(0)).unwrap().left);
}

#[test]
fn a_machine_broken_open_spills_exactly_what_was_put_in() {
    let mut w = World::generate(&cfg(0));
    let machine = w.fixtures.iter().find(|f| f.kind == FixtureKind::Vending).unwrap().clone();
    put(&mut w, 1, BodyType::Heavy, machine.pos.x - 30.0, machine.pos.y, 1.0);
    let mut names = Vec::new();
    let mut run = |w: &mut World, action: Action, ticks: u32| {
        names.extend(w.step(&[(AgentId(1), action)]).iter().map(|e| e.kind.name()));
        for _ in 0..ticks {
            names.extend(w.step(&[]).iter().map(|e| e.kind.name()));
            assert!(w.census().balanced());
        }
    };
    for _ in 0..2 {
        run(&mut w, Action::Grab { from: GrabFrom::Fixture(machine.id) }, BEND_TICKS);
    }
    for _ in 0..VENDING_HITS_BARE {
        run(&mut w, Action::Strike { heavy: true, at: Some(Target::Fixture(machine.id)) }, 30);
    }
    run(&mut w, Action::Grab { from: GrabFrom::Fixture(machine.id) }, BEND_TICKS);
    let on_ground: u32 = w.items.iter().filter(|it| it.kind == ItemKind::Cash).map(|it| it.cash).sum();
    assert_eq!((on_ground, w.fixtures[0].cash, w.fixtures[0].broken), (2, 0, true), "{names:?}");
    assert_eq!(names.iter().filter(|n| **n == "FixtureHit").count(), VENDING_HITS_BARE as usize);
    assert_eq!(names.last(), Some(&"Refused"), "a broken machine gives nothing: {names:?}");
}

#[test]
fn a_light_strike_begun_as_someone_bends_lands_while_they_are_bent() {
    for striker in [BodyType::Light, BodyType::Medium, BodyType::Heavy] {
        for weapon in [None, Some(ItemKind::Pipe), Some(ItemKind::Bat)] {
            // The striker is at ease, so this is the slowest light swing there is.
            let mut w = stage(&[(1, striker, 2000.0, 100.0, 1.0), (2, BodyType::Medium, 2040.0, 100.0, -1.0)]);
            let bait = w.mint(ItemKind::Pipe, Place::Ground(Vec2::new(2040.0, 100.0)), None, 0, 0);
            if let Some(kind) = weapon {
                let it = w.mint(kind, Place::Gone, None, 0, 0);
                w.stow(0, it, false);
            }
            let mut actions = vec![(AgentId(1), Action::Strike { heavy: false, at: None }), (AgentId(2), Action::Grab { from: GrabFrom::Item(bait) })];
            let mut caught = None;
            for _ in 0..BEND_TICKS + 2 {
                for e in w.step(&actions) {
                    if let EventKind::Hit { target_was_bending, .. } = e.kind {
                        caught = Some(target_was_bending);
                    }
                }
                actions.clear();
            }
            assert_eq!(caught, Some(true), "{striker:?} with {weapon:?}");
            assert!(w.items.iter().any(|it| it.id == bait && matches!(it.place, Place::Ground(_))), "the blow broke off the grab");
        }
    }
}

#[test]
fn someone_in_a_doorway_is_seen_only_from_close_by() {
    let mut w = World::generate(&cfg(0));
    let door = w.fixtures.iter().find(|f| f.kind == FixtureKind::Doorway).unwrap().clone();
    put(&mut w, 1, BodyType::Medium, door.pos.x, door.pos.y, 1.0);
    put(&mut w, 2, BodyType::Medium, door.pos.x - 100.0, door.pos.y, 1.0);
    w.step(&[]);
    assert_eq!(w.body(AgentId(1)).unwrap().in_doorway, Some(door.id));
    let far = look(&w, 2);
    assert!(far.seen.is_empty(), "hidden at 100");
    assert!(far.fixtures.iter().any(|f| f.id == door.id && f.tell), "but the doorway shows a shadow");
    let blob_far = {
        w.bodies[1].pos.x = door.pos.x - 50.0;
        w.step(&[]);
        let near = look(&w, 2);
        assert_eq!(near.seen.len(), 1, "seen at 50");
        assert_eq!(near.seen[0].id, Some(AgentId(1)));
        near.seen[0].blob
    };
    // The handle holds while the figure stays in view, and changes after a gap.
    w.step(&[]);
    assert_eq!(look(&w, 2).seen[0].blob, blob_far);
    w.bodies[1].pos.x = door.pos.x - 100.0;
    w.step(&[]);
    w.bodies[1].pos.x = door.pos.x - 50.0;
    w.step(&[]);
    assert_ne!(look(&w, 2).seen[0].blob, blob_far);
}

#[test]
fn the_crate_never_names_the_body_a_person_steers() {
    fn walk(dir: &std::path::Path, needle: &str) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, needle);
            } else if let Ok(text) = std::fs::read_to_string(&path) {
                assert!(!text.contains(needle), "{path:?}");
            }
        }
    }
    walk(std::path::Path::new(env!("CARGO_MANIFEST_DIR")), &["PLA", "YER"].concat());
}

#[test]
fn nobody_hears_how_a_story_travelled() {
    let mut w = stage(&[(1, BodyType::Medium, 2000.0, 100.0, 1.0), (2, BodyType::Medium, 2060.0, 100.0, -1.0), (3, BodyType::Medium, 1900.0, 100.0, -1.0)]);
    let rumor = Rumor { subject: AgentId(9), claim: Claim::IsWeak, strength: 0.5, firsthand: false, said_to_come_from: None };
    let speech = Speech { act: SpeechAct::Tell { rumor, retells: Some(41) }, to: Some(AgentId(2)), loud: false, text: None };
    let events = w.step(&[(AgentId(1), Action::Say { speech })]).to_vec();
    let kept = |e: &truth::LedgerEvent| matches!(&e.kind, EventKind::Said { speech, .. } if matches!(speech.act, SpeechAct::Tell { retells: Some(41), .. }));
    assert!(events.iter().any(kept), "the ledger keeps the trail");
    for id in [1, 2, 3] {
        let p = look(&w, id);
        assert_eq!(p.heard.len(), 1, "body {id}");
        assert!(matches!(p.heard[0].speech.act, SpeechAct::Tell { retells: None, .. }));
    }
    // Facing the speaker one knows the voice's owner; with one's back turned, not.
    assert_eq!(look(&w, 2).heard[0].from, Some(AgentId(1)));
    assert!(look(&w, 2).heard[0].addressed_to_me);
    assert_eq!(look(&w, 3).heard[0].from, None);
    // Three ticks on, the same words are not handed over a second time.
    for _ in 0..SENSE_EVERY {
        w.step(&[]);
    }
    assert!(look(&w, 2).heard.is_empty());
}

#[test]
fn a_heavy_windup_can_be_pulled_back_only_early() {
    let heavy = Action::Strike { heavy: true, at: None };
    let run = |wait: u64| {
        let mut w = stage(&[(1, BodyType::Medium, 2000.0, 100.0, 1.0), (2, BodyType::Medium, 2040.0, 100.0, -1.0)]);
        let mut names = Vec::new();
        w.step(&[(AgentId(1), heavy.clone())]);
        for _ in 1..wait {
            w.step(&[]);
        }
        names.extend(w.step(&[(AgentId(1), Action::Guard)]).iter().map(|e| e.kind.name()));
        for _ in 0..20 {
            names.extend(w.step(&[]).iter().map(|e| e.kind.name()));
        }
        names
    };
    assert_eq!(run(FEINT_WINDOW), ["Feinted"]);
    let late = run(FEINT_WINDOW + 1);
    assert!(late.contains(&"Hit") && !late.contains(&"Feinted"), "{late:?}");
}

#[test]
fn finishing_takes_a_named_heavy_blow_and_a_hit_breaks_it_off() {
    let run = |rescued: bool| {
        let mut w = stage(&[(1, BodyType::Medium, 2000.0, 100.0, 1.0), (2, BodyType::Medium, 2040.0, 100.0, -1.0), (3, BodyType::Medium, 1960.0, 100.0, 1.0)]);
        w.motors[1].down = Some(Down { since: 0, until: 10_000, out: false });
        let at = Some(Target::Agent(AgentId(2)));
        let mut names = Vec::new();
        // A light blow, even by name, never touches the fallen.
        names.extend(w.step(&[(AgentId(1), Action::Strike { heavy: false, at })]).iter().map(|e| e.kind.name()));
        for _ in 0..17 {
            names.extend(w.step(&[]).iter().map(|e| e.kind.name()));
        }
        assert!(names.contains(&"Whiff") && !names.contains(&"Hit"), "{names:?}");
        names.clear();
        let mut actions = vec![(AgentId(1), Action::Strike { heavy: true, at })];
        if rescued {
            actions.push((AgentId(3), Action::Strike { heavy: false, at: None }));
        }
        let mut landed_at = None;
        for k in 0..40 {
            names.extend(w.step(&actions).iter().map(|e| e.kind.name()));
            actions.clear();
            if landed_at.is_none() && names.contains(&"Finished") {
                landed_at = Some(k);
            }
        }
        assert!(w.census().balanced());
        (names, landed_at, w.body(AgentId(2)).unwrap().alive)
    };
    let (names, landed_at, alive) = run(false);
    assert_eq!(landed_at, Some(FINISH_WINDUP), "{names:?}");
    assert!(!alive && names.contains(&"Died") && names.contains(&"Placed"), "{names:?}");
    let (names, landed_at, alive) = run(true);
    assert!(alive && landed_at.is_none() && names.contains(&"Hit"), "{names:?}");
}

#[test]
fn a_saved_street_goes_on_exactly_as_the_original() {
    let mut a = World::generate(&WorldConfig { seed: 11, n_npcs: 22, pop_cap: 22, day_ticks: 300, scarcity: 1.0, gravity_wells: true });
    a.spawn_body(AgentId(0), BodyType::Light, 3);
    let mut rng = Rng::new(5).stream(Stream::Audit, 1);
    let run = |w: &mut World, rng: &mut Rng, ticks: u32| {
        for _ in 0..ticks {
            let actions: Vec<(AgentId, Action)> = w.living().into_iter().map(|id| (id, random_action(w, id, rng))).collect();
            w.step(&actions);
        }
    };
    run(&mut a, &mut rng, 500);
    let mut b: World = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
    let mut rng_b = rng.clone();
    run(&mut a, &mut rng, 400);
    run(&mut b, &mut rng_b, 400);
    assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap());
    let who = a.living()[0].0;
    assert_eq!(format!("{:?}", look(&a, who)), format!("{:?}", look(&b, who)));
}

#[test]
fn two_bodies_meeting_head_on_slip_past_without_passing_through() {
    let mut w = stage(&[(1, BodyType::Medium, 2000.0, 100.0, 1.0), (2, BodyType::Heavy, 2120.0, 100.0, -1.0)]);
    let walk = [(AgentId(1), Action::Move { dx: 1.0, dy: 0.0, run: false }), (AgentId(2), Action::Move { dx: -1.0, dy: 0.0, run: true })];
    let mut closest = f32::MAX;
    for _ in 0..90 {
        w.step(&walk);
        closest = closest.min(w.bodies[0].pos.dist(w.bodies[1].pos));
    }
    assert!(w.bodies[0].pos.x > w.bodies[1].pos.x + 2.0 * BODY_RADIUS, "they got past each other");
    assert!(closest > 2.0 * BODY_RADIUS - 12.0, "never through each other: {closest}");
}

#[test]
fn someone_gone_can_walk_in_again_and_the_books_still_balance() {
    let mut w = stage(&[(1, BodyType::Light, 300.0, 100.0, 1.0), (2, BodyType::Medium, 600.0, 100.0, 1.0)]);
    // One walks off without paying a toll; the other dies where it stands.
    w.withdraw(AgentId(1));
    let dead = w.bi(AgentId(2)).unwrap();
    w.bodies[dead].alive = false;
    let events = w.step(&[]).to_vec();
    assert!(events.iter().any(|e| matches!(e.kind, EventKind::Left { who: AgentId(1), cash: 5, .. })));
    assert!(w.body(AgentId(1)).unwrap().left && w.living().is_empty());
    assert!(w.census().balanced());

    w.spawn_body(AgentId(1), BodyType::Light, 3);
    w.spawn_body(AgentId(2), BodyType::Light, 3);
    w.step(&[]);
    for id in [AgentId(1), AgentId(2)] {
        let b = w.body(id).unwrap();
        assert!(b.alive && !b.left && b.cash == 3 && b.held.is_none(), "{id:?} is back as a fresh body");
    }
    assert_eq!(w.bodies().len(), 2, "no second body under the same id");
    // What the dead one had on it lies where it fell.
    let fell = Vec2::new(600.0, 100.0);
    assert!(w.items().iter().any(|it| it.kind == ItemKind::Cash && it.cash == 5 && matches!(it.place, Place::Ground(p) if p.dist(fell) < 1.0)));
    assert!(w.census().balanced());
}
