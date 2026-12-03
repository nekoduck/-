use crate::{BotKind, Sim};
use contract::*;
use truth::{PlayerInput, SimConfig};

fn short_days(seed: u64) -> SimConfig {
    SimConfig { day_ticks: 300, warmup_days: 1, interlude_days: 1, ..SimConfig::headless(seed) }
}

#[test]
fn looks_arrive_late_and_the_books_balance() {
    let mut sim = Sim::begin(short_days(3)).finish();
    sim.set_bot(Some(BotKind::Watcher));
    for _ in 0..300 {
        sim.step(&PlayerInput::default());
    }
    let t = sim.telemetry();
    assert!(t.cash_ok, "cash was made or lost");
    assert!(t.min_delay >= MIN_REACTION_TICKS && t.min_delay != Tick::MAX, "youngest look handed over: {}", t.min_delay);
    let snap = sim.snapshot();
    let me = snap.agents.iter().find(|a| a.is_player).expect("the player's body is in the picture");
    assert!(!me.unseen && me.anim == truth::Anim::Guard);
    // Nobody behind the player's back is drawn as seen.
    for a in snap.agents.iter().filter(|a| !a.is_player && !a.unseen) {
        let ahead = (a.pos.x - me.pos.x) * me.facing >= 0.0;
        assert!(ahead || a.pos.dist(me.pos) <= REAR_SENSE, "{:?} is behind and far, yet shown", a.id);
    }
}

#[test]
fn a_saved_street_is_the_same_street_and_the_player_can_walk_in_again() {
    let path = std::env::temp_dir().join(format!("echo-street-test-{}.json", std::process::id()));
    let cfg = SimConfig { save_path: Some(path.to_string_lossy().into_owned()), ..short_days(5) };
    let mut sim = Sim::begin(cfg.clone()).finish();
    for _ in 0..120 {
        sim.step(&PlayerInput { dir: Vec2::new(1.0, 0.0), ..PlayerInput::default() });
    }
    sim.save().expect("the street can be written");
    let someone = sim.world().living().into_iter().find(|id| *id != PLAYER).expect("somebody lives here");
    let latent = sim.mind(someone).expect("they have a head").probe().latent;
    let saved_at = sim.tick();

    let warm = Sim::begin(cfg);
    assert_eq!(warm.world().tick(), saved_at, "the loaded street starts where the saved one stopped");
    assert!(warm.world().body(PLAYER).is_some_and(|b| b.left), "the body left standing has walked off");
    let again = warm.finish();
    std::fs::remove_file(&path).ok();
    assert_eq!(again.tick() % 300, 0, "the player walks in at a dawn");
    assert!(again.tick() >= saved_at + 300, "a day went by without the player");
    assert_eq!(again.mind(someone).expect("same head").probe().latent, latent);
    let me = again.world().body(PLAYER).expect("the player's body");
    assert!(me.alive && !me.left && me.cash == 3 && me.held.is_none());
    assert!(again.world().census().balanced() && again.telemetry().cash_ok);
}
