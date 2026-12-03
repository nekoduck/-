//! Checks on spoken lines: short, street talk, never a service desk, and not the same thing everyone
//! else says. The registry of lines already accepted for other speakers lives here.

use contract::{AgentId, Lang};
use std::collections::{BTreeSet, VecDeque};

/// The slots a line may carry for the mind to fill in when it is spoken.
pub(crate) const SLOTS: [&str; 3] = ["{nick}", "{habit}", "{thing}"];

/// How much room a kind of line gets.
#[derive(Copy, Clone, PartialEq, Debug)]
pub(crate) enum Room {
    /// A shouted line.
    Bark,
    /// One full sentence: a rumour, a diary line, what is said as a plan closes.
    Sentence,
    /// A street name.
    Name,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub(crate) enum Reject {
    Empty,
    TooLong,
    ServiceTone,
    BadSlot,
    WrongLanguage,
    TooSimilar,
}

/// Phrases of a help desk, an apology form or a model speaking as itself. Lower case.
const SERVICE_EN: [&str; 26] = [
    "how can i help",
    "how may i",
    "i understand",
    "i apologize",
    "i apologise",
    "sorry to hear",
    "for the inconvenience",
    "thank you for",
    "thanks for reaching",
    "certainly",
    "of course!",
    "happy to help",
    "glad to help",
    "glad to assist",
    "assist you",
    "let me know if",
    "feel free",
    "i appreciate",
    "as an ai",
    "is there anything",
    "rest assured",
    "kindly",
    "my pleasure",
    "you're welcome",
    "i'd be happy",
    "please note",
];
const SERVICE_ZH: [&str; 22] = [
    "您", "请问", "很抱歉", "非常抱歉", "抱歉给", "不好意思打扰", "感谢你的", "很高兴", "乐意效劳", "乐意为", "为你服务", "有什么可以", "有什么需要",
    "希望这对", "希望能对", "祝你", "不客气", "理解你的感受", "作为一个", "温馨提示", "欢迎", "请随时",
];

fn is_cjk(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

fn without_slots(text: &str) -> String {
    let mut t = text.to_string();
    for s in SLOTS {
        t = t.replace(s, "");
    }
    t
}

pub(crate) fn has_slot(text: &str) -> bool {
    SLOTS.iter().any(|s| text.contains(s))
}

/// Lower case, letters and digits only: what two lines are compared by.
fn bare(text: &str) -> Vec<char> {
    without_slots(text).chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn too_long(text: &str, lang: Lang, room: Room) -> bool {
    let plain = without_slots(text);
    let chars = plain.chars().filter(|c| !c.is_whitespace()).count();
    let words = plain.split_whitespace().count();
    match (lang, room) {
        (Lang::Zh, Room::Bark) => chars > 26,
        (Lang::Zh, Room::Sentence) => chars > 48,
        (Lang::Zh, Room::Name) => chars > 5,
        (Lang::En, Room::Bark) => words > 16 || chars > 90,
        (Lang::En, Room::Sentence) => words > 30 || chars > 170,
        (Lang::En, Room::Name) => words > 3 || chars > 20,
    }
}

/// Everything that can be judged from the line alone.
pub(crate) fn check(text: &str, lang: Lang, room: Room) -> Result<(), Reject> {
    let plain = without_slots(text);
    if bare(text).is_empty() {
        return Err(Reject::Empty);
    }
    if plain.contains('{') || plain.contains('}') || text.contains('\n') || (room == Room::Name && has_slot(text)) {
        return Err(Reject::BadSlot);
    }
    if too_long(text, lang, room) {
        return Err(Reject::TooLong);
    }
    let lower = plain.to_lowercase();
    let listed: &[&str] = match lang {
        Lang::Zh => &SERVICE_ZH,
        Lang::En => &SERVICE_EN,
    };
    if listed.iter().any(|p| lower.contains(p)) {
        return Err(Reject::ServiceTone);
    }
    let cjk = plain.chars().any(is_cjk);
    if (lang == Lang::Zh) != cjk {
        return Err(Reject::WrongLanguage);
    }
    Ok(())
}

fn grams(chars: &[char]) -> BTreeSet<(char, char)> {
    chars.windows(2).map(|w| (w[0], w[1])).collect()
}

/// 0 = nothing in common, 1 = the same line. Compared on letter pairs, so it works for both languages.
pub(crate) fn similarity(a: &str, b: &str) -> f32 {
    let (x, y) = (bare(a), bare(b));
    if x == y {
        return 1.0;
    }
    let (gx, gy) = (grams(&x), grams(&y));
    let union = gx.union(&gy).count();
    if union == 0 {
        return 0.0;
    }
    gx.intersection(&gy).count() as f32 / union as f32
}

const TOO_SIMILAR: f32 = 0.6;
const REMEMBERED: usize = 800;

/// Lines already accepted, by speaker. A new line must not echo what somebody else already says.
#[derive(Default)]
pub(crate) struct LineRegistry {
    lines: VecDeque<(AgentId, String)>,
}

impl LineRegistry {
    pub(crate) fn echoes_another(&self, speaker: AgentId, text: &str) -> bool {
        self.lines.iter().any(|(who, line)| *who != speaker && similarity(line, text) >= TOO_SIMILAR)
    }

    pub(crate) fn accept(&mut self, speaker: AgentId, text: &str) {
        if self.lines.len() >= REMEMBERED {
            self.lines.pop_front();
        }
        self.lines.push_back((speaker, text.to_string()));
    }

    /// The full check for a line somebody is about to own.
    pub(crate) fn admit(&mut self, speaker: AgentId, text: &str, lang: Lang, room: Room) -> Result<(), Reject> {
        check(text, lang, room)?;
        if self.echoes_another(speaker, text) {
            return Err(Reject::TooSimilar);
        }
        self.accept(speaker, text);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validators_turn_away_what_they_should() {
        assert_eq!(check("再动一下试试。", Lang::Zh, Room::Bark), Ok(()));
        assert_eq!(check("Hand over the {thing}.", Lang::En, Room::Bark), Ok(()));
        assert_eq!(check("  …  ", Lang::Zh, Room::Bark), Err(Reject::Empty));
        assert_eq!(check("我今天从街这头走到街那头又走回来，一路上什么吃的都没找到，真是倒了大霉。", Lang::Zh, Room::Bark), Err(Reject::TooLong));
        assert_eq!(check("I understand how you feel.", Lang::En, Room::Bark), Err(Reject::ServiceTone));
        assert_eq!(check("请问有什么可以效劳的？", Lang::Zh, Room::Bark), Err(Reject::ServiceTone));
        assert_eq!(check("Give me the {item}.", Lang::En, Room::Bark), Err(Reject::BadSlot));
        assert_eq!(check("Back off.", Lang::Zh, Room::Bark), Err(Reject::WrongLanguage));
        assert_eq!(check("{nick}", Lang::En, Room::Name), Err(Reject::Empty));
    }

    #[test]
    fn nobody_gets_another_speakers_line() {
        let mut reg = LineRegistry::default();
        let (a, b) = (AgentId(1), AgentId(2));
        assert_eq!(reg.admit(a, "Don't make me come over there.", Lang::En, Room::Bark), Ok(()));
        assert_eq!(reg.admit(b, "Don't make me come over there!", Lang::En, Room::Bark), Err(Reject::TooSimilar));
        assert_eq!(reg.admit(b, "don't make me come over here", Lang::En, Room::Bark), Err(Reject::TooSimilar));
        assert_eq!(reg.admit(a, "Don't make me come over there.", Lang::En, Room::Bark), Ok(()), "a speaker may repeat themselves");
        assert_eq!(reg.admit(b, "You want to crawl home?", Lang::En, Room::Bark), Ok(()));
        assert!(similarity("滚远点", "再动一下试试") < 0.2);
    }
}
