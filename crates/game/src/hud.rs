//! Everything drawn over the street: the player's own state, what was heard, what can be answered or said,
//! the opening and ending cards, the loading screen and the source panel.

use crate::icons::{good_icon, item_icon, speech_icon};
use crate::people::Layout;
use crate::text::Txt;
use crate::view::*;
use contract::{is_dawn, FixtureKind, ItemKind, MindSource, Posture, SourceStatus, SpeechKind, POUCH_SLOTS, WORLD_W};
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

/// The player's body, pockets and the clock. Returns the screen area taken.
pub fn draw_status(snap: &Snapshot, txt: &Txt) -> Rect {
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
    item_icon(ItemKind::Key, 228.0, 157.0, 28.0);
    txt.draw(&format!("×{}", h.keys), 244.0, 164.0, 18, if h.keys > 0 { WHITE } else { DIM });
    // The purse against what the gate takes: the one number that says how far the way out is.
    item_icon(ItemKind::Cash, 286.0, 157.0, 28.0);
    let enough = h.toll > 0 && h.cash >= h.toll;
    txt.draw(txt.p("过闸钱", "gate toll"), 303.0, 150.0, 15, DIM);
    txt.draw(&format!("{}/{}", h.cash, h.toll), 303.0, 170.0, 18, if enough { rgb(140, 240, 150) } else { GOLD });
    bar(20.0, 183.0, 332.0, 4.0, if h.toll == 0 { 1.0 } else { h.cash as f32 / h.toll as f32 }, GOLD);
    Rect::new(10.0, 8.0, 352.0, 184.0)
}

/// The street-talk panel: what was heard, and what was said of the player beside what in fact happened.
/// Returns the screen area taken.
pub fn draw_talk(snap: &Snapshot, txt: &Txt) -> Rect {
    let h = &snap.hud;
    let (x, w) = (SCREEN_W - 440.0, 430.0);
    let shown = &h.talk[h.talk.len().saturating_sub(5)..];
    let pairs = h.said_of_me.len().max(h.did_in_fact.len()).min(2);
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
        lx += txt.draw(&format!("{}{}", line.speaker, txt.p("：", ": ")), lx, y, 15, rgb(150, 200, 255));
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
    Rect::new(x, 8.0, w, height)
}

/// Words about the player from beyond the edge of the screen, pinned to the side they came from,
/// under whatever panel sits in that corner (`left_top`, `right_top`).
pub fn draw_edge_voices(snap: &Snapshot, layout: &Layout, txt: &Txt, left_top: f32, right_top: f32) {
    let recent = snap.hud.talk.iter().filter(|l| l.offscreen && l.about_me && snap.tick.saturating_sub(l.tick) < 150);
    let (mut ly, mut ry) = (left_top + 8.0, right_top + 8.0);
    for line in recent.rev().take(3) {
        let side_right = snap
            .agents
            .iter()
            .find(|a| a.name == line.speaker)
            .and_then(|a| layout.get(&a.id))
            .is_some_and(|p| p.x > SCREEN_W * 0.5);
        let label = txt.clip(&format!("{}{}{}", line.speaker, txt.p("：", ": "), line.text), 15, 300.0);
        let w = txt.width(&label, 15) + 46.0;
        let y = if side_right { &mut ry } else { &mut ly };
        let x = if side_right { SCREEN_W - w - 6.0 } else { 6.0 };
        let age = snap.tick.saturating_sub(line.tick) as f32 / 150.0;
        let a = (1.0 - age) * 2.0;
        panel(x, *y, w, 30.0, alpha(rgb(40, 22, 14), 0.9 * a), alpha(rgb(255, 150, 60), a));
        let ax = if side_right { x + w - 16.0 } else { x + 16.0 };
        arrow_head(if side_right { ax + 10.0 } else { ax - 10.0 }, *y + 15.0, if side_right { 1.0 } else { -1.0 }, 0.0, 12.0, alpha(rgb(255, 150, 60), a));
        for r in [5.0, 9.0] {
            draw_circle_lines(ax, *y + 15.0, r, 1.4, alpha(rgb(255, 200, 140), a * 0.7));
        }
        txt.draw(&label, if side_right { x + 10.0 } else { x + 34.0 }, *y + 20.0, 15, alpha(rgb(255, 232, 190), a));
        *y += 38.0;
    }
}

/// What the grab key would do right now, and where to find the rest of the keys.
pub fn draw_grab_hint(snap: &Snapshot, txt: &Txt) {
    txt.edged(txt.p("H 操作 · Esc 暂停", "H controls · Esc pause"), 12.0, SCREEN_H - 8.0, 15, alpha(DIM, 0.85));
    if let Some(hint) = &snap.hud.grab_hint {
        let w = txt.width(hint, 18) + 54.0;
        let y = SCREEN_H - 64.0;
        panel(12.0, y, w, 34.0, PLATE, rgb(120, 220, 255));
        round_rect(18.0, y + 5.0, 26.0, 24.0, 4.0, rgb(120, 220, 255));
        txt.draw("E", 25.0, y + 23.0, 18, rgb(10, 20, 30));
        txt.draw(hint, 52.0, y + 23.0, 18, WHITE);
    }
}

/// The whole street on one line, between the two top panels: the west wall, the food machines, the gate,
/// the people in view, and where the player stands and which way they look. Returns the screen area taken.
pub fn draw_street_line(snap: &Snapshot, txt: &Txt, left: f32, right: f32) -> Rect {
    let (x, w, y, h) = (left + 10.0, right - left - 20.0, 8.0, 28.0);
    panel(x, y, w, h, PLATE, EDGE);
    let (west, east) = (txt.p("西墙", "wall"), txt.p("闸门", "gate"));
    let lw = txt.draw(west, x + 8.0, y + 19.0, 15, DIM);
    let ew = txt.width(east, 15);
    txt.draw(east, x + w - 8.0 - ew, y + 19.0, 15, GOLD);
    let (x0, x1, ly) = (x + 18.0 + lw, x + w - 18.0 - ew, y + h * 0.5 + 3.0);
    let at = |wx: f32| x0 + (x1 - x0) * (wx / WORLD_W).clamp(0.0, 1.0);
    draw_line(x0, ly, x1, ly, 2.0, rgb(88, 92, 108));
    draw_line(x0, ly - 6.0, x0, ly + 6.0, 3.0, DIM);
    draw_line(x1, ly - 6.0, x1, ly + 6.0, 3.0, GOLD);
    for f in snap.fixtures.iter().filter(|f| f.kind == FixtureKind::Vending) {
        let fx = at(f.pos.x);
        // A machine known to be broken or sold out today is drawn dim; any other may still have food.
        let spent = f.broken || f.stock == 0;
        draw_rectangle(fx - 4.0, ly - 9.0, 8.0, 10.0, if spent { rgb(70, 72, 84) } else { rgb(236, 150, 44) });
        draw_rectangle_lines(fx - 4.0, ly - 9.0, 8.0, 10.0, 1.5, rgb(10, 10, 14));
        if f.broken {
            draw_line(fx - 4.0, ly - 9.0, fx + 4.0, ly + 1.0, 1.5, rgb(214, 62, 48));
        }
    }
    for a in snap.agents.iter().filter(|a| !a.is_player && !a.unseen && a.posture != Posture::Dead) {
        draw_circle(at(a.pos.x), ly + 5.0, 2.2, if a.unrecognised { rgb(130, 136, 160) } else { WHITE });
    }
    if let Some(me) = snap.agents.iter().find(|a| a.is_player) {
        let (mx, c) = (at(me.pos.x), rgb(90, 225, 255));
        let look = if me.facing < 0.0 { -1.0 } else { 1.0 };
        draw_triangle(vec2(mx - 5.0, ly - 12.0), vec2(mx + 5.0, ly - 12.0), vec2(mx, ly - 3.0), c);
        draw_line(mx, ly + 5.0, mx + look * 9.0, ly + 5.0, 2.0, c);
        arrow_head(mx + look * 12.0, ly + 5.0, look, 0.0, 5.0, c);
    }
    Rect::new(x, y, w, h)
}

/// Between the two top panels, from `top` down: things said to the player that can still be answered,
/// with the keys that answer them, and under those the first-time hints. Returns the screen areas taken.
pub fn draw_asks(snap: &Snapshot, txt: &Txt, left: f32, right: f32, top: f32) -> Vec<Rect> {
    let h = &snap.hud;
    let (x, w) = (left + 10.0, right - left - 20.0);
    let mut out = Vec::new();
    let mut y = top;
    let index_of = |k: SpeechKind| h.say_menu.iter().position(|o| o.kind == k).filter(|i| *i < 9).map(|i| i + 1);
    for prop in h.pending.iter().take(3) {
        panel(x, y, w, 50.0, PLATE, rgb(255, 120, 90));
        speech_icon(prop.kind, x + 22.0, y + 19.0, 30.0);
        let mut cx = x + 42.0;
        cx += txt.draw(&format!("{}{}", prop.name, txt.p("：", ": ")), cx, y + 23.0, 18, rgb(150, 200, 255)) + 2.0;
        if let Some(g) = prop.good {
            good_icon(txt, g, cx + 14.0, y + 17.0, 28.0);
            cx += 34.0;
        }
        if let Some(g) = prop.want {
            draw_line(cx, y + 17.0, cx + 10.0, y + 17.0, 2.5, DIM);
            arrow_head(cx + 14.0, y + 17.0, 1.0, 0.0, 7.0, DIM);
            good_icon(txt, g, cx + 32.0, y + 17.0, 28.0);
            cx += 52.0;
        }
        if let Some(t) = &prop.text {
            txt.draw(&txt.clip(t, 18, x + w - 10.0 - cx), cx, y + 23.0, 18, WHITE);
        }
        let mut keys: Vec<String> = Vec::new();
        if matches!(prop.kind, SpeechKind::Demand | SpeechKind::Offer) {
            keys.push(format!("F {}", txt.p("给", "give")));
        }
        match (index_of(SpeechKind::Accept), index_of(SpeechKind::Refuse)) {
            (None, None) => keys.push(format!("C {}", txt.p("答复", "answer"))),
            (a, r) => {
                if let Some(i) = a {
                    keys.push(format!("C {i} {}", txt.p("答应", "accept")));
                }
                if let Some(i) = r {
                    keys.push(format!("C {i} {}", txt.p("拒绝", "refuse")));
                }
            }
        }
        let keys = keys.join("   ");
        txt.draw(&keys, x + w - txt.width(&keys, 15) - 10.0, y + 43.0, 15, rgb(255, 226, 150));
        // How long the asker will still wait for an answer.
        bar(x + 12.0, y + 38.0, 150.0, 4.0, prop.ticks_left as f32 / 180.0, rgb(255, 120, 90));
        out.push(Rect::new(x, y, w, 50.0));
        y += 56.0;
    }
    for p in h.prompts.iter().rev().take(2) {
        let lines = txt.wrap(p, 15, w - 24.0);
        let lines = &lines[..lines.len().min(2)];
        let ph = 12.0 + lines.len() as f32 * 19.0;
        panel(x, y, w, ph, PLATE, GOLD);
        for (i, l) in lines.iter().enumerate() {
            txt.centered(l, x + w * 0.5, y + 21.0 + i as f32 * 19.0, 15, rgb(255, 240, 200));
        }
        out.push(Rect::new(x, y, w, ph));
        y += ph + 6.0;
    }
    out
}

/// The say menu: at most nine things, picked with the number keys, while the street runs at quarter speed.
pub fn draw_say_menu(snap: &Snapshot, txt: &Txt) {
    let opts = &snap.hud.say_menu;
    let n = opts.len().min(9);
    draw_rectangle(0.0, 0.0, SCREEN_W, SCREEN_H, alpha(rgb(10, 16, 40), 0.3));
    let (x, y, w) = (40.0, 204.0, 420.0);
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

/// Every key, as (keys, what it does).
fn controls(txt: &Txt) -> Vec<(&'static str, &'static str)> {
    vec![
        (txt.p("WASD / 方向键", "WASD / arrows"), txt.p("移动（上下 = 街的里外）", "move (up/down = depth)")),
        ("Shift", txt.p("按住跑（耗体力）", "hold to run (costs wind)")),
        ("J", txt.p("轻击", "light strike")),
        ("K", txt.p("重击；对着倒地的人或售货机长按 = 指名打它", "heavy; hold at a fallen body or a machine to aim at it")),
        ("L", txt.p("按住举防（只挡正面）", "hold to guard (front only)")),
        (txt.p("空格", "Space"), txt.p("跳", "jump")),
        ("E", txt.p("拿 / 买 / 翻 / 搜（左下角先写明会做什么）", "take / buy / search (the chip says which)")),
        ("Q", txt.p("放下手里的", "put down what you hold")),
        ("R", txt.p("吃 / 用药", "eat / heal")),
        ("1  2  3", txt.p("用腰包里的那一格", "use that pouch slot")),
        ("Tab", txt.p("把目标光环换到下一个人", "move the target ring")),
        ("F", txt.p("给（有人向你要 = 给他要的）", "give (what was asked for, if anything)")),
        ("G", txt.p("给一枚硬币", "give one coin")),
        ("C", txt.p("开口：数字键选一句，期间全场慢放", "speak: pick with a number; the street slows")),
        ("F1  F2  F3", txt.p("信念层 / 关系层 / 来源与统计", "beliefs / ties / sources")),
        (txt.p("H 或 ?", "H or ?"), txt.p("这张操作表", "this list")),
        ("Esc", txt.p("暂停；再按一次离开", "pause; again to leave")),
    ]
}

/// The controls as rows of key caps and words. Returns the y after the last row.
fn draw_controls(txt: &Txt, rows: &[(&str, &str)], x: f32, mut y: f32, w: f32) -> f32 {
    let cap_w = rows.iter().map(|(k, _)| txt.width(k, 15)).fold(0.0, f32::max) + 14.0;
    for (keys, what) in rows {
        round_rect(x, y - 15.0, cap_w, 20.0, 4.0, rgb(52, 56, 72));
        txt.draw(keys, x + (cap_w - txt.width(keys, 15)) * 0.5, y, 15, rgb(170, 230, 255));
        txt.draw(&txt.clip(what, 15, w - cap_w - 10.0), x + cap_w + 10.0, y, 15, rgb(232, 232, 238));
        y += 23.0;
    }
    y
}

/// The card before play: the way out, what the street already says, and the keys.
pub fn draw_opening(snap: &Snapshot, txt: &Txt) {
    let (x, y) = card(1120.0, 664.0, GOLD);
    let cx = SCREEN_W * 0.5;
    txt.centered(txt.p("回声街", "ECHO STREET"), cx, y + 54.0, 44, WHITE);
    txt.centered(txt.p("你做过的事，会在这条街上被说成别的样子。", "What you do here comes back to you as something else."), cx, y + 82.0, 15, DIM);
    let goal = match txt.lang {
        contract::Lang::Zh => format!("出路只有东头的闸门：过闸要 {} 块钱。吃的只在黎明到货，先到先得。", snap.hud.toll),
        contract::Lang::En => format!("The only way out is the gate at the east end: it takes {} coins. Food comes at dawn, first come first served.", snap.hud.toll),
    };
    txt.centered(&goal, cx, y + 112.0, 18, rgb(255, 240, 200));
    let sight = txt.p(
        "你只看得见脸朝的那一边：背后暗下去的地方有没有人，转过身才知道。",
        "You see only the side you face: who stands in the dark behind you shows when you turn.",
    );
    txt.centered(sight, cx, y + 136.0, 15, DIM);
    draw_line(x + 30.0, y + 148.0, x + 1090.0, y + 148.0, 1.0, EDGE);

    let (lx, lw) = (x + 36.0, 470.0);
    match &snap.hud.nickname {
        Some(n) => {
            let w = txt.draw(txt.p("这条街管你叫", "This street calls you"), lx, y + 170.0, 18, DIM);
            txt.draw(n, lx + w + 12.0, y + 172.0, 28, GOLD);
        }
        None => {
            txt.draw(txt.p("这条街还不认识你。", "This street does not know you yet."), lx, y + 170.0, 18, DIM);
        }
    }
    txt.draw(txt.p("街上流传最广的话（未必是真的）", "What the street says most (true or not)"), lx, y + 212.0, 18, GOLD);
    let mut ly = y + 242.0;
    if snap.hud.said_of_me.is_empty() {
        txt.draw(txt.p("还没有人说起你。", "Nobody speaks of you yet."), lx + 18.0, ly, 18, DIM);
        ly += 28.0;
    } else {
        ly = bullets(txt, &snap.hud.said_of_me, lx, ly, lw, GOLD, 3);
    }
    if !snap.hud.epilogue.is_empty() {
        let dread = rgb(190, 150, 250);
        txt.draw(txt.p("这条街忌讳的事", "What the street dreads"), lx, ly + 14.0, 18, dread);
        bullets(txt, &snap.hud.epilogue, lx, ly + 44.0, lw, dread, 1);
    }

    let rx = x + 540.0;
    draw_line(rx - 18.0, y + 158.0, rx - 18.0, y + 610.0, 1.0, EDGE);
    txt.draw(txt.p("操作（游戏中按 H 再看）", "Controls (H shows them again)"), rx, y + 170.0, 18, rgb(120, 220, 255));
    draw_controls(txt, &controls(txt), rx, y + 200.0, 548.0);
    txt.centered(txt.p("按任意键走进这条街", "Press any key to walk in"), cx, y + 642.0, 22, rgb(120, 220, 255));
}

/// The controls reminder, brought up during play.
pub fn draw_help(txt: &Txt) {
    let rows = controls(txt);
    let (x, y) = card(1120.0, 320.0, rgb(120, 220, 255));
    txt.draw(txt.p("操作", "Controls"), x + 30.0, y + 40.0, 22, WHITE);
    let close = txt.p("H / Esc 收起", "H / Esc to close");
    txt.draw(close, x + 1090.0 - txt.width(close, 15), y + 38.0, 15, DIM);
    let half = rows.len().div_ceil(2);
    draw_controls(txt, &rows[..half], x + 30.0, y + 78.0, 520.0);
    draw_controls(txt, &rows[half..], x + 574.0, y + 78.0, 520.0);
}

/// Esc was pressed once: the street holds still until the player decides.
pub fn draw_leaving(txt: &Txt, keeps: bool) {
    let (_, y) = card(560.0, 150.0, DIM);
    let cx = SCREEN_W * 0.5;
    txt.centered(txt.p("暂停", "Paused"), cx, y + 54.0, 28, WHITE);
    txt.centered(txt.p("再按一次 Esc 离开 · 按别的键继续", "Esc again to leave · any other key to go on"), cx, y + 100.0, 18, DIM);
    let kept = if keeps {
        txt.p("离开时这条街会存下来：下次回来，它还记得你", "leaving keeps the street: next time it will remember you")
    } else {
        txt.p("这一局不存档", "this run is not kept")
    };
    txt.centered(kept, cx, y + 126.0, 15, alpha(DIM, 0.7));
}

/// Something could not be loaded: say what, and wait.
pub fn draw_error(txt: &Txt, msg: &str) {
    clear_background(rgb(14, 13, 20));
    let cx = SCREEN_W * 0.5;
    txt.centered(txt.p("出错了", "Something went wrong"), cx, 280.0, 28, rgb(240, 100, 90));
    let mut y = 330.0;
    for line in txt.wrap(msg, 18, 1000.0).iter().take(6) {
        txt.centered(line, cx, y, 18, WHITE);
        y += 26.0;
    }
    txt.centered(txt.p("按任意键退出", "Press any key to quit"), cx, y + 30.0, 15, DIM);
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
    /// Counters the street keeps since the player walked in: (what is counted, the counts by source).
    pub tally: &'a [(String, String)],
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
    let (w, h) = (560.0, 190.0 + info.tally.len() as f32 * 20.0);
    let (x, y) = (SCREEN_W - w - 10.0, SCREEN_H - h - 30.0);
    panel(x, y, w, h, alpha(rgb(10, 12, 18), 0.92), rgb(120, 220, 255));
    txt.draw(txt.p("来源与统计 (F3)", "Sources and counters (F3)"), x + 12.0, y + 24.0, 18, WHITE);
    for (i, (what, counts)) in info.tally.iter().enumerate() {
        txt.draw(&txt.clip(&format!("{what}: {counts}"), 15, w - 24.0), x + 12.0, y + 196.0 + i as f32 * 20.0, 15, rgb(190, 255, 200));
    }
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
