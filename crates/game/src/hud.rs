//! Everything drawn over the street: the player's own state, what was heard, what can be answered or said,
//! the opening and ending cards, the loading screen and the source panel.

use crate::icons::{good_icon, item_icon, speech_icon};
use crate::people::Layout;
use crate::text::Txt;
use crate::view::*;
use contract::{is_dawn, ItemKind, MindSource, SourceStatus, SpeechKind, POUCH_SLOTS};
use macroquad::prelude::*;
use truth::{GameOver, Snapshot};

const PLATE: Color = Color::new(0.07, 0.07, 0.10, 0.84);
const EDGE: Color = Color::new(0.42, 0.44, 0.52, 1.0);
const DIM: Color = Color::new(0.72, 0.74, 0.80, 1.0);
const GOLD: Color = Color::new(0.98, 0.83, 0.38, 1.0);

fn bar(x: f32, y: f32, w: f32, h: f32, frac: f32, c: Color) {
    draw_rectangle(x - 1.0, y - 1.0, w + 2.0, h + 2.0, rgb(10, 10, 14));
    draw_rectangle(x, y, w, h, rgb(44, 46, 56));
    draw_rectangle(x, y, w * frac.clamp(0.0, 1.0), h, c);
}

fn slot(x: f32, y: f32, label: &str, txt: &Txt, item: Option<ItemKind>) {
    round_rect(x, y, 42.0, 42.0, 5.0, rgb(30, 32, 42));
    draw_rectangle_lines(x + 1.0, y + 1.0, 40.0, 40.0, 1.5, EDGE);
    if let Some(k) = item {
        item_icon(k, x + 21.0, y + 21.0, 30.0);
    }
    txt.edged(label, x + 3.0, y + 13.0, 15, DIM);
}

/// The player's body, pockets and the clock.
pub fn draw_status(snap: &Snapshot, txt: &Txt) {
    let h = &snap.hud;
    panel(10.0, 8.0, 352.0, 116.0, PLATE, EDGE);
    match &h.nickname {
        Some(n) => {
            let w = txt.draw(txt.p("这条街叫你：", "The street calls you: "), 20.0, 30.0, 15, DIM);
            txt.draw(n, 20.0 + w, 31.0, 18, GOLD);
        }
        None => {
            txt.draw(txt.p("这条街还没给你起名", "The street has no name for you yet"), 20.0, 30.0, 15, DIM);
        }
    }
    let hungry = h.hunger > 0.8 && (snap.tick / 8) % 2 == 0;
    let rows = [
        (txt.p("生命", "Health"), h.health, rgb(226, 66, 58)),
        (txt.p("体力", "Wind"), h.stamina, rgb(120, 214, 96)),
        (txt.p("饥饿", "Hunger"), h.hunger, if hungry { rgb(255, 230, 120) } else { rgb(236, 150, 44) }),
    ];
    for (i, (label, v, c)) in rows.iter().enumerate() {
        let y = 52.0 + i as f32 * 22.0;
        txt.draw(label, 20.0, y + 4.0, 15, WHITE);
        bar(76.0, y - 8.0, 150.0, 12.0, *v, *c);
    }
    // Day and time of day: a sun or moon crossing a short track.
    let label = if is_dawn(snap.phase) {
        txt.p("黎明", "dawn")
    } else if snap.night {
        txt.p("夜里", "night")
    } else {
        txt.p("白天", "day")
    };
    let day = match txt.lang {
        contract::Lang::Zh => format!("第 {} 天", h.day + 1),
        contract::Lang::En => format!("Day {}", h.day + 1),
    };
    txt.draw(&day, 244.0, 56.0, 18, WHITE);
    let rain = if snap.raining { txt.p(" · 雨", " · rain") } else { "" };
    txt.draw(&format!("{label}{rain}"), 244.0, 78.0, 15, if snap.night { rgb(160, 180, 255) } else { rgb(255, 226, 150) });
    let (tx, ty, tw) = (244.0, 96.0, 104.0);
    draw_rectangle(tx, ty, tw, 4.0, rgb(44, 46, 56));
    draw_rectangle(tx + tw * contract::NIGHT_FROM, ty, tw * (1.0 - contract::NIGHT_FROM), 4.0, rgb(40, 50, 110));
    let mx = tx + tw * snap.phase.clamp(0.0, 1.0);
    draw_circle(mx, ty + 2.0, 7.0, rgb(10, 10, 14));
    draw_circle(mx, ty + 2.0, 5.5, if snap.night { rgb(200, 210, 255) } else { rgb(255, 210, 80) });

    panel(10.0, 130.0, 352.0, 62.0, PLATE, EDGE);
    slot(20.0, 136.0, txt.p("手", "hand"), txt, h.held);
    for i in 0..POUCH_SLOTS {
        slot(74.0 + i as f32 * 46.0, 136.0, &format!("{}", i + 1), txt, h.pouch.get(i).copied());
    }
    item_icon(ItemKind::Key, 232.0, 157.0, 28.0);
    txt.draw(&format!("×{}", h.keys), 248.0, 164.0, 18, if h.keys > 0 { WHITE } else { DIM });
    item_icon(ItemKind::Cash, 294.0, 157.0, 28.0);
    let enough = h.toll > 0 && h.cash >= h.toll;
    txt.draw(&format!("{}/{}", h.cash, h.toll), 311.0, 164.0, 18, if enough { rgb(140, 240, 150) } else { GOLD });
    // How far the purse is from what the gate takes.
    bar(20.0, 183.0, 332.0, 4.0, if h.toll == 0 { 1.0 } else { h.cash as f32 / h.toll as f32 }, GOLD);
}

/// The street-talk panel: what was heard, and what was said of the player beside what in fact happened.
pub fn draw_talk(snap: &Snapshot, txt: &Txt) {
    let h = &snap.hud;
    let (x, w) = (SCREEN_W - 400.0, 390.0);
    let shown = &h.talk[h.talk.len().saturating_sub(6)..];
    let pairs = h.said_of_me.len().max(h.did_in_fact.len()).min(3);
    let first = h.said_of_me.len().max(h.did_in_fact.len()) - pairs;
    let col = (w - 30.0) * 0.5;
    let cell = |list: &[String], i: usize| list.get(first + i).map(|s| txt.wrap(s, 15, col - 4.0)).unwrap_or_default();
    let row_h: Vec<f32> = (0..pairs).map(|i| cell(&h.said_of_me, i).len().max(cell(&h.did_in_fact, i).len()).clamp(1, 2) as f32 * 17.0 + 5.0).collect();
    let prices = if h.street_prices.is_empty() { 0.0 } else { 22.0 };
    let table = if pairs == 0 { 0.0 } else { 26.0 + row_h.iter().sum::<f32>() };
    let height = 30.0 + shown.len().max(1) as f32 * 19.0 + table + prices + 6.0;
    panel(x, 8.0, w, height, PLATE, EDGE);
    txt.draw(txt.p("街谈", "Street talk"), x + 10.0, 28.0, 18, WHITE);
    let alive = match txt.lang {
        contract::Lang::Zh => format!("街上 {} 人", h.alive_npcs),
        contract::Lang::En => format!("{} on the street", h.alive_npcs),
    };
    txt.draw(&alive, x + w - 10.0 - txt.width(&alive, 15), 27.0, 15, DIM);
    let mut y = 48.0;
    if shown.is_empty() {
        txt.draw(txt.p("（还没听到什么）", "(nothing heard yet)"), x + 10.0, y, 15, DIM);
        y += 19.0;
    }
    for line in shown {
        let c = if line.about_me { GOLD } else { rgb(226, 228, 236) };
        let mut lx = x + 10.0;
        if line.about_me {
            draw_poly(lx + 5.0, y - 5.0, 4, 5.0, 0.0, GOLD);
            lx += 14.0;
        }
        if line.offscreen {
            lx += txt.draw(txt.p("(远处) ", "(far) "), lx, y, 15, DIM);
        }
        lx += txt.draw(&format!("{}：", line.speaker), lx, y, 15, rgb(150, 200, 255));
        txt.draw(&txt.clip(&line.text, 15, x + w - 8.0 - lx), lx, y, 15, c);
        y += 19.0;
    }
    if pairs > 0 {
        y += 2.0;
        draw_line(x + 8.0, y - 12.0, x + w - 8.0, y - 12.0, 1.0, EDGE);
        txt.draw(txt.p("他们说你", "Said of you"), x + 10.0, y + 6.0, 15, GOLD);
        txt.draw(txt.p("实际发生的", "What in fact happened"), x + 20.0 + col, y + 6.0, 15, rgb(140, 240, 170));
        y += 26.0;
        for i in 0..pairs {
            let (l, r) = (cell(&h.said_of_me, i), cell(&h.did_in_fact, i));
            draw_rectangle(x + 8.0, y - 14.0, w - 16.0, row_h[i] - 2.0, alpha(WHITE, 0.05));
            draw_line(x + 14.0 + col, y - 13.0, x + 14.0 + col, y - 17.0 + row_h[i], 1.0, EDGE);
            for (k, s) in l.iter().take(2).enumerate() {
                txt.draw(s, x + 12.0, y + k as f32 * 17.0, 15, rgb(250, 226, 170));
            }
            for (k, s) in r.iter().take(2).enumerate() {
                txt.draw(s, x + 20.0 + col, y + k as f32 * 17.0, 15, rgb(190, 240, 205));
            }
            y += row_h[i];
        }
    }
    if !h.street_prices.is_empty() {
        let list: Vec<String> = h.street_prices.iter().map(|(a, b)| format!("{a} = {b}")).collect();
        let line = format!("{}{}", txt.p("行情：", "Going rates: "), list.join(" · "));
        txt.draw(&txt.clip(&line, 15, w - 20.0), x + 10.0, y + 4.0, 15, DIM);
    }
}

/// Words about the player from beyond the edge of the screen, pinned to the side they came from.
pub fn draw_edge_voices(snap: &Snapshot, layout: &Layout, txt: &Txt) {
    let recent = snap.hud.talk.iter().filter(|l| l.offscreen && l.about_me && snap.tick.saturating_sub(l.tick) < 150);
    for (i, line) in recent.rev().take(3).enumerate() {
        let side_right = snap
            .agents
            .iter()
            .find(|a| a.name == line.speaker)
            .and_then(|a| layout.get(&a.id))
            .is_some_and(|p| p.x > SCREEN_W * 0.5);
        let label = txt.clip(&format!("{}：{}", line.speaker, line.text), 15, 300.0);
        let w = txt.width(&label, 15) + 46.0;
        let y = 236.0 + i as f32 * 40.0;
        let x = if side_right { SCREEN_W - w - 6.0 } else { 6.0 };
        let age = snap.tick.saturating_sub(line.tick) as f32 / 150.0;
        let a = (1.0 - age) * 2.0;
        panel(x, y, w, 30.0, alpha(rgb(40, 22, 14), 0.9 * a), alpha(rgb(255, 150, 60), a));
        let ax = if side_right { x + w - 16.0 } else { x + 16.0 };
        arrow_head(if side_right { ax + 10.0 } else { ax - 10.0 }, y + 15.0, if side_right { 1.0 } else { -1.0 }, 0.0, 12.0, alpha(rgb(255, 150, 60), a));
        for r in [5.0, 9.0] {
            draw_circle_lines(ax, y + 15.0, r, 1.4, alpha(rgb(255, 200, 140), a * 0.7));
        }
        txt.draw(&label, if side_right { x + 10.0 } else { x + 34.0 }, y + 20.0, 15, alpha(rgb(255, 232, 190), a));
    }
}

/// What the grab key would do, what has been asked of the player, and first-time hints.
pub fn draw_chips(snap: &Snapshot, txt: &Txt) {
    let h = &snap.hud;
    let legend = txt.p(
        "WASD 移动 · Shift 跑 · J 轻击 · K 重击 · L 举防 · 空格 跳 · E 拿 · Q 放 · R 吃 · 1-3 腰包 · Tab 目标 · F 给 · G 给钱 · C 开口 · F1 F2 F3",
        "WASD move · Shift run · J light · K heavy · L guard · Space jump · E take · Q drop · R eat · 1-3 pouch · Tab target · F give · G coin · C speak · F1 F2 F3",
    );
    txt.edged(legend, 12.0, SCREEN_H - 8.0, 15, alpha(DIM, 0.8));
    if let Some(hint) = &h.grab_hint {
        let w = txt.width(hint, 18) + 54.0;
        panel(12.0, SCREEN_H - 66.0, w, 34.0, PLATE, rgb(120, 220, 255));
        round_rect(18.0, SCREEN_H - 61.0, 26.0, 24.0, 4.0, rgb(120, 220, 255));
        txt.draw("E", 25.0, SCREEN_H - 43.0, 18, rgb(10, 20, 30));
        txt.draw(hint, 52.0, SCREEN_H - 43.0, 18, WHITE);
    }
    let mut y = SCREEN_H - 66.0;
    for p in h.prompts.iter().rev().take(2) {
        let w = txt.width(p, 18) + 28.0;
        panel((SCREEN_W - w) * 0.5, y, w, 32.0, PLATE, GOLD);
        txt.centered(p, SCREEN_W * 0.5, y + 22.0, 18, rgb(255, 240, 200));
        y -= 40.0;
    }
    // Things said to the player that can still be answered, with the keys that answer them.
    let index_of = |k: SpeechKind| h.say_menu.iter().position(|o| o.kind == k).filter(|i| *i < 9).map(|i| i + 1);
    for prop in h.pending.iter().take(3) {
        let (w, x) = (620.0, (SCREEN_W - 620.0) * 0.5);
        y -= 16.0;
        panel(x, y, w, 48.0, PLATE, rgb(255, 120, 90));
        speech_icon(prop.kind, x + 24.0, y + 24.0, 32.0);
        let mut cx = x + 46.0;
        cx += txt.draw(&format!("{}：", prop.name), cx, y + 21.0, 18, rgb(150, 200, 255)) + 4.0;
        if let Some(g) = prop.good {
            good_icon(txt, g, cx + 14.0, y + 15.0, 28.0);
            cx += 36.0;
        }
        if let Some(g) = prop.want {
            draw_line(cx, y + 15.0, cx + 10.0, y + 15.0, 2.5, DIM);
            arrow_head(cx + 14.0, y + 15.0, 1.0, 0.0, 7.0, DIM);
            good_icon(txt, g, cx + 32.0, y + 15.0, 28.0);
            cx += 54.0;
        }
        let mut keys: Vec<String> = Vec::new();
        if matches!(prop.kind, SpeechKind::Demand | SpeechKind::Offer) {
            keys.push(format!("F {}", txt.p("给", "give")));
        }
        match (index_of(SpeechKind::Accept), index_of(SpeechKind::Refuse)) {
            (None, None) => keys.push(format!("C {}", txt.p("答复", "answer"))),
            (a, r) => {
                if let Some(i) = a {
                    keys.push(format!("C→{i} {}", txt.p("答应", "accept")));
                }
                if let Some(i) = r {
                    keys.push(format!("C→{i} {}", txt.p("拒绝", "refuse")));
                }
            }
        }
        let keys = keys.join("   ");
        let kw = txt.width(&keys, 15);
        txt.draw(&keys, x + w - kw - 12.0, y + 40.0, 15, rgb(255, 226, 150));
        if let Some(t) = &prop.text {
            txt.draw(&txt.clip(t, 18, x + w - 12.0 - cx), cx, y + 21.0, 18, WHITE);
        }
        bar(x + 46.0, y + 34.0, 180.0, 4.0, prop.ticks_left as f32 / 180.0, rgb(255, 120, 90));
        y -= 40.0;
    }
}

/// The say menu: at most nine things, picked with the number keys, while the street runs at quarter speed.
pub fn draw_say_menu(snap: &Snapshot, txt: &Txt) {
    let opts = &snap.hud.say_menu;
    let n = opts.len().min(9);
    draw_rectangle(0.0, 0.0, SCREEN_W, SCREEN_H, alpha(rgb(10, 16, 40), 0.3));
    let (x, y, w) = (40.0, 204.0, 310.0);
    panel(x, y, w, 48.0 + n as f32 * 36.0 + 24.0, alpha(rgb(14, 16, 26), 0.94), rgb(120, 220, 255));
    txt.draw(txt.p("开口", "Speak"), x + 14.0, y + 28.0, 22, WHITE);
    let slow = txt.p("全场 ¼ 速", "street at ¼ speed");
    txt.draw(slow, x + w - 14.0 - txt.width(slow, 15), y + 26.0, 15, rgb(120, 220, 255));
    for (i, o) in opts.iter().take(9).enumerate() {
        let ry = y + 44.0 + i as f32 * 36.0;
        round_rect(x + 10.0, ry, w - 20.0, 32.0, 5.0, alpha(WHITE, 0.07));
        round_rect(x + 14.0, ry + 4.0, 24.0, 24.0, 4.0, rgb(120, 220, 255));
        txt.draw(&format!("{}", i + 1), x + 20.0, ry + 23.0, 18, rgb(10, 20, 30));
        round_rect(x + 46.0, ry + 1.0, 34.0, 30.0, 6.0, rgb(244, 244, 238));
        speech_icon(o.kind, x + 63.0, ry + 16.0, 28.0);
        txt.draw(&txt.clip(&o.label, 18, w - 110.0), x + 90.0, ry + 23.0, 18, WHITE);
    }
    txt.draw(txt.p("C / Esc 收回", "C / Esc to close"), x + 14.0, y + 48.0 + n as f32 * 36.0 + 12.0, 15, DIM);
}

fn card(w: f32, h: f32, edge: Color) -> (f32, f32) {
    draw_rectangle(0.0, 0.0, SCREEN_W, SCREEN_H, alpha(BLACK, 0.62));
    let (x, y) = ((SCREEN_W - w) * 0.5, (SCREEN_H - h) * 0.5);
    panel(x, y, w, h, alpha(rgb(16, 15, 22), 0.97), edge);
    (x, y)
}

fn name_line(snap: &Snapshot, txt: &Txt, cx: f32, y: f32) {
    match &snap.hud.nickname {
        Some(n) => {
            let lead = txt.p("这条街管你叫", "This street calls you");
            let w = txt.width(lead, 18) + 12.0 + txt.width(n, 28);
            txt.draw(lead, cx - w * 0.5, y, 18, DIM);
            txt.draw(n, cx - w * 0.5 + txt.width(lead, 18) + 12.0, y + 2.0, 28, GOLD);
        }
        None => txt.centered(txt.p("这条街还不认识你", "This street does not know you yet"), cx, y, 18, DIM),
    }
}

/// Wrapped lines, each led by a mark. Returns the y after the last one.
fn bullets(txt: &Txt, lines: &[String], x: f32, mut y: f32, w: f32, c: Color, limit: usize) -> f32 {
    for s in lines.iter().take(limit) {
        draw_poly(x + 5.0, y - 6.0, 4, 4.5, 0.0, c);
        for l in txt.wrap(s, 18, w - 20.0).iter().take(2) {
            txt.draw(l, x + 18.0, y, 18, rgb(236, 236, 240));
            y += 24.0;
        }
        y += 4.0;
    }
    y
}

/// The card before play: what the street calls the player, what it says, and one thing it dreads.
pub fn draw_opening(snap: &Snapshot, txt: &Txt) {
    let (x, y) = card(780.0, 452.0, GOLD);
    let cx = SCREEN_W * 0.5;
    txt.centered(txt.p("回声街", "ECHO STREET"), cx, y + 62.0, 44, WHITE);
    txt.centered(txt.p("你做过的事，会在这条街上被说成别的样子。", "What you do here comes back to you as something else."), cx, y + 94.0, 15, DIM);
    name_line(snap, txt, cx, y + 138.0);
    txt.draw(txt.p("街上流传最广的话（未必是真的）", "What the street says most (true or not)"), x + 40.0, y + 180.0, 18, GOLD);
    let mut ly = y + 210.0;
    if snap.hud.said_of_me.is_empty() {
        txt.draw(txt.p("还没有人说起你。", "Nobody speaks of you yet."), x + 58.0, ly, 18, DIM);
        ly += 28.0;
    } else {
        ly = bullets(txt, &snap.hud.said_of_me, x + 40.0, ly, 700.0, GOLD, 3);
    }
    if !snap.hud.epilogue.is_empty() {
        txt.draw(txt.p("这条街忌讳的事", "What the street dreads"), x + 40.0, ly + 12.0, 18, rgb(190, 150, 250));
        bullets(txt, &snap.hud.epilogue, x + 40.0, ly + 42.0, 700.0, rgb(190, 150, 250), 1);
    }
    txt.centered(txt.p("按任意键走进这条街", "Press any key to walk in"), cx, y + 428.0, 18, rgb(120, 220, 255));
}

/// The card after the end: how it ended and what the street will remember.
pub fn draw_ending(snap: &Snapshot, over: GameOver, txt: &Txt) {
    let (title, edge) = match over {
        GameOver::Died => (txt.p("你死在了这条街上", "You died on this street"), rgb(220, 70, 60)),
        GameOver::ThroughTheGate => (txt.p("你过了闸门", "You are through the gate"), rgb(140, 230, 150)),
    };
    let (x, y) = card(820.0, 520.0, edge);
    let cx = SCREEN_W * 0.5;
    txt.centered(title, cx, y + 60.0, 40, edge);
    name_line(snap, txt, cx, y + 104.0);
    txt.draw(txt.p("这条街会记得", "The street will remember"), x + 40.0, y + 146.0, 18, GOLD);
    let mut ly = bullets(txt, &snap.hud.epilogue, x + 40.0, y + 176.0, 740.0, GOLD, 5);
    let h = &snap.hud;
    let pairs = h.said_of_me.len().min(h.did_in_fact.len()).min(2);
    if pairs > 0 && ly < y + 400.0 {
        ly += 8.0;
        txt.draw(txt.p("他们说你", "Said of you"), x + 40.0, ly, 15, rgb(250, 226, 170));
        txt.draw(txt.p("实际发生的", "What in fact happened"), x + 420.0, ly, 15, rgb(140, 240, 170));
        for i in 0..pairs {
            ly += 22.0;
            txt.draw(&txt.clip(&h.said_of_me[i], 15, 360.0), x + 40.0, ly, 15, rgb(236, 236, 240));
            txt.draw(&txt.clip(&h.did_in_fact[i], 15, 360.0), x + 420.0, ly, 15, rgb(236, 236, 240));
        }
    }
    txt.centered(txt.p("Esc 离开", "Esc to leave"), cx, y + 496.0, 18, DIM);
}

/// Title, a progress bar and one line of text. `frac` in 0..=1.
pub fn draw_loading(txt: &Txt, frac: f32, line: &str) {
    clear_background(rgb(14, 13, 20));
    let cx = SCREEN_W * 0.5;
    txt.centered(txt.p("回声街", "ECHO STREET"), cx, 300.0, 44, WHITE);
    let (w, h) = (520.0, 16.0);
    let (x, y) = (cx - w * 0.5, 360.0);
    round_rect(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 8.0, EDGE);
    round_rect(x, y, w, h, 6.0, rgb(30, 32, 42));
    if frac > 0.01 {
        round_rect(x, y, w * frac.clamp(0.0, 1.0), h, 6.0, GOLD);
    }
    txt.centered(line, cx, 410.0, 18, DIM);
}

/// Extra facts for the F3 panel that only the frontend knows.
pub struct FrontInfo<'a> {
    pub fps: i32,
    pub scripted: bool,
    pub font: Option<&'a str>,
    pub slow: bool,
}

fn source_name(s: Option<MindSource>) -> &'static str {
    match s {
        None => "-",
        Some(MindSource::Local) => "Local",
        Some(MindSource::JevLive) => "JevLive",
        Some(MindSource::JevCache) => "JevCache",
        Some(MindSource::ClaudeLive) => "ClaudeLive",
        Some(MindSource::Template) => "Template",
    }
}

fn light(x: f32, y: f32, s: Option<MindSource>) {
    let c = match s {
        Some(MindSource::JevLive) | Some(MindSource::ClaudeLive) => rgb(90, 230, 120),
        Some(MindSource::JevCache) => rgb(90, 200, 230),
        Some(MindSource::Local) | Some(MindSource::Template) => rgb(230, 170, 60),
        None => rgb(90, 90, 100),
    };
    draw_circle(x, y, 6.5, rgb(10, 10, 14));
    draw_circle(x, y, 5.0, c);
}

/// Two small lights that are always on: where the last appraisal and the last deliberation really came from.
pub fn draw_source_lights(snap: &Snapshot, txt: &Txt) {
    let (x, y) = (SCREEN_W - 150.0, SCREEN_H - 12.0);
    light(x, y - 4.0, snap.last_s1);
    txt.edged("S1", x + 10.0, y, 15, DIM);
    light(x + 50.0, y - 4.0, snap.last_s2);
    txt.edged("S2", x + 60.0, y, 15, DIM);
}

/// F3: sources and counters.
pub fn draw_sources(snap: &Snapshot, txt: &Txt, info: &FrontInfo) {
    let (w, h) = (470.0, 190.0);
    let (x, y) = (SCREEN_W - w - 10.0, SCREEN_H - h - 30.0);
    panel(x, y, w, h, alpha(rgb(10, 12, 18), 0.92), rgb(120, 220, 255));
    txt.draw(txt.p("来源与统计 (F3)", "Sources and counters (F3)"), x + 12.0, y + 24.0, 18, WHITE);
    let row = |i: usize, name: &str, last: Option<MindSource>, s: &SourceStatus| {
        let ry = y + 50.0 + i as f32 * 40.0;
        light(x + 20.0, ry - 5.0, last);
        txt.draw(&format!("{name}  {}: {}", txt.p("最近一次", "last"), source_name(last)), x + 34.0, ry, 15, WHITE);
        let live = if s.live { txt.p("在线", "live") } else { txt.p("离线", "offline") };
        let line = format!(
            "{live} · {} {} · {} {} · {} {} · {} ms",
            txt.p("调用", "calls"),
            s.calls,
            txt.p("缓存", "cache"),
            s.cache_hits,
            txt.p("出错", "errors"),
            s.errors,
            s.avg_latency_ms
        );
        txt.draw(&line, x + 34.0, ry + 18.0, 15, DIM);
    };
    row(0, "S1 Jev", snap.last_s1, &snap.hud.jev);
    row(1, "S2 Claude", snap.last_s2, &snap.hud.claude);
    let seen = snap.agents.iter().filter(|a| !a.unseen && !a.is_player).count();
    let line = format!(
        "tick {} · {} fps · {} {} / {} {} · fx {} · {}",
        snap.tick,
        info.fps,
        txt.p("看得见", "seen"),
        seen,
        txt.p("活着", "alive"),
        snap.hud.alive_npcs,
        snap.fx.len(),
        if info.slow { "0.25x" } else { "1x" }
    );
    txt.draw(&line, x + 12.0, y + 136.0, 15, rgb(190, 255, 200));
    let stage = if info.scripted { txt.p("舞台：脚本木偶（不是模拟）", "stage: scripted puppets (not the simulation)") } else { txt.p("舞台：模拟", "stage: simulation") };
    txt.draw(stage, x + 12.0, y + 156.0, 15, if info.scripted { rgb(255, 170, 90) } else { DIM });
    let font = format!("{} {}", txt.p("字体：", "font:"), info.font.unwrap_or("built-in (no CJK)"));
    txt.draw(&txt.clip(&font, 15, w - 24.0), x + 12.0, y + 176.0, 15, DIM);
}

/// Shown whenever the picture is the scripted stand-in, so nobody takes it for the living street.
pub fn draw_scripted_tag(txt: &Txt) {
    let s = txt.p("演示舞台：脚本木偶，不是模拟", "DEMO STAGE: scripted puppets, not the simulation");
    let w = txt.width(s, 15) + 20.0;
    panel(SCREEN_W - w - 164.0, SCREEN_H - 28.0, w, 22.0, alpha(rgb(60, 30, 10), 0.9), rgb(255, 170, 90));
    txt.draw(s, SCREEN_W - w - 154.0, SCREEN_H - 12.0, 15, rgb(255, 220, 180));
}
