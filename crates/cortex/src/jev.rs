//! System One: Jev. It is asked, one concern at a time, which option would serve that concern best and
//! which would hurt it most, plus two coarse feelings and a few yes/no beliefs. It is never asked to
//! weigh one concern against another: that is settled inside the mind.
//!
//! Requests run on worker threads; `submit` and `poll` never wait for the network.

use crate::canon::{canon, contract_token, Answer, Canon, Tally, NONE_LABEL};
use contract::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const ENDPOINT: &str = "https://api.typesafe.ai/v1/systemone";
const DEFAULT_MODEL: &str = "jev-1.14.0";
/// An answer older than this many ticks when it is collected is thrown away.
const STALE_TICKS: Tick = 30;
/// Requests per second, shared by everyone, and how many may go out at once after a lull.
const RATE: f64 = 10.0;
const BURST: f64 = 10.0;
const WORKERS: usize = 4;
const TRIES: u32 = 3;
const FEAR_LEVELS: [&str; 4] = ["calm, not afraid at all", "uneasy", "afraid", "terrified"];
const ANGER_LEVELS: [&str; 4] = ["not angry at all", "irritated", "angry", "furious"];
const MAX_CACHED: usize = 20_000;

pub(crate) fn model() -> String {
    std::env::var("STREET_JEV_MODEL").ok().filter(|m| !m.trim().is_empty()).unwrap_or_else(|| DEFAULT_MODEL.to_string())
}

// ---------------------------------------------------------------------------------------------
// Wire format
// ---------------------------------------------------------------------------------------------

/// The order options are shown in, and its mirror image. The model leans toward whatever comes
/// first, so each brief is asked both ways round and the two answers averaged. Index `n` is "none".
pub(crate) fn orders(c: &Canon) -> (Vec<usize>, Vec<usize>) {
    let mut fwd: Vec<usize> = (0..=c.options.len()).collect();
    Rng::new(c.seed).shuffle(&mut fwd);
    let rev = fwd.iter().rev().copied().collect();
    (fwd, rev)
}

fn choice(instructions: String, c: &Canon, order: &[usize], none_means: &str) -> Json {
    // An order-preserving map: the order of these keys is the order the model reads them in.
    let mut criteria = Map::new();
    for i in order {
        match c.options.get(*i) {
            Some((label, desc)) => criteria.insert(label.clone(), json!(desc)),
            None => criteria.insert(NONE_LABEL.to_string(), json!(none_means)),
        };
    }
    json!({ "type": "choice", "instructions": instructions, "criteria": criteria })
}

pub(crate) fn request_body(model: &str, c: &Canon, order: &[usize]) -> Json {
    let mut questions = Map::new();
    if !c.options.is_empty() {
        for (value, text) in &c.concerns {
            let v = contract_token(*value);
            questions.insert(
                format!("help_{v}"),
                choice(
                    format!(
                        "Think about one thing only: {text}. Leave every other concern of the person in `state` out of it. \
                         Which one of these actions, done by that person right now, would be best for that one thing? \
                         Choose \"{NONE_LABEL}\" if none of them would do it any good."
                    ),
                    c,
                    order,
                    "No listed action would do this one thing any good.",
                ),
            );
            questions.insert(
                format!("harm_{v}"),
                choice(
                    format!(
                        "Think about one thing only: {text}. Leave every other concern of the person in `state` out of it. \
                         Which one of these actions, done by that person right now, would be worst for that one thing? \
                         Choose \"{NONE_LABEL}\" if none of them would do it any harm."
                    ),
                    c,
                    order,
                    "No listed action would do this one thing any harm.",
                ),
            );
        }
    }
    questions.insert(
        "fear".into(),
        json!({ "type": "score", "instructions": "How afraid is the person in `state` right now, given everything in it?", "criteria": FEAR_LEVELS }),
    );
    questions.insert(
        "anger".into(),
        json!({ "type": "score", "instructions": "How angry is the person in `state` right now, given everything in it?", "criteria": ANGER_LEVELS }),
    );
    for (i, statement) in c.queries.iter().enumerate() {
        questions.insert(
            format!("q{i}"),
            json!({
                "type": "noul",
                "instructions": format!("Going only by what the person in `state` knows and believes, is this statement of theirs true? \"{statement}\""),
            }),
        );
    }
    let mut body = Map::new();
    body.insert("model".into(), json!(model));
    body.insert("state".into(), c.state.clone());
    body.insert("questions".into(), Json::Object(questions));
    Json::Object(body)
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum AnswerWire {
    Noul { noul: f32 },
    Choice { probabilities: BTreeMap<String, f32> },
    Score { score: f32 },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct ResponseWire {
    answers: BTreeMap<String, AnswerWire>,
}

/// One response body, by question name.
#[derive(Default, Debug)]
pub(crate) struct Parsed {
    choices: BTreeMap<String, BTreeMap<String, f32>>,
    scores: BTreeMap<String, f32>,
    nouls: BTreeMap<String, f32>,
}

pub(crate) fn parse(text: &str) -> Result<Parsed, String> {
    let wire: ResponseWire = serde_json::from_str(text).map_err(|e| format!("unreadable answer: {e}"))?;
    let mut p = Parsed::default();
    for (name, a) in wire.answers {
        match a {
            AnswerWire::Noul { noul } => {
                p.nouls.insert(name, noul);
            }
            AnswerWire::Choice { probabilities } => {
                p.choices.insert(name, probabilities);
            }
            AnswerWire::Score { score } => {
                p.scores.insert(name, score);
            }
            AnswerWire::Other => {}
        }
    }
    Ok(p)
}

fn unit(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Average the two mirrored askings into one answer about labels.
pub(crate) fn combine(c: &Canon, a: &Parsed, b: &Parsed) -> Result<Answer, String> {
    let tally = |prefix: &str, value: Value| -> Result<Tally, String> {
        let name = format!("{prefix}_{}", contract_token(value));
        let (pa, pb) = (a.choices.get(&name).ok_or_else(|| format!("no answer to {name}"))?, b.choices.get(&name).ok_or_else(|| format!("no answer to {name}"))?);
        let mean = |label: &str| unit((pa.get(label).copied().unwrap_or(0.0) + pb.get(label).copied().unwrap_or(0.0)) / 2.0);
        Ok(Tally { value, by_label: c.options.iter().map(|(label, _)| (label.clone(), mean(label))).collect(), none: mean(NONE_LABEL) })
    };
    let (mut helps, mut harms) = (Vec::new(), Vec::new());
    if !c.options.is_empty() {
        for (value, _) in &c.concerns {
            helps.push(tally("help", *value)?);
            harms.push(tally("harm", *value)?);
        }
    }
    // A score is the expected rubric level, 0 ..= n-1.
    let score = |name: &str, levels: usize| match (a.scores.get(name), b.scores.get(name)) {
        (Some(x), Some(y)) => Some(unit((x + y) / 2.0 / (levels - 1) as f32)),
        _ => None,
    };
    let nouls = c
        .queries
        .iter()
        .enumerate()
        .filter_map(|(i, statement)| {
            let name = format!("q{i}");
            Some((statement.clone(), unit((a.nouls.get(&name)? + b.nouls.get(&name)?) / 2.0)))
        })
        .collect();
    Ok(Answer { helps, harms, fear: score("fear", FEAR_LEVELS.len()), anger: score("anger", ANGER_LEVELS.len()), nouls })
}

// ---------------------------------------------------------------------------------------------
// Cache
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    /// Insertion order, for dropping the oldest when the cache is full.
    seq: u64,
    answer: Answer,
}

#[derive(Default, Serialize, Deserialize)]
struct CacheFile {
    entries: BTreeMap<String, Entry>,
}

/// Answers by canonical brief. Lives in memory and, if a path is given, on disk between runs.
pub(crate) struct Cache {
    path: Option<PathBuf>,
    entries: BTreeMap<String, Entry>,
    seq: u64,
    dirty: bool,
    saved: Instant,
}

impl Cache {
    pub(crate) fn open(path: Option<PathBuf>) -> Cache {
        let file: CacheFile = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let seq = file.entries.values().map(|e| e.seq).max().unwrap_or(0);
        Cache { path, entries: file.entries, seq, dirty: false, saved: Instant::now() }
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Answer> {
        self.entries.get(key).map(|e| &e.answer)
    }

    pub(crate) fn put(&mut self, key: String, answer: Answer) {
        self.seq += 1;
        self.entries.insert(key, Entry { seq: self.seq, answer });
        if self.entries.len() > MAX_CACHED {
            let cut = self.seq.saturating_sub(MAX_CACHED as u64 / 2);
            self.entries.retain(|_, e| e.seq > cut);
        }
        self.dirty = true;
    }

    /// The file contents to write, if there is something new and the last write was long enough ago.
    fn due_save(&mut self, force: bool) -> Option<(PathBuf, String)> {
        let path = self.path.clone()?;
        if !self.dirty || (!force && self.saved.elapsed() < Duration::from_secs(5)) {
            return None;
        }
        let text = serde_json::to_string(&CacheFile { entries: self.entries.clone() }).ok()?;
        self.dirty = false;
        self.saved = Instant::now();
        Some((path, text))
    }
}

/// Write beside the target and rename over it, so a crash never leaves half a file.
fn write_whole(path: &Path, text: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

// ---------------------------------------------------------------------------------------------
// Live client
// ---------------------------------------------------------------------------------------------

struct Waiting {
    req: IntuitionRequest,
    canon: Canon,
}

struct Queue {
    /// At most one request per agent waits; a newer one replaces it.
    waiting: BTreeMap<AgentId, Waiting>,
    /// Agents with a request on the wire.
    flying: BTreeSet<AgentId>,
    tokens: f64,
    refilled: Instant,
    /// Set by a 429 or 529: nothing goes out before this.
    pause_until: Option<Instant>,
    throttled: u32,
    shutdown: bool,
}

impl Queue {
    /// How long until `n` requests may go out (zero if now).
    fn delay_for(&mut self, n: f64) -> Duration {
        let now = Instant::now();
        self.tokens = (self.tokens + now.duration_since(self.refilled).as_secs_f64() * RATE).min(BURST);
        self.refilled = now;
        if let Some(until) = self.pause_until {
            if until > now {
                return until - now;
            }
            self.pause_until = None;
        }
        if self.tokens >= n {
            Duration::ZERO
        } else {
            Duration::from_secs_f64((n - self.tokens) / RATE)
        }
    }
}

struct Shared {
    key: String,
    model: String,
    http: reqwest::blocking::Client,
    record: Option<PathBuf>,
    q: Mutex<Queue>,
    wake: Condvar,
    cache: Mutex<Cache>,
    /// The latest tick the caller has told us about.
    now: AtomicU64,
    calls: AtomicU64,
    errors: AtomicU64,
    latency_sum: AtomicU64,
    answered: AtomicU64,
    /// The key was refused: stop asking.
    dead: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    fn stale(&self, asked: Tick) -> bool {
        self.now.load(Relaxed).saturating_sub(asked) > STALE_TICKS
    }

    /// Block this worker until the most urgent waiting request may go out, and take it.
    fn next(&self) -> Option<Waiting> {
        let mut q = lock(&self.q);
        loop {
            if q.shutdown {
                return None;
            }
            q.waiting.retain(|_, w| !self.stale(w.req.tick));
            let pick = q
                .waiting
                .iter()
                .filter(|(agent, _)| !q.flying.contains(agent))
                .max_by(|x, y| x.1.req.salience.total_cmp(&y.1.req.salience).then(y.0.cmp(x.0)))
                .map(|(agent, _)| *agent);
            let wait = match pick {
                None => Duration::from_millis(250),
                Some(agent) => {
                    // Each brief costs two requests: one order and its mirror.
                    let wait = q.delay_for(2.0);
                    if wait.is_zero() {
                        q.tokens -= 2.0;
                        q.flying.insert(agent);
                        return q.waiting.remove(&agent);
                    }
                    wait
                }
            };
            q = self.wake.wait_timeout(q, wait).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Wait for leave to send one more request (a retry). False if shutting down.
    fn leave_to_retry(&self) -> bool {
        loop {
            let wait = {
                let mut q = lock(&self.q);
                if q.shutdown {
                    return false;
                }
                let wait = q.delay_for(1.0);
                if wait.is_zero() {
                    q.tokens -= 1.0;
                    return true;
                }
                wait
            };
            std::thread::sleep(wait.min(Duration::from_millis(250)));
        }
    }

    /// The service said to slow down: everyone backs off, longer each time in a row.
    fn throttle(&self, retry_after: Option<f64>) {
        let mut q = lock(&self.q);
        q.throttled += 1;
        let backoff = (0.5 * 2f64.powi(q.throttled.min(6) as i32 - 1)).max(retry_after.unwrap_or(0.0)).min(30.0);
        let until = Instant::now() + Duration::from_secs_f64(backoff);
        q.pause_until = Some(q.pause_until.map_or(until, |p| p.max(until)));
    }

    /// One request, retried while the service says to slow down and the answer would still be wanted.
    fn call(&self, body: &str, asked: Tick, tag: &str) -> Result<Parsed, String> {
        for attempt in 0..TRIES {
            if attempt > 0 && (!self.leave_to_retry() || self.stale(asked)) {
                return Err("gave up waiting".into());
            }
            self.calls.fetch_add(1, Relaxed);
            let sent = self.http.post(ENDPOINT).bearer_auth(&self.key).header("content-type", "application/json").body(body.to_string()).send();
            let resp = sent.map_err(|e| format!("no connection: {}", e.without_url()))?;
            let status = resp.status().as_u16();
            let retry_after = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<f64>().ok());
            let text = resp.text().unwrap_or_default();
            if let Some(dir) = &self.record {
                let name = if status == 200 { format!("jev_{tag}.json") } else { format!("jev_error_{status}.json") };
                write_whole(&dir.join(name), &text);
            }
            match status {
                200 => {
                    lock(&self.q).throttled = 0;
                    return parse(&text);
                }
                429 | 529 => self.throttle(retry_after),
                401 | 403 => {
                    self.dead.store(true, Relaxed);
                    return Err(format!("key refused ({status})"));
                }
                _ => return Err(format!("http {status}")),
            }
        }
        Err("still throttled".into())
    }

    fn answer(&self, w: &Waiting) -> Result<(Answer, u32), String> {
        let (fwd, rev) = orders(&w.canon);
        let a = request_body(&self.model, &w.canon, &fwd).to_string();
        let b = request_body(&self.model, &w.canon, &rev).to_string();
        let started = Instant::now();
        let (ra, rb) = std::thread::scope(|s| {
            let mirror = s.spawn(|| self.call(&b, w.req.tick, "mirror"));
            let ra = self.call(&a, w.req.tick, "forward");
            (ra, mirror.join().unwrap_or_else(|_| Err("worker panicked".into())))
        });
        let answer = combine(&w.canon, &ra?, &rb?)?;
        Ok((answer, started.elapsed().as_millis() as u32))
    }

    fn work(&self, out: Sender<IntuitionResponse>) {
        while let Some(w) = self.next() {
            match self.answer(&w) {
                Ok((answer, ms)) => {
                    self.latency_sum.fetch_add(ms as u64, Relaxed);
                    self.answered.fetch_add(1, Relaxed);
                    let _ = out.send(w.canon.respond(&w.req, &answer, MindSource::JevLive, ms));
                    let save = {
                        let mut cache = lock(&self.cache);
                        cache.put(w.canon.key.clone(), answer);
                        cache.due_save(false)
                    };
                    if let Some((path, text)) = save {
                        write_whole(&path, &text);
                    }
                }
                Err(_) => {
                    self.errors.fetch_add(1, Relaxed);
                }
            }
            lock(&self.q).flying.remove(&w.req.agent);
            self.wake.notify_all();
        }
    }
}

pub(crate) struct JevIntuition {
    shared: Arc<Shared>,
    inbox: Receiver<IntuitionResponse>,
    /// Cache hits, handed over at the next poll.
    ready: Vec<IntuitionResponse>,
    cache_hits: u64,
}

impl JevIntuition {
    /// `None` if no HTTP client can be built on this machine.
    pub(crate) fn start(key: String, cache_path: Option<PathBuf>, record: Option<PathBuf>) -> Option<JevIntuition> {
        let http = reqwest::blocking::Client::builder().timeout(Duration::from_secs(6)).user_agent("cortex/0.1").build().ok()?;
        let shared = Arc::new(Shared {
            key,
            model: model(),
            http,
            record,
            q: Mutex::new(Queue { waiting: BTreeMap::new(), flying: BTreeSet::new(), tokens: BURST, refilled: Instant::now(), pause_until: None, throttled: 0, shutdown: false }),
            wake: Condvar::new(),
            cache: Mutex::new(Cache::open(cache_path)),
            now: AtomicU64::new(0),
            calls: AtomicU64::new(0),
            errors: AtomicU64::new(0),
            latency_sum: AtomicU64::new(0),
            answered: AtomicU64::new(0),
            dead: AtomicBool::new(false),
        });
        let (tx, inbox) = channel();
        for i in 0..WORKERS {
            let (shared, tx) = (shared.clone(), tx.clone());
            std::thread::Builder::new().name(format!("jev-{i}")).spawn(move || shared.work(tx)).ok()?;
        }
        Some(JevIntuition { shared, inbox, ready: Vec::new(), cache_hits: 0 })
    }
}

impl Intuition for JevIntuition {
    fn submit(&mut self, req: IntuitionRequest) {
        if self.shared.dead.load(Relaxed) {
            return;
        }
        self.shared.now.store(req.tick, Relaxed);
        let canon = canon(&req.brief, &self.shared.model);
        let hit = lock(&self.shared.cache).get(&canon.key).cloned();
        let mut q = lock(&self.shared.q);
        match hit {
            Some(answer) => {
                q.waiting.remove(&req.agent);
                self.cache_hits += 1;
                self.ready.push(canon.respond(&req, &answer, MindSource::JevCache, 0));
            }
            None => {
                q.waiting.insert(req.agent, Waiting { req, canon });
                self.shared.wake.notify_one();
            }
        }
    }

    fn poll(&mut self, now: Tick) -> Vec<IntuitionResponse> {
        self.shared.now.store(now, Relaxed);
        let mut out = std::mem::take(&mut self.ready);
        out.extend(self.inbox.try_iter());
        out.retain(|r| now.saturating_sub(r.asked_tick) <= STALE_TICKS);
        out.sort_by_key(|r| (r.agent, r.req_id));
        out
    }

    fn live(&self) -> bool {
        !self.shared.dead.load(Relaxed)
    }

    fn status(&self) -> SourceStatus {
        let answered = self.shared.answered.load(Relaxed);
        SourceStatus {
            live: self.live(),
            calls: self.shared.calls.load(Relaxed),
            cache_hits: self.cache_hits,
            errors: self.shared.errors.load(Relaxed),
            avg_latency_ms: (self.shared.latency_sum.load(Relaxed) / answered.max(1)) as u32,
        }
    }
}

impl Drop for JevIntuition {
    fn drop(&mut self) {
        lock(&self.shared.q).shutdown = true;
        self.shared.wake.notify_all();
        let save = lock(&self.shared.cache).due_save(true);
        if let Some((path, text)) = save {
            write_whole(&path, &text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::brief as sample_brief;

    /// Where each of `needles` first appears in `hay`, which must be in the order given.
    fn appear_in_order(hay: &str, needles: &[String]) -> bool {
        let at: Vec<Option<usize>> = needles.iter().map(|n| hay.find(&format!("\"{n}\":"))).collect();
        at.iter().all(|x| x.is_some()) && at.windows(2).all(|w| w[0] < w[1])
    }

    #[test]
    fn options_are_sent_in_the_order_asked_and_then_mirrored() {
        let c = canon(&sample_brief(), "jev-test");
        let (fwd, rev) = orders(&c);
        assert_eq!(fwd.len(), 5);
        assert_eq!(rev, fwd.iter().rev().copied().collect::<Vec<_>>());
        let label = |i: &usize| c.options.get(*i).map(|o| o.0.clone()).unwrap_or_else(|| NONE_LABEL.to_string());
        for order in [&fwd, &rev, &vec![4, 0, 3, 1, 2]] {
            let body = request_body("jev-test", &c, order);
            let want: Vec<String> = order.iter().map(label).collect();
            // Both in the parsed map and in the bytes that go on the wire.
            let sent: Vec<String> = body["questions"]["help_face"]["criteria"].as_object().unwrap().keys().cloned().collect();
            assert_eq!(sent, want);
            let text = body.to_string();
            let harm = &text[text.find("\"harm_survive\"").unwrap()..];
            assert!(appear_in_order(harm, &want), "{harm}");
        }
        let body = request_body("jev-test", &c, &fwd);
        let names: Vec<&String> = body["questions"].as_object().unwrap().keys().collect();
        assert_eq!(names, ["help_survive", "harm_survive", "help_face", "harm_face", "fear", "anger", "q0"]);
        // Nothing that identifies anyone goes out.
        let text = body.to_string();
        assert!(!text.contains("attack:a7") && !text.contains("a7"), "{text}");
    }

    #[test]
    fn a_recorded_answer_parses_and_maps_back() {
        let brief = sample_brief();
        let c = canon(&brief, DEFAULT_MODEL);
        let a = parse(include_str!("../tests/data/jev_forward.json")).unwrap();
        let b = parse(include_str!("../tests/data/jev_mirror.json")).unwrap();
        let answer = combine(&c, &a, &b).unwrap();
        assert_eq!(answer.helps.len(), brief.concerns.len());
        for t in answer.helps.iter().chain(answer.harms.iter()) {
            let total: f32 = t.by_label.iter().map(|x| x.1).sum::<f32>() + t.none;
            assert!((total - 1.0).abs() < 0.05, "{:?} sums to {total}", t.value);
        }
        assert!(answer.fear.is_some_and(|f| (0.0..=1.0).contains(&f)));
        assert!(answer.anger.is_some_and(|f| (0.0..=1.0).contains(&f)));
        assert_eq!(answer.nouls.len(), brief.queries.len());
        let req = IntuitionRequest { req_id: 1, agent: AgentId(4), tick: 10, salience: 1.0, brief };
        let r = c.respond(&req, &answer, MindSource::JevLive, 300);
        assert_eq!(r.helps[0].votes.len(), req.brief.options.len());
        assert_eq!(r.helps[0].votes[0].0, req.brief.options[0].key);
        assert_eq!(r.nouls[0].0, "bait");
    }

    #[test]
    fn the_cache_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("cortex-cache-{}", std::process::id()));
        let path = dir.join("intuition_cache.json");
        let answer = Answer { helps: vec![Tally { value: Value::Eat, by_label: vec![("buy food".into(), 0.9)], none: 0.1 }], harms: vec![], fear: Some(0.25), anger: None, nouls: vec![] };
        let mut cache = Cache::open(Some(path.clone()));
        cache.put("k".into(), answer.clone());
        let (p, text) = cache.due_save(true).unwrap();
        write_whole(&p, &text);
        assert_eq!(Cache::open(Some(path)).get("k"), Some(&answer));
        let _ = std::fs::remove_dir_all(dir);
    }
}
