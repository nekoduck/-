//! What the street does to everyone alike: dawn deliveries, rot, arrivals, weather, hunger and rest.

use crate::state::*;
use crate::tune::*;
use crate::{Place, World};
use contract::*;
use truth::{DeathCause, EventKind, HealCause};

impl World {
    pub(crate) fn dawn(&mut self, now: Tick) {
        let day = day_of(now, self.day_ticks);
        self.emit(EventKind::DayBegan { day });
        self.spoil(now);
        self.deliver(day);
        self.arrivals(day);
    }

    /// Yesterday's food turns to scraps; yesterday's scraps rot away. Nothing keeps.
    fn spoil(&mut self, now: Tick) {
        let keeps = (FOOD_KEEPS_DAYS * self.day_ticks as f32) as Tick;
        for ix in 0..self.items.len() {
            let it = &self.items[ix];
            let (item, kind) = (it.id, it.kind);
            if it.place == Place::Gone || !kind.is_edible() || now - it.born < keeps {
                continue;
            }
            if kind == ItemKind::Food {
                self.items[ix].kind = ItemKind::Scraps;
                self.items[ix].born = now;
                self.emit(EventKind::Spoiled { item, from: kind, to: Some(ItemKind::Scraps) });
                continue;
            }
            if let Place::Hand(a) | Place::Pouch(a, _) = it.place {
                let b = self.bi(a).expect("holder exists");
                self.unhand(b, item);
            }
            self.items[ix].place = Place::Gone;
            self.emit(EventKind::Spoiled { item, from: kind, to: None });
        }
    }

    /// The day's delivery replaces whatever was left. Broken machines come back mended.
    pub(crate) fn deliver(&mut self, day: u32) {
        let mut rng = self.root.stream(Stream::Restock, day);
        let machines: Vec<usize> = (0..self.fixtures.len()).filter(|&fi| self.fixtures[fi].kind == FixtureKind::Vending).collect();
        let food = FOOD_PER_DAY + ((1.0 - self.scarcity.clamp(0.0, 1.0)) * FOOD_ABUNDANCE_EXTRA).round() as u32;
        let shares = split(food, machines.len(), FOOD_MIN_PER_MACHINE, &mut rng);
        for fi in 0..self.fixtures.len() {
            let count = match self.fixtures[fi].kind {
                FixtureKind::Vending => shares[machines.iter().position(|&m| m == fi).expect("listed")],
                FixtureKind::Dumpster => DUMPSTER_SCRAPS,
                FixtureKind::ClinicBox if day.is_multiple_of(CLINIC_EVERY_DAYS) => 1,
                _ => continue,
            };
            let f = &mut self.fixtures[fi];
            f.stock = count;
            f.broken = false;
            f.hits = 0;
            let (fixture, kind) = (f.id, f.gives.expect("gives something"));
            self.emit(EventKind::Restocked { fixture, kind, count });
        }
    }

    /// Each empty place on the street may be taken by someone new, walking in from the west.
    fn arrivals(&mut self, day: u32) {
        let mut rng = self.root.stream(Stream::Arrivals, day);
        let here = (0..self.bodies.len()).filter(|&i| self.present(i) && self.motors[i].counted).count() as u32;
        for _ in here..self.pop_cap {
            if !rng.chance(ARRIVAL_CHANCE) {
                continue;
            }
            let body = [BodyType::Light, BodyType::Medium, BodyType::Heavy][rng.weighted(&[LIGHT_SHARE, 1.0 - LIGHT_SHARE - HEAVY_SHARE, HEAVY_SHARE])];
            let cash = ARRIVAL_CASH_MIN + rng.below(ARRIVAL_CASH_SPAN) as u32;
            let y = rng.range(START_DEPTH.0, START_DEPTH.1);
            self.enter(AgentId(self.next_agent), body, cash, y, true);
        }
    }

    pub(crate) fn weather(&mut self, now: Tick) {
        if now < self.weather_next {
            return;
        }
        self.raining = !self.raining;
        self.weather_n += 1;
        self.weather_next = now + self.spell();
        self.emit(EventKind::WeatherChanged { raining: self.raining });
    }

    /// How long the current stretch of weather lasts.
    pub(crate) fn spell(&self) -> Tick {
        let (lo, hi) = if self.raining { RAIN_SPELL } else { DRY_SPELL };
        let days = self.root.stream(Stream::Weather, self.weather_n).range(lo, hi);
        ((days * self.day_ticks as f32) as Tick).max(1)
    }

    /// Hunger always runs. Stamina and health come back only at rest, and nobody settles into rest in a doorway.
    pub(crate) fn metabolise(&mut self, now: Tick) {
        let per_tick = 1.0 / self.day_ticks as f32;
        for i in 0..self.bodies.len() {
            if !self.present(i) {
                continue;
            }
            let b = &mut self.bodies[i];
            let m = &mut self.motors[i];
            b.hunger = (b.hunger + HUNGER_PER_DAY * body_spec(b.body).appetite * per_tick).min(1.0);
            if b.hunger >= 1.0 {
                m.starve_ticks += 1;
            }
            // (`resting` is never true in a doorway; a body knocked flat mends wherever it lies.)
            if m.resting || m.down.is_some() {
                b.stamina = (b.stamina + REST_STAMINA_PER_SEC * DT).min(1.0);
                if b.hunger < REST_HEAL_MAX_HUNGER && b.health < 1.0 {
                    m.rest_ticks += 1;
                }
            }
            // Once a second per body, staggered by id: one lump, one ledger event.
            if !(now + b.id.0 as Tick).is_multiple_of(LUMP_TICKS) {
                continue;
            }
            let who = b.id;
            let mending = matches!(m.act, Act::Use { .. }) || m.healed_at.is_some_and(|t| now < t + LUMP_TICKS);
            if m.rest_ticks > 0 && !mending {
                let amount = (std::mem::take(&mut m.rest_ticks) as f32 * REST_HEAL_PER_DAY * per_tick).min(1.0 - b.health);
                if amount > 0.0 {
                    b.health += amount;
                    m.healed_at = Some(now);
                    self.emit(EventKind::Healed { who, amount, cause: HealCause::Rest });
                }
            }
            let starved = std::mem::take(&mut self.motors[i].starve_ticks);
            if starved > 0 {
                let damage = starved as f32 * STARVE_PER_DAY * per_tick;
                self.bodies[i].health -= damage;
                self.emit(EventKind::Starved { who, damage });
                if self.bodies[i].health <= 0.0 {
                    self.die(i, DeathCause::Starvation, now);
                }
            }
        }
    }
}

/// Split a delivery over `n` machines: everyone gets `least`, the rest falls unevenly.
fn split(total: u32, n: usize, least: u32, rng: &mut Rng) -> Vec<u32> {
    if n == 0 {
        return Vec::new();
    }
    let least = least.min(total / n as u32);
    let spare = total - least * n as u32;
    let weights: Vec<f32> = (0..n).map(|_| -rng.f32().max(1e-6).ln()).collect();
    let sum: f32 = weights.iter().sum();
    let mut shares: Vec<u32> = weights.iter().map(|w| least + (spare as f32 * w / sum) as u32).collect();
    let mut left = total - shares.iter().sum::<u32>().min(total);
    while left > 0 {
        shares[rng.below(n)] += 1;
        left -= 1;
    }
    shares
}
