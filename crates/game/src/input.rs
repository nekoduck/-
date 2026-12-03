//! Keyboard to `PlayerInput`. Held keys are read each tick; key presses are queued so that none is lost
//! between a frame and the next tick.

use contract::Vec2 as Wv;
use macroquad::prelude::*;
use std::collections::VecDeque;
use truth::{PlayerInput, Press};

/// While K stays down, `Press::Heavy` is sent again this often. A heavy press that arrives while the
/// previous one is still winding up is how "hold K" (name the fallen body or the machine) reaches the simulation.
const HEAVY_REPEAT_TICKS: u32 = 10;

/// The debug layers, the say menu and the controls reminder: frontend state that the keyboard also drives.
#[derive(Default, Clone, Copy)]
pub struct Toggles {
    pub beliefs: bool,
    pub ties: bool,
    pub sources: bool,
    pub say_menu: bool,
    pub help: bool,
}

pub struct Keys {
    presses: VecDeque<Press>,
    heavy_held: u32,
    pub toggles: Toggles,
    /// Any key went down this frame (dismisses the opening card).
    pub any_pressed: bool,
}

const DIGITS: [KeyCode; 9] =
    [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9];

impl Keys {
    pub fn new(toggles: Toggles) -> Keys {
        Keys { presses: VecDeque::new(), heavy_held: 0, toggles, any_pressed: false }
    }

    /// Forget presses that were made while the street stood still (a card was up).
    pub fn drop_presses(&mut self) {
        self.presses.clear();
        self.heavy_held = 0;
    }

    fn push(&mut self, p: Press) {
        if self.presses.len() < 4 {
            self.presses.push_back(p);
        }
    }

    /// Once per rendered frame: collect key presses. `say_len` is how many things can be said right now.
    pub fn frame(&mut self, say_len: usize) {
        self.any_pressed = get_last_key_pressed().is_some();
        for (key, flag) in [(KeyCode::F1, 0), (KeyCode::F2, 1), (KeyCode::F3, 2)] {
            if is_key_pressed(key) {
                match flag {
                    0 => self.toggles.beliefs ^= true,
                    1 => self.toggles.ties ^= true,
                    _ => self.toggles.sources ^= true,
                }
            }
        }
        if is_key_pressed(KeyCode::H) || is_key_pressed(KeyCode::Slash) {
            self.toggles.help ^= true;
        }
        if is_key_pressed(KeyCode::C) {
            self.toggles.say_menu = !self.toggles.say_menu && say_len > 0;
        }
        if is_key_pressed(KeyCode::Escape) {
            self.toggles.say_menu = false;
            self.toggles.help = false;
        }
        if say_len == 0 {
            self.toggles.say_menu = false;
        }
        for (i, key) in DIGITS.iter().enumerate() {
            if !is_key_pressed(*key) {
                continue;
            }
            if self.toggles.say_menu {
                if i < say_len {
                    self.push(Press::Say(i as u8));
                    self.toggles.say_menu = false;
                }
            } else if i < 3 {
                self.push(Press::UseSlot(i as u8));
            }
        }
        let map = [
            (KeyCode::Space, Press::Jump),
            (KeyCode::J, Press::Light),
            (KeyCode::K, Press::Heavy),
            (KeyCode::E, Press::Grab),
            (KeyCode::Q, Press::Drop),
            (KeyCode::R, Press::Use),
            (KeyCode::Tab, Press::CycleTarget),
            (KeyCode::F, Press::Give),
            (KeyCode::G, Press::GiveCoin),
        ];
        for (key, press) in map {
            if is_key_pressed(key) {
                self.push(press);
            }
        }
    }

    /// Once per tick: what the body is asked to do now.
    pub fn tick(&mut self) -> PlayerInput {
        let down = |a: KeyCode, b: KeyCode| is_key_down(a) || is_key_down(b);
        let mut dir = Wv::ZERO;
        if down(KeyCode::A, KeyCode::Left) {
            dir.x -= 1.0;
        }
        if down(KeyCode::D, KeyCode::Right) {
            dir.x += 1.0;
        }
        if down(KeyCode::W, KeyCode::Up) {
            dir.y -= 1.0;
        }
        if down(KeyCode::S, KeyCode::Down) {
            dir.y += 1.0;
        }
        if is_key_down(KeyCode::K) {
            self.heavy_held += 1;
            if self.heavy_held % HEAVY_REPEAT_TICKS == 0 && self.presses.is_empty() {
                self.push(Press::Heavy);
            }
        } else {
            self.heavy_held = 0;
        }
        PlayerInput { dir, run: down(KeyCode::LeftShift, KeyCode::RightShift), guard: is_key_down(KeyCode::L), press: self.presses.pop_front() }
    }
}
