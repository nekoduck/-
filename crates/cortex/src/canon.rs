//! The canonical form of a brief: what the fast source is shown, what the cache is keyed by, and how an
//! answer about id-free labels is mapped back onto the option keys of whoever asked.

use contract::{IntuitionRequest, IntuitionResponse, MindSource, SituationBrief, Value, Votes};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value as Json};

/// The extra choice on every help/harm question.
pub(crate) const NONE_LABEL: &str = "none of these";
/// Bump when the questions asked about a brief are reworded: answers to the old wording are then
/// no longer served from the cache.
const WORDING: u32 = 1;

pub(crate) struct Canon {
    /// Cache key: a stable hash of the canonical brief and the model name.
    pub key: String,
    /// Seeds the order in which options are shown.
    pub seed: u64,
    /// The believed situation as the model sees it.
    pub state: Json,
    /// One entry per value, sorted by value.
    pub concerns: Vec<(Value, String)>,
    /// (label, description), sorted by label; labels are unique.
    pub options: Vec<(String, String)>,
    /// Statements, sorted, unique.
    pub queries: Vec<String>,
    /// The unique label of each option of the brief, in the brief's own order.
    labels: Vec<String>,
}

/// What the source said about one canonical brief. Keyed by label and statement, never by id, so the
/// same answer serves anyone in the same believed situation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Answer {
    pub helps: Vec<Tally>,
    pub harms: Vec<Tally>,
    pub fear: Option<f32>,
    pub anger: Option<f32>,
    pub nouls: Vec<(String, f32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Tally {
    pub value: Value,
    pub by_label: Vec<(String, f32)>,
    pub none: f32,
}

fn fnv(bytes: &[u8], basis: u64) -> u64 {
    let mut h = basis;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

fn pairs(v: &[(String, String)]) -> Json {
    let mut m = Map::new();
    for (k, val) in v {
        m.insert(k.clone(), Json::String(val.clone()));
    }
    Json::Object(m)
}

pub(crate) fn canon(brief: &SituationBrief, model: &str) -> Canon {
    // Labels must be unique for the answer to map back. Clashes are numbered in an order that does not
    // depend on how the options happened to be listed.
    let mut order: Vec<usize> = (0..brief.options.len()).collect();
    order.sort_by(|a, b| {
        let (x, y) = (&brief.options[*a], &brief.options[*b]);
        (&x.label, &x.desc, &x.key).cmp(&(&y.label, &y.desc, &y.key))
    });
    let mut labels = vec![String::new(); brief.options.len()];
    let mut options: Vec<(String, String)> = Vec::with_capacity(order.len());
    let mut run = 0;
    for (n, i) in order.iter().enumerate() {
        let o = &brief.options[*i];
        run = if n > 0 && brief.options[order[n - 1]].label == o.label { run + 1 } else { 0 };
        let nth = if o.label == NONE_LABEL { run + 2 } else { run + 1 };
        let label = if nth > 1 { format!("{} ({})", o.label, nth) } else { o.label.clone() };
        labels[*i] = label.clone();
        options.push((label, o.desc.clone()));
    }
    options.sort();

    let mut concerns: Vec<(Value, String)> = Vec::new();
    let mut sorted: Vec<(Value, &str)> = brief.concerns.iter().map(|c| (c.value, c.text.as_str())).collect();
    sorted.sort();
    for (v, text) in sorted {
        match concerns.last_mut() {
            Some(last) if last.0 == v => {
                last.1.push_str("; ");
                last.1.push_str(text);
            }
            _ => concerns.push((v, text.to_string())),
        }
    }

    let mut queries: Vec<String> = brief.queries.iter().map(|q| q.statement.clone()).collect();
    queries.sort();
    queries.dedup();

    let mut state = Map::new();
    state.insert("person".into(), json!(brief.who));
    state.insert("traits".into(), json!(brief.traits));
    state.insert("body".into(), pairs(&brief.body));
    state.insert("feelings".into(), pairs(&brief.feelings));
    state.insert("what_i_believe".into(), json!(brief.beliefs));
    state.insert("what_is_at_stake".into(), json!(brief.stakes));
    state.insert("who_is_watching".into(), json!(brief.audience));
    let state = Json::Object(state);

    let text = json!([WORDING, model, state, concerns.iter().map(|c| (contract_token(c.0), &c.1)).collect::<Vec<_>>(), options, queries]).to_string();
    let seed = fnv(text.as_bytes(), 0xCBF2_9CE4_8422_2325);
    let key = format!("{:016x}{:016x}", seed, fnv(text.as_bytes(), 0x8422_2325_CBF2_9CE4));
    Canon { key, seed, state, concerns, options, queries, labels }
}

/// `survive`, `eat`, ... as used in question names.
pub(crate) fn contract_token(v: Value) -> String {
    format!("{:?}", v).to_lowercase()
}

impl Canon {
    /// Turn an answer about labels into a response about this request's option keys.
    pub(crate) fn respond(&self, req: &IntuitionRequest, a: &Answer, source: MindSource, latency_ms: u32) -> IntuitionResponse {
        let votes = |t: &Tally| Votes {
            value: t.value,
            votes: req
                .brief
                .options
                .iter()
                .zip(&self.labels)
                .map(|(o, label)| (o.key.clone(), t.by_label.iter().find(|(l, _)| l == label).map(|(_, p)| *p).unwrap_or(0.0)))
                .collect(),
            none: t.none,
        };
        IntuitionResponse {
            req_id: req.req_id,
            agent: req.agent,
            asked_tick: req.tick,
            helps: a.helps.iter().map(votes).collect(),
            harms: a.harms.iter().map(votes).collect(),
            fear: a.fear,
            anger: a.anger,
            nouls: req.brief.queries.iter().filter_map(|q| a.nouls.iter().find(|(s, _)| *s == q.statement).map(|(_, p)| (q.key.clone(), *p))).collect(),
            source,
            latency_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::*;

    use crate::sample::brief as sample_brief;

    #[test]
    fn key_ignores_order_and_who_asks() {
        let a = sample_brief();
        let mut b = a.clone();
        b.options.reverse();
        b.concerns.reverse();
        // The same situation seen by someone else: other ids behind the same words.
        for o in b.options.iter_mut() {
            if let Some(t) = o.intent.toward.as_mut() {
                *t = AgentId(19);
            }
            o.key = o.intent.key();
        }
        let (ca, cb) = (canon(&a, "jev-x"), canon(&b, "jev-x"));
        assert_eq!(ca.key, cb.key);
        assert_eq!(ca.options, cb.options);
        assert_ne!(ca.key, canon(&a, "jev-y").key);
        let mut c = a.clone();
        c.beliefs.swap(0, 1);
        assert_ne!(ca.key, canon(&c, "jev-x").key, "beliefs are ordered by salience");
    }

    #[test]
    fn answers_map_back_to_the_askers_keys() {
        let mut brief = sample_brief();
        brief.options.reverse();
        let c = canon(&brief, "m");
        let req = IntuitionRequest { req_id: 9, agent: AgentId(3), tick: 100, salience: 1.0, brief };
        let a = Answer {
            helps: vec![Tally { value: Value::Survive, by_label: vec![("run".into(), 0.7), ("hit the big one".into(), 0.1)], none: 0.2 }],
            harms: vec![],
            fear: Some(0.5),
            anger: None,
            nouls: vec![("the thing on the ground was left there to draw me in".into(), 0.8)],
        };
        let r = c.respond(&req, &a, MindSource::JevCache, 0);
        assert_eq!(r.helps[0].votes.iter().map(|v| v.0.as_str()).collect::<Vec<_>>(), vec!["fetch", "yield:a7", "flee", "attack:a7"]);
        assert_eq!(r.helps[0].votes[2].1, 0.7);
        assert_eq!(r.helps[0].none, 0.2);
        assert_eq!(r.nouls, vec![("bait".to_string(), 0.8)]);
    }

    #[test]
    fn clashing_labels_are_told_apart() {
        let mut brief = sample_brief();
        brief.options[1].label = "hit the big one".into();
        let c = canon(&brief, "m");
        let mut labels: Vec<&String> = c.options.iter().map(|o| &o.0).collect();
        labels.dedup();
        assert_eq!(labels.len(), 4);
    }
}
