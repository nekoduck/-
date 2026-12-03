//! Echo Street, the frontend: a window, a loading screen, the fixed-step loop, and the order things are drawn in.
//! Everything it knows about the street comes through `truth::Stage` as a `Snapshot`.

mod assets;
mod boot;
mod fake;
mod fxs;
mod hud;
mod icons;
mod input;
mod people;
mod street;
mod text;
mod view;

use assets::{Assets, Loader};
use boot::{Args, Show};
use contract::{FixtureKind, Posture, DT, PLAYER};
use fxs::Effects;
use input::{Keys, Toggles};
use macroquad::prelude::*;
use people::People;
use std::sync::atomic::{AtomicI32, Ordering};
use street::Street;
use text::Txt;
use truth::{PlayerInput, Snapshot};
use view::{Cam, Fit, SCREEN_H, SCREEN_W};

/// What the process exits with: 0 unless something could not be loaded or written.
static EXIT: AtomicI32 = AtomicI32::new(0);

/// Share of the loading bar given to the art; the rest is the street getting ready.
const ART_SHARE: f32 = 0.3;
/// After the end the street runs on this many ticks behind the card, then holds still.
const AFTERMATH_TICKS: u32 = 90;
/// Never more than this many ticks in one frame: a stall is dropped, not caught up.
const MAX_STEPS: u32 = 3;

fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.iter().any(|a| a == "--help" || a == "-h") {
        println!("{}", boot::USAGE);
        return;
    }
    let args = match boot::parse_args(raw.into_iter()) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("game: {e}\n{}", boot::USAGE);
            std::process::exit(2);
        }
    };
    let conf = Conf {
        window_title: "回声街 Echo Street".to_owned(),
        window_width: SCREEN_W as i32,
        window_height: SCREEN_H as i32,
        high_dpi: false,
        window_resizable: true,
        ..Default::default()
    };
    macroquad::Window::from_config(conf, run(args));
    std::process::exit(EXIT.load(Ordering::Relaxed));
}

/// Screenshots for unattended checks.
struct Shots {
    dir: Option<String>,
    every: u32,
}

impl Shots {
    fn new(args: &Args) -> Result<Shots, String> {
        if let Some(dir) = &args.shots {
            std::fs::create_dir_all(dir).map_err(|e| format!("cannot create screenshot directory {dir}: {e}"))?;
        }
        Ok(Shots { dir: args.shots.clone(), every: args.shot_every })
    }

    /// Write what is on screen now as `<name>.png`.
    fn save(&self, name: &str) {
        let Some(dir) = &self.dir else { return };
        let img = get_screen_data();
        let (w, h) = (img.width as usize, img.height as usize);
        // The frame comes bottom row first, with whatever alpha the last blend left.
        let mut px = Vec::with_capacity(w * h * 4);
        for row in img.bytes.chunks_exact(w * 4).rev() {
            for p in row.chunks_exact(4) {
                px.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
        let path = format!("{dir}/{name}.png");
        if let Err(e) = image::save_buffer(&path, &px, w as u32, h as u32, image::ColorType::Rgba8) {
            eprintln!("game: cannot write {path}: {e}");
            EXIT.store(1, Ordering::Relaxed);
        }
    }

    fn frame(&self, frame: u32) {
        if frame % self.every == 0 {
            self.save(&format!("shot_{frame:05}"));
        }
    }
}

/// Say what went wrong on stderr and, when somebody is watching, on screen until a key is pressed.
async fn fail(txt: &Txt, msg: &str, unattended: bool) {
    eprintln!("game: {msg}");
    EXIT.store(1, Ordering::Relaxed);
    while !unattended && !is_quit_requested() && get_last_key_pressed().is_none() {
        set_camera(&Fit);
        hud::draw_error(txt, msg);
        next_frame().await;
    }
}

/// One thing standing or lying on the street, for drawing back to front.
enum Thing {
    Item(usize),
    Fixture(usize),
    Body(usize),
}

struct Game {
    args: Args,
    txt: Txt,
    assets: Assets,
    street: Street,
    stage: Box<dyn Show>,
    snap: Snapshot,
    people: People,
    fx: Effects,
    cam: Cam,
    keys: Keys,
    /// The opening card is up; the street waits.
    opening: bool,
    /// Esc was pressed once: the street waits for a second Esc or any other key.
    leaving: bool,
    /// Ticks stepped since the end came.
    aftermath: u32,
    /// Time owed to the simulation, in seconds.
    acc: f32,
}

impl Game {
    fn unattended(&self) -> bool {
        self.args.frames.is_some()
    }

    fn step(&mut self) {
        let hands_off = self.args.autoplay.is_some() || self.snap.hud.game_over.is_some();
        let input = if hands_off { PlayerInput::default() } else { self.keys.tick() };
        self.stage.step(&input);
        self.snap = self.stage.snapshot();
        self.fx.absorb(&self.snap);
        self.people.absorb(&self.snap, &mut self.fx);
        if self.snap.hud.game_over.is_some() {
            self.aftermath += 1;
        } else {
            self.aftermath = 0;
        }
    }

    /// Read the keyboard and advance the street by however many ticks this frame owes. Returns false to quit.
    fn update(&mut self) -> bool {
        let over = self.snap.hud.game_over.is_some();
        let esc = is_key_pressed(KeyCode::Escape);
        let had_overlay = self.keys.toggles.say_menu || self.keys.toggles.help;
        self.keys.frame(self.snap.hud.say_menu.len().min(9));
        if self.opening {
            if self.keys.any_pressed && !esc {
                self.opening = false;
            } else if esc {
                return false;
            }
        } else if esc && !had_overlay {
            if over || self.leaving {
                return false;
            }
            self.leaving = true;
        } else if self.leaving && self.keys.any_pressed {
            self.leaving = false;
        }

        // A card on screen: nothing can be said from under it.
        if self.opening || self.leaving || over {
            self.keys.toggles.say_menu = false;
        }
        // The street waits while the player reads: the opening card, the pause plate, the controls.
        let running = !self.opening && !self.leaving && !self.keys.toggles.help && self.aftermath < AFTERMATH_TICKS;
        if !running {
            self.keys.drop_presses();
            self.acc = 0.0;
        } else if self.unattended() {
            self.step();
        } else {
            // The street runs at quarter speed while the player picks what to say.
            let speed = if self.keys.toggles.say_menu { 0.25 } else { 1.0 };
            self.acc += get_frame_time().min(0.1) * speed;
            let mut steps = 0;
            while self.acc >= DT && steps < MAX_STEPS {
                self.acc -= DT;
                steps += 1;
                self.step();
            }
            self.acc = self.acc.min(DT);
        }
        true
    }

    fn draw(&mut self) {
        let snap = &self.snap;
        let t = self.keys.toggles;
        // Bodies glide between the last two ticks; with one tick per frame they are simply where they are.
        let blend = if self.unattended() { 1.0 } else { (self.acc / DT).clamp(0.0, 1.0) };
        let me = self.people.glide(PLAYER, blend);
        if let Some(p) = me {
            let dt = if self.unattended() { DT } else { get_frame_time() };
            self.cam.follow(p.x, dt);
        }
        self.cam.shake = self.fx.shake_offset(snap.tick);
        let cam = &self.cam;
        let layout = self.people.layout(snap, cam, &self.assets, blend);
        // The belief layer shows everybody, seen or not.
        let all_bodies = t.beliefs;

        set_camera(&Fit);
        clear_background(BLACK);
        self.street.backdrop(&self.assets, cam, snap);
        self.people.draw_ties(snap, &layout, &self.txt, false);
        self.people.draw_ground(snap, &layout, &self.assets, all_bodies);

        let mut order: Vec<(f32, Thing)> = Vec::new();
        order.extend(snap.items.iter().enumerate().map(|(i, it)| (it.pos.y, Thing::Item(i))));
        order.extend(snap.fixtures.iter().enumerate().filter(|(_, f)| f.kind != FixtureKind::Doorway).map(|(i, f)| (f.pos.y, Thing::Fixture(i))));
        order.extend(snap.agents.iter().enumerate().filter(|(_, a)| all_bodies || !a.unseen).map(|(i, a)| (a.pos.y, Thing::Body(i))));
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, thing) in &order {
            match thing {
                Thing::Item(i) => street::draw_item(&snap.items[*i], cam, &self.txt),
                Thing::Fixture(i) => {
                    let f = &snap.fixtures[*i];
                    let near = me.is_some_and(|p| (p.x - f.pos.x).abs() < 150.0);
                    street::draw_fixture(f, cam, &self.assets, &self.txt, near);
                }
                Thing::Body(i) => {
                    let a = &snap.agents[*i];
                    if let Some(p) = layout.get(&a.id) {
                        self.people.draw_body(a, p, &self.assets, snap, a.unseen);
                    }
                }
            }
        }
        // The player's own body shows faintly through whoever stands in front of it.
        if let (Some(a), Some(p)) = (snap.agents.iter().find(|a| a.is_player && a.posture != Posture::Dead), layout.get(&PLAYER)) {
            self.people.draw_body(a, p, &self.assets, snap, true);
        }
        self.fx.draw(cam, snap, &self.txt);
        self.street.weather(cam, snap, me.map(|p| p.x));
        if t.ties {
            self.people.draw_ties(snap, &layout, &self.txt, true);
        }
        if t.beliefs {
            self.people.draw_beliefs(snap, &layout, cam, &self.txt);
        }

        // Panels first, so that faces and speech can keep clear of them and are never hidden by them.
        let status = hud::draw_status(snap, &self.txt);
        let talk = hud::draw_talk(snap, &self.txt);
        let line = hud::draw_street_line(snap, &self.txt, status.x + status.w, talk.x);
        let mut panels = hud::draw_asks(snap, &self.txt, status.x + status.w, talk.x, line.y + line.h + 6.0);
        panels.extend([status, talk, line]);
        self.people.draw_overhead(snap, &layout, cam, &self.txt, &panels);
        hud::draw_edge_voices(snap, &layout, &self.txt, status.y + status.h, talk.y + talk.h);
        hud::draw_grab_hint(snap, &self.txt);
        hud::draw_source_lights(snap, &self.txt);
        let scripted = boot::is_scripted(&self.args);
        if scripted {
            hud::draw_scripted_tag(&self.txt);
        }
        if t.sources {
            let tally = self.stage.tally();
            let info = hud::FrontInfo { fps: get_fps(), scripted, font: self.txt.font_path.as_deref(), slow: t.say_menu, tally: &tally };
            hud::draw_sources(snap, &self.txt, &info);
        }
        if t.say_menu {
            hud::draw_say_menu(snap, &self.txt);
        }
        if self.opening {
            hud::draw_opening(snap, &self.txt);
        } else if let Some(over) = snap.hud.game_over {
            hud::draw_ending(snap, over, &self.txt);
        } else if self.leaving {
            hud::draw_leaving(&self.txt, boot::keeps_street(&self.args));
        } else if t.help {
            hud::draw_help(&self.txt);
        }
    }
}

async fn run(mut args: Args) {
    prevent_quit();
    let unattended = args.frames.is_some();
    let txt = Txt::load(args.lang);
    // Without a font for Chinese the street itself must speak English too.
    args.lang = txt.lang;
    let shots = match Shots::new(&args) {
        Ok(s) => s,
        Err(e) => return fail(&txt, &e, unattended).await,
    };

    // The art, a group of frames at a time.
    let mut loader = Loader::new();
    loop {
        if is_quit_requested() {
            return;
        }
        let done = match loader.step() {
            Ok(f) => f,
            Err(e) => return fail(&txt, &e, unattended).await,
        };
        set_camera(&Fit);
        hud::draw_loading(&txt, done * ART_SHARE, txt.p("搬布景…", "Setting the street…"));
        next_frame().await;
        if done >= 1.0 {
            break;
        }
    }
    let assets = match loader.finish() {
        Ok(a) => a,
        Err(e) => return fail(&txt, &e, unattended).await,
    };

    // The street itself, a slice at a time.
    let mut warm = match boot::begin(&args) {
        Ok(w) => w,
        Err(e) => return fail(&txt, &e, unattended).await,
    };
    let waiting = if warm.returning() {
        txt.p("你不在的这几天，这条街照常过日子…", "The street has gone on living while you were away…")
    } else {
        txt.p("这条街在你来之前已经过了好些天…", "The street has been living for days before you…")
    };
    let mut shot_loading = false;
    loop {
        if is_quit_requested() {
            return;
        }
        let done = warm.advance();
        set_camera(&Fit);
        hud::draw_loading(&txt, ART_SHARE + (1.0 - ART_SHARE) * done, waiting);
        if !shot_loading && done >= 0.5 {
            shots.save("loading");
            shot_loading = true;
        }
        next_frame().await;
        if done >= 1.0 {
            break;
        }
    }
    let stage = warm.finish();

    let snap = stage.snapshot();
    let l = args.layers;
    let mut game = Game {
        street: Street::new(&assets),
        keys: Keys::new(Toggles { beliefs: l.beliefs, ties: l.ties, sources: l.sources, say_menu: l.say, help: l.help }),
        people: People::new(),
        fx: Effects::new(),
        cam: Cam::new(),
        opening: true,
        leaving: false,
        aftermath: 0,
        acc: 0.0,
        args,
        txt,
        assets,
        stage,
        snap,
    };
    game.fx.absorb(&game.snap);
    game.people.absorb(&game.snap, &mut game.fx);
    if let Some(p) = game.people.glide(PLAYER, 1.0) {
        game.cam.snap_to(p.x);
    }

    let mut frame: u32 = 0;
    let mut shot_opening = false;
    // A counted run steps one tick per frame. With live sources that must not outrun the clock: their
    // answers take real time, and one that comes back too many ticks late is thrown away.
    let paced = unattended && !game.args.offline && !game.args.fake;
    loop {
        let began = get_time();
        if is_quit_requested() || !game.update() {
            break;
        }
        game.draw();
        if game.opening {
            if !shot_opening {
                shots.save("opening");
                shot_opening = true;
            }
            // Nobody is there to press a key: one look at the card, then on.
            if unattended {
                game.opening = false;
            }
        } else {
            frame += 1;
            shots.frame(frame);
            if game.args.frames.is_some_and(|n| frame >= n) {
                break;
            }
        }
        next_frame().await;
        if paced {
            let spare = DT as f64 - (get_time() - began);
            if spare > 0.0 {
                std::thread::sleep(std::time::Duration::from_secs_f64(spare));
            }
        }
    }
    // The run is over, however it ended: keep the street and say how it went.
    for line in game.stage.close() {
        println!("game: {line}");
    }
}
