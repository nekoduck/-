//! The tour: a scripted player presses every control once on a fresh street, and this checks from the
//! ledger (and from the body itself, for moves that leave no ledger line) that each one took effect.
//!
//!   controls [--seed N] [--warmup DAYS]

use contract::*;
use sim::{BotKind, Sim};
use truth::{EventKind, PlayerInput, SimConfig};

fn arg<T: std::str::FromStr>(name: &str, default: T) -> T {
    let args: Vec<String> = std::env::args().collect();
    match args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)) {
        Some(v) => v.parse().unwrap_or_else(|_| {
            eprintln!("controls: cannot read the value of {name}: {v}");
            std::process::exit(2)
        }),
        None => default,
    }
}

const CONTROLS: [(&str, &str); 14] = [
    ("walk", "walk (WASD)"),
    ("run", "run (Shift)"),
    ("jump", "jump (Space)"),
    ("light strike", "light strike (J)"),
    ("heavy strike", "heavy strike (K)"),
    ("guard", "guard (L)"),
    ("buy", "buy with E"),
    ("drop", "drop with Q"),
    ("pick up", "pick up with E"),
    ("eat", "eat with R"),
    ("tab", "change target with Tab"),
    ("give coin", "give a coin with G"),
    ("say", "say something from the menu (C, 1-9)"),
    ("answer", "answer what was put to the player"),
];

fn main() {
    let seed: u64 = arg("--seed", 1);
    let warmup: u32 = arg("--warmup", 1);
    let cfg = SimConfig { warmup_days: warmup, ..SimConfig::headless(seed) };
    let mut sim = Sim::begin(cfg).finish();
    sim.set_bot(Some(BotKind::Tour));
    let name = |sim: &Sim, id: AgentId| sim.street_name(id);

    // For each control: what showed that it worked, and the last thing the world refused while it was tried.
    let mut worked: Vec<Option<String>> = vec![None; CONTROLS.len()];
    let mut refused: Vec<Option<String>> = vec![None; CONTROLS.len()];
    let mut tried: Vec<u64> = vec![0; CONTROLS.len()];
    let mut blocked = 0u32;
    let mut blows = 0u32;
    let mut asked = 0u32;
    let idle = PlayerInput::default();
    let start = sim.tick();

    while sim.tick() < start + 27_000 {
        let Some(stage) = sim.bot_stage() else { break };
        if stage == "done" || sim.game_over().is_some() {
            break;
        }
        let at = CONTROLS.iter().position(|c| c.0 == stage);
        let before = sim.world().body(PLAYER).map(|b| b.pos);
        let ring_before = if stage == "tab" { sim.snapshot().hud.target } else { None };
        sim.step(&idle);
        let Some(i) = at else { continue };
        tried[i] += 1;
        let Some(me) = sim.world().body(PLAYER) else { continue };
        let moved = before.map_or(0.0, |p| me.pos.x - p.x);
        let swing = sim.world().strike_in_progress(PLAYER);
        let mut ok = |text: String| {
            if worked[i].is_none() {
                worked[i] = Some(text);
            }
        };
        match stage {
            "walk" if me.doing == Doing::Walking && moved > 0.0 => ok(format!("the body walked east ({:.1} px a tick)", moved)),
            "run" if me.doing == Doing::Running && moved > 0.0 => ok(format!("the body ran east ({:.1} px a tick)", moved)),
            "jump" if me.doing == Doing::Airborne && me.z > 0.0 => ok("the body left the ground".into()),
            "light strike" if swing.is_some_and(|s| !s.heavy) => ok("a light swing went out".into()),
            "heavy strike" if swing.is_some_and(|s| s.heavy) => ok("a heavy swing went out".into()),
            "guard" if me.doing == Doing::Guarding => ok("the guard went up".into()),
            "tab" => {
                let ring = sim.snapshot().hud.target;
                if let (Some(a), Some(b)) = (ring_before, ring) {
                    if a != b {
                        ok(format!("the ring moved from {} to {}", name(&sim, a), name(&sim, b)));
                    }
                }
            }
            _ => {}
        }
        for e in sim.last_events() {
            match &e.kind {
                EventKind::Bought { by, kind, paid, .. } if *by == PLAYER && stage == "buy" => ok(format!("ledger: Bought {kind:?} for {paid}")),
                EventKind::Dropped { by, kind, .. } if *by == PLAYER && stage == "drop" => ok(format!("ledger: Dropped {kind:?}")),
                EventKind::Picked { by, kind, .. } if *by == PLAYER && stage == "pick up" => ok(format!("ledger: Picked {kind:?}")),
                EventKind::Consumed { by, kind, .. } if *by == PLAYER && stage == "eat" => ok(format!("ledger: Consumed {kind:?}")),
                EventKind::Gave { by, to, kind: ItemKind::Cash, cash, .. } if *by == PLAYER && stage == "give coin" => {
                    ok(format!("ledger: Gave {cash} coin to {}", name(&sim, *to)))
                }
                EventKind::Said { by, speech, .. } if *by == PLAYER => {
                    let kind = speech.act.kind();
                    let answer = matches!(kind, SpeechKind::Accept | SpeechKind::Refuse);
                    if (stage == "say" && !answer) || (stage == "answer" && answer) {
                        ok(format!("ledger: Said {kind:?}{}", speech.to.map(|t| format!(" to {}", name(&sim, t))).unwrap_or_default()));
                    }
                }
                EventKind::Said { speech, .. } if speech.to == Some(PLAYER) && matches!(speech.act.kind(), SpeechKind::Demand | SpeechKind::Offer | SpeechKind::Ask) => asked += 1,
                EventKind::Hit { on, blocked: b, .. } if *on == PLAYER => {
                    blows += 1;
                    blocked += u32::from(*b);
                }
                EventKind::Refused { by, verb, why } if *by == PLAYER => refused[i] = Some(format!("the world refused {verb:?}: {why:?}")),
                _ => {}
            }
        }
    }

    println!("== controls: seed {seed}, warm-up {warmup} d, tour of {} ticks ==", sim.tick() - start);
    let mut failed = 0;
    for (i, (key, label)) in CONTROLS.iter().enumerate() {
        match (&worked[i], tried[i]) {
            (Some(how), _) => println!("{label}: worked - {how}"),
            (None, 0) => {
                failed += 1;
                println!("{label}: did not - the tour never got to it ({})", sim.game_over().map_or("ran out of time".to_string(), |g| format!("the run ended: {g:?}")));
            }
            (None, n) => {
                failed += 1;
                let why = match (*key, &refused[i]) {
                    ("answer", _) if asked == 0 => format!("nobody put a demand, an offer or a request to the player in {n} ticks of standing among people"),
                    (_, Some(r)) => r.clone(),
                    _ => format!("nothing in the ledger or on the body showed it in {n} ticks"),
                };
                println!("{label}: did not - {why}");
            }
        }
    }
    match (blows, blocked) {
        (0, _) => println!("guard a blow: not tried - no blow landed on the player during the tour"),
        (n, 0) => {
            failed += 1;
            println!("guard a blow: did not - {n} blow(s) landed on the player and none was blocked");
        }
        (n, b) => println!("guard a blow: worked - {b} of {n} blow(s) on the player were blocked"),
    }
    println!("{} of {} controls worked", CONTROLS.len() - failed.min(CONTROLS.len()), CONTROLS.len());
    if failed > 0 {
        std::process::exit(1);
    }
}
