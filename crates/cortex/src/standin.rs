//! What System Two answers when no model is asked: results composed from parts, labelled `Template`
//! by whoever delivers them. Pure functions of the job, the language and a seed.
//!
//! Plans are put together from means and ends (`plan_for`), lines from voice parts (`barks_for`);
//! there are no whole-sentence templates per situation.

use crate::lines::{self, Room};
use contract::*;

pub(crate) fn compose(job: &DeliberationJob, lang: Lang, seed: u64) -> DeliberationOutput {
    match job {
        DeliberationJob::Plan { job_id, planner, target, dossier, patterns, roster, terrain, history } => {
            DeliberationOutput::Plan(plan_for(*job_id, planner, *target, dossier, patterns, roster, terrain, history, lang, seed))
        }
        DeliberationJob::RumorWording { teller, rumor, subject_known_as, .. } => {
            DeliberationOutput::RumorWording { text: rumor_words(teller, rumor, subject_known_as.as_deref(), lang, seed) }
        }
        DeliberationJob::Nickname { coiner, subject, deeds, .. } => DeliberationOutput::Nickname { name: nickname(coiner, *subject, deeds, lang, seed) },
        DeliberationJob::Barks { speaker, tags, .. } => DeliberationOutput::Barks { lines: barks_for(speaker, tags, lang, seed) },
        DeliberationJob::Reflect { thinker, episodes, blamed, bias, .. } => {
            let (rule, diary) = reflect(thinker, episodes, *blamed, *bias, lang);
            DeliberationOutput::Reflect { rule, diary }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Voice parts
// ---------------------------------------------------------------------------------------------

fn zh(lang: Lang) -> bool {
    lang == Lang::Zh
}

/// Split a line into its body and its closing punctuation.
fn split_end(s: &str) -> (&str, &str) {
    let cut = s.trim_end_matches(|c: char| "。！？…—.!?".contains(c)).len();
    s.split_at(cut)
}

fn trails_off(end: &str) -> bool {
    end.contains('…') || end.contains('—') || end.contains("..")
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Hang the speaker's tic on a line: particles close it, grunts open it.
fn with_tic(line: &str, tic: &str, lang: Lang) -> String {
    let (body, end) = split_end(line);
    if tic.is_empty() || trails_off(end) {
        return line.to_string();
    }
    if zh(lang) {
        if tic.chars().count() >= 2 {
            format!("{}，{}{}", body, tic, if end.is_empty() { "？" } else { end })
        } else if "啊嘛哈呗呐".contains(tic) {
            // Two particles in a row is not how anyone talks.
            if body.ends_with(|c: char| "呢吗吧啊呀啦嘛哈呗呐".contains(c)) {
                return line.to_string();
            }
            format!("{}{}{}", body, tic, end)
        } else {
            format!("{}，{}", tic, line)
        }
    } else if ["heh", "tch", "mm"].contains(&tic) {
        format!("{}. {}", capital(tic), line)
    } else {
        format!("{}, {}{}", body, tic, if tic == "pal" { end } else { "?" })
    }
}

/// Put the speaker's pet phrase beside a line.
fn with_catch(line: &str, catch: &str, lang: Lang) -> String {
    if catch.is_empty() {
        return line.to_string();
    }
    if zh(lang) {
        format!("{}，{}", catch, line)
    } else {
        let (body, end) = split_end(line);
        format!("{}{} {}.", body, if end.is_empty() { "." } else { end }, capital(catch))
    }
}

fn with_oath(line: &str, crude: f32, lang: Lang, pick: u64) -> String {
    let words: [&str; 2] = match (zh(lang), crude >= 0.7) {
        (true, true) => ["他妈的，", "操，"],
        (true, false) => ["妈的，", "靠，"],
        (false, true) => ["Goddamn. ", "Shit. "],
        (false, false) => ["Damn. ", "Hell. "],
    };
    format!("{}{}", words[(pick % 2) as usize], line)
}

/// Keep a dressed-up line only if it still fits in a breath.
fn fits(dressed: String, plain: &str, lang: Lang, room: Room) -> String {
    if lines::check(&dressed, lang, room).is_ok() {
        dressed
    } else {
        plain.to_string()
    }
}

// ---------------------------------------------------------------------------------------------
// Barks
// ---------------------------------------------------------------------------------------------

/// Word stems for one kind of moment: plain ones, and ones that carry a slot.
fn stems(tag: BarkTag, lang: Lang) -> (&'static [&'static str], &'static [&'static str]) {
    use BarkTag::*;
    if zh(lang) {
        match tag {
            Threat => (&["再动一下试试", "别逼我动手", "想躺着回去？", "我数到三"], &["{nick}，再往前一步试试"]),
            Taunt => (&["就这点能耐？", "回去再练两年", "跟挠痒似的", "站都站不稳"], &["{nick}也不过如此"]),
            Fear => (&["别……别过来", "我不想惹事", "离我远点", "有话好说"], &["{nick}来了，快走"]),
            Pain => (&["嘶——", "下手真黑", "我的肋巴骨……", "疼死了"], &[]),
            Regret => (&["早知道不伸这个手", "怪我眼馋", "这回亏大了", "真不该来"], &["就不该碰那{thing}"]),
            Greed => (&["好东西，别动", "这个我要了", "谁先摸到算谁的", "归我了"], &["那{thing}归我"]),
            Suspicion => (&["你想干什么？", "少来这套", "手放我看得见的地方", "又想阴我？"], &["{nick}，你打的什么主意"]),
            Yield => (&["我认了，别打了", "行行行，你赢", "停手，我服", "不打了"], &[]),
            Demand => (&["身上的掏出来", "给我，现在", "别让我说第二遍", "拿来"], &["把{thing}拿来"]),
            Offer => (&["换不换？", "我出这个，你出那个", "各取所需", "谁也不吃亏"], &["拿{thing}换，干不干"]),
            Accept => (&["成", "行，就这么办", "说定了", "可以"], &[]),
            Refuse => (&["不干", "想都别想", "没门", "做梦去吧"], &[]),
            Thanks => (&["记下了", "欠你一回", "这情我领", "够意思"], &[]),
            Warning => (&["后面有人！", "那边不对劲，留神", "别过去", "当心"], &["小心{nick}"]),
            Gossip => (&["跟你说个事", "有人亲眼看见了", "这话别外传", "听说了吗"], &["听说了吗，{nick}{habit}"]),
            Pledge => (&["我说到做到", "这话我撂这儿", "算我一个", "有我在"], &[]),
            Grief => (&["就这么没了……", "不该是他", "昨天还一块吃东西", "……走好"], &[]),
            Reproach => (&["你当时在哪？", "说好的呢？", "我挨打，你看着", "信你一回，够了"], &[]),
            Bored => (&["没劲", "又是一天", "困了", "这街真闷"], &[]),
            Hungry => (&["饿得眼发花", "肚子叫半天了", "谁有吃的", "再不吃要倒了"], &[]),
            Ask => (&["搭把手", "有件事，干不干", "跟我走一趟", "出把力"], &["{nick}的事，算你一份"]),
            Grudge => (&["我记着你呢", "又是你", "那一下我没忘", "账还没算完"], &["{nick}，上回的账没完"]),
            Searching => (&["人呢？", "刚才还在这", "跑哪去了", "躲哪了？"], &["{nick}呢？"]),
            Startled => (&["嗯？！", "什么——", "怎么会", "哪来的？"], &[]),
            Sprung => (&["等你半天了", "上钩了", "果然来了", "一步都没走错"], &["就知道你{habit}"]),
        }
    } else {
        match tag {
            Threat => (&["One more step. Try it.", "Don't make me.", "You want to crawl home?", "I count to three."], &["{nick}. One more step."]),
            Taunt => (&["That all you got?", "Go practice.", "My gran hits harder.", "Can't even stand straight."], &["So that's {nick}. Huh."]),
            Fear => (&["Stay back. Stay back!", "I don't want trouble.", "Keep away from me.", "Easy. Easy now."], &["It's {nick}. Go, go."]),
            Pain => (&["Agh—", "My ribs...", "That one hurt.", "Son of a—"], &[]),
            Regret => (&["Should've left it lying.", "Greedy. Stupid.", "Cost me plenty.", "Never should've come."], &["Should've left that {thing} alone."]),
            Greed => (&["Hands off. Saw it first.", "I'm having that.", "Finders keepers.", "Mine now."], &["That {thing}'s mine."]),
            Suspicion => (&["What are you after?", "Don't try it.", "Hands where I see them.", "Again with the tricks?"], &["What's your game, {nick}?"]),
            Yield => (&["Enough. I'm done.", "Fine, you win.", "Stop. I give.", "No more."], &[]),
            Demand => (&["Empty your pockets.", "Give. Now.", "I won't say it twice.", "Hand it over."], &["Hand over the {thing}."]),
            Offer => (&["Swap?", "Mine for yours.", "Fair trade. Yes or no.", "Nobody loses."], &["Trade you for the {thing}."]),
            Accept => (&["Done.", "Fine by me.", "Deal.", "All right."], &[]),
            Refuse => (&["No.", "Not a chance.", "Forget it.", "Dream on."], &[]),
            Thanks => (&["I'll remember that.", "I owe you one.", "Good of you.", "Won't forget it."], &[]),
            Warning => (&["Behind you!", "Something's off over there.", "Don't go that way.", "Heads up."], &["Watch out for {nick}."]),
            Gossip => (&["Got something for you.", "Somebody saw it happen.", "Keep this quiet.", "You hear the latest?"], &["You hear? {nick} {habit}."]),
            Pledge => (&["My word on it.", "I said it, I'll do it.", "Count me in.", "I'll be there."], &[]),
            Grief => (&["Just like that. Gone.", "Shouldn't have been him.", "We ate together yesterday.", "...Rest easy."], &[]),
            Reproach => (&["Where were you?", "You said you'd come.", "I took the beating. You watched.", "Trusted you once. Enough."], &[]),
            Bored => (&["Nothing doing.", "Another day.", "I'm beat.", "Dead street."], &[]),
            Hungry => (&["So hungry I'm seeing spots.", "Belly's been growling all day.", "Anybody got food?", "I eat soon or I drop."], &[]),
            Ask => (&["Give me a hand.", "Got a job. You in?", "Walk with me.", "Need your arm on this."], &["It's about {nick}. You in?"]),
            Grudge => (&["I remember you.", "You again.", "Haven't forgot that hit.", "We're not square."], &["{nick}. We're not square."]),
            Searching => (&["Where'd he go?", "He was right here.", "Where are you hiding?", "Gone? How?"], &["Where's {nick}?"]),
            Startled => (&["Huh?!", "What the—", "How—", "Where'd that come from?"], &[]),
            Sprung => (&["Been waiting on you.", "Took the bait.", "Right on time.", "Not one step wrong."], &["Knew it. {nick} {habit}."]),
        }
    }
}

/// Moments in which a foul mouth shows.
fn rough(tag: BarkTag) -> bool {
    use BarkTag::*;
    matches!(tag, Threat | Taunt | Pain | Regret | Suspicion | Demand | Refuse | Reproach | Grudge | Startled | Hungry | Searching | Sprung)
}

/// Dress a stem in one of the speaker's own parts. Which part changes from line to line: a quiet
/// person leaves more lines bare, a talker leans on the pet phrase, a foul mouth swears. This varies
/// wording only; nothing anyone does is chosen here.
fn dress(stem: &str, v: &Voice, rough: bool, lang: Lang, h: u64) -> String {
    // A grunt or a sentence that trails off takes no ornament.
    if trails_off(split_end(stem).1) {
        return stem.to_string();
    }
    let weights = [
        if v.tic.is_empty() { 0.0 } else { 3.0 },
        if v.catchphrase.is_empty() { 0.0 } else { 1.0 + 3.0 * v.talkative },
        if rough && v.crude >= 0.4 { 4.0 * v.crude } else { 0.0 },
        3.0 * (1.0 - v.talkative),
    ];
    let mut r = (h >> 40) as f32 / (1u64 << 24) as f32 * weights.iter().sum::<f32>();
    let mut pick = weights.len() - 1;
    for (i, w) in weights.iter().enumerate() {
        if r < *w {
            pick = i;
            break;
        }
        r -= w;
    }
    match pick {
        0 => with_tic(stem, &v.tic, lang),
        1 => with_catch(stem, &v.catchphrase, lang),
        2 => with_oath(stem, v.crude, lang, h),
        _ => stem.to_string(),
    }
}

/// Three lines per moment in this person's voice. The first two never carry a slot, so there is
/// always something to say; which stems a person uses and how they are dressed differs from speaker
/// to speaker.
pub(crate) fn barks_for(speaker: &PersonaSheet, tags: &[BarkTag], lang: Lang, seed: u64) -> Vec<(BarkTag, String)> {
    let mut out = Vec::with_capacity(tags.len() * 3);
    for tag in tags {
        let (plain, slotted) = stems(*tag, lang);
        let h = hash4(seed, speaker.agent.0, *tag as u32, 0xBA2C);
        let n = plain.len() as u64;
        let first = h % n;
        let second = (first + 1 + (h >> 8) % (n - 1)) % n;
        let third = (0..n).find(|i| *i != first && *i != second).unwrap_or(first);
        // The third line names a person, a habit or a thing where the moment has such a stem.
        let last = if slotted.is_empty() { plain[third as usize] } else { slotted[((h >> 24) % slotted.len() as u64) as usize] };
        for (i, stem) in [plain[first as usize], plain[second as usize], last].into_iter().enumerate() {
            let dressed = dress(stem, &speaker.voice, rough(*tag), lang, hash4(seed, speaker.agent.0, (*tag as u32) * 4 + i as u32, 0xD2E5));
            out.push((*tag, fits(dressed, stem, lang, Room::Bark)));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Rumour wording and names
// ---------------------------------------------------------------------------------------------

pub(crate) fn rumor_words(teller: &PersonaSheet, rumor: &Rumor, subject_known_as: Option<&str>, lang: Lang, seed: u64) -> String {
    let who = subject_known_as.unwrap_or(if zh(lang) { "那个人" } else { "that one" });
    let claim = claim_words(who, &rumor.claim, lang);
    let h = hash4(seed, teller.agent.0, rumor.subject.0, 0x2A07);
    let lead = match (rumor.firsthand, rumor.said_to_come_from, zh(lang)) {
        (true, _, true) => ["我亲眼看见的，", "我就在边上，"][(h % 2) as usize],
        (true, _, false) => ["Saw it myself: ", "I was right there: "][(h % 2) as usize],
        (false, Some(HEARSAY), true) => ["都在传，", "街上都这么说，"][(h % 2) as usize],
        (false, Some(HEARSAY), false) => ["Word is, ", "Everybody's saying it: "][(h % 2) as usize],
        (false, Some(_), true) => ["有人跟我说，", "我听来的，"][(h % 2) as usize],
        (false, Some(_), false) => ["Somebody told me, ", "Way I heard it, "][(h % 2) as usize],
        (false, None, _) => "",
    };
    let tail = match (rumor.strength >= 0.75, rumor.strength <= 0.3, zh(lang)) {
        (true, _, true) => "，千真万确",
        (true, _, false) => ". No mistake",
        (_, true, true) => "，也不知真假",
        (_, true, false) => ". Could be just talk",
        _ => "",
    };
    let plain = format!("{}{}{}{}", lead, claim, tail, if zh(lang) { "。" } else { "." });
    let dressed = if teller.voice.talkative >= 0.5 { with_catch(&plain, &teller.voice.catchphrase, lang) } else { with_tic(&plain, &teller.voice.tic, lang) };
    fits(dressed, &plain, lang, Room::Sentence)
}

/// What a deed gets a person called, two ways each.
fn epithets(kind: DeedKind, lang: Lang) -> [&'static str; 2] {
    use DeedKind::*;
    if zh(lang) {
        match kind {
            Beat => ["铁拳", "狠手"],
            Killed => ["阎王", "黑手"],
            Spared => ["留一手", "活菩萨"],
            Robbed => ["扒皮", "刮地风"],
            Fed => ["散饭的", "大方鬼"],
            Paid => ["散财的", "漏勺"],
            SmashedMachine => ["砸罐的", "拆机的"],
            BrokeWord => ["变卦的", "两张嘴"],
            KeptWord => ["一口钉", "板上钉"],
            Tricked => ["狐狸", "鬼点子"],
            Ran => ["飞毛腿", "兔子"],
            StoodBy => ["看客", "木桩"],
            Warned => ["哨子", "报信的"],
        }
    } else {
        match kind {
            Beat => ["Knuckles", "Hammer"],
            Killed => ["Reaper", "Gravedigger"],
            Spared => ["Mercy", "Soft Hand"],
            Robbed => ["Magpie", "Picker"],
            Fed => ["Breadhand", "Ladle"],
            Paid => ["Coins", "Sieve"],
            SmashedMachine => ["Smasher", "Can-Opener"],
            BrokeWord => ["Weathervane", "Two-Tongue"],
            KeptWord => ["Ironword", "Nailed-Down"],
            Tricked => ["Fox", "Sly"],
            Ran => ["Rabbit", "Heels"],
            StoodBy => ["Bystander", "Fencepost"],
            Warned => ["Whistle", "Crow"],
        }
    }
}

const DEEDS: [DeedKind; 13] = [
    DeedKind::Killed,
    DeedKind::Robbed,
    DeedKind::SmashedMachine,
    DeedKind::Tricked,
    DeedKind::BrokeWord,
    DeedKind::Beat,
    DeedKind::Ran,
    DeedKind::Fed,
    DeedKind::Paid,
    DeedKind::Spared,
    DeedKind::KeptWord,
    DeedKind::StoodBy,
    DeedKind::Warned,
];

/// A street name from what is said about someone: the deed most told of names them (the graver one
/// on a tie), and two coiners need not land on the same word.
pub(crate) fn nickname(coiner: &PersonaSheet, subject: AgentId, deeds: &[String], lang: Lang, seed: u64) -> String {
    let h = hash4(seed, coiner.agent.0, subject.0, 0x71C4);
    // The deed list is in the coiner's own words; the shared vocabulary is how it is read back.
    let told = |k: DeedKind| deeds.iter().filter(|d| d.contains(deed_words(k, Lang::Zh)) || d.contains(deed_words(k, Lang::En))).count();
    let mut best: Option<(usize, DeedKind)> = None;
    for kind in DEEDS {
        let n = told(kind);
        if n > 0 && best.is_none_or(|b| n > b.0) {
            best = Some((n, kind));
        }
    }
    match best {
        Some((_, kind)) => epithets(kind, lang)[(h % 2) as usize].to_string(),
        None if zh(lang) => ["生面孔", "那一位", "闷葫芦"][(h % 3) as usize].to_string(),
        None => ["Newface", "Shadow", "Nobody"][(h % 3) as usize].to_string(),
    }
}

// ---------------------------------------------------------------------------------------------
// Reflection
// ---------------------------------------------------------------------------------------------

/// Which way a person turns a bad day into a rule.
#[derive(Copy, Clone, PartialEq)]
enum Lesson {
    /// Keep away, look first.
    Avoid,
    /// Get the blow in first.
    Strike,
    /// Do not face it alone.
    Gather,
}

fn lesson_of(traits: &[String]) -> Lesson {
    for t in traits {
        match t.as_str() {
            "reckless" | "hot-headed" => return Lesson::Strike,
            "seeks company" | "stands by people" => return Lesson::Gather,
            "cautious" | "cool-headed" | "keeps to themselves" => return Lesson::Avoid,
            _ => {}
        }
    }
    Lesson::Avoid
}

/// One rule and one muttered sentence from a lapse and whoever is blamed for it. The lapse says what
/// the rule is about; the person's own bent says which way it points.
pub(crate) fn reflect(thinker: &PersonaSheet, episodes: &[String], blamed: Option<AgentId>, bias: Option<Bias>, lang: Lang) -> (LearnedRule, String) {
    use IntentKind as K;
    use Verdict::{Forbids, Wants};
    let lesson = lesson_of(&thinker.traits);
    let has_foe = blamed.is_some() && !matches!(bias, Some(Bias::Paranoia | Bias::StaleBelief));
    let (option, value, effect) = match (lesson, has_foe) {
        (Lesson::Strike, true) => (K::Attack, Value::Survive, Wants),
        (Lesson::Gather, true) => (K::CallHelp, Value::Survive, Wants),
        _ => match bias {
            Some(Bias::Covet) => (K::Fetch, Value::Survive, Forbids),
            Some(Bias::SunkCost) => (K::Attack, Value::Survive, Forbids),
            Some(Bias::Paranoia) => (K::Watch, Value::Bond, Wants),
            Some(Bias::Overconfidence) => (K::Hold, Value::Survive, Wants),
            Some(Bias::StaleBelief) => (K::Watch, Value::Survive, Wants),
            Some(Bias::Tilt) => (K::Flee, Value::Survive, Wants),
            Some(Bias::Superstition) => (K::Approach, Value::Survive, Forbids),
            None => (K::Watch, Value::Survive, Wants),
        },
    };
    // Circumstances the episodes themselves mention become part of the rule: this is how a wet night
    // turns into a rule about rain.
    let mut when: Vec<CtxAtom> = [CtxAtom::Rain, CtxAtom::Night, CtxAtom::Dawn]
        .into_iter()
        .filter(|c| episodes.iter().any(|e| e.contains(told_as(*c, Lang::Zh)) || e.contains(told_as(*c, Lang::En))))
        .collect();
    when.truncate(2);
    let about = if has_foe { blamed } else { None };
    let rule = LearnedRule { when, about, option, value, effect, strength: if bias.is_some() { 0.6 } else { 0.45 }, source: RuleSource::Reflection };

    let what = match (bias, zh(lang)) {
        (Some(Bias::Covet), true) => "眼馋那一下，差点搭上自己",
        (Some(Bias::SunkCost), true) => "早该收手，硬撑什么",
        (Some(Bias::Paranoia), true) => "看谁都像要害我，结果打错了人",
        (Some(Bias::Overconfidence), true) => "太小看人了",
        (Some(Bias::StaleBelief), true) => "人早不在那了，我还冲着空处使劲",
        (Some(Bias::Tilt), true) => "血一上头，什么都忘了",
        (Some(Bias::Superstition), true) => "那种时候就不该出门",
        (None, true) => "这回吃了亏",
        (Some(Bias::Covet), false) => "Eyes on the prize and I never saw it coming",
        (Some(Bias::SunkCost), false) => "Should've walked away sooner",
        (Some(Bias::Paranoia), false) => "Saw knives everywhere and hit the wrong one",
        (Some(Bias::Overconfidence), false) => "Took them too lightly",
        (Some(Bias::StaleBelief), false) => "Swung at where they used to be",
        (Some(Bias::Tilt), false) => "Blood up, sense gone",
        (Some(Bias::Superstition), false) => "Shouldn't have been out on a day like that",
        (None, false) => "That one cost me",
    };
    let next = match (lesson, has_foe, zh(lang)) {
        (Lesson::Strike, true, true) => "下回我先动手",
        (Lesson::Gather, true, true) => "下回先喊人",
        (_, _, true) => "往后先看清再动",
        (Lesson::Strike, true, false) => "Next time I hit first",
        (Lesson::Gather, true, false) => "Next time I shout for the others",
        (_, _, false) => "Next time I look first",
    };
    let plain = if zh(lang) { format!("{}。{}。", what, next) } else { format!("{}. {}.", what, next) };
    let diary = fits(with_tic(&plain, &thinker.voice.tic, lang), &plain, lang, Room::Sentence);
    (rule, diary)
}

/// How an episode mentions the weather or the hour (narrower than `ctx_words`, to match plain telling).
fn told_as(c: CtxAtom, lang: Lang) -> &'static str {
    match (c, zh(lang)) {
        (CtxAtom::Rain, true) => "雨",
        (CtxAtom::Night, true) => "夜",
        (CtxAtom::Dawn, true) => "天一亮",
        (CtxAtom::Rain, false) => "rain",
        (CtxAtom::Night, false) => "night",
        _ => "at dawn",
    }
}

// ---------------------------------------------------------------------------------------------
// Plans: means and ends
// ---------------------------------------------------------------------------------------------

/// The moment a habit leaves its owner open, and so when those waiting should move.
fn opening(does: ActAtom) -> Option<Trigger> {
    use Doing::*;
    let at = |d| Some(Trigger::Expect(d));
    match does {
        // Taking anything means bending for it; so does going through a fallen body.
        ActAtom::Takes(_) | ActAtom::Does(Bending) | ActAtom::Did(DeedKind::Robbed) => at(Bending),
        ActAtom::Does(Airborne) => at(Airborne),
        ActAtom::Does(Eating) => at(Eating),
        ActAtom::Does(Resting) => at(Resting),
        // The long wind-up of a heavy blow, as when breaking a machine open.
        ActAtom::Does(WindingUpHeavy) | ActAtom::Did(DeedKind::SmashedMachine) => at(WindingUpHeavy),
        // A mouth that is busy cannot strike.
        ActAtom::Does(Talking) | ActAtom::Said(_) => at(Talking),
        // Someone who always swings first is open while the swing recovers.
        ActAtom::Does(WindingUp | Striking | Recovering) | ActAtom::Strikes(_) => at(Striking),
        // Runners and turtles have no open moment: they are closed in on instead.
        ActAtom::Does(Running | Guarding) | ActAtom::Did(DeedKind::Ran) => Some(Trigger::TargetEngaged),
        _ => None,
    }
}

/// How those who strike must stand for a given opening.
#[derive(Copy, Clone, PartialEq)]
enum Stance {
    /// In reach but out of sight until the moment comes.
    Hidden,
    /// In plain view, grounded, guard up.
    Braced,
    /// Around both sides.
    Closing,
}

fn stance(arm: Trigger) -> Stance {
    match arm {
        Trigger::Expect(Doing::Airborne | Doing::Striking) => Stance::Braced,
        Trigger::Expect(_) => Stance::Hidden,
        _ => Stance::Closing,
    }
}

/// The places a planner knows, read back from their own notes.
struct Ground<'a> {
    notes: &'a [TerrainNote],
}

impl Ground<'_> {
    fn of_kind(&self, kind: FixtureKind) -> Vec<FixtureId> {
        self.notes
            .iter()
            .filter(|n| n.what.contains(fixture_name(kind, Lang::Zh)) || n.what.to_lowercase().contains(fixture_name(kind, Lang::En)))
            .map(|n| n.fixture)
            .collect()
    }
    fn any(&self) -> Option<FixtureId> {
        self.notes.first().map(|n| n.fixture)
    }
    fn block(&self) -> u8 {
        let named = |n: &TerrainNote, b: u8| n.what.contains(&ctx_words(CtxAtom::Block(b), Lang::Zh)) || n.what.contains(&ctx_words(CtxAtom::Block(b), Lang::En));
        self.notes.first().and_then(|n| (0..N_BLOCKS).find(|b| named(n, *b))).unwrap_or(0)
    }
}

/// A part one of the crew can play, with their own ten verbs, to bring one circumstance about.
/// `None` means it cannot be made to happen and has to be waited for.
fn means(atom: CtxAtom, ground: &Ground, hide: Option<FixtureId>) -> Option<Role> {
    match atom {
        // A thing lying in view: somebody puts one down, close to where the others wait.
        // The same goes for a thing in their hand: leave one where they will find it.
        CtxAtom::ItemInView(item) | CtxAtom::Holding(item) => hide.or(ground.any()).map(|near| Role::PlaceBait { item, near }),
        // A place that hands things out: somebody gets there first.
        CtxAtom::NearFixture(k @ (FixtureKind::Vending | FixtureKind::Dumpster | FixtureKind::ClinicBox)) => {
            ground.of_kind(k).first().map(|at| Role::Deny { at: *at })
        }
        // Being asked for something: somebody goes and asks.
        CtxAtom::Asked => Some(Role::Parley { offer: Good::Nothing, want: Good::Cash(0) }),
        // A fight that seems to be going their way, or against them: somebody hits and backs off.
        CtxAtom::Tide(Tide::Winning | Tide::Losing) => Some(Role::Harass),
        // People standing about: somebody stands about.
        CtxAtom::Company(Company::Few | Company::Crowd) => ground.any().map(|at| Role::HoldGround { at }),
        _ => None,
    }
}

/// Parts for one believed habit, or `None` if this crew on this ground cannot use it.
fn parts_for(p: &Pattern, crew: &[AgentId], ground: &Ground) -> Option<(Trigger, Vec<(AgentId, Role)>)> {
    let arm = opening(p.does)?;
    let stance = stance(arm);
    let doorways = ground.of_kind(FixtureKind::Doorway);
    let hide = if stance == Stance::Hidden { doorways.first().copied() } else { None };

    // Circumstances the habit needs: the ones believed, plus what the act itself implies.
    let mut needs: Vec<CtxAtom> = p.when.clone();
    if let ActAtom::Takes(k) = p.does {
        if !needs.iter().any(|c| matches!(c, CtxAtom::ItemInView(_))) {
            needs.push(CtxAtom::ItemInView(k));
        }
    }
    if matches!(p.does, ActAtom::Said(_) | ActAtom::Does(Doing::Talking)) && !needs.contains(&CtxAtom::Asked) {
        needs.push(CtxAtom::Asked);
    }
    let mut makers: Vec<Role> = Vec::new();
    for atom in needs {
        if let Some(role) = means(atom, ground, hide) {
            if !makers.iter().any(|r| r.kind() == role.kind()) {
                makers.push(role);
            }
        }
    }
    // Somebody must be left over to strike once the scene is set.
    if crew.len() < makers.len() + 1 {
        return None;
    }

    let alone = p.when.contains(&CtxAtom::Company(Company::Alone));
    let mut free_doorways = doorways.into_iter();
    let mut side = -1i8;
    let mut striker = |first: bool| -> Option<Role> {
        match stance {
            Stance::Hidden => match free_doorways.next() {
                Some(at) => Some(Role::WaitHidden { at, trigger: arm }),
                // Nowhere left to hide: come from behind instead, unless the habit only shows when they think they are alone.
                None if alone && !first => None,
                None => {
                    side = -side;
                    Some(Role::Flank { side })
                }
            },
            Stance::Braced if first => Some(Role::Brace),
            Stance::Closing if first => Some(Role::Harass),
            _ => {
                side = -side;
                Some(Role::Flank { side })
            }
        }
    };

    let mut people = crew.iter().copied();
    let mut out: Vec<(AgentId, Role)> = Vec::new();
    // The one with the grievance takes the blow for themselves; the scene-setting goes to the others.
    out.push((people.next()?, striker(true)?));
    for role in makers {
        out.push((people.next()?, role));
    }
    for who in people {
        if let Some(role) = striker(false) {
            out.push((who, role));
        }
    }
    // Waiting for someone to rest means someone has to watch for it.
    if arm == Trigger::Expect(Doing::Resting) && out.len() >= 2 {
        let last = out.len() - 1;
        out[last].1 = Role::Lookout { block: ground.block(), side: 1 };
    }
    Some((arm, out))
}

/// Who the planner says they had it from, if the dossier says so in so many words.
fn informant(dossier: &[String], roster: &[RosterEntry]) -> Option<String> {
    const SAID: [&str; 6] = ["说", " says", " said", " told", " reckons", " swears"];
    for line in dossier {
        if let Some(r) = roster.iter().find(|r| !r.name.is_empty() && SAID.iter().any(|m| line.contains(&format!("{}{}", r.name, m)))) {
            return Some(r.name.clone());
        }
        if let Some(rest) = line.strip_prefix('听') {
            if let Some((name, _)) = rest.split_once('说') {
                if (1..=4).contains(&name.chars().count()) && name != "人" {
                    return Some(name.to_string());
                }
            }
        }
        for marker in ["heard from ", "Heard from ", "heard it from ", "Heard it from "] {
            if let Some(rest) = line.split(marker).nth(1) {
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '-').collect();
                if !name.is_empty() {
                    return Some(name);
                }
            }
        }
    }
    None
}

/// What the planner says as it closes: the habit in the shared words, and where they had it from.
pub(crate) fn plan_line(planner: &PersonaSheet, exploits: Option<&Pattern>, dossier: &[String], roster: &[RosterEntry], lang: Lang, seed: u64) -> String {
    let h = hash4(seed, planner.agent.0, 0, 0x91A7);
    let from = informant(dossier, roster);
    let plain = match (exploits, zh(lang)) {
        (Some(p), true) => {
            let habit = pattern_words(p, lang);
            let lead = ["就知道你", "早料到你", "你果然"][(h % 3) as usize];
            match &from {
                Some(name) => format!("{}{}——{}早说过。", lead, habit, name),
                None => format!("{}{}。", lead, habit),
            }
        }
        (Some(p), false) => {
            let habit = pattern_words(p, lang);
            let lead = ["Knew it", "Same as ever", "Every time"][(h % 3) as usize];
            match &from {
                Some(name) => format!("{}: {}. {} called it.", lead, habit, name),
                None => format!("{}: {}.", lead, habit),
            }
        }
        (None, true) => ["等你半天了。", "这回人齐了。", "你走不脱了。"][(h % 3) as usize].to_string(),
        (None, false) => ["Been waiting on you.", "All here this time.", "Nowhere to go now."][(h % 3) as usize].to_string(),
    };
    fits(with_catch(&plain, &planner.voice.catchphrase, lang), &plain, lang, Room::Sentence)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_for(
    job_id: u64,
    planner: &PersonaSheet,
    target: AgentId,
    dossier: &[String],
    patterns: &[(Pattern, f32)],
    roster: &[RosterEntry],
    terrain: &[TerrainNote],
    history: &[PlanMemory],
    lang: Lang,
    seed: u64,
) -> Plan {
    let mut crew = vec![planner.agent];
    for r in roster {
        if r.agent != target && !crew.contains(&r.agent) {
            crew.push(r.agent);
        }
    }
    let ground = Ground { notes: terrain };
    // Strongest belief first, but a habit already played on is left for last: they may have learned.
    let used = |p: &Pattern| history.iter().any(|h| h.exploited.as_ref() == Some(p));
    let fresh = patterns.iter().filter(|(p, _)| !used(p));
    let stale = patterns.iter().filter(|(p, _)| used(p));
    let built = fresh.chain(stale).find_map(|(p, _)| parts_for(p, &crew, &ground).map(|(arm, parts)| (p.clone(), arm, parts)));
    let (exploits, arm, assignments) = match built {
        Some((p, arm, parts)) => (Some(p), arm, parts),
        // Nothing known to build on: numbers and both sides.
        None => {
            let mut side = 1i8;
            let parts = crew
                .iter()
                .enumerate()
                .map(|(i, who)| {
                    side = -side;
                    (*who, if i == 0 { Role::Harass } else { Role::Flank { side } })
                })
                .collect();
            (None, Trigger::TargetEngaged, parts)
        }
    };
    let line = plan_line(planner, exploits.as_ref(), dossier, roster, lang, seed);
    Plan { id: job_id, planner: planner.agent, target, exploits, arm, assignments, line }
}

/// The fixtures a planner's notes call doorways: the only places anyone can wait unseen.
pub(crate) fn doorways(terrain: &[TerrainNote]) -> Vec<FixtureId> {
    Ground { notes: terrain }.of_kind(FixtureKind::Doorway)
}

/// Words for a lapse, for the model that is asked to reflect on one.
pub(crate) fn bias_words(b: Bias) -> &'static str {
    match b {
        Bias::Covet => "eyes caught by something wanted, blind to the rest for a moment",
        Bias::SunkCost => "too much already put in to walk away",
        Bias::Paranoia => "fooled once, then reading threat into everything",
        Bias::Overconfidence => "won too easily before, guard down",
        Bias::StaleBelief => "acted on where things were, not where they are",
        Bias::Tilt => "hot blood: getting even mattered more than getting hurt",
        Bias::Superstition => "dread of a circumstance that once went badly",
    }
}

/// One slot-free line for a moment, in this person's voice: what a patched-up bank falls back on.
pub(crate) fn plain_bark(speaker: &PersonaSheet, tag: BarkTag, lang: Lang, seed: u64) -> String {
    barks_for(speaker, &[tag], lang, seed).swap_remove(0).1
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sheet(id: u32, catch: &str, tic: &str, crude: f32) -> PersonaSheet {
        PersonaSheet {
            agent: AgentId(id),
            name: format!("n{id}"),
            body: BodyType::Medium,
            traits: vec!["cautious".into()],
            leanings: vec![],
            voice: Voice { talkative: 0.6, crude, catchphrase: catch.into(), tic: tic.into(), manner: "blunt, short words only".into() },
        }
    }

    #[test]
    fn a_bait_taker_gets_bait_and_someone_behind_a_door() {
        for lang in [Lang::En, Lang::Zh] {
            let DeliberationOutput::Plan(plan) = compose(&crate::sample::plan_job(lang), lang, 1) else { panic!("not a plan") };
            assert_eq!(plan.arm, Trigger::Expect(Doing::Bending));
            assert!(plan.exploits.is_some());
            let roles: Vec<&Role> = plan.assignments.iter().map(|a| &a.1).collect();
            assert!(roles.contains(&&Role::PlaceBait { item: ItemKind::Pipe, near: FixtureId(4) }), "{roles:?}");
            assert!(roles.contains(&&Role::WaitHidden { at: FixtureId(4), trigger: Trigger::Expect(Doing::Bending) }), "{roles:?}");
            assert!(roles.contains(&&Role::WaitHidden { at: FixtureId(6), trigger: Trigger::Expect(Doing::Bending) }), "{roles:?}");
            // The planner strikes; nobody is given two parts; the target is given none.
            assert_eq!(plan.assignments[0].0, AgentId(5));
            assert_eq!(plan.assignments.len(), 3);
            assert!(plan.line.contains(if lang == Lang::Zh { "阿鬼" } else { "Spook" }), "{}", plan.line);
            assert!(plan.line.contains(&pattern_words(plan.exploits.as_ref().unwrap(), lang)), "{}", plan.line);
        }
    }

    #[test]
    fn other_habits_compose_other_plans() {
        let plan = |p: Pattern| {
            let DeliberationJob::Plan { planner, roster, terrain, .. } = crate::sample::plan_job(Lang::En) else { unreachable!() };
            plan_for(1, &planner, AgentId(0), &[], &[(p, 0.9)], &roster, &terrain, &[], Lang::En, 1)
        };
        // Jumps in at first contact: stand grounded, the rest come round.
        let jump = plan(Pattern { when: vec![CtxAtom::Tide(Tide::Opening)], does: ActAtom::Does(Doing::Airborne) });
        assert_eq!(jump.arm, Trigger::Expect(Doing::Airborne));
        assert_eq!(jump.assignments[0].1, Role::Brace);
        // Comes to the machine at dawn for food: get there first, bait, and wait.
        let dawn = plan(Pattern { when: vec![CtxAtom::Dawn, CtxAtom::NearFixture(FixtureKind::Vending)], does: ActAtom::Takes(ItemKind::Food) });
        assert!(dawn.assignments.iter().any(|a| a.1 == Role::Deny { at: FixtureId(3) }), "{:?}", dawn.assignments);
        // Nothing to exploit in a kept word: fall back on numbers.
        let none = plan(Pattern { when: vec![], does: ActAtom::Did(DeedKind::KeptWord) });
        assert!(none.exploits.is_none() && none.arm == Trigger::TargetEngaged);
    }

    #[test]
    fn two_voices_rarely_share_a_line_and_every_line_is_sayable() {
        for lang in [Lang::Zh, Lang::En] {
            let (a, b) = if lang == Lang::Zh { (sheet(1, "我跟你讲", "啊", 0.9), sheet(2, "走着瞧", "哼", 0.1)) } else { (sheet(1, "listen", "eh", 0.9), sheet(2, "bet on it", "tch", 0.1)) };
            let la = barks_for(&a, &BarkTag::ALL, lang, 3);
            let lb = barks_for(&b, &BarkTag::ALL, lang, 3);
            assert_eq!(la.len(), 75);
            for (tag, text) in la.iter().chain(lb.iter()) {
                assert_eq!(lines::check(text, lang, Room::Bark), Ok(()), "{tag:?} {text}");
            }
            for tag in BarkTag::ALL {
                assert!(!lines::has_slot(&la.iter().find(|l| l.0 == tag).unwrap().1));
            }
            let shared = la.iter().filter(|l| lb.iter().any(|m| m.1 == l.1)).count();
            assert!(shared <= 7, "{shared} shared lines in {lang:?}");
        }
    }

    #[test]
    fn the_same_lapse_teaches_different_people_different_things() {
        let mut bold = sheet(1, "", "", 0.0);
        bold.traits = vec!["reckless".into()];
        let timid = sheet(2, "", "", 0.0);
        let ep = vec!["was knocked down by Brick, in the rain".to_string()];
        let (r1, _) = reflect(&bold, &ep, Some(AgentId(9)), Some(Bias::Covet), Lang::En);
        let (r2, d2) = reflect(&timid, &ep, Some(AgentId(9)), Some(Bias::Covet), Lang::En);
        assert_eq!((r1.option, r1.effect, r1.about), (IntentKind::Attack, Verdict::Wants, Some(AgentId(9))));
        assert_eq!((r2.option, r2.effect, r2.about), (IntentKind::Fetch, Verdict::Forbids, Some(AgentId(9))));
        assert_eq!(r2.when, vec![CtxAtom::Rain]);
        assert_eq!(r2.source, RuleSource::Reflection);
        assert!(lines::check(&d2, Lang::En, Room::Sentence).is_ok());
    }

    #[test]
    fn names_and_rumours_come_from_the_shared_words() {
        let s = sheet(4, "讲真的", "呗", 0.3);
        let deeds = vec![claim_words("阿彪", &Claim::Deed { kind: DeedKind::SmashedMachine, count: 2, block: 1 }, Lang::Zh)];
        let name = nickname(&s, AgentId(0), &deeds, Lang::Zh, 5);
        assert!(epithets(DeedKind::SmashedMachine, Lang::Zh).contains(&name.as_str()));
        assert!(lines::check(&name, Lang::Zh, Room::Name).is_ok());
        let rumor = Rumor { subject: AgentId(0), claim: Claim::IsWeak, strength: 0.9, firsthand: false, said_to_come_from: Some(HEARSAY) };
        let text = rumor_words(&s, &rumor, Some("生面孔"), Lang::Zh, 5);
        assert!(text.contains(&claim_words("生面孔", &Claim::IsWeak, Lang::Zh)), "{text}");
    }
}
