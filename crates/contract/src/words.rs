//! Plain words for the shared vocabulary, in both languages. One place, so that the HUD, the stand-in
//! lines and the briefs all describe a thing the same way. No word here names an institution.

use crate::action::*;
use crate::brain::Lang;
use crate::percept::*;
use crate::probe::*;
use crate::social::*;

pub fn item_name(k: ItemKind, lang: Lang) -> &'static str {
    match (k, lang) {
        (ItemKind::Food, Lang::Zh) => "吃的",
        (ItemKind::Scraps, Lang::Zh) => "残渣",
        (ItemKind::Medkit, Lang::Zh) => "药",
        (ItemKind::Cash, Lang::Zh) => "钱",
        (ItemKind::Pipe, Lang::Zh) => "铁管",
        (ItemKind::Bat, Lang::Zh) => "球棒",
        (ItemKind::Key, Lang::Zh) => "钥匙",
        (ItemKind::Food, Lang::En) => "food",
        (ItemKind::Scraps, Lang::En) => "scraps",
        (ItemKind::Medkit, Lang::En) => "medkit",
        (ItemKind::Cash, Lang::En) => "cash",
        (ItemKind::Pipe, Lang::En) => "pipe",
        (ItemKind::Bat, Lang::En) => "bat",
        (ItemKind::Key, Lang::En) => "key",
    }
}

pub fn fixture_name(k: FixtureKind, lang: Lang) -> &'static str {
    match (k, lang) {
        (FixtureKind::Vending, Lang::Zh) => "售货机",
        (FixtureKind::Dumpster, Lang::Zh) => "垃圾箱",
        (FixtureKind::ClinicBox, Lang::Zh) => "诊所箱",
        (FixtureKind::Doorway, Lang::Zh) => "门洞",
        (FixtureKind::Stash, Lang::Zh) => "储物箱",
        (FixtureKind::Gate, Lang::Zh) => "闸门",
        (FixtureKind::Vending, Lang::En) => "vending machine",
        (FixtureKind::Dumpster, Lang::En) => "dumpster",
        (FixtureKind::ClinicBox, Lang::En) => "clinic box",
        (FixtureKind::Doorway, Lang::En) => "doorway",
        (FixtureKind::Stash, Lang::En) => "lockbox",
        (FixtureKind::Gate, Lang::En) => "gate",
    }
}

pub fn good_words(g: Good, lang: Lang) -> String {
    match (g, lang) {
        (Good::Items { kind, n }, Lang::Zh) if n <= 1 => item_name(kind, lang).to_string(),
        (Good::Items { kind, n }, Lang::Zh) => format!("{}份{}", n, item_name(kind, lang)),
        (Good::Items { kind, n }, Lang::En) if n <= 1 => item_name(kind, lang).to_string(),
        (Good::Items { kind, n }, Lang::En) => format!("{} {}", n, item_name(kind, lang)),
        (Good::Cash(0), Lang::Zh) => "钱".to_string(),
        (Good::Cash(n), Lang::Zh) => format!("{}块钱", n),
        (Good::Cash(0), Lang::En) => "money".to_string(),
        (Good::Cash(n), Lang::En) => format!("{} coins", n),
        (Good::News, Lang::Zh) => "消息".to_string(),
        (Good::News, Lang::En) => "news".to_string(),
        (Good::Nothing, Lang::Zh) => "不要东西".to_string(),
        (Good::Nothing, Lang::En) => "nothing".to_string(),
    }
}

/// The one-character (or one-word) caption drawn beside a face icon.
pub fn expression_glyph(e: Expression, lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => match e {
            Expression::Covet => "贪",
            Expression::Fear => "怕",
            Expression::Rage => "怒",
            Expression::Suspicion => "疑",
            Expression::Hesitate => "犹",
            Expression::Smug => "傲",
            Expression::Regret => "悔",
            Expression::Shame => "羞",
            Expression::Hungry => "饿",
            Expression::Pain => "痛",
            Expression::Plotting => "谋",
            Expression::Awe => "畏",
            Expression::Grief => "悲",
            Expression::Alert => "警",
            Expression::Stubborn => "犟",
            Expression::Snapped => "崩",
            Expression::Bored => "闷",
            Expression::Startled => "惊",
            Expression::Searching => "寻",
            Expression::Grudge => "恨",
        },
        Lang::En => match e {
            Expression::Covet => "WANT",
            Expression::Fear => "FEAR",
            Expression::Rage => "RAGE",
            Expression::Suspicion => "WARY",
            Expression::Hesitate => "TORN",
            Expression::Smug => "SMUG",
            Expression::Regret => "RUE",
            Expression::Shame => "SHAME",
            Expression::Hungry => "HUNGRY",
            Expression::Pain => "PAIN",
            Expression::Plotting => "PLOT",
            Expression::Awe => "DREAD",
            Expression::Grief => "GRIEF",
            Expression::Alert => "ALERT",
            Expression::Stubborn => "DUG IN",
            Expression::Snapped => "BROKE",
            Expression::Bored => "BORED",
            Expression::Startled => "JOLT",
            Expression::Searching => "WHERE",
            Expression::Grudge => "GRUDGE",
        },
    }
}

pub fn speech_label(k: SpeechKind, lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => match k {
            SpeechKind::Bark => "喊一声",
            SpeechKind::Demand => "要",
            SpeechKind::Offer => "换",
            SpeechKind::Accept => "答应",
            SpeechKind::Refuse => "拒绝",
            SpeechKind::Threaten => "威胁",
            SpeechKind::Yield => "认输",
            SpeechKind::Taunt => "嘲讽",
            SpeechKind::Warn => "警告",
            SpeechKind::CallHelp => "求助",
            SpeechKind::Tell => "转述",
            SpeechKind::Ask => "请人帮忙",
            SpeechKind::Pledge => "许诺",
        },
        Lang::En => match k {
            SpeechKind::Bark => "shout",
            SpeechKind::Demand => "demand",
            SpeechKind::Offer => "offer",
            SpeechKind::Accept => "accept",
            SpeechKind::Refuse => "refuse",
            SpeechKind::Threaten => "threaten",
            SpeechKind::Yield => "yield",
            SpeechKind::Taunt => "taunt",
            SpeechKind::Warn => "warn",
            SpeechKind::CallHelp => "call for help",
            SpeechKind::Tell => "tell",
            SpeechKind::Ask => "ask for a hand",
            SpeechKind::Pledge => "pledge",
        },
    }
}

fn doing_words(d: Doing, lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => match d {
            Doing::Idle => "站着",
            Doing::Resting => "歇着",
            Doing::Walking => "走着",
            Doing::Running => "跑",
            Doing::WindingUp | Doing::WindingUpHeavy => "起手",
            Doing::Striking => "出手",
            Doing::Recovering => "收招",
            Doing::Guarding => "举着防",
            Doing::Bending => "弯腰去捡",
            Doing::Airborne => "先跳起来",
            Doing::Eating => "吃东西",
            Doing::Talking => "说话",
            Doing::Reeling => "踉跄",
            Doing::Down => "倒着",
        },
        Lang::En => match d {
            Doing::Idle => "stand about",
            Doing::Resting => "rest",
            Doing::Walking => "walk",
            Doing::Running => "run",
            Doing::WindingUp | Doing::WindingUpHeavy => "wind up",
            Doing::Striking => "strike",
            Doing::Recovering => "recover",
            Doing::Guarding => "keep a guard up",
            Doing::Bending => "bend down to take it",
            Doing::Airborne => "jump in first",
            Doing::Eating => "eat",
            Doing::Talking => "talk",
            Doing::Reeling => "reel",
            Doing::Down => "lie on the ground",
        },
    }
}

fn posture_words(p: Posture, lang: Lang) -> &'static str {
    match (p, lang) {
        (Posture::Fine, Lang::Zh) => "好好的",
        (Posture::Hurt, Lang::Zh) => "带伤",
        (Posture::Staggering, Lang::Zh) => "站不稳",
        (Posture::Down, Lang::Zh) => "倒地",
        (Posture::Dead, Lang::Zh) => "死了",
        (Posture::Fine, Lang::En) => "unhurt",
        (Posture::Hurt, Lang::En) => "hurt",
        (Posture::Staggering, Lang::En) => "staggering",
        (Posture::Down, Lang::En) => "down",
        (Posture::Dead, Lang::En) => "dead",
    }
}

pub fn ctx_words(c: CtxAtom, lang: Lang) -> String {
    match lang {
        Lang::Zh => match c {
            CtxAtom::Rain => "下雨时".into(),
            CtxAtom::Night => "夜里".into(),
            CtxAtom::Dawn => "天一亮".into(),
            CtxAtom::Block(b) => format!("在第{}街", b + 1),
            CtxAtom::ItemInView(k) => format!("地上有{}时", item_name(k, lang)),
            CtxAtom::NearFixture(f) => format!("在{}旁边", fixture_name(f, lang)),
            CtxAtom::OtherPosture(p) => format!("对方{}时", posture_words(p, lang)),
            CtxAtom::OtherDoing(d) => format!("对方{}时", doing_words(d, lang)),
            CtxAtom::Holding(k) => format!("手里有{}时", item_name(k, lang)),
            CtxAtom::EmptyHanded => "空着手时".into(),
            CtxAtom::Company(Company::Alone) => "落单时".into(),
            CtxAtom::Company(Company::Few) => "人少时".into(),
            CtxAtom::Company(Company::Crowd) => "人多时".into(),
            CtxAtom::Tide(Tide::Opening) => "一照面".into(),
            CtxAtom::Tide(Tide::Winning) => "占上风时".into(),
            CtxAtom::Tide(Tide::Losing) => "吃亏时".into(),
            CtxAtom::Asked => "有人开口要东西时".into(),
        },
        Lang::En => match c {
            CtxAtom::Rain => "in the rain".into(),
            CtxAtom::Night => "at night".into(),
            CtxAtom::Dawn => "at dawn".into(),
            CtxAtom::Block(b) => format!("on block {}", b + 1),
            CtxAtom::ItemInView(k) => format!("when a {} is lying about", item_name(k, lang)),
            CtxAtom::NearFixture(f) => format!("near a {}", fixture_name(f, lang)),
            CtxAtom::OtherPosture(p) => format!("when the other one is {}", posture_words(p, lang)),
            CtxAtom::OtherDoing(d) => format!("when the other one is about to {}", doing_words(d, lang)),
            CtxAtom::Holding(k) => format!("when holding a {}", item_name(k, lang)),
            CtxAtom::EmptyHanded => "when empty-handed".into(),
            CtxAtom::Company(Company::Alone) => "when alone".into(),
            CtxAtom::Company(Company::Few) => "when few are about".into(),
            CtxAtom::Company(Company::Crowd) => "in a crowd".into(),
            CtxAtom::Tide(Tide::Opening) => "at first contact".into(),
            CtxAtom::Tide(Tide::Winning) => "when winning".into(),
            CtxAtom::Tide(Tide::Losing) => "when losing".into(),
            CtxAtom::Asked => "when asked for something".into(),
        },
    }
}

pub fn deed_words(d: DeedKind, lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => match d {
            DeedKind::Beat => "动手打人",
            DeedKind::Killed => "下死手",
            DeedKind::Spared => "放人一马",
            DeedKind::Robbed => "搜人的身",
            DeedKind::Fed => "给人吃的",
            DeedKind::Paid => "给钱",
            DeedKind::SmashedMachine => "砸机器",
            DeedKind::BrokeWord => "说话不算",
            DeedKind::KeptWord => "说到做到",
            DeedKind::Tricked => "使诈",
            DeedKind::Ran => "撒腿就跑",
            DeedKind::StoodBy => "袖手旁观",
            DeedKind::Warned => "给人报信",
        },
        Lang::En => match d {
            DeedKind::Beat => "beat people",
            DeedKind::Killed => "kill",
            DeedKind::Spared => "let people live",
            DeedKind::Robbed => "rob the fallen",
            DeedKind::Fed => "hand out food",
            DeedKind::Paid => "pay up",
            DeedKind::SmashedMachine => "smash machines",
            DeedKind::BrokeWord => "go back on their word",
            DeedKind::KeptWord => "keep their word",
            DeedKind::Tricked => "play tricks",
            DeedKind::Ran => "run",
            DeedKind::StoodBy => "stand by and watch",
            DeedKind::Warned => "give warning",
        },
    }
}

pub fn act_words(a: ActAtom, lang: Lang) -> String {
    match lang {
        Lang::Zh => match a {
            ActAtom::Does(d) => format!("会{}", doing_words(d, lang)),
            ActAtom::Did(d) => format!("会{}", deed_words(d, lang)),
            ActAtom::Said(k) => format!("会开口{}", speech_label(k, lang)),
            ActAtom::Strikes(Pick::Weakest) => "专挑最弱的打".into(),
            ActAtom::Strikes(Pick::Strongest) => "专挑最硬的打".into(),
            ActAtom::Strikes(Pick::Armed) => "先打拿家伙的".into(),
            ActAtom::Strikes(Pick::Fallen) => "连倒地的都打".into(),
            ActAtom::Strikes(Pick::FromBehind) => "从背后下手".into(),
            ActAtom::Strikes(Pick::Bending) => "趁人弯腰下手".into(),
            ActAtom::Takes(k) => format!("见了{}就拿", item_name(k, lang)),
        },
        Lang::En => match a {
            ActAtom::Does(d) => format!("will {}", doing_words(d, lang)),
            ActAtom::Did(d) => format!("will {}", deed_words(d, lang)),
            ActAtom::Said(k) => format!("will {}", speech_label(k, lang)),
            ActAtom::Strikes(Pick::Weakest) => "goes for the weakest".into(),
            ActAtom::Strikes(Pick::Strongest) => "goes for the strongest".into(),
            ActAtom::Strikes(Pick::Armed) => "goes for whoever is armed".into(),
            ActAtom::Strikes(Pick::Fallen) => "hits people on the ground".into(),
            ActAtom::Strikes(Pick::FromBehind) => "hits from behind".into(),
            ActAtom::Strikes(Pick::Bending) => "hits people as they bend down".into(),
            ActAtom::Takes(k) => format!("grabs any {} in sight", item_name(k, lang)),
        },
    }
}

pub fn pattern_words(p: &Pattern, lang: Lang) -> String {
    let when: Vec<String> = p.when.iter().map(|c| ctx_words(*c, lang)).collect();
    let does = act_words(p.does, lang);
    match lang {
        Lang::Zh => {
            if when.is_empty() {
                does
            } else {
                format!("{}，{}", when.join("、"), does)
            }
        }
        Lang::En => {
            if when.is_empty() {
                does
            } else {
                format!("{} {}", does, when.join(" and "))
            }
        }
    }
}

/// What a claim says about `who` (a name or a phrase such as "那个外来的" / "the stranger").
pub fn claim_words(who: &str, c: &Claim, lang: Lang) -> String {
    match lang {
        Lang::Zh => match c {
            Claim::Does(p) => format!("{}{}", who, pattern_words(p, lang)),
            Claim::Deed { kind, count, block } => {
                if *count <= 1 {
                    format!("{}在第{}街{}", who, block + 1, deed_words(*kind, lang))
                } else {
                    format!("{}在第{}街{}，足有{}回", who, block + 1, deed_words(*kind, lang), count)
                }
            }
            Claim::Called(n) => format!("都管{}叫「{}」", who, n),
            Claim::IsWeak => format!("{}这会儿带着伤", who),
            Claim::Carries(k) => format!("{}身上有{}", who, item_name(*k, lang)),
            Claim::HasChanged => format!("{}跟以前不一样了", who),
        },
        Lang::En => match c {
            Claim::Does(p) => format!("{} {}", who, pattern_words(p, lang)),
            Claim::Deed { kind, count, block } => {
                if *count <= 1 {
                    format!("{} was seen to {} on block {}", who, deed_words(*kind, lang), block + 1)
                } else {
                    format!("{} was seen to {} on block {}, {} times", who, deed_words(*kind, lang), block + 1, count)
                }
            }
            Claim::Called(n) => format!("they call {} \"{}\"", who, n),
            Claim::IsWeak => format!("{} is hurt right now", who),
            Claim::Carries(k) => format!("{} is carrying {}", who, item_name(*k, lang)),
            Claim::HasChanged => format!("{} is not what they used to be", who),
        },
    }
}
