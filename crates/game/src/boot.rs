//! Command line, and the one place that decides which street runs behind the frontend.

use crate::fake::FakeStage;
use contract::Lang;
use truth::Stage;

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
    /// Name of a scripted player. While set, the keyboard is ignored.
    pub autoplay: Option<String>,
    /// Exit after this many rendered frames (one tick per frame, so runs repeat exactly).
    pub frames: Option<u32>,
    /// Directory for screenshots.
    pub shots: Option<String>,
    /// A screenshot every this many frames.
    pub shot_every: u32,
}

impl Default for Args {
    fn default() -> Self {
        Self { offline: false, seed: 1, fresh: false, lang: Lang::Zh, fake: false, autoplay: None, frames: None, shots: None, shot_every: 60 }
    }
}

pub const USAGE: &str = "usage: game [--offline] [--seed N] [--fresh] [--lang zh|en] [--fake] \
[--autoplay <bot>] [--frames N] [--shots <dir>] [--shot-every N]";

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
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(a)
}

/// Whether this run shows the scripted stand-in instead of a living street.
/// The `sim` crate has no street yet, so every run does, whatever `--fake` says.
pub fn is_scripted(_args: &Args) -> bool {
    true
}

/// The street the frontend draws and steps. The integrator replaces this body with the real simulation
/// (and keeps the stand-in behind `args.fake`).
pub fn make_stage(args: &Args) -> Box<dyn Stage> {
    if !args.fake {
        eprintln!("game: no simulation is linked yet; showing the scripted demo stage");
    }
    Box::new(FakeStage::new(args.seed, args.lang))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Does every documented flag land in the right field, and is a bad one refused?
    #[test]
    fn flags_parse() {
        let v = "--offline --seed 7 --fresh --lang en --fake --autoplay none --frames 240 --shots /tmp/x --shot-every 30";
        let a = parse_args(v.split(' ').map(String::from)).unwrap();
        assert!(a.offline && a.fresh && a.fake);
        assert_eq!((a.seed, a.lang, a.frames, a.shot_every), (7, Lang::En, Some(240), 30));
        assert_eq!((a.autoplay.as_deref(), a.shots.as_deref()), (Some("none"), Some("/tmp/x")));
        assert!(parse_args(["--bogus".to_string()].into_iter()).is_err());
        assert!(parse_args(["--seed".to_string()].into_iter()).is_err());
    }
}
