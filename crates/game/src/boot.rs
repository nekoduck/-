//! Command line, and the one place that decides which street runs behind the frontend.
//!
//! The frontend starts a street in two steps: `begin` returns something that is advanced a slice at a
//! time while the loading screen shows its fraction, and that then hands over the street.
//! Without `--fake` that street is the simulation; with it, the scripted stand-in.

use crate::fake::FakeStage;
use contract::{Lang, Tick};
use sim::{BotKind, Sim, Telemetry, Warmup, SOURCES};
use truth::{PlayerInput, SimConfig, Snapshot, Stage};

/// Everything the command line can ask for. The integrator passes this on to the simulation.
#[derive(Clone, Debug)]
pub struct Args {
    /// Never touch the network.
    pub offline: bool,
    pub seed: u64,
    /// Ignore any saved street.
    pub fresh: bool,
    pub lang: Lang,
    /// Force the scripted stand-in stage.
    pub fake: bool,
    /// Name of a scripted player. While set, the keyboard does not move the body.
    pub autoplay: Option<String>,
    /// Exit after this many stepped frames (one tick per frame, so runs repeat exactly).
    pub frames: Option<u32>,
    /// Directory for screenshots.
    pub shots: Option<String>,
    /// A screenshot every this many frames.
    pub shot_every: u32,
    /// Overlays switched on from the start, for unattended screenshots.
    pub layers: Layers,
}

/// The overlays a key would toggle, as asked for by `--layers`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layers {
    pub beliefs: bool,
    pub ties: bool,
    pub sources: bool,
    pub say: bool,
    pub help: bool,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            offline: false,
            seed: 1,
            fresh: false,
            lang: Lang::Zh,
            fake: false,
            autoplay: None,
            frames: None,
            shots: None,
            shot_every: 60,
            layers: Layers::default(),
        }
    }
}

pub const USAGE: &str = "usage: game [--offline] [--seed N] [--fresh] [--lang zh|en] [--fake]
            [--autoplay <bot>] [--frames N] [--shots <dir>] [--shot-every N]
            [--layers beliefs,ties,sources,say,help]

  --offline        never touch the network
  --seed N         which street
  --fresh          drop the kept street and start a new one
  --lang zh|en     language on screen (default zh)
  --fake           scripted demo stage instead of the simulation
  --autoplay BOT   a scripted player holds the controls: tour, shopper, rusher or watcher
  --frames N       run N frames (one tick each) and exit
  --shots DIR      write screenshots there
  --shot-every N   one screenshot every N frames (default 60)
  --layers LIST    start with these overlays on (F1 beliefs, F2 ties, F3 sources, C say, H help)

The street is kept in save/street.json between runs of your own play. Runs with --fake, --autoplay
or --frames neither read nor write it.";

fn parse_layers(list: &str) -> Result<Layers, String> {
    let mut l = Layers::default();
    for name in list.split(',').filter(|s| !s.is_empty()) {
        match name {
            "beliefs" => l.beliefs = true,
            "ties" => l.ties = true,
            "sources" => l.sources = true,
            "say" => l.say = true,
            "help" => l.help = true,
            other => return Err(format!("--layers does not know {other}")),
        }
    }
    Ok(l)
}

/// Parse the arguments after the program name.
pub fn parse_args<I: Iterator<Item = String>>(mut it: I) -> Result<Args, String> {
    let mut a = Args::default();
    while let Some(flag) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match flag.as_str() {
            "--offline" => a.offline = true,
            "--fresh" => a.fresh = true,
            "--fake" => a.fake = true,
            "--seed" => a.seed = value("--seed")?.parse().map_err(|_| "--seed needs a number".to_string())?,
            "--lang" => {
                a.lang = match value("--lang")?.as_str() {
                    "zh" => Lang::Zh,
                    "en" => Lang::En,
                    other => return Err(format!("--lang must be zh or en, not {other}")),
                }
            }
            "--autoplay" => a.autoplay = Some(value("--autoplay")?),
            "--frames" => a.frames = Some(value("--frames")?.parse().map_err(|_| "--frames needs a number".to_string())?),
            "--shots" => a.shots = Some(value("--shots")?),
            "--shot-every" => {
                a.shot_every = value("--shot-every")?.parse::<u32>().map_err(|_| "--shot-every needs a number".to_string())?.max(1)
            }
            "--layers" => a.layers = parse_layers(&value("--layers")?)?,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if let (false, Some(name)) = (a.fake, &a.autoplay) {
        name.parse::<BotKind>().map_err(|e| format!("--autoplay: {e}"))?;
    }
    Ok(a)
}

/// A street the frontend steps and draws, and puts down when the run ends.
pub trait Show: Stage {
    /// Where the verdicts and the slow answers have come from since the player walked in, as
    /// (what is counted, the counts by source). Empty when nothing keeps count.
    fn tally(&self) -> Vec<(String, String)>;
    /// Keep the street for next time (if this run keeps one) and tell, in a few lines, how the run went.
    fn close(&mut self) -> Vec<String>;
}

/// A street that is still being made ready.
pub trait Warming {
    /// Do one slice of work, short enough that the loading screen keeps moving (a few tens of milliseconds).
    /// Returns how much is done, 0..=1; at 1 the street is ready.
    fn advance(&mut self) -> f32;
    /// This is a kept street living through the days since the player last left it, not a new one.
    fn returning(&self) -> bool;
    /// Hand over the finished street.
    fn finish(self: Box<Self>) -> Box<dyn Show>;
}

/// Whether this run shows the scripted stand-in instead of the living street.
pub fn is_scripted(args: &Args) -> bool {
    args.fake
}

/// Whether this run reads the kept street and writes it back. Only a person's own play does: a scripted
/// player or a counted run of frames is a check, and must not leave its mark on the street the person keeps.
pub fn keeps_street(args: &Args) -> bool {
    !args.fake && args.autoplay.is_none() && args.frames.is_none()
}

/// Ticks the puppets play before the curtain goes up, so that the talk panel is not empty on the first frame.
const REHEARSAL_TICKS: u32 = 150;
const REHEARSAL_SLICE: u32 = 6;

/// The scripted stage's stand-in for a warm-up.
struct Rehearsal {
    stage: FakeStage,
    played: u32,
}

impl Warming for Rehearsal {
    fn advance(&mut self) -> f32 {
        for _ in 0..REHEARSAL_SLICE.min(REHEARSAL_TICKS - self.played) {
            self.stage.step(&PlayerInput::default());
            self.played += 1;
        }
        self.played as f32 / REHEARSAL_TICKS as f32
    }

    fn returning(&self) -> bool {
        false
    }

    fn finish(self: Box<Self>) -> Box<dyn Show> {
        Box::new(self.stage)
    }
}

impl Show for FakeStage {
    fn tally(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn close(&mut self) -> Vec<String> {
        vec![format!("scripted demo stage: {} ticks, no simulation ran", self.tick())]
    }
}

/// Street ticks lived per loading-screen frame (about 20 ms of work).
const WARM_SLICE: u32 = 600;

/// The living street before the player walks in.
struct StreetWarmup {
    warm: Warmup,
    bot: Option<BotKind>,
    keeps: bool,
}

impl Warming for StreetWarmup {
    fn advance(&mut self) -> f32 {
        self.warm.advance(WARM_SLICE)
    }

    fn returning(&self) -> bool {
        self.warm.resumed()
    }

    fn finish(self: Box<Self>) -> Box<dyn Show> {
        let before = self.warm.telemetry().clone();
        let mut sim = self.warm.finish();
        sim.set_bot(self.bot);
        Box::new(StreetRun { arrived: sim.tick(), sim, before, keeps: self.keeps })
    }
}

/// The living street with the player on it.
struct StreetRun {
    sim: Sim,
    /// The counters as they stood when the player walked in, so the summary can tell play from the days before.
    before: Telemetry,
    arrived: Tick,
    keeps: bool,
}

impl Stage for StreetRun {
    fn step(&mut self, input: &PlayerInput) {
        self.sim.step(input)
    }
    fn snapshot(&self) -> Snapshot {
        self.sim.snapshot()
    }
    fn tick(&self) -> Tick {
        self.sim.tick()
    }
}

impl Show for StreetRun {
    fn tally(&self) -> Vec<(String, String)> {
        let t = self.sim.telemetry();
        vec![
            ("decisions by source".to_string(), by_source(&t.by_source, &self.before.by_source)),
            ("deliberations by source".to_string(), by_source(&t.deliberations, &self.before.deliberations)),
            ("fast answers".to_string(), by_fate(&t.answers, &self.before.answers)),
        ]
    }
    fn close(&mut self) -> Vec<String> {
        let mut lines = self.summary();
        if self.keeps {
            match self.sim.save() {
                Ok(()) => lines.push(format!("street kept in {SAVE_PATH}")),
                Err(e) => lines.push(format!("could not keep the street in {SAVE_PATH}: {e}")),
            }
        } else {
            lines.push("street not kept (scripted or counted run)".to_string());
        }
        lines
    }
}

impl StreetRun {
    /// Ticks played, where the verdicts and the slow answers came from, and how the two sources fared.
    fn summary(&self) -> Vec<String> {
        let hud = self.sim.snapshot().hud;
        let status = |name: &str, s: &contract::SourceStatus| {
            format!(
                "{name}: {}, calls {}, cache hits {}, errors {}, avg latency {} ms",
                if s.live { "live" } else { "offline stand-in" },
                s.calls,
                s.cache_hits,
                s.errors,
                s.avg_latency_ms
            )
        };
        let mut lines = vec![format!("ticks played: {} (the street lived {} before you came)", self.sim.tick() - self.arrived, self.arrived)];
        lines.extend(self.tally().into_iter().map(|(what, counts)| format!("{what}: {counts}")));
        lines.push(status("Jev", &hud.jev));
        lines.push(status("Claude", &hud.claude));
        lines
    }
}

/// Counts per source since `then`, in the order the sources are listed.
fn by_source(now: &[u64; 5], then: &[u64; 5]) -> String {
    SOURCES.iter().enumerate().map(|(i, s)| format!("{s:?} {}", now[i] - then[i])).collect::<Vec<_>>().join("  ")
}

/// What became of the fast source's answers since `then`.
fn by_fate(now: &[u64; 3], then: &[u64; 3]) -> String {
    contract::AnswerFate::ALL.iter().enumerate().map(|(i, f)| format!("{f:?} {}", now[i] - then[i])).collect::<Vec<_>>().join("  ")
}

const SAVE_PATH: &str = "save/street.json";

/// Start making the street the frontend will draw and step.
pub fn begin(args: &Args) -> Result<Box<dyn Warming>, String> {
    if args.fake {
        return Ok(Box::new(Rehearsal { stage: FakeStage::new(args.seed, args.lang, args.autoplay.is_some()), played: 0 }));
    }
    let bot = args.autoplay.as_deref().map(str::parse::<BotKind>).transpose()?;
    let keeps = keeps_street(args);
    if keeps && args.fresh {
        // The old street is gone for good: this run's street is written over it at the end.
        match std::fs::remove_file(SAVE_PATH) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot remove {SAVE_PATH}: {e}")),
        }
    }
    let cfg = SimConfig {
        seed: args.seed,
        offline: args.offline,
        lang: args.lang,
        save_path: keeps.then(|| SAVE_PATH.to_string()),
        ..SimConfig::default()
    };
    Ok(Box::new(StreetWarmup { warm: Sim::begin(cfg), bot, keeps }))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Does every documented flag land in the right field, and is a bad one refused?
    #[test]
    fn flags_parse() {
        let v = "--offline --seed 7 --fresh --lang en --fake --autoplay none --frames 240 --shots /tmp/x --shot-every 30 --layers ties,help";
        let a = parse_args(v.split(' ').map(String::from)).unwrap();
        assert!(a.offline && a.fresh && a.fake);
        assert_eq!((a.seed, a.lang, a.frames, a.shot_every), (7, Lang::En, Some(240), 30));
        assert_eq!((a.autoplay.as_deref(), a.shots.as_deref()), (Some("none"), Some("/tmp/x")));
        assert_eq!(a.layers, Layers { ties: true, help: true, ..Layers::default() });
        assert!(parse_args(["--bogus".to_string()].into_iter()).is_err());
        assert!(parse_args(["--seed".to_string()].into_iter()).is_err());
        assert!(parse_args(["--layers".to_string(), "nope".to_string()].into_iter()).is_err());
    }
}
