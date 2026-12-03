//! One real call to each live source: a built-in brief to Jev, a built-in bank of lines to Claude.
//! Prints what came back and where it says it came from. Never prints a key.
//!
//! `cargo run -p cortex --bin live_check [-- --lang zh|en] [--all]`. With `--all` the bank covers every
//! kind of moment and the other four kinds of job are asked as well. With `STREET_CORTEX_RECORD=<dir>`
//! the raw response bodies are also written to that directory.

use contract::*;
use cortex::{build, sample, CortexConfig};
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let lang = if args.windows(2).any(|w| w[0] == "--lang" && w[1] == "en") { Lang::En } else { Lang::Zh };
    let mut sources = build(&CortexConfig { offline: false, lang, seed: 1, cache_path: None });
    let mut ok = true;

    println!("== System One ==  live: {}", sources.s1.live());
    if sources.s1.live() {
        let brief = sample::brief();
        // Asked twice: the second time the same situation is answered from memory.
        for (round, expect) in [(1u64, MindSource::JevLive), (2, MindSource::JevCache)] {
            let req = IntuitionRequest { req_id: round, agent: AgentId(4), tick: 0, salience: 1.0, brief: brief.clone() };
            sources.s1.submit(req);
            let started = Instant::now();
            let mut got = Vec::new();
            while got.is_empty() && started.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(10));
                got = sources.s1.poll(0);
            }
            match got.first() {
                Some(r) => {
                    println!("round {round}: source {:?}, latency {} ms (waited {} ms)", r.source, r.latency_ms, started.elapsed().as_millis());
                    for (what, votes) in r.helps.iter().map(|v| ("helps", v)).chain(r.harms.iter().map(|v| ("harms", v))) {
                        let listed: Vec<String> = votes.votes.iter().map(|(k, p)| format!("{k} {p:.2}")).collect();
                        println!("  {what} {:?}: {}  | none {:.2}", votes.value, listed.join(", "), votes.none);
                    }
                    println!("  fear {:?}  anger {:?}  beliefs {:?}", r.fear, r.anger, r.nouls);
                    ok &= r.source == expect;
                }
                None => {
                    println!("round {round}: no answer");
                    ok = false;
                }
            }
        }
    } else {
        ok = false;
    }
    println!("status: {:?}", sources.s1.status());

    println!("== System Two ==  live: {}", sources.s2.live());
    if sources.s2.live() {
        let mut jobs = vec![sample::barks_job(lang)];
        if args.iter().any(|a| a == "--all") {
            // The whole bank at once, as a mind asks for it.
            if let DeliberationJob::Barks { tags, .. } = &mut jobs[0] {
                *tags = BarkTag::ALL.to_vec();
            }
            jobs.push(sample::plan_job(lang));
            jobs.extend(sample::other_jobs(lang));
        }
        let mut open = jobs.len();
        for job in jobs {
            sources.s2.submit(0, job);
        }
        let started = Instant::now();
        while open > 0 && started.elapsed() < Duration::from_secs(240) {
            std::thread::sleep(Duration::from_millis(50));
            for r in sources.s2.poll(0) {
                println!("job {:x}: source {:?}, provisional {}, latency {} ms (waited {} ms)", r.job_id, r.source, r.provisional, r.latency_ms, started.elapsed().as_millis());
                match &r.output {
                    DeliberationOutput::Barks { lines } => lines.iter().for_each(|(tag, line)| println!("  {tag:?}: {line}")),
                    other => println!("  {other:?}"),
                }
                if !r.provisional {
                    ok &= r.source == MindSource::ClaudeLive;
                    open -= 1;
                }
            }
        }
        ok &= open == 0;
    } else {
        ok = false;
    }
    println!("status: {:?}", sources.s2.status());
    println!("{}", if ok { "LIVE CHECK PASSED" } else { "LIVE CHECK FAILED" });
    std::process::exit(if ok { 0 } else { 1 });
}
