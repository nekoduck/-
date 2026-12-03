//! Words for the person at the keyboard: menu labels, the player's own spoken lines, hints and notices.
//! Plain physical words in both languages; nothing here names an institution.

use contract::*;

pub fn tx(lang: Lang, zh: &str, en: &str) -> String {
    match lang {
        Lang::Zh => zh.to_string(),
        Lang::En => en.to_string(),
    }
}

/// What a deed promised in a pledge amounts to, in words.
pub fn deed_line(deed: Deed, lang: Lang) -> String {
    match (deed, lang) {
        (Deed::Give { what }, Lang::Zh) => format!("回头给你{}", good_words(what, lang)),
        (Deed::Give { what }, Lang::En) => format!("I will bring you {}", good_words(what, lang)),
        (Deed::Strike { at: Whom::WhoeverStrikesYou }, Lang::Zh) => "谁动你，我就动谁".into(),
        (Deed::Strike { at: Whom::WhoeverStrikesYou }, Lang::En) => "whoever hits you, I hit".into(),
        (Deed::Strike { at: Whom::WhoeverYouStrike }, Lang::Zh) => "你打谁，我也打谁".into(),
        (Deed::Strike { at: Whom::WhoeverYouStrike }, Lang::En) => "whoever you hit, I hit too".into(),
        (Deed::Strike { at: Whom::Agent(_) }, Lang::Zh) => "我替你动手".into(),
        (Deed::Strike { at: Whom::Agent(_) }, Lang::En) => "I will do the hitting for you".into(),
        (Deed::Warn, Lang::Zh) => "有动静我先告诉你".into(),
        (Deed::Warn, Lang::En) => "I will warn you when something is up".into(),
        (Deed::NotStrike, Lang::Zh) => "我不再对你动手".into(),
        (Deed::NotStrike, Lang::En) => "I will not hit you again".into(),
    }
}

pub fn cond_line(cond: Cond, lang: Lang) -> String {
    match (cond, lang) {
        (Cond::Always, _) => String::new(),
        (Cond::AfterYouGive(g), Lang::Zh) => format!("（等你给了{}）", good_words(g, lang)),
        (Cond::AfterYouGive(g), Lang::En) => format!(" (once you have given {})", good_words(g, lang)),
        (Cond::WhileYouGive, Lang::Zh) => "（只要你一直给）".into(),
        (Cond::WhileYouGive, Lang::En) => " (for as long as you keep giving)".into(),
    }
}

fn role_words(role: &Role, lang: Lang) -> &'static str {
    match (role.kind(), lang) {
        (RoleKind::WaitHidden, Lang::Zh) => "躲在门洞里等着",
        (RoleKind::PlaceBait, Lang::Zh) => "放个东西引人",
        (RoleKind::HoldGround, Lang::Zh) => "守住地方",
        (RoleKind::Screen, Lang::Zh) => "挡在中间",
        (RoleKind::Harass, Lang::Zh) => "打了就退",
        (RoleKind::Brace, Lang::Zh) => "站稳了防着",
        (RoleKind::Flank, Lang::Zh) => "从侧面绕过去",
        (RoleKind::Parley, Lang::Zh) => "过去谈",
        (RoleKind::Lookout, Lang::Zh) => "望风",
        (RoleKind::Deny, Lang::Zh) => "抢先占住",
        (RoleKind::WaitHidden, Lang::En) => "wait out of sight",
        (RoleKind::PlaceBait, Lang::En) => "put something down as a lure",
        (RoleKind::HoldGround, Lang::En) => "hold the spot",
        (RoleKind::Screen, Lang::En) => "stand in the way",
        (RoleKind::Harass, Lang::En) => "hit and back off",
        (RoleKind::Brace, Lang::En) => "stand firm with a guard up",
        (RoleKind::Flank, Lang::En) => "come round the side",
        (RoleKind::Parley, Lang::En) => "go and talk",
        (RoleKind::Lookout, Lang::En) => "keep watch",
        (RoleKind::Deny, Lang::En) => "get there first",
    }
}

/// A speech act in plain words, for when the speaker gave it no line of their own. `name` turns an id into
/// what the listener would call that person.
pub fn speech_words(act: &SpeechAct, name: &dyn Fn(AgentId) -> String, lang: Lang) -> String {
    match (act, lang) {
        (SpeechAct::Bark, Lang::Zh) => "（喊了一声）".into(),
        (SpeechAct::Bark, Lang::En) => "(a shout)".into(),
        (SpeechAct::Demand { what }, Lang::Zh) => format!("把{}交出来", good_words(*what, lang)),
        (SpeechAct::Demand { what }, Lang::En) => format!("hand over the {}", good_words(*what, lang)),
        (SpeechAct::Offer { give, want }, Lang::Zh) => format!("我出{}，换你的{}", good_words(*give, lang), good_words(*want, lang)),
        (SpeechAct::Offer { give, want }, Lang::En) => format!("my {} for your {}", good_words(*give, lang), good_words(*want, lang)),
        (SpeechAct::Accept { .. }, Lang::Zh) => "行".into(),
        (SpeechAct::Accept { .. }, Lang::En) => "all right".into(),
        (SpeechAct::Refuse { .. }, Lang::Zh) => "不行".into(),
        (SpeechAct::Refuse { .. }, Lang::En) => "no".into(),
        (SpeechAct::Threaten, Lang::Zh) => "别逼我动手".into(),
        (SpeechAct::Threaten, Lang::En) => "do not make me hit you".into(),
        (SpeechAct::Yield, Lang::Zh) => "我认输".into(),
        (SpeechAct::Yield, Lang::En) => "I give up".into(),
        (SpeechAct::Taunt, Lang::Zh) => "就这点本事？".into(),
        (SpeechAct::Taunt, Lang::En) => "is that all you have?".into(),
        (SpeechAct::Warn { about }, Lang::Zh) => format!("小心{}", name(*about)),
        (SpeechAct::Warn { about }, Lang::En) => format!("watch out for {}", name(*about)),
        (SpeechAct::CallHelp, Lang::Zh) => "来人！帮我！".into(),
        (SpeechAct::CallHelp, Lang::En) => "somebody help me!".into(),
        (SpeechAct::Tell { rumor, .. }, _) => claim_words(&name(rumor.subject), &rumor.claim, lang),
        (SpeechAct::Ask { role, target, .. }, Lang::Zh) => format!("帮我对付{}：你{}", name(*target), role_words(role, lang)),
        (SpeechAct::Ask { role, target, .. }, Lang::En) => format!("help me against {}: you {}", name(*target), role_words(role, lang)),
        (SpeechAct::Pledge { deed, cond }, _) => format!("{}{}", deed_line(*deed, lang), cond_line(*cond, lang)),
    }
}

/// The label of a say-menu entry: the kind of act, what it concerns and who it is said to.
pub fn menu_label(act: &SpeechAct, to: Option<&str>, name: &dyn Fn(AgentId) -> String, lang: Lang) -> String {
    let kind = speech_label(act.kind(), lang);
    let detail = match (act, lang) {
        (SpeechAct::Demand { what }, _) => good_words(*what, lang),
        (SpeechAct::Offer { give, want }, Lang::Zh) => format!("{}换{}", good_words(*give, lang), good_words(*want, lang)),
        (SpeechAct::Offer { give, want }, Lang::En) => format!("{} for {}", good_words(*give, lang), good_words(*want, lang)),
        (SpeechAct::Warn { about }, _) => name(*about),
        (SpeechAct::Tell { rumor, .. }, _) => claim_words(&name(rumor.subject), &rumor.claim, lang),
        (SpeechAct::Ask { target, .. }, Lang::Zh) => format!("对付{}", name(*target)),
        (SpeechAct::Ask { target, .. }, Lang::En) => format!("against {}", name(*target)),
        (SpeechAct::Pledge { deed, .. }, _) => deed_line(*deed, lang),
        _ => String::new(),
    };
    let head = if detail.is_empty() { kind.to_string() } else { format!("{kind}：{detail}") };
    match (to, lang) {
        (Some(t), Lang::Zh) => format!("{head} → {t}"),
        (Some(t), Lang::En) => format!("{head} -> {t}"),
        (None, _) => head,
    }
}

/// Why a key press did nothing, when that is worth a line. `spent`: the body is out of breath.
pub fn refusal_notice(verb: Verb, why: Refusal, spent: bool, lang: Lang) -> Option<String> {
    let s = match (why, lang) {
        (Refusal::OutOfReach, Lang::Zh) => "够不着，再走近些",
        (Refusal::OutOfReach, Lang::En) => "Out of reach: step closer",
        (Refusal::HandsFull, Lang::Zh) => "手和腰包都满了（Q 放下一样）",
        (Refusal::HandsFull, Lang::En) => "Hands and pouch are full (Q puts something down)",
        (Refusal::NoCoin, Lang::Zh) => "钱不够",
        (Refusal::NoCoin, Lang::En) => "Not enough coins",
        (Refusal::Empty, Lang::Zh) => "里面是空的",
        (Refusal::Empty, Lang::En) => "It is empty",
        (Refusal::Locked, Lang::Zh) => "锁着：要带着它的钥匙",
        (Refusal::Locked, Lang::En) => "Locked: you need its key",
        (Refusal::Nothing, Lang::Zh) if verb == Verb::Strike => "这东西得用重击或家伙才砸得动",
        (Refusal::Nothing, Lang::En) if verb == Verb::Strike => "That takes a heavy blow or a weapon",
        (Refusal::Nothing, Lang::Zh) => "没有可用的东西",
        (Refusal::Nothing, Lang::En) => "Nothing to do that with",
        // Too tired to swing or jump is the one "busy" worth telling: the rest pass in a moment.
        (Refusal::Busy, Lang::Zh) if spent && matches!(verb, Verb::Strike | Verb::Jump) => "没力气了：站着别动，喘口气",
        (Refusal::Busy, Lang::En) if spent && matches!(verb, Verb::Strike | Verb::Jump) => "Out of breath: stand still a moment",
        (Refusal::Busy, _) | (Refusal::Occupied, _) => return None,
    };
    Some(s.to_string())
}
