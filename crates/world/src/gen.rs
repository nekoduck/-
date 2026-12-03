//! Laying out the street, and letting bodies onto it.

use crate::fight::wear_of;
use crate::state::*;
use crate::tune::*;
use crate::{BodyTruth, FixtureTruth, Place, World, WorldConfig};
use contract::*;
use truth::EventKind;

impl World {
    /// A new street at the first dawn: fixtures, bodies 1..=n_npcs, keys, loose weapons, the day's delivery.
    pub fn generate(cfg: &WorldConfig) -> World {
        let root = Rng::new(cfg.seed);
        let mut rng = root.stream(Stream::WorldGen, 0);
        let mut w = World {
            seed: cfg.seed,
            pop_cap: cfg.pop_cap,
            day_ticks: cfg.day_ticks.max(1),
            scarcity: cfg.scarcity,
            gravity_wells: cfg.gravity_wells,
            root,
            tick: 0,
            raining: false,
            weather_next: 0,
            weather_n: 0,
            toll: 0,
            bodies: Vec::new(),
            motors: Vec::new(),
            items: Vec::new(),
            uses: Vec::new(),
            fixtures: Vec::new(),
            events: Vec::new(),
            events_returned: false,
            traces: Vec::new(),
            stepping: false,
            next_item: 1,
            next_utterance: 0,
            next_agent: 1,
            cash_in: 0,
            cash_out: 0,
        };
        w.weather_next = w.spell();

        // Fixtures. Supply sits on the main path; with the traps off it moves to the kerb.
        let supply_y = if cfg.gravity_wells { CENTRE_Y } else { KERB_Y };
        for b in 0..N_BLOCKS {
            let x0 = b as f32 * BLOCK_W;
            let mut wall = |at: (f32, f32)| Vec2::new(x0 + at.0 + rng.range(-at.1, at.1), rng.range(WALL_Y.0, WALL_Y.1));
            let (dumpster, doors, stashes, clinic) = (wall(DUMPSTER_AT), DOORWAYS_AT.map(&mut wall), STASHES_AT.map(&mut wall), wall(CLINIC_AT));
            let vending = Vec2::new(x0 + VENDING_AT.0 + rng.range(-VENDING_AT.1, VENDING_AT.1), supply_y + rng.range(-VENDING_DEPTH_JITTER, VENDING_DEPTH_JITTER));
            w.add_fixture(FixtureKind::Vending, vending);
            w.add_fixture(FixtureKind::Dumpster, dumpster);
            for p in doors {
                w.add_fixture(FixtureKind::Doorway, p);
            }
            for p in stashes {
                w.add_fixture(FixtureKind::Stash, p);
            }
            // Clinic boxes stand in the first and third blocks only.
            if b % 2 == 0 {
                w.add_fixture(FixtureKind::ClinicBox, clinic);
            }
        }
        w.add_fixture(FixtureKind::Gate, Vec2::new(WORLD_W - GATE_INSET, CENTRE_Y));

        // Bodies, spread over the blocks.
        let n = cfg.n_npcs as usize;
        let light = (n as f32 * LIGHT_SHARE).round() as usize;
        let heavy = (n as f32 * HEAVY_SHARE).round() as usize;
        let mut builds: Vec<BodyType> = (0..n).map(|k| if k < light { BodyType::Light } else if k < light + heavy { BodyType::Heavy } else { BodyType::Medium }).collect();
        rng.shuffle(&mut builds);
        for (k, body) in builds.into_iter().enumerate() {
            let x0 = (k % N_BLOCKS as usize) as f32 * BLOCK_W;
            let mut pos = Vec2::ZERO;
            for _ in 0..20 {
                pos = Vec2::new(x0 + rng.range(START_MARGIN, BLOCK_W - START_MARGIN), rng.range(START_DEPTH.0, START_DEPTH.1));
                if w.bodies.iter().all(|o| o.pos.dist(pos) > 3.0 * BODY_RADIUS) {
                    break;
                }
            }
            let cash = START_CASH_MIN + rng.below(START_CASH_SPAN) as u32;
            let i = w.place_body(AgentId(k as u32 + 1), body, pos, cash, true);
            w.bodies[i].facing = if rng.chance(0.5) { 1.0 } else { -1.0 };
            w.bodies[i].hunger = rng.range(START_HUNGER.0, START_HUNGER.1);
        }

        // Lockboxes: each has one key, worn by someone at random, and a little cash inside.
        if cfg.gravity_wells {
            let stashes: Vec<usize> = (0..w.fixtures.len()).filter(|&fi| w.fixtures[fi].kind == FixtureKind::Stash).collect();
            let mut holders: Vec<usize> = (0..n).collect();
            rng.shuffle(&mut holders);
            for (k, fi) in stashes.into_iter().take(N_KEYS_MAX).enumerate() {
                let (fixture, at) = (w.fixtures[fi].id, w.fixtures[fi].pos);
                let cash = rng.below(STASH_START_CASH_SPAN) as u32;
                w.fixtures[fi].cash = cash;
                w.cash_in += cash as u64;
                let key = w.mint(ItemKind::Key, Place::Ground(at), Some(fixture), 0, 0);
                // With nobody (or no room) to wear it, the key lies at its box.
                if n == 0 || !w.stow(holders[k % n], key, true) {
                    w.emit(EventKind::Placed { item: key, kind: ItemKind::Key, cash: 0, pos: at });
                }
            }
            w.toll = (w.cash_in as f32 * TOLL_FRACTION).round() as u32;
        }
        let gate = w.fixtures.len() - 1;
        w.fixtures[gate].price = Some(w.toll);

        for i in 0..w.bodies.len() {
            let b = &w.bodies[i];
            let items = w.carried_ids(i).into_iter().map(|id| (id, w.kind_of(id).expect("exists"))).collect();
            w.emit(EventKind::Spawned { who: b.id, body: b.body, pos: b.pos, cash: b.cash, items });
        }

        // A few things to fight with, lying about.
        for bat in WEAPONS_ON_GROUND {
            let kind = if bat { ItemKind::Bat } else { ItemKind::Pipe };
            let pos = Vec2::new(rng.range(START_MARGIN, WORLD_W - START_MARGIN), rng.range(START_DEPTH.0, START_DEPTH.1));
            let item = w.mint(kind, Place::Ground(pos), None, 0, 0);
            let used = rng.below(START_WEAR_SPAN) as u32;
            w.uses.push((item, used));
            let ix = w.ii(item).expect("just minted");
            w.items[ix].wear = wear_of(used);
            w.emit(EventKind::Placed { item, kind, cash: 0, pos });
        }

        w.emit(EventKind::DayBegan { day: 0 });
        w.deliver(0);
        let order = w.draw_order(0);
        w.settle(0, &order);
        w
    }

    /// Put a new body in at the west wall. This is how anyone from outside comes onto the street.
    pub fn spawn_body(&mut self, id: AgentId, body: BodyType, cash: u32) {
        if self.events_returned {
            self.events.clear();
            self.events_returned = false;
        }
        self.enter(id, body, cash, CENTRE_Y, false);
        let order = self.draw_order(self.tick);
        self.settle(self.tick.saturating_sub(1), &order);
    }

    /// Take a body off the street without the gate: it walks out the way it came, with what it carries.
    /// The same bookkeeping as leaving through the gate, minus the toll. Nothing happens if it is not here.
    pub fn withdraw(&mut self, id: AgentId) {
        let Some(i) = self.bi(id).filter(|&i| self.present(i)) else { return };
        if self.events_returned {
            self.events.clear();
            self.events_returned = false;
        }
        for f in self.fixtures.iter_mut().filter(|f| f.occupant == Some(id)) {
            f.occupant = None;
        }
        self.bodies[i].in_doorway = None;
        self.walk_off(i);
    }

    /// What someone who is no longer here still had on them is left lying where they lay.
    fn spill(&mut self, i: usize) {
        let pos = self.bodies[i].pos;
        for item in self.carried_ids(i) {
            if let Some(ix) = self.ii(item) {
                self.items[ix].place = Place::Ground(pos);
                let kind = self.items[ix].kind;
                self.emit(EventKind::Placed { item, kind, cash: 0, pos });
            }
        }
        self.bodies[i].held = None;
        self.bodies[i].pouch = [None; POUCH_SLOTS];
        let cash = std::mem::take(&mut self.bodies[i].cash);
        if cash > 0 {
            let item = self.mint(ItemKind::Cash, Place::Ground(pos), None, cash, self.tick);
            self.emit(EventKind::Placed { item, kind: ItemKind::Cash, cash, pos });
        }
    }

    /// A body walks in from the west, at about depth `y`, clear of whoever stands there already.
    /// Someone who died or left earlier may come in again under the same id, as a fresh body.
    pub(crate) fn enter(&mut self, id: AgentId, body: BodyType, cash: u32, y: f32, counted: bool) {
        if let Some(i) = self.bi(id) {
            if self.present(i) {
                return;
            }
            if !self.bodies[i].left {
                self.spill(i);
            }
            self.bodies.remove(i);
            self.motors.remove(i);
        }
        let clear = |p: Vec2| (0..self.bodies.len()).all(|j| !self.present(j) || self.bodies[j].pos.dist(p) >= 2.0 * BODY_RADIUS);
        // Try the asked-for depth, then alternate to either side of it.
        let step = 2.0 * BODY_RADIUS + 2.0;
        let pos = (0..12)
            .map(|k| Vec2::new(SPAWN_X, y + ((k + 1) / 2) as f32 * step * if k % 2 == 0 { 1.0 } else { -1.0 }))
            .find(|p| (0.0..=WORLD_D).contains(&p.y) && clear(*p))
            .unwrap_or(Vec2::new(SPAWN_X, y));
        self.place_body(id, body, pos, cash, counted);
        self.emit(EventKind::Spawned { who: id, body, pos, cash, items: Vec::new() });
        self.sight(pos, Witnessed::Arrived { who: Some(id) }, false);
    }

    fn place_body(&mut self, id: AgentId, body: BodyType, pos: Vec2, cash: u32, counted: bool) -> usize {
        let i = self.bodies.partition_point(|b| b.id < id);
        self.bodies.insert(
            i,
            BodyTruth {
                id,
                body,
                pos,
                z: 0.0,
                facing: 1.0,
                health: 1.0,
                stamina: 1.0,
                hunger: 0.0,
                doing: Doing::Idle,
                doing_t: 0.0,
                posture: Posture::Fine,
                held: None,
                pouch: [None; POUCH_SLOTS],
                cash,
                in_doorway: None,
                squared: false,
                alive: true,
                left: false,
                since_hit: u32::MAX / 2,
                arrived: self.tick,
            },
        );
        self.motors.insert(i, Motor::new(counted));
        self.next_agent = self.next_agent.max(id.0 + 1);
        self.cash_in += cash as u64;
        i
    }

    fn add_fixture(&mut self, kind: FixtureKind, pos: Vec2) {
        let gives = match kind {
            FixtureKind::Vending => Some(ItemKind::Food),
            FixtureKind::Dumpster => Some(ItemKind::Scraps),
            FixtureKind::ClinicBox => Some(ItemKind::Medkit),
            _ => None,
        };
        let price = (kind == FixtureKind::Vending).then_some(COIN_PRICE);
        let id = FixtureId(self.fixtures.len() as u32 + 1);
        self.fixtures.push(FixtureTruth { id, kind, pos, gives, price, stock: 0, cash: 0, broken: false, occupant: None, hits: 0 });
    }
}
