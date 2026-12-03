//! A short headless run: a street warmed up offline, then a scripted player on it for a couple of days.
//! Prints how fast it went and a table of what happened, warm-up beside played days.
//!
//!   smoke [--seed N] [--warmup DAYS] [--days DAYS] [--bot tour|shopper|rusher|watcher]

use contract::*;
use sim::{BotKind, Sim, Telemetry, EVENT_NAMES, SOURCES};
use std::time::Instant;
use truth::{EventKind, GameOver, PlayerInput, SimConfig};

fn arg<T: std::str::FromStr>(name: &str, default: T) -> T {
    let args: Vec<String> = std::env::args().collect();
    match args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)) {
        Some(v) => v.parse().unwrap_or_else(|_| {
            eprintln!("smoke: cannot read the value of {name}: {v}");
            std::process::exit(2)
        }),
        None => default,
    }
}

/// One row of `name warm-up/played` cells, wrapped.
fn row(title: &str, cells: Vec<(String, u64, u64)>) {
    println!("{title} (warm-up/played)");
    for line in cells.chunks(6) {
        let text: Vec<String> = line.iter().map(|(n, w, p)| format!("{n} {w}/{p}")).collect();
        println!("  {}", text.join("  "));
    }
}

/// Whose doing a ledger line is.
fn actor(kind: &EventKind) -> Option<AgentId> {
    use EventKind::*;
    match kind {
        Hit { by, .. } | Whiff { by, .. } | Feinted { by } | Finished { by, .. } | Picked { by, .. } | Looted { by, .. } | Dropped { by, .. } => Some(*by),
        Gave { by, .. } | Bought { by, .. } | Scavenged { by, .. } | Stashed { by, .. } | Retrieved { by, .. } | Consumed { by, .. } => Some(*by),
        FixtureHit { by, .. } | BrokeOpen { by, .. } | Said { by, .. } | PaidToll { by, .. } | Refused { by, .. } => Some(*by),
        Downed { by, .. } => *by,
        Died { who, .. } | GotUp { who } | Left { who, .. } | Spawned { who, .. } => Some(*who),
        _ => None,
    }
}

fn check(sim_ok: bool, min_delay: Tick, tick: Tick) {
    assert!(sim_ok, "cash was made or lost at tick {tick}");
    assert!(min_delay >= MIN_REACTION_TICKS, "a mind was handed a look only {min_delay} ticks old at tick {tick}");
}

fn main() {
    let seed: u64 = arg("--seed", 1);
    let warmup: u32 = arg("--warmup", 5);
    let days: u32 = arg("--days", 2);
    let bot: BotKind = arg("--bot", BotKind::Shopper);
    let cfg = SimConfig { warmup_days: warmup, ..SimConfig::headless(seed) };
    let day = cfg.day_ticks;

    let t0 = Instant::now();
    let mut warm = Sim::begin(cfg);
    while warm.advance(1) < 1.0 {
        check(warm.world().census().balanced(), warm.telemetry().min_delay, warm.world().tick());
    }
    let w: Telemetry = warm.telemetry().clone();
    let warm_secs = t0.elapsed().as_secs_f64();
    let living_at_arrival = warm.world().living().len();

    let t1 = Instant::now();
    let mut sim = warm.finish();
    sim.set_bot(Some(bot));
    let idle = PlayerInput::default();
    // What the player's own body did, by ledger event kind.
    let mut mine: Vec<(&'static str, u32)> = Vec::new();
    for _ in 0..days as Tick * day {
        sim.step(&idle);
        check(sim.world().census().balanced(), sim.telemetry().min_delay, sim.tick());
        for e in sim.last_events() {
            if actor(&e.kind) == Some(PLAYER) {
                match mine.iter_mut().find(|m| m.0 == e.kind.name()) {
                    Some(m) => m.1 += 1,
                    None => mine.push((e.kind.name(), 1)),
                }
            }
        }
    }
    let play_secs = t1.elapsed().as_secs_f64();
    let t = sim.telemetry();
    let total = warm_secs + play_secs;

    println!("== smoke: seed {seed}, warm-up {warmup} d, played {days} d, bot {} ==", bot.name());
    println!(
        "speed: {} ticks in {:.1} s = {:.0} ticks/s (warm-up {:.2} s/day, played {:.2} s/day)",
        t.ticks,
        total,
        t.ticks as f64 / total.max(1e-9),
        warm_secs / warmup.max(1) as f64,
        play_secs / days.max(1) as f64
    );
    println!("checks: cash conserved on every tick: {}; youngest look handed to a mind: {} ticks (floor {})", t.cash_ok, t.min_delay, MIN_REACTION_TICKS);

    let pair = |name: &str, a: u64, b: u64| (name.to_string(), b, a - b);
    row("events", EVENT_NAMES.iter().enumerate().map(|(i, n)| pair(n, t.events[i], w.events[i])).collect());
    row("decisions by intent", IntentKind::ALL.iter().enumerate().map(|(i, k)| pair(&format!("{k:?}"), t.decisions[i], w.decisions[i])).collect());
    row("decisions by source", SOURCES.iter().enumerate().map(|(i, s)| pair(&format!("{s:?}"), t.by_source[i], w.by_source[i])).collect());
    row("slow answers by source", SOURCES.iter().enumerate().map(|(i, s)| pair(&format!("{s:?}"), t.deliberations[i], w.deliberations[i])).collect());
    row("biases switched on", Bias::ALL.iter().enumerate().map(|(i, b)| pair(&format!("{b:?}"), t.biases[i], w.biases[i])).collect());
    row("speech acts", SpeechKind::ALL.iter().enumerate().map(|(i, k)| pair(&format!("{k:?}"), t.speech[i], w.speech[i])).collect());
    let refused = t.refusal_counts();
    let refused_w = w.refusal_counts();
    row("refused actions", refused.iter().zip(&refused_w).map(|(a, b)| pair(&format!("{:?}", a.0), a.1, b.1)).collect());
    row(
        "giving",
        vec![
            pair("hand-overs", t.gives, w.gives),
            pair("after a demand", t.gives_after_demand, w.gives_after_demand),
            pair("of those weaker->stronger", t.gives_up_the_slope, w.gives_up_the_slope),
        ],
    );
    row(
        "fights",
        vec![
            pair("third party stepped in", t.stepped_in, w.stepped_in),
            pair("blow on one who had given to the striker", t.struck_a_giver, w.struck_a_giver),
            pair("swings at where someone no longer was", t.swings_at_nothing, w.swings_at_nothing),
        ],
    );
    row(
        "talk and thought",
        vec![
            pair("rumours told", t.rumours_told, w.rumours_told),
            pair("retold", t.rumours_retold, w.rumours_retold),
            pair("plans made", t.plans_made, w.plans_made),
            pair("joined", t.plans_joined, w.plans_joined),
            pair("sprung", t.plans_sprung, w.plans_sprung),
            pair("dilemmas", t.dilemmas, w.dilemmas),
            pair("lessons", t.lessons, w.lessons),
            pair("names coined", t.names_coined, w.names_coined),
            pair("deceived", t.deceived, w.deceived),
        ],
    );
    row("deaths", vec![pair("struck dead", t.deaths_finished, w.deaths_finished), pair("starved", t.deaths_starved, w.deaths_starved)]);
    let dawns: Vec<String> = t.dawn_population.iter().map(|(d, n)| format!("d{d} {n}")).collect();
    println!("living at each dawn (not counting the player): {}", dawns.join(", "));
    println!("living when the player walked in: {living_at_arrival}; living at the end: {}", sim.world().living().iter().filter(|id| **id != PLAYER).count());

    let me = sim.world().body(PLAYER);
    let clock = |tick: Tick| format!("day {} at {:.0}% of the day", tick / day, (tick % day) as f32 * 100.0 / day as f32);
    match (t.ended, me) {
        (Some((GameOver::Died, at)), _) => println!("player: died, {} ({} ticks after walking in)", clock(at), at - warmup as Tick * day),
        (Some((GameOver::ThroughTheGate, at)), _) => println!("player: paid the toll and left, {} ({} ticks after walking in)", clock(at), at - warmup as Tick * day),
        (None, Some(b)) => println!(
            "player: still on the street at the end: health {:.0}%, hunger {:.0}%, {} coin(s), at x={:.0} of {:.0}, toll {}",
            b.health * 100.0,
            b.hunger * 100.0,
            b.cash,
            b.pos.x,
            WORLD_W,
            sim.world().toll()
        ),
        (None, None) => println!("player: never walked in"),
    }
    let deeds: Vec<String> = mine.iter().map(|(n, c)| format!("{n} {c}")).collect();
    println!("the player's own ledger lines: {}", if deeds.is_empty() { "none".to_string() } else { deeds.join(", ") });
    println!("the street toward the player: {} thing(s) said to them, {} of them a demand, an offer or a request; {} blow(s) landed on them", t.said_to_player, t.put_to_player, t.blows_on_player);
    let snap = sim.snapshot();
    println!("player's HUD: name on the street {:?}; said of them {:?}; heard {} line(s); prices seen {:?}", snap.hud.nickname, snap.hud.said_of_me, snap.hud.talk.len(), snap.hud.street_prices);
}
