//! A built-in situation and built-in jobs, used by `live_check` to exercise the live paths and by the
//! tests that read back what those calls returned.

use contract::*;

/// Someone hungry and proud, told to hand over their food by someone bigger, with a pipe at their feet.
pub fn brief() -> SituationBrief {
    let opt = |kind: IntentKind, toward: Option<u32>, label: &str, desc: &str| {
        let mut intent = Intent::new(kind);
        intent.toward = toward.map(AgentId);
        IntentOption { key: intent.key(), intent, label: label.into(), desc: desc.into() }
    };
    SituationBrief {
        who: "a light, quick person who has lived on this street a long time".into(),
        traits: vec!["proud".into(), "holds grudges".into()],
        body: vec![("health".into(), "hurt".into()), ("hunger".into(), "hungry".into()), ("hands".into(), "empty".into())],
        feelings: vec![("fear".into(), "uneasy".into()), ("anger".into(), "angry".into())],
        beliefs: vec![
            "the big one looks ready to hurt me, seems stronger than me, and is close".into(),
            "the big one has just told me to hand over my food".into(),
            "a pipe is lying on the ground right by me".into(),
        ],
        stakes: vec!["I have nothing to eat on me".into()],
        audience: vec!["a few people are watching".into()],
        concerns: vec![
            Concern { value: Value::Survive, text: "not getting hurt or killed".into() },
            Concern { value: Value::Face, text: "not being seen to back down or be pushed around".into() },
        ],
        options: vec![
            opt(IntentKind::Attack, Some(7), "hit the big one", "Walk up to the big one and strike them."),
            opt(IntentKind::Flee, None, "run", "Run away from here as fast as I can."),
            opt(IntentKind::Yield, Some(7), "give up to the big one", "Tell the big one I give up."),
            opt(IntentKind::Fetch, None, "pick up the pipe", "Bend down and take the pipe lying by me."),
        ],
        queries: vec![BeliefQuery { key: "bait".into(), statement: "the thing on the ground was left there to draw me in".into() }],
    }
}

pub fn speaker(lang: Lang) -> PersonaSheet {
    let zh = lang == Lang::Zh;
    PersonaSheet {
        agent: AgentId(12),
        name: if zh { "老猫" } else { "Tomcat" }.into(),
        body: BodyType::Light,
        traits: vec!["cautious".into(), "holds grudges".into(), "grasping".into()],
        leanings: vec!["would rather lose face than get hurt".into(), "would rather go hungry than lose money".into()],
        voice: Voice {
            talkative: 0.3,
            crude: 0.7,
            catchphrase: if zh { "走着瞧" } else { "you'll see" }.into(),
            tic: if zh { "啧" } else { "tch" }.into(),
            manner: if zh { "话短，带刺，从不发问" } else { "clipped, sarcastic, never asks questions" }.into(),
        },
    }
}

/// A small bank of lines for one speaker: enough to see the voice, cheap to ask for.
pub fn barks_job(lang: Lang) -> DeliberationJob {
    let zh = lang == Lang::Zh;
    DeliberationJob::Barks {
        job_id: make_id(AgentId(12), 1),
        speaker: speaker(lang),
        tags: vec![BarkTag::Threat, BarkTag::Greed, BarkTag::Yield, BarkTag::Grudge, BarkTag::Sprung, BarkTag::Hungry],
        about: Some(Reputation {
            known_as: Some(if zh { "生面孔" } else { "Newface" }.into()),
            sayings: vec![claim_words(
                if zh { "生面孔" } else { "Newface" },
                &Claim::Does(Pattern { when: vec![CtxAtom::ItemInView(ItemKind::Pipe)], does: ActAtom::Does(Doing::Bending) }),
                lang,
            )],
        }),
        recent_memories: vec![if zh { "倒地时被生面孔搜了身，那会儿下着雨".into() } else { "was searched by Newface while down, in the rain".into() }],
    }
}

/// Someone who bends for any pipe they see, two people who might take a part, and a block with doorways.
pub fn plan_job(lang: Lang) -> DeliberationJob {
    let zh = lang == Lang::Zh;
    let (door, vend) = if zh { ("门洞 (在第2街)", "售货机 (在第2街)") } else { ("doorway (on block 2)", "vending machine (on block 2)") };
    let mut planner = speaker(lang);
    planner.agent = AgentId(5);
    DeliberationJob::Plan {
        job_id: 77,
        planner,
        target: AgentId(0),
        dossier: vec![
            if zh { "听阿鬼说，他见了铁管就拿" } else { "heard from Spook that he grabs any pipe in sight" }.into(),
            if zh { "比我能打" } else { "stronger than me" }.into(),
        ],
        patterns: vec![(Pattern { when: vec![CtxAtom::ItemInView(ItemKind::Pipe)], does: ActAtom::Does(Doing::Bending) }, 0.8)],
        roster: vec![
            RosterEntry { agent: AgentId(7), name: if zh { "铁头" } else { "Brick" }.into(), note: if zh { "大个子" } else { "big" }.into() },
            RosterEntry { agent: AgentId(9), name: if zh { "麻杆" } else { "Stilts" }.into(), note: if zh { "腿快" } else { "quick on their feet" }.into() },
        ],
        terrain: vec![
            TerrainNote { fixture: FixtureId(3), what: vend.into() },
            TerrainNote { fixture: FixtureId(4), what: door.into() },
            TerrainNote { fixture: FixtureId(6), what: door.into() },
        ],
        history: vec![],
    }
}

/// One job of each remaining kind, small enough to ask for in a live check.
pub fn other_jobs(lang: Lang) -> Vec<DeliberationJob> {
    let zh = lang == Lang::Zh;
    let who = if zh { "生面孔" } else { "Newface" };
    let deed = Claim::Deed { kind: DeedKind::SmashedMachine, count: 2, block: 1 };
    vec![
        DeliberationJob::RumorWording {
            job_id: make_id(AgentId(12), 2),
            teller: speaker(lang),
            rumor: Rumor { subject: AgentId(0), claim: deed.clone(), strength: 0.8, firsthand: false, said_to_come_from: Some(HEARSAY) },
            subject_known_as: Some(who.into()),
        },
        DeliberationJob::Nickname {
            job_id: make_id(AgentId(12), 3),
            coiner: speaker(lang),
            subject: AgentId(0),
            deeds: vec![claim_words(who, &deed, lang), claim_words(who, &Claim::Deed { kind: DeedKind::Spared, count: 1, block: 2 }, lang)],
        },
        DeliberationJob::Reflect {
            job_id: make_id(AgentId(12), 4),
            thinker: speaker(lang),
            episodes: vec![if zh { "倒地时被生面孔搜了身，那会儿下着雨".into() } else { "was searched by Newface while down, in the rain".into() }],
            blamed: Some(AgentId(0)),
            bias: Some(Bias::Covet),
        },
    ]
}
