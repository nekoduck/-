//! The believed situation in bucketed English, for the fast source. No ids, no proper names, no numbers:
//! other people are "the stranger", "the big one I gave things to". Identical situations give identical
//! briefs. Built only when a fast source is listening; the choice never waits for it.

use crate::appraise::Scene;
use crate::belief::Person;
use crate::options::Opt;
use crate::persona::trait_words;
use crate::talk::InKind;
use crate::Mind;
use contract::*;

fn good_en(g: Good) -> &'static str {
    match g {
        Good::Items { kind, .. } => item_name(kind, Lang::En),
        Good::Cash(_) => "money",
        Good::News => "news",
        Good::Nothing => "nothing",
    }
}

fn level(x: f32, words: [&'static str; 4]) -> &'static str {
    if x < 0.15 {
        words[0]
    } else if x < 0.4 {
        words[1]
    } else if x < 0.7 {
        words[2]
    } else {
        words[3]
    }
}

fn concern_text(v: Value) -> &'static str {
    match v {
        Value::Survive => "not getting hurt or killed",
        Value::Eat => "getting something to eat before there is none to be had",
        Value::Wealth => "money and things worth having, and not losing what is theirs",
        Value::Face => "not being seen to back down or be pushed around",
        Value::Bond => "standing by the people they have dealings with",
        Value::Revenge => "getting even with someone who wronged them",
        Value::Ease => "not wearing themselves out",
    }
}

fn option_words(k: IntentKind) -> &'static str {
    use IntentKind::*;
    match k {
        Rest => "resting",
        Wander => "walking about",
        Eat => "eating",
        Heal => "patching myself up",
        Fetch => "picking things up",
        Buy => "buying food",
        Scavenge => "digging in dumpsters",
        Smash => "smashing a machine",
        Loot => "searching someone on the ground",
        Stash => "putting money away",
        Retrieve => "taking from my lockbox",
        Attack => "hitting",
        Finish => "striking someone dead",
        Hold => "standing my ground",
        Approach => "going near",
        Watch => "waiting and watching first",
        Flee => "running",
        Hide => "hiding",
        Give => "giving things",
        Demand => "demanding things",
        Offer => "offering a swap",
        Accept => "saying yes",
        Refuse => "saying no",
        Threaten => "threatening",
        Yield => "giving up",
        Taunt => "mocking",
        Warn => "warning others",
        CallHelp => "calling for help",
        Tell => "telling what I know",
        Ask => "asking for a hand",
        Pledge => "making a promise",
        TakePart => "doing what I was asked",
    }
}

fn value_words(v: Value) -> &'static str {
    match v {
        Value::Survive => "staying in one piece",
        Value::Eat => "getting fed",
        Value::Wealth => "my pocket",
        Value::Face => "my standing",
        Value::Bond => "the people I deal with",
        Value::Revenge => "getting even",
        Value::Ease => "an easy time",
    }
}

/// Words for other people, unique within one brief, with nothing that identifies anyone.
struct Refs {
    ids: Vec<AgentId>,
    words: Vec<String>,
}

impl Refs {
    fn get(&mut self, m: &Mind, id: AgentId) -> String {
        if let Some(i) = self.ids.iter().position(|a| *a == id) {
            return self.words[i].clone();
        }
        let base = m.person(id).map(|p| m.describe(p)).unwrap_or_else(|| "the stranger".to_string());
        let n = self.words.iter().filter(|w| w.ends_with(&base[4..])).count();
        let word = match n {
            0 => base,
            1 => format!("the second {}", &base[4..]),
            2 => format!("the third {}", &base[4..]),
            _ => format!("yet another {}", &base[4..]),
        };
        self.ids.push(id);
        self.words.push(word.clone());
        word
    }
}

impl Mind {
    /// A phrase for someone built from build and from my own ledger with them. Always starts with "the ".
    fn describe(&self, p: &Person) -> String {
        let size = match p.body {
            Some(BodyType::Heavy) => "big ",
            Some(BodyType::Light) => "small ",
            _ => "",
        };
        let what = if self.lost_key.is_some_and(|k| p.keys.contains(&k)) {
            "one wearing my key"
        } else if p.struck_by >= 0.8 {
            "one who hit me"
        } else if p.aided_by >= 0.8 {
            "one who stood up for me"
        } else if p.got >= 0.8 {
            "one who gave me things"
        } else if p.gave >= 0.8 {
            "one I gave things to"
        } else if p.fear >= 0.35 {
            "one I have heard bad things about"
        } else if p.familiar > 0.5 {
            "one I see around"
        } else {
            "stranger"
        };
        format!("the {}{}", size, what)
    }

    fn label(&self, o: &Opt, refs: &mut Refs, fetch_seen: &mut Vec<ItemKind>) -> (String, String) {
        use IntentKind::*;
        let who = o.intent.toward.map(|a| refs.get(self, a));
        let w = who.clone().unwrap_or_else(|| "the figure nearby".to_string());
        let third = o.about.map(|a| refs.get(self, a)).unwrap_or_else(|| "someone".to_string());
        let item = o.intent.item.map(|k| item_name(k, Lang::En)).unwrap_or("thing");
        match o.intent.kind {
            Rest => match who {
                Some(w) => (format!("rest near {}", w), format!("Sit down close to {} and rest; resting dulls sight and hearing.", w)),
                None => ("rest here".into(), "Sit down and rest where I am; resting dulls sight and hearing.".into()),
            },
            Watch => ("wait and watch".into(), "Stay put, do nothing yet, keep an eye on things.".into()),
            Wander => ("walk about".into(), "Stroll along the street with no aim.".into()),
            Eat => ("eat what I carry".into(), "Eat the food I have on me now.".into()),
            Heal => {
                if o.intent.at.is_some() {
                    ("go to the clinic box".into(), "Walk to the clinic box, bend down and take a medkit.".into())
                } else {
                    ("use my medkit".into(), "Use the medkit I carry on my own wounds.".into())
                }
            }
            Fetch => {
                let again = fetch_seen.contains(&o.intent.item.unwrap_or(ItemKind::Cash));
                fetch_seen.push(o.intent.item.unwrap_or(ItemKind::Cash));
                let other = if again { "other " } else { "" };
                (format!("take the {}{} on the ground", other, item), format!("Walk to the {}{} lying on the ground, bend down and pick it up.", other, item))
            }
            Buy => ("buy food at the machine".into(), "Walk to the vending machine, put in a coin and take the food.".into()),
            Scavenge => ("dig in the dumpster".into(), "Walk to the dumpster, bend down and take what scraps are there.".into()),
            Smash => ("smash the machine open".into(), "Beat the vending machine until it breaks and its coins spill; it gives no more food today.".into()),
            Loot => (format!("search {} on the ground", w), format!("Bend over {}, who is down, and take what they carry.", w)),
            Stash => ("put money in my lockbox".into(), "Walk to my lockbox and put most of my coins inside.".into()),
            Retrieve => ("take from my lockbox".into(), "Walk to my lockbox and take out something I saved.".into()),
            Attack => (format!("hit {}", w), format!("Go up to {} and strike them.", w)),
            Finish => (format!("strike {} dead", w), format!("Stand over {}, who is down, and strike to kill.", w)),
            Hold => ("stand my ground".into(), "Stay where I am with my guard up.".into()),
            Approach => match who {
                Some(w) => (format!("go over to {}", w), format!("Walk over to {}.", w)),
                None => ("go and wait at the machine".into(), "Walk to the vending machine and wait there for food to come.".into()),
            },
            Flee => match who {
                Some(w) => (format!("run from {}", w), format!("Turn and run away from {}.", w)),
                None => ("run away".into(), "Turn and run from here.".into()),
            },
            Hide => ("hide in the doorway".into(), "Go and stand in a doorway where I cannot be seen from far off.".into()),
            Give => (format!("give {} to {}", good_en(o.good), w), format!("Hand my {} over to {}.", good_en(o.good), w)),
            Demand => (format!("demand {} from {}", good_en(o.good), w), format!("Tell {} to hand over their {}.", w, good_en(o.good))),
            Offer => (
                format!("offer {} my {} for {}", w, good_en(o.good), good_en(o.want)),
                format!("Offer {} a swap: my {} for their {}.", w, good_en(o.good), good_en(o.want)),
            ),
            Accept => (format!("say yes to {}", w), format!("Agree to what {} proposed.", w)),
            Refuse => (format!("say no to {}", w), format!("Turn down what {} said.", w)),
            Threaten => (format!("threaten {}", w), format!("Tell {} they will get hurt.", w)),
            Yield => match who {
                Some(w) => (format!("give up to {}", w), format!("Tell {} I give up.", w)),
                None => ("give up".into(), "Say out loud that I give up.".into()),
            },
            Taunt => (format!("mock {}", w), format!("Mock {} out loud.", w)),
            Warn => (format!("warn {} about {}", w, third), format!("Tell {} to watch out for {}.", w, third)),
            CallHelp => (format!("call {} for help", w), format!("Shout to {} for help.", w)),
            Tell => (format!("tell {} about {}", w, third), format!("Tell {} what I know about {}.", w, third)),
            Ask => (format!("ask {} to help against {}", w, third), format!("Ask {} to take a part in something against {}.", w, third)),
            Pledge => (format!("make {} a promise", w), format!("Promise {} something out loud, where others can hear.", w)),
            TakePart => (format!("do my part against {}", w), format!("Do what I was asked to do against {}.", w)),
        }
    }

    pub(crate) fn brief(&self, sc: &Scene, opts: &[Opt]) -> SituationBrief {
        let me = &self.me;
        let now = self.now;
        let mut refs = Refs { ids: Vec::new(), words: Vec::new() };
        let build = match me.body {
            BodyType::Light => "slightly built",
            BodyType::Medium => "of middling build",
            BodyType::Heavy => "heavily built",
        };
        let who = format!("someone {} living on a rough street where food is short", build);
        let body = vec![
            (
                "health".to_string(),
                match me.condition {
                    Condition::Fresh => "unhurt",
                    Condition::Bruised => "bruised",
                    Condition::Hurt => "hurt",
                    Condition::Bad => "badly hurt",
                    Condition::Critical => "barely standing",
                }
                .to_string(),
            ),
            (
                "wind".to_string(),
                match me.wind {
                    Wind::Fresh => "fresh",
                    Wind::Winded => "winded",
                    Wind::Spent => "spent",
                }
                .to_string(),
            ),
            (
                "hunger".to_string(),
                match me.hunger {
                    HungerFeel::Full => "fed",
                    HungerFeel::Peckish => "peckish",
                    HungerFeel::Hungry => "hungry",
                    HungerFeel::Starving => "starving",
                }
                .to_string(),
            ),
            ("hands".to_string(), me.held.map(|c| format!("holding a {}", item_name(c.kind, Lang::En))).unwrap_or_else(|| "empty".to_string())),
            (
                "money".to_string(),
                match me.cash {
                    0 => "none",
                    1..=2 => "a coin or so",
                    3..=6 => "some",
                    _ => "a lot",
                }
                .to_string(),
            ),
        ];
        let feelings = vec![
            ("fear".to_string(), level(self.feel.fear, ["calm", "uneasy", "afraid", "terrified"]).to_string()),
            ("anger".to_string(), level(self.feel.anger, ["none", "irritated", "angry", "furious"]).to_string()),
            ("shame".to_string(), level(self.feel.shame, ["none", "stung", "ashamed", "humiliated"]).to_string()),
            ("suspicion".to_string(), level(self.feel.suspicion, ["none", "watchful", "suspicious", "sees enemies everywhere"]).to_string()),
        ];

        let mut beliefs: Vec<String> = Vec::new();
        if let Some(i) = sc.threat {
            let p = &self.people[i];
            let r = refs.get(self, p.id);
            let strength = if sc.threat_power > 1.2 { "stronger than me" } else if sc.threat_power < 0.8 { "weaker than me" } else { "about my match" };
            let dist = if sc.threat_dist < 120.0 { "within arm's reach" } else if sc.threat_dist < 260.0 { "close" } else { "some way off" };
            beliefs.push(format!("{} looks ready to hurt me, seems {}, and is {}", r, strength, dist));
        }
        if sc.unknown_threat.is_some() {
            beliefs.push("a figure I cannot make out is closing on me".to_string());
        }
        if let Some(i) = sc.key_holder {
            beliefs.push(format!("{} is wearing the key to my lockbox", refs.get(self, self.people[i].id)));
        }
        for m in &self.talk.inbox {
            let r = refs.get(self, m.from);
            beliefs.push(match &m.kind {
                InKind::Demand(g) => format!("{} has just told me to hand over my {}", r, good_en(*g)),
                InKind::Offer { give, want } => format!("{} has offered me {} for my {}", r, good_en(*give), good_en(*want)),
                InKind::Ask { target, .. } => format!("{} has asked me to help against {}", r, refs.get(self, *target)),
            });
        }
        if let Some((f, a)) = sc.friend_hit {
            beliefs.push(format!("{}, whom I have dealings with, is being hit by {}", refs.get(self, f), refs.get(self, a)));
        }
        if let Some(i) = sc.foe {
            beliefs.push(format!("{} wronged me and I have not got even", refs.get(self, self.people[i].id)));
        }
        for t in self.things.iter().filter(|t| now.saturating_sub(t.seen_at) < secs(10.0)).take(2) {
            let near = if t.pos.dist(me.pos) < 120.0 { "right by me" } else { "a little way off" };
            beliefs.push(format!("a {} is lying on the ground {}", item_name(t.kind, Lang::En), near));
        }
        if let Some(i) = sc.any_machine {
            let pl = &self.places[i];
            let state = if pl.broken {
                "has been broken open"
            } else if sc.machine == Some(i) {
                "may still have food"
            } else {
                "is empty until dawn"
            };
            beliefs.push(format!("the nearest vending machine {}", state));
        }
        let mut learned: Vec<&LearnedRule> = self.rules.rules.iter().filter(|r| r.strength >= 0.5 && sc.ctx.holds(&r.when)).collect();
        learned.sort_by(|a, b| b.strength.total_cmp(&a.strength).then(a.option.cmp(&b.option)));
        for r in learned.into_iter().take(2) {
            let whom = r.about.map(|a| format!(" where {} is concerned", refs.get(self, a))).unwrap_or_default();
            let good = if r.effect == Verdict::Wants { "has been good for" } else { "has been bad for" };
            beliefs.push(format!("I have learned that {}{} {} {}", option_words(r.option), whom, good, value_words(r.value)));
        }
        beliefs.truncate(8);

        let mut stakes: Vec<String> = Vec::new();
        if me.hunger >= HungerFeel::Hungry && me.edible().is_none() {
            stakes.push(if me.cash == 0 { "I have nothing to eat and no coin" } else { "I have nothing to eat on me" }.to_string());
        }
        if self.lost_key.is_some() {
            stakes.push("everything I have saved is behind a key I no longer hold".to_string());
        }
        if self.feel.bends(Bias::SunkCost, now) {
            stakes.push("I have already put a great deal into this fight".to_string());
        }
        if self.amb.night {
            stakes.push("it is night".to_string());
        } else if self.amb.dawn {
            stakes.push("it is dawn, when the machines are filled".to_string());
        }
        if self.amb.raining {
            stakes.push("it is raining".to_string());
        }

        let mut audience = vec![if sc.audience < 1.0 {
            "nobody is watching"
        } else if sc.audience < 2.0 {
            "one person is watching"
        } else if sc.audience < 4.5 {
            "a few people are watching"
        } else {
            "a crowd is watching"
        }
        .to_string()];
        if sc.friend_awake.is_some() {
            audience.push("someone I have dealings with is near and awake".to_string());
        }

        let concerns = Value::ALL.into_iter().filter(|v| self.claims[v.index()].active).map(|v| Concern { value: v, text: concern_text(v).to_string() }).collect();

        let mut fetch_seen = Vec::new();
        let mut options: Vec<IntentOption> = Vec::with_capacity(opts.len());
        for o in opts {
            let (mut label, desc) = self.label(o, &mut refs, &mut fetch_seen);
            if options.iter().any(|x| x.label == label) {
                label.push_str(" instead");
            }
            options.push(IntentOption { intent: o.intent.clone(), key: o.intent.key(), label, desc });
        }

        let mut queries = Vec::new();
        if opts.iter().any(|o| o.intent.kind == IntentKind::Fetch) && (sc.strangers_near || sc.threat.is_some()) {
            queries.push(BeliefQuery { key: "bait".to_string(), statement: "the thing on the ground was left there to draw me in".to_string() });
        }

        SituationBrief { who, traits: trait_words(&self.persona.latent), body, feelings, beliefs, stakes, audience, concerns, options, queries }
    }
}
