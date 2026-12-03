//! System Two: Claude. Plans, rumour wording, street names, banks of lines, reflection.
//!
//! Every job gets a stand-in result at once (provisional, labelled `Template`) so nobody waits to
//! speak; the model's own result follows under the same job id. What comes back is read through flat
//! wire structs and checked here: ids against the job, lines against the validators in `lines`.

use crate::lines::{self, LineRegistry, Room};
use crate::standin;
use crate::wire::{self, find, token, tokens};
use contract::*;
use serde::Deserialize;
use serde_json::{json, Map, Value as Json};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

const ENDPOINT: &str = "https://api.anthropic.com/v1/messages";
const DEFAULT_MODEL: &str = "claude-opus-5-5";
const VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
const WORKERS: usize = 3;
/// Jobs beyond this many waiting are answered by the stand-in alone.
const MAX_WAITING: usize = 48;
const THROTTLE_TRIES: u32 = 4;

pub(crate) fn model() -> String {
    std::env::var("STREET_CLAUDE_MODEL").ok().filter(|m| !m.trim().is_empty()).unwrap_or_else(|| DEFAULT_MODEL.to_string())
}

/// The same bytes on every request, so the prefix can be cached.
pub(crate) const SYSTEM: &str = r#"You give words to people who live on one closed street in a side-scrolling brawler. You are never a narrator and never an assistant. Every string you return is something one of these people would say out loud or mutter to themselves, or a small structured choice made on their behalf, in their voice and from what they believe.

THE STREET
- Four blocks in a row. A wall at the west end. At the east end a gate that lets one person through for a toll and shuts again.
- Food comes only at dawn, into vending machines that take one coin for one piece. There is never enough for everyone, and it spoils within a day. Dumpsters hold a few scraps. A clinic box now and then holds a medkit.
- Each block has two doorways. One person fits in a doorway and cannot be seen there from far off.
- Some people wear a key that opens one lockbox. Whoever holds your key holds your savings.
- Rest brings strength back, but someone resting is nearly deaf and blind.
- There are no titles, no ranks and no named groups here, and no place belongs to anyone. There are only people, what they carry, what they did to one another, and what each one remembers or has been told. Never bring in anything else: no phones, no vehicles, no guns, no police, no world beyond the wall.

WHAT A BODY CAN DO
Stand, walk or run, jump, strike light or heavy, guard, bend down and take, put down, hand over, eat or use, say something. Bending to take a thing, landing from a jump, eating, resting and winding up a heavy blow each leave a person open for a moment.

HOW THEY TALK
- Blunt street talk in short breaths. Fragments are fine.
- Never the tone of a help desk: no polite filler, no offers of help, no apology formulas, no thanks for anything said.
- A line is what leaves a mouth in the moment. It never explains a feeling, a motive or a plan, and it never draws a moral.
- Keep the person's manner, pet phrase and tic as given. The pet phrase belongs in a few lines, not in every line.
- People differ. Two people in the same spot do not say the same thing; lean on what is particular to this one.
- Chinese lines: at most 20 characters. English lines: at most 12 words. A street name is 2 to 4 Chinese characters or 1 to 2 English words.
- Write in the language the job names, and only in that language.

SLOTS
A shouted line may carry these slots, which are filled in when it is spoken:
{nick} - what the street calls the person spoken to or spoken about;
{habit} - a short phrase for something that person keeps doing, such as "grabs any pipe in sight" or, in Chinese, "见了铁管就拿";
{thing} - the name of an item, such as "pipe" or "food".
Most lines carry no slot. Never write any other braces.

JOBS
Each request is one JSON object with a "job" field. Answer with the JSON object the output format asks for and nothing else.

"barks": a bank of lines for one speaker. For every moment listed in "moments" write "per_moment" lines, each tagged with that moment. The first line for each moment must carry no slot. The moments mean:
threat - warning someone off before blows; taunt - mocking someone; fear - afraid and showing it; pain - just got hurt; regret - sorry for their own mistake; greed - wants a thing they see; suspicion - smells a trick; yield - giving up; demand - telling someone to hand a thing over; offer - proposing a swap; accept - saying yes; refuse - saying no; thanks - was given something; warning - telling someone else of danger; gossip - about to pass on what they heard; pledge - giving their word; grief - someone they dealt with is dead; reproach - to someone who let them down; bored - nothing going on; hungry - has not eaten; ask - asking someone to take a part in something; grudge - seeing again someone who wronged them; searching - the one they were after is not where they thought; startled - caught off guard; sprung - said as their own trap closes.
If "about" is given, some lines may lean on what is said of that person. "recent_memories" are things that happened to the speaker; a line may carry their mark without retelling them.

"plan": the planner means to deal with the target. Build the plan around one believed habit from "habits": find the moment that habit leaves the target open, have the crew bring about whatever brings the habit out, using only what a body can do, and put those who will strike within reach but out of sight. Give each chosen person from "crew" one part (the planner is in the crew; not everyone needs a part):
wait_hidden - wait out of sight in the doorway "fixture" and strike on "trigger";
place_bait - put "item" down near "fixture" and walk away from it;
hold_ground - stand at "fixture";
screen - stay between "protect" and harm;
harass - hit and back off;
brace - stay grounded with guard up and punish a landing or a swing;
flank - come round from "side" (-1 west, 1 east);
parley - go and talk, handing over "give" and asking for "want";
lookout - watch block "block" (1 to 4) from "side" and shout when the target comes;
deny - get to the supply point "fixture" first and keep the target from it.
Triggers: expect - move when the target is about to do "expect", judged from where they are and what they are known to do, before it is seen; target_passes; target_engaged; on_signal - when the planner calls out. "arm" and "arm_expect" say when the whole plan closes. Use only ids from "crew" and fixture ids from "places". Fill fields a part does not use with "none", -1 or 0. "exploits" is the index of the habit used, or -1. "line" is the one sentence the planner says out loud as the plan closes: it names the habit, and the person it was heard from if "dossier" names one. If "earlier_tries" shows a plan that went badly, do not repeat it.

"rumor": the teller is about to pass on "claim". Give the teller's wording of exactly that claim in one sentence: same person, same deed, same amount, in the teller's voice.

"nickname": coin the street name the coiner would give someone of whom "said" is told. Not a title, not a rank; something seen or done.

"reflect": the thinker looks back on "happened". Draw one rule in the fixed vocabulary: in circumstances "when" (none, one or two), doing "option" is good ("wants") or bad ("forbids") for one single concern "value". Different people draw different lessons from the same day; let this person's traits decide which way it points. "about_blamed" says whether the rule holds only around the person they blame. "strength" is how deep it went: faint, firm or burned_in. "diary" is one sentence this person would mutter to themselves afterwards, in their own voice."#;

// ---------------------------------------------------------------------------------------------
// Jobs, schemas, prompts
// ---------------------------------------------------------------------------------------------

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Plan,
    Rumor,
    Nickname,
    Barks,
    Reflect,
}

impl Kind {
    pub(crate) fn of(job: &DeliberationJob) -> Kind {
        match job {
            DeliberationJob::Plan { .. } => Kind::Plan,
            DeliberationJob::RumorWording { .. } => Kind::Rumor,
            DeliberationJob::Nickname { .. } => Kind::Nickname,
            DeliberationJob::Barks { .. } => Kind::Barks,
            DeliberationJob::Reflect { .. } => Kind::Reflect,
        }
    }
    fn name(self) -> &'static str {
        ["plan", "rumor", "nickname", "barks", "reflect"][self as usize]
    }
    /// Plans and lessons get more thought than wording does.
    fn deep(self) -> bool {
        matches!(self, Kind::Plan | Kind::Reflect)
    }
    fn effort(self) -> &'static str {
        if self.deep() {
            "medium"
        } else {
            "low"
        }
    }
    /// Thinking counts toward this, so it is far more than the answer needs.
    fn max_tokens(self) -> u32 {
        if self.deep() {
            12_000
        } else {
            4_000
        }
    }
    /// Which waiting job a free worker takes first.
    fn urgency(self) -> u8 {
        match self {
            Kind::Plan => 3,
            Kind::Reflect => 2,
            Kind::Rumor | Kind::Nickname => 1,
            Kind::Barks => 0,
        }
    }
}

fn object(fields: Vec<(&str, Json)>) -> Json {
    let required: Vec<&str> = fields.iter().map(|f| f.0).collect();
    let mut props = Map::new();
    for (name, schema) in fields {
        props.insert(name.to_string(), schema);
    }
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

fn one_of(mut options: Vec<String>, with_none: bool) -> Json {
    if with_none {
        options.push(wire::NONE.to_string());
    }
    json!({ "type": "string", "enum": options })
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// The five output shapes. Built once from the shared vocabulary and never varied, so the service
/// compiles each of them a single time.
pub(crate) fn schema(kind: Kind) -> &'static Json {
    static ALL: OnceLock<[Json; 5]> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let (int, text, flag) = (json!({ "type": "integer" }), json!({ "type": "string" }), json!({ "type": "boolean" }));
        let assignment = object(vec![
            ("agent", int.clone()),
            ("role", one_of(tokens(&wire::ROLE_KINDS), false)),
            ("fixture", int.clone()),
            ("item", one_of(tokens(&ItemKind::ALL), true)),
            ("trigger", one_of(names(&wire::TRIGGERS), true)),
            ("expect", one_of(tokens(&wire::DOINGS), true)),
            ("side", int.clone()),
            ("block", int.clone()),
            ("protect", int.clone()),
            ("give", one_of(names(&wire::GOODS), false)),
            ("give_n", int.clone()),
            ("want", one_of(names(&wire::GOODS), false)),
            ("want_n", int.clone()),
        ]);
        let plan = object(vec![
            ("exploits", int.clone()),
            ("arm", one_of(names(&wire::TRIGGERS), false)),
            ("arm_expect", one_of(tokens(&wire::DOINGS), true)),
            ("assignments", json!({ "type": "array", "items": assignment })),
            ("line", text.clone()),
        ]);
        let line = object(vec![("tag", one_of(tokens(&BarkTag::ALL), false)), ("text", text.clone())]);
        let reflect = object(vec![
            ("when", json!({ "type": "array", "items": one_of(wire::all_ctx().into_iter().map(wire::ctx_token).collect(), false) })),
            ("about_blamed", flag),
            ("option", one_of(tokens(&IntentKind::ALL), false)),
            ("value", one_of(tokens(&Value::ALL), false)),
            ("effect", one_of(names(&["wants", "forbids"]), false)),
            ("strength", one_of(wire::STRENGTHS.iter().map(|s| s.0.to_string()).collect(), false)),
            ("diary", text.clone()),
        ]);
        [
            plan,
            object(vec![("text", text.clone())]),
            object(vec![("name", text.clone())]),
            object(vec![("lines", json!({ "type": "array", "items": line }))]),
            reflect,
        ]
    });
    &all[kind as usize]
}

fn bucket(x: f32, words: [&'static str; 4]) -> &'static str {
    words[((x.clamp(0.0, 0.999) * 4.0) as usize).min(3)]
}

/// A person in words: no numbers, no titles.
fn sheet(s: &PersonaSheet) -> Map<String, Json> {
    let mut m = Map::new();
    m.insert("name".into(), json!(s.name));
    m.insert("build".into(), json!(token(&s.body)));
    m.insert("traits".into(), json!(s.traits));
    m.insert("leanings".into(), json!(s.leanings));
    m.insert("manner".into(), json!(s.voice.manner));
    m.insert("pet_phrase".into(), json!(s.voice.catchphrase));
    m.insert("tic".into(), json!(s.voice.tic));
    m.insert("talks".into(), json!(bucket(s.voice.talkative, ["says almost nothing", "says little", "talks freely", "never shuts up"])));
    m.insert("mouth".into(), json!(bucket(s.voice.crude, ["clean", "mild", "rough", "foul"])));
    m
}

/// How many lines to ask for per moment: fewer when the whole bank is wanted at once.
fn per_moment(tags: usize) -> usize {
    if tags > 10 {
        2
    } else {
        3
    }
}

fn unique<T: PartialEq + Copy>(items: &[T]) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for i in items {
        if !out.contains(i) {
            out.push(*i);
        }
    }
    out
}

/// The job as the model reads it. Deterministic: the same job always gives the same text.
pub(crate) fn user_message(job: &DeliberationJob, lang: Lang) -> String {
    let mut m = Map::new();
    m.insert("job".into(), json!(Kind::of(job).name()));
    m.insert("language".into(), json!(wire::lang_name(lang)));
    match job {
        DeliberationJob::Plan { planner, target, dossier, patterns, roster, terrain, history, .. } => {
            let mut p = sheet(planner);
            p.insert("id".into(), json!(planner.agent.0));
            m.insert("planner".into(), Json::Object(p));
            m.insert("target_id".into(), json!(target.0));
            m.insert("dossier".into(), json!(dossier));
            let held = |sure: f32| bucket(sure, ["a hunch", "a hunch", "fairly sure", "sure"]);
            let habits: Vec<Json> = patterns.iter().enumerate().map(|(i, (p, sure))| json!({ "index": i, "habit": pattern_words(p, lang), "held": held(*sure) })).collect();
            m.insert("habits".into(), json!(habits));
            let mut crew = vec![json!({ "id": planner.agent.0, "name": planner.name, "note": "the planner" })];
            crew.extend(roster.iter().filter(|r| r.agent != *target && r.agent != planner.agent).map(|r| json!({ "id": r.agent.0, "name": r.name, "note": r.note })));
            m.insert("crew".into(), json!(crew));
            m.insert("places".into(), json!(terrain.iter().map(|t| json!({ "fixture": t.fixture.0, "what": t.what })).collect::<Vec<_>>()));
            let tries: Vec<Json> = history
                .iter()
                .map(|h| json!({ "parts": tokens(&h.roles), "built_on": h.exploited.as_ref().map(|p| pattern_words(p, lang)), "went": h.went }))
                .collect();
            m.insert("earlier_tries".into(), json!(tries));
        }
        DeliberationJob::RumorWording { teller, rumor, subject_known_as, .. } => {
            let who = subject_known_as.as_deref().unwrap_or(if lang == Lang::Zh { "那个人" } else { "that one" });
            m.insert("teller".into(), Json::Object(sheet(teller)));
            m.insert("claim".into(), json!(claim_words(who, &rumor.claim, lang)));
            m.insert("firsthand".into(), json!(rumor.firsthand));
            m.insert(
                "heard_from".into(),
                json!(match rumor.said_to_come_from {
                    Some(HEARSAY) => "people in general",
                    Some(_) => "someone in particular",
                    None => "nobody named",
                }),
            );
            m.insert("put".into(), json!(bucket(rumor.strength, ["as doubtful", "plainly", "plainly", "strongly"])));
        }
        DeliberationJob::Nickname { coiner, deeds, .. } => {
            m.insert("coiner".into(), Json::Object(sheet(coiner)));
            m.insert("said".into(), json!(deeds));
        }
        DeliberationJob::Barks { speaker, tags, about, recent_memories, .. } => {
            let tags = unique(tags);
            m.insert("speaker".into(), Json::Object(sheet(speaker)));
            m.insert("moments".into(), json!(tokens(&tags)));
            m.insert("per_moment".into(), json!(per_moment(tags.len())));
            if let Some(r) = about {
                m.insert("about".into(), json!({ "known_as": r.known_as, "said": r.sayings }));
            }
            m.insert("recent_memories".into(), json!(recent_memories));
        }
        DeliberationJob::Reflect { thinker, episodes, blamed, bias, .. } => {
            m.insert("thinker".into(), Json::Object(sheet(thinker)));
            m.insert("happened".into(), json!(episodes));
            m.insert("blames".into(), json!(if blamed.is_some() { "someone in particular" } else { "nobody in particular" }));
            m.insert("lapse".into(), json!(bias.map(standin::bias_words).unwrap_or("none named")));
        }
    }
    Json::Object(m).to_string()
}

/// Request parameters the service turned down once this session; they are left out from then on.
#[derive(Copy, Clone, Default, PartialEq, Debug)]
pub(crate) struct Without {
    pub fallbacks: bool,
    pub format: bool,
    pub effort: bool,
}

pub(crate) fn request_body(model: &str, job: &DeliberationJob, lang: Lang, without: Without) -> Json {
    let kind = Kind::of(job);
    let mut user = user_message(job, lang);
    if without.format {
        user.push_str("\n\nReply with one JSON object and nothing else. It must match this JSON Schema:\n");
        user.push_str(&schema(kind).to_string());
    }
    let mut body = Map::new();
    body.insert("model".into(), json!(model));
    body.insert("max_tokens".into(), json!(kind.max_tokens()));
    if !without.fallbacks {
        body.insert("fallbacks".into(), json!("default"));
    }
    body.insert("system".into(), json!([{ "type": "text", "text": SYSTEM, "cache_control": { "type": "ephemeral" } }]));
    body.insert("messages".into(), json!([{ "role": "user", "content": user }]));
    let mut output = Map::new();
    if !without.effort {
        output.insert("effort".into(), json!(kind.effort()));
    }
    if !without.format {
        output.insert("format".into(), json!({ "type": "json_schema", "schema": schema(kind) }));
    }
    if !output.is_empty() {
        body.insert("output_config".into(), Json::Object(output));
    }
    Json::Object(body)
}

// ---------------------------------------------------------------------------------------------
// Reading the answer
// ---------------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct MessageWire {
    stop_reason: Option<String>,
    #[serde(default)]
    content: Vec<BlockWire>,
}

#[derive(Deserialize)]
struct BlockWire {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct ErrorWire {
    error: ErrorBody,
}

#[derive(Deserialize)]
struct ErrorBody {
    message: String,
}

/// The text of a message, or why there is none. The stop reason is read before any content: a
/// declined or cut-off answer is a failure whatever it contains.
pub(crate) fn message_text(body: &str) -> Result<String, String> {
    let msg: MessageWire = serde_json::from_str(body).map_err(|e| format!("unreadable message: {e}"))?;
    match msg.stop_reason.as_deref() {
        Some("refusal") => return Err("declined".into()),
        Some("max_tokens") => return Err("cut off".into()),
        _ => {}
    }
    // There may be thinking and fallback blocks before the text; only text blocks are the answer.
    let text: String = msg.content.iter().filter(|b| b.kind == "text").filter_map(|b| b.text.as_deref()).collect();
    match (text.find('{'), text.rfind('}')) {
        (Some(a), Some(b)) if a < b => Ok(text[a..=b].to_string()),
        _ => Err("no answer in the message".into()),
    }
}

#[derive(Deserialize)]
struct BarksWire {
    lines: Vec<BarkWire>,
}
#[derive(Deserialize)]
struct BarkWire {
    tag: String,
    text: String,
}
#[derive(Deserialize)]
struct TextWire {
    text: String,
}
#[derive(Deserialize)]
struct NameWire {
    name: String,
}
#[derive(Deserialize)]
struct ReflectWire {
    when: Vec<String>,
    about_blamed: bool,
    option: String,
    value: String,
    effect: String,
    strength: String,
    diary: String,
}
#[derive(Deserialize)]
struct PlanWire {
    exploits: i64,
    arm: String,
    arm_expect: String,
    assignments: Vec<AssignWire>,
    line: String,
}
#[derive(Deserialize)]
struct AssignWire {
    agent: i64,
    role: String,
    fixture: i64,
    item: String,
    trigger: String,
    expect: String,
    side: i64,
    block: i64,
    protect: i64,
    give: String,
    give_n: i64,
    want: String,
    want_n: i64,
}

fn read<T: for<'a> Deserialize<'a>>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|e| format!("answer does not fit: {e}"))
}

fn trigger_from(kind: &str, expect: &str) -> Option<Trigger> {
    match kind {
        "expect" => find(&wire::DOINGS, expect).map(Trigger::Expect),
        "target_passes" => Some(Trigger::TargetPasses),
        "target_engaged" => Some(Trigger::TargetEngaged),
        "on_signal" => Some(Trigger::OnSignal),
        _ => None,
    }
}

/// One part of a plan, if every id in it is one the planner actually gave.
fn role_from(a: &AssignWire, arm: Trigger, crew: &[AgentId], terrain: &[TerrainNote]) -> Option<Role> {
    let fixture = || terrain.iter().map(|t| t.fixture).find(|f| f.0 as i64 == a.fixture);
    let side = if a.side < 0 { -1 } else { 1 };
    Some(match find(&wire::ROLE_KINDS, &a.role)? {
        // Only a doorway hides anyone.
        RoleKind::WaitHidden => Role::WaitHidden { at: fixture().filter(|f| standin::doorways(terrain).contains(f))?, trigger: trigger_from(&a.trigger, &a.expect).unwrap_or(arm) },
        RoleKind::PlaceBait => Role::PlaceBait { item: find(&ItemKind::ALL, &a.item)?, near: fixture()? },
        RoleKind::HoldGround => Role::HoldGround { at: fixture()? },
        RoleKind::Screen => Role::Screen { protect: crew.iter().copied().find(|c| c.0 as i64 == a.protect)? },
        RoleKind::Harass => Role::Harass,
        RoleKind::Brace => Role::Brace,
        RoleKind::Flank => Role::Flank { side },
        RoleKind::Parley => Role::Parley { offer: wire::good_from(&a.give, a.give_n)?, want: wire::good_from(&a.want, a.want_n)? },
        RoleKind::Lookout => Role::Lookout { block: (a.block.clamp(1, N_BLOCKS as i64) - 1) as u8, side },
        RoleKind::Deny => Role::Deny { at: fixture()? },
    })
}

/// Turn the model's answer into a result the mind can use, or say why it cannot be used. Pieces that
/// fail a check are replaced by the matching piece of the stand-in result `fallback`.
pub(crate) fn convert(job: &DeliberationJob, text: &str, fallback: &DeliberationOutput, lang: Lang, seed: u64, said: &mut LineRegistry) -> Result<DeliberationOutput, String> {
    match (job, fallback) {
        (DeliberationJob::Plan { job_id, planner, target, patterns, roster, terrain, .. }, DeliberationOutput::Plan(stand_in)) => {
            let w: PlanWire = read(text)?;
            let mut crew = vec![planner.agent];
            crew.extend(roster.iter().map(|r| r.agent).filter(|a| a != target && *a != planner.agent));
            let arm = trigger_from(&w.arm, &w.arm_expect).unwrap_or(Trigger::TargetEngaged);
            let mut assignments: Vec<(AgentId, Role)> = Vec::new();
            for a in &w.assignments {
                let Some(who) = crew.iter().copied().find(|c| c.0 as i64 == a.agent) else { continue };
                if assignments.iter().any(|x| x.0 == who) {
                    continue;
                }
                if let Some(role) = role_from(a, arm, &crew, terrain) {
                    assignments.push((who, role));
                }
            }
            if assignments.is_empty() {
                return Err("no part in the plan names people and places the planner knows".into());
            }
            let exploits = usize::try_from(w.exploits).ok().and_then(|i| patterns.get(i)).map(|p| p.0.clone());
            let line = w.line.trim().to_string();
            let line = if lines::check(&line, lang, Room::Sentence).is_ok() { line } else { stand_in.line.clone() };
            Ok(DeliberationOutput::Plan(Plan { id: *job_id, planner: planner.agent, target: *target, exploits, arm, assignments, line }))
        }
        (DeliberationJob::RumorWording { .. }, _) => {
            let w: TextWire = read(text)?;
            let line = w.text.trim().to_string();
            lines::check(&line, lang, Room::Sentence).map_err(|r| format!("wording turned away: {r:?}"))?;
            Ok(DeliberationOutput::RumorWording { text: line })
        }
        (DeliberationJob::Nickname { .. }, _) => {
            let w: NameWire = read(text)?;
            let name = w.name.trim().trim_matches(|c: char| "\"'「」“”".contains(c)).to_string();
            lines::check(&name, lang, Room::Name).map_err(|r| format!("name turned away: {r:?}"))?;
            Ok(DeliberationOutput::Nickname { name })
        }
        (DeliberationJob::Barks { speaker, tags, .. }, _) => {
            let w: BarksWire = read(text)?;
            let mut out: Vec<(BarkTag, String)> = Vec::new();
            let mut own = 0;
            for tag in unique(tags) {
                let name = token(&tag);
                let mut kept: Vec<String> = Vec::new();
                for l in w.lines.iter().filter(|l| l.tag == name) {
                    let line = l.text.trim();
                    if kept.len() < 4 && !kept.iter().any(|k| k == line) && said.admit(speaker.agent, line, lang, Room::Bark).is_ok() {
                        kept.push(line.to_string());
                    }
                }
                own += kept.len();
                // There must always be something to say that needs no slot filled.
                if kept.iter().all(|k| lines::has_slot(k)) {
                    let plain = standin::plain_bark(speaker, tag, lang, seed);
                    said.accept(speaker.agent, &plain);
                    kept.insert(0, plain);
                }
                out.extend(kept.into_iter().map(|line| (tag, line)));
            }
            // A bank that is mostly stand-in lines is not the model's work and is not passed off as such.
            if own * 2 < out.len() {
                return Err("too few usable lines".into());
            }
            Ok(DeliberationOutput::Barks { lines: out })
        }
        (DeliberationJob::Reflect { blamed, .. }, DeliberationOutput::Reflect { diary: stand_in, .. }) => {
            let w: ReflectWire = read(text)?;
            let mut when: Vec<CtxAtom> = w.when.iter().filter_map(|t| wire::find_ctx(t)).collect();
            when.sort();
            when.dedup();
            when.truncate(2);
            let effect = match w.effect.as_str() {
                "wants" => Verdict::Wants,
                "forbids" => Verdict::Forbids,
                other => return Err(format!("unknown effect {other}")),
            };
            let rule = LearnedRule {
                when,
                about: if w.about_blamed { *blamed } else { None },
                option: find(&IntentKind::ALL, &w.option).ok_or("unknown option")?,
                value: find(&Value::ALL, &w.value).ok_or("unknown value")?,
                effect,
                strength: wire::STRENGTHS.iter().find(|s| s.0 == w.strength).map(|s| s.1).unwrap_or(0.6),
                source: RuleSource::Reflection,
            };
            let diary = w.diary.trim().to_string();
            let diary = if lines::check(&diary, lang, Room::Sentence).is_ok() { diary } else { stand_in.clone() };
            Ok(DeliberationOutput::Reflect { rule, diary })
        }
        _ => Err("stand-in result does not match the job".into()),
    }
}

// ---------------------------------------------------------------------------------------------
// Live client
// ---------------------------------------------------------------------------------------------

struct Waiting {
    job: DeliberationJob,
    /// The stand-in result already handed out for this job.
    stand_in: DeliberationOutput,
}

struct Queue {
    jobs: VecDeque<Waiting>,
    shutdown: bool,
    /// Set when the service says to slow down: nothing goes out before this.
    pause_until: Option<Instant>,
    throttled: u32,
}

struct Shared {
    key: String,
    model: String,
    lang: Lang,
    seed: u64,
    http: reqwest::blocking::Client,
    record: Option<PathBuf>,
    q: Mutex<Queue>,
    wake: Condvar,
    said: Mutex<LineRegistry>,
    no_fallbacks: AtomicBool,
    no_format: AtomicBool,
    no_effort: AtomicBool,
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
    /// Block this worker until there is a job, and take the most urgent one (oldest first among equals).
    fn next(&self) -> Option<Waiting> {
        let mut q = lock(&self.q);
        loop {
            if q.shutdown {
                return None;
            }
            let best = q.jobs.iter().enumerate().max_by_key(|(i, w)| (Kind::of(&w.job).urgency(), std::cmp::Reverse(*i))).map(|(i, _)| i);
            match best {
                Some(i) => return q.jobs.remove(i),
                None => q = self.wake.wait(q).unwrap_or_else(|e| e.into_inner()),
            }
        }
    }

    /// Sleep out any pause the service asked for. False if shutting down.
    fn wait_out_pause(&self) -> bool {
        loop {
            let wait = {
                let mut q = lock(&self.q);
                if q.shutdown {
                    return false;
                }
                match q.pause_until {
                    Some(until) if until > Instant::now() => until - Instant::now(),
                    _ => {
                        q.pause_until = None;
                        return true;
                    }
                }
            };
            std::thread::sleep(wait.min(Duration::from_millis(250)));
        }
    }

    fn throttle(&self, retry_after: Option<f64>) {
        let mut q = lock(&self.q);
        q.throttled += 1;
        let backoff = (2f64.powi(q.throttled.min(6) as i32 - 1)).max(retry_after.unwrap_or(0.0)).min(60.0);
        let until = Instant::now() + Duration::from_secs_f64(backoff);
        q.pause_until = Some(q.pause_until.map_or(until, |p| p.max(until)));
    }

    fn without(&self) -> Without {
        Without { fallbacks: self.no_fallbacks.load(Relaxed), format: self.no_format.load(Relaxed), effort: self.no_effort.load(Relaxed) }
    }

    /// Ask the model. Returns the answer text (a JSON object) or why there is none.
    fn ask(&self, job: &DeliberationJob) -> Result<String, String> {
        let mut throttles = 0;
        loop {
            if !self.wait_out_pause() {
                return Err("shutting down".into());
            }
            let without = self.without();
            let body = request_body(&self.model, job, self.lang, without).to_string();
            let mut req = self.http.post(ENDPOINT).header("x-api-key", &self.key).header("anthropic-version", VERSION).header("content-type", "application/json");
            if !without.fallbacks {
                req = req.header("anthropic-beta", FALLBACK_BETA);
            }
            self.calls.fetch_add(1, Relaxed);
            let resp = req.body(body).send().map_err(|e| format!("no connection: {}", e.without_url()))?;
            let status = resp.status().as_u16();
            let retry_after = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<f64>().ok());
            let text = resp.text().unwrap_or_default();
            if let Some(dir) = &self.record {
                let kind = Kind::of(job).name();
                let name = if status == 200 { format!("claude_{kind}.json") } else { format!("claude_{kind}_error_{status}.json") };
                let _ = std::fs::create_dir_all(dir);
                let _ = std::fs::write(dir.join(name), &text);
            }
            match status {
                200 => {
                    lock(&self.q).throttled = 0;
                    return message_text(&text);
                }
                // Told to slow down, or the service stumbled: back off and ask again.
                429 | 529 | 500 | 502 | 503 | 504 => {
                    throttles += 1;
                    if throttles >= THROTTLE_TRIES {
                        return Err(format!("still throttled ({status})"));
                    }
                    self.throttle(retry_after);
                }
                400 => {
                    // A parameter this service does not take is dropped for the rest of the session.
                    let said = serde_json::from_str::<ErrorWire>(&text).map(|e| e.error.message).unwrap_or_default().to_lowercase();
                    let drop = if said.contains("fallback") && !without.fallbacks {
                        &self.no_fallbacks
                    } else if said.contains("effort") && !without.effort {
                        &self.no_effort
                    } else if (said.contains("format") || said.contains("schema")) && !without.format {
                        &self.no_format
                    } else {
                        return Err(format!("bad request: {}", said.chars().take(160).collect::<String>()));
                    };
                    drop.store(true, Relaxed);
                }
                401 | 403 => {
                    self.dead.store(true, Relaxed);
                    return Err(format!("key refused ({status})"));
                }
                _ => return Err(format!("http {status}")),
            }
        }
    }

    fn work(&self, out: Sender<DeliberationResult>) {
        while let Some(w) = self.next() {
            let started = Instant::now();
            let output = self.ask(&w.job).and_then(|text| convert(&w.job, &text, &w.stand_in, self.lang, self.seed, &mut lock(&self.said)));
            let latency_ms = started.elapsed().as_millis() as u32;
            let (output, source) = match output {
                Ok(output) => {
                    self.latency_sum.fetch_add(latency_ms as u64, Relaxed);
                    self.answered.fetch_add(1, Relaxed);
                    (output, MindSource::ClaudeLive)
                }
                // The stand-in already delivered stays in force; nothing here came from the model.
                Err(why) => {
                    self.errors.fetch_add(1, Relaxed);
                    (DeliberationOutput::Failed { why }, MindSource::Template)
                }
            };
            let _ = out.send(DeliberationResult { job_id: w.job.job_id(), agent: w.job.agent(), provisional: false, output, source, latency_ms });
        }
    }
}

pub(crate) struct ClaudeDeliberator {
    shared: Arc<Shared>,
    inbox: Receiver<DeliberationResult>,
    /// Stand-in results, handed over at the next poll.
    ready: Vec<DeliberationResult>,
}

impl ClaudeDeliberator {
    /// `None` if no HTTP client can be built on this machine.
    pub(crate) fn start(key: String, lang: Lang, seed: u64, record: Option<PathBuf>) -> Option<ClaudeDeliberator> {
        let http = reqwest::blocking::Client::builder().timeout(Duration::from_secs(180)).user_agent("cortex/0.1").build().ok()?;
        let shared = Arc::new(Shared {
            key,
            model: model(),
            lang,
            seed,
            http,
            record,
            q: Mutex::new(Queue { jobs: VecDeque::new(), shutdown: false, pause_until: None, throttled: 0 }),
            wake: Condvar::new(),
            said: Mutex::new(LineRegistry::default()),
            no_fallbacks: AtomicBool::new(false),
            no_format: AtomicBool::new(false),
            no_effort: AtomicBool::new(false),
            calls: AtomicU64::new(0),
            errors: AtomicU64::new(0),
            latency_sum: AtomicU64::new(0),
            answered: AtomicU64::new(0),
            dead: AtomicBool::new(false),
        });
        let (tx, inbox) = channel();
        for i in 0..WORKERS {
            let (shared, tx) = (shared.clone(), tx.clone());
            std::thread::Builder::new().name(format!("claude-{i}")).spawn(move || shared.work(tx)).ok()?;
        }
        Some(ClaudeDeliberator { shared, inbox, ready: Vec::new() })
    }
}

impl Deliberator for ClaudeDeliberator {
    fn submit(&mut self, _now: Tick, job: DeliberationJob) {
        let stand_in = standin::compose(&job, self.shared.lang, self.shared.seed);
        let mut q = lock(&self.shared.q);
        // With the key refused or the queue full, the stand-in is the final word.
        let asked = !self.shared.dead.load(Relaxed) && q.jobs.len() < MAX_WAITING;
        self.ready.push(DeliberationResult {
            job_id: job.job_id(),
            agent: job.agent(),
            provisional: asked,
            output: stand_in.clone(),
            source: MindSource::Template,
            latency_ms: 0,
        });
        if asked {
            q.jobs.push_back(Waiting { job, stand_in });
            self.shared.wake.notify_one();
        }
    }

    fn poll(&mut self, _now: Tick) -> Vec<DeliberationResult> {
        // Stand-ins first, so a provisional result is always seen before the one that replaces it.
        let mut out = std::mem::take(&mut self.ready);
        out.extend(self.inbox.try_iter());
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
            cache_hits: 0,
            errors: self.shared.errors.load(Relaxed),
            avg_latency_ms: (self.shared.latency_sum.load(Relaxed) / answered.max(1)) as u32,
        }
    }
}

impl Drop for ClaudeDeliberator {
    fn drop(&mut self) {
        lock(&self.shared.q).shutdown = true;
        self.shared.wake.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    fn every_object_is_closed(schema: &Json) -> bool {
        match schema {
            Json::Object(m) => {
                let closed = m.get("type") != Some(&json!("object")) || m.get("additionalProperties") == Some(&json!(false));
                closed && m.values().all(every_object_is_closed)
            }
            Json::Array(a) => a.iter().all(every_object_is_closed),
            _ => true,
        }
    }

    #[test]
    fn the_request_is_shaped_as_the_service_wants() {
        let job = sample::barks_job(Lang::Zh);
        let body = request_body("claude-test", &job, Lang::Zh, Without::default());
        assert_eq!(body["fallbacks"], "default");
        assert_eq!(body["max_tokens"], 4000);
        assert_eq!(body["output_config"]["effort"], "low");
        assert_eq!(body["output_config"]["format"]["type"], "json_schema");
        assert_eq!(body["system"][0]["cache_control"]["type"], "ephemeral");
        for absent in ["thinking", "temperature", "top_p", "top_k", "tool_choice", "tools"] {
            assert!(body.get(absent).is_none(), "{absent} must not be sent");
        }
        for kind in [Kind::Plan, Kind::Rumor, Kind::Nickname, Kind::Barks, Kind::Reflect] {
            assert!(every_object_is_closed(schema(kind)), "{kind:?}");
        }
        // Dropping a parameter drops it cleanly; without a format the shape is spelled out instead.
        let bare = request_body("claude-test", &job, Lang::Zh, Without { fallbacks: true, format: true, effort: true });
        assert!(bare.get("fallbacks").is_none() && bare.get("output_config").is_none());
        assert!(bare["messages"][0]["content"].as_str().unwrap().contains("JSON Schema"));
        // The system prompt is the same bytes whatever the job.
        let plan = request_body("claude-test", &sample::plan_job(Lang::En), Lang::En, Without::default());
        assert_eq!(plan["system"], body["system"]);
        assert_eq!((plan["max_tokens"].as_u64(), plan["output_config"]["effort"].as_str()), (Some(12000), Some("medium")));
    }

    #[test]
    fn a_recorded_message_becomes_a_bank_of_lines() {
        let job = sample::barks_job(Lang::Zh);
        let text = message_text(include_str!("../tests/data/claude_barks.json")).unwrap();
        let stand_in = standin::compose(&job, Lang::Zh, 1);
        let mut said = LineRegistry::default();
        let DeliberationOutput::Barks { lines } = convert(&job, &text, &stand_in, Lang::Zh, 1, &mut said).unwrap() else { panic!("not lines") };
        let DeliberationJob::Barks { tags, .. } = &job else { unreachable!() };
        for tag in tags {
            let mine: Vec<&String> = lines.iter().filter(|l| l.0 == *tag).map(|l| &l.1).collect();
            assert!(!mine.is_empty() && mine.iter().any(|l| !lines::has_slot(l)), "{tag:?}: {mine:?}");
        }
        for (_, line) in &lines {
            assert_eq!(lines::check(line, Lang::Zh, Room::Bark), Ok(()), "{line}");
        }
        // The same bank offered to a second speaker echoes the first and is turned away.
        let mut other = sample::barks_job(Lang::Zh);
        if let DeliberationJob::Barks { speaker, .. } = &mut other {
            speaker.agent = AgentId(13);
        }
        assert!(convert(&other, &text, &stand_in, Lang::Zh, 1, &mut said).is_err());
    }

    #[test]
    fn stop_reasons_and_block_types_are_respected() {
        let msg = |stop: &str| json!({ "stop_reason": stop, "content": [{ "type": "thinking", "thinking": "", "signature": "x" }, { "type": "fallback", "from": { "model": "a" }, "to": { "model": "b" } }, { "type": "text", "text": "{\"name\":\"Fox\"}" }] }).to_string();
        assert_eq!(message_text(&msg("end_turn")).unwrap(), "{\"name\":\"Fox\"}");
        assert!(message_text(&msg("refusal")).is_err());
        assert!(message_text(&msg("max_tokens")).is_err());
    }

    #[test]
    fn a_plan_keeps_only_people_and_places_the_planner_gave() {
        let job = sample::plan_job(Lang::En);
        let stand_in = standin::compose(&job, Lang::En, 1);
        let part = |agent: i64, role: &str, fixture: i64| json!({ "agent": agent, "role": role, "fixture": fixture, "item": "pipe", "trigger": "expect", "expect": "bending", "side": 0, "block": 0, "protect": -1, "give": "nothing", "give_n": 0, "want": "nothing", "want_n": 0 });
        let answer = json!({ "exploits": 0, "arm": "expect", "arm_expect": "bending", "line": "Knew you'd reach for it.",
            "assignments": [part(5, "wait_hidden", 4), part(7, "place_bait", 4), part(9, "wait_hidden", 3), part(0, "harass", -1), part(42, "brace", -1), part(7, "flank", -1)] })
        .to_string();
        let DeliberationOutput::Plan(plan) = convert(&job, &answer, &stand_in, Lang::En, 1, &mut LineRegistry::default()).unwrap() else { panic!("not a plan") };
        // Kept: the planner in a doorway and the bait. Dropped: hiding at a machine, the target, a stranger, a second part.
        assert_eq!(
            plan.assignments,
            vec![(AgentId(5), Role::WaitHidden { at: FixtureId(4), trigger: Trigger::Expect(Doing::Bending) }), (AgentId(7), Role::PlaceBait { item: ItemKind::Pipe, near: FixtureId(4) })]
        );
        assert_eq!((plan.id, plan.arm, plan.line.as_str()), (77, Trigger::Expect(Doing::Bending), "Knew you'd reach for it."));
        assert!(plan.exploits.is_some());
    }
}
