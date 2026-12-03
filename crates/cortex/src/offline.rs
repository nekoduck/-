//! The stand-ins used with no key, during warm-up and between runs. No threads, no clock, no files:
//! their behaviour is a pure function of what was submitted and when (in ticks).

use crate::standin;
use contract::*;
use serde::{Deserialize, Serialize};

/// System One with nobody listening: the mind keeps its own appraisal.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct OfflineIntuition;

impl Intuition for OfflineIntuition {
    fn submit(&mut self, _req: IntuitionRequest) {}
    fn poll(&mut self, _now: Tick) -> Vec<IntuitionResponse> {
        Vec::new()
    }
    fn live(&self) -> bool {
        false
    }
    fn status(&self) -> SourceStatus {
        SourceStatus::default()
    }
}

/// System Two composed from parts. Thinking takes time: a result falls due a number of ticks after it
/// was asked for, fixed by the job id and the seed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OfflineDeliberator {
    seed: u64,
    lang: Lang,
    /// (due tick, result), in the order submitted.
    waiting: Vec<(Tick, DeliberationResult)>,
    done: u64,
}

impl OfflineDeliberator {
    pub fn new(seed: u64, lang: Lang) -> Self {
        Self { seed, lang, waiting: Vec::new(), done: 0 }
    }
}

/// How long a job is thought over: a line or a name about a second, a plan or a lesson a few.
pub(crate) fn thinking_ticks(seed: u64, job: &DeliberationJob) -> Tick {
    let id = job.job_id();
    let r = hash01(seed, (id >> 32) as u32, id as u32, 0x0FF1);
    let (lo, hi) = match job {
        DeliberationJob::Plan { .. } | DeliberationJob::Reflect { .. } => (secs(2.0), secs(5.0)),
        _ => (secs(0.6), secs(2.0)),
    };
    lo + ((hi - lo) as f32 * r) as Tick
}

impl Deliberator for OfflineDeliberator {
    fn submit(&mut self, now: Tick, job: DeliberationJob) {
        let due = now + thinking_ticks(self.seed, &job);
        let result = DeliberationResult {
            job_id: job.job_id(),
            agent: job.agent(),
            provisional: false,
            output: standin::compose(&job, self.lang, self.seed),
            source: MindSource::Template,
            latency_ms: 0,
        };
        self.waiting.push((due, result));
    }

    fn poll(&mut self, now: Tick) -> Vec<DeliberationResult> {
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting).into_iter().partition(|w| w.0 <= now);
        self.waiting = later;
        self.done += due.len() as u64;
        let mut due = due;
        due.sort_by_key(|w| (w.0, w.1.job_id));
        due.into_iter().map(|w| w.1).collect()
    }

    fn live(&self) -> bool {
        false
    }

    fn status(&self) -> SourceStatus {
        SourceStatus { live: false, calls: self.done, ..SourceStatus::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_fall_due_later_and_say_where_they_came_from() {
        let mut s = crate::build_offline(4, Lang::En);
        assert!(!s.s1.live() && !s.s2.live());
        let job = DeliberationJob::Barks { job_id: make_id(AgentId(3), 1), speaker: crate::standin::tests::sheet(3, "listen", "eh", 0.2), tags: vec![BarkTag::Threat], about: None, recent_memories: vec![] };
        let wait = thinking_ticks(4, &job);
        assert!(wait >= secs(0.6) && wait <= secs(2.0));
        s.s2.submit(100, job);
        assert!(s.s2.poll(100).is_empty());
        assert!(s.s2.poll(100 + wait - 1).is_empty());
        let got = s.s2.poll(100 + wait);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].source, got[0].provisional, got[0].agent), (MindSource::Template, false, AgentId(3)));
        assert!(matches!(&got[0].output, DeliberationOutput::Barks { lines } if lines.len() == 3));
        assert!(s.s1.poll(200).is_empty());
    }
}
