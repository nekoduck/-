//! Flat string tokens for the shared vocabulary, used in output schemas and when reading answers back.
//! One token per value; parsing is a table lookup, so nothing outside the tables can ever be produced.

use contract::*;
use std::fmt::Debug;

pub(crate) const DOINGS: [Doing; 15] = [
    Doing::Idle,
    Doing::Resting,
    Doing::Walking,
    Doing::Running,
    Doing::WindingUp,
    Doing::WindingUpHeavy,
    Doing::Striking,
    Doing::Recovering,
    Doing::Guarding,
    Doing::Bending,
    Doing::Airborne,
    Doing::Eating,
    Doing::Talking,
    Doing::Reeling,
    Doing::Down,
];
pub(crate) const FIXTURE_KINDS: [FixtureKind; 6] =
    [FixtureKind::Vending, FixtureKind::Dumpster, FixtureKind::ClinicBox, FixtureKind::Doorway, FixtureKind::Stash, FixtureKind::Gate];
pub(crate) const POSTURES: [Posture; 5] = [Posture::Fine, Posture::Hurt, Posture::Staggering, Posture::Down, Posture::Dead];
pub(crate) const ROLE_KINDS: [RoleKind; 10] = [
    RoleKind::WaitHidden,
    RoleKind::PlaceBait,
    RoleKind::HoldGround,
    RoleKind::Screen,
    RoleKind::Harass,
    RoleKind::Brace,
    RoleKind::Flank,
    RoleKind::Parley,
    RoleKind::Lookout,
    RoleKind::Deny,
];
pub(crate) const TRIGGERS: [&str; 4] = ["expect", "target_passes", "target_engaged", "on_signal"];
pub(crate) const GOODS: [&str; 9] = ["nothing", "news", "cash", "food", "scraps", "medkit", "pipe", "bat", "key"];
pub(crate) const STRENGTHS: [(&str, f32); 3] = [("faint", 0.35), ("firm", 0.6), ("burned_in", 0.85)];
pub(crate) const NONE: &str = "none";

/// `WindingUpHeavy` -> `winding_up_heavy`; `ItemInView(Food)` -> `item_in_view:food`.
pub(crate) fn token<T: Debug>(x: &T) -> String {
    let raw = format!("{:?}", x);
    let mut out = String::with_capacity(raw.len() + 4);
    let mut fresh = true;
    for c in raw.chars() {
        match c {
            '(' => {
                out.push(':');
                fresh = true;
            }
            ')' => {}
            c if c.is_ascii_uppercase() => {
                if !fresh {
                    out.push('_');
                }
                out.push(c.to_ascii_lowercase());
                fresh = false;
            }
            c => {
                out.push(c);
                fresh = false;
            }
        }
    }
    out
}

pub(crate) fn find<T: Debug + Copy>(table: &[T], tok: &str) -> Option<T> {
    table.iter().copied().find(|x| token(x) == tok)
}

pub(crate) fn tokens<T: Debug>(table: &[T]) -> Vec<String> {
    table.iter().map(token).collect()
}

/// Every circumstance a pattern or a learned rule can name.
pub(crate) fn all_ctx() -> Vec<CtxAtom> {
    let mut v = vec![CtxAtom::Rain, CtxAtom::Night, CtxAtom::Dawn];
    v.extend((0..N_BLOCKS).map(CtxAtom::Block));
    v.extend(ItemKind::ALL.map(CtxAtom::ItemInView));
    v.extend(FIXTURE_KINDS.map(CtxAtom::NearFixture));
    v.extend(POSTURES.map(CtxAtom::OtherPosture));
    v.extend(DOINGS.map(CtxAtom::OtherDoing));
    v.extend(ItemKind::ALL.map(CtxAtom::Holding));
    v.push(CtxAtom::EmptyHanded);
    v.extend([Company::Alone, Company::Few, Company::Crowd].map(CtxAtom::Company));
    v.extend([Tide::Opening, Tide::Winning, Tide::Losing].map(CtxAtom::Tide));
    v.push(CtxAtom::Asked);
    v
}

/// Blocks are spoken of counting from one, as in `ctx_words`.
pub(crate) fn ctx_token(c: CtxAtom) -> String {
    match c {
        CtxAtom::Block(b) => format!("block:{}", b + 1),
        other => token(&other),
    }
}

pub(crate) fn find_ctx(tok: &str) -> Option<CtxAtom> {
    all_ctx().into_iter().find(|c| ctx_token(*c) == tok)
}

pub(crate) fn good_from(kind: &str, n: i64) -> Option<Good> {
    match kind {
        "nothing" => Some(Good::Nothing),
        "news" => Some(Good::News),
        "cash" => Some(Good::Cash(n.clamp(0, 99) as u32)),
        other => find(&ItemKind::ALL, other).map(|kind| Good::Items { kind, n: n.clamp(1, 9) as u8 }),
    }
}

pub(crate) fn lang_name(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "Chinese",
        Lang::En => "English",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_round_trip() {
        assert_eq!(token(&Doing::WindingUpHeavy), "winding_up_heavy");
        assert_eq!(ctx_token(CtxAtom::ItemInView(ItemKind::Pipe)), "item_in_view:pipe");
        assert_eq!(ctx_token(CtxAtom::Block(2)), "block:3");
        for c in all_ctx() {
            assert_eq!(find_ctx(&ctx_token(c)), Some(c));
        }
        assert_eq!(find(&IntentKind::ALL, "call_help"), Some(IntentKind::CallHelp));
        assert_eq!(good_from("pipe", 0), Some(Good::Items { kind: ItemKind::Pipe, n: 1 }));
    }
}
