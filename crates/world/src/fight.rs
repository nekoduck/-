//! Strikes, guards, feints, falls and deaths. Blows that land on the same tick are resolved together.

use crate::state::*;
use crate::tune::*;
use crate::{Place, World};
use contract::*;
use truth::{DeathCause, EventKind};

/// What one body took from all the blows of a tick.
#[derive(Default)]
struct Taken {
    hurt: f32,
    /// At least one blow got past the guard.
    open: bool,
    knocked: bool,
    lights: u32,
    /// The one who hit hardest.
    worst: Option<(f32, usize)>,
}

impl World {
    pub(crate) fn begin_strike(&mut self, i: usize, heavy: bool, at: Option<Target>, now: Tick) {
        let m = &self.motors[i];
        let airborne = m.air.is_some();
        if m.down.is_some() || m.busy() || now < m.say_until {
            return self.refuse(i, Verb::Strike, Refusal::Busy);
        }
        let at_ease = now >= m.squared_until;
        let b = &self.bodies[i];
        let weapon = b.held.and_then(|id| self.kind_of(id).filter(|k| k.is_weapon()).map(|k| (id, k))).filter(|_| !airborne);
        let spec = if airborne { AIR_STRIKE } else { strike_spec(heavy, weapon.map(|w| w.1)) };
        if b.stamina < spec.stamina {
            return self.refuse(i, Verb::Strike, Refusal::Busy);
        }
        let heavy = heavy && !airborne;
        let reach = body_spec(b.body).reach + spec.reach_bonus;
        let mut aim = Aim::Bodies;
        let mut named = None;
        match at {
            Some(Target::Fixture(f)) => {
                // Only a machine, a dumpster or a clinic box, and only with weight or a weapon behind the blow.
                let breakable = |k| matches!(k, FixtureKind::Vending | FixtureKind::Dumpster | FixtureKind::ClinicBox);
                let Some(fx) = self.fi(f).map(|fi| &self.fixtures[fi]).filter(|fx| breakable(fx.kind)) else {
                    return self.refuse(i, Verb::Strike, Refusal::Nothing);
                };
                if airborne || !(heavy || weapon.is_some()) {
                    return self.refuse(i, Verb::Strike, Refusal::Nothing);
                }
                if b.pos.dist(fx.pos) > reach + FIXTURE_PAD {
                    return self.refuse(i, Verb::Strike, Refusal::OutOfReach);
                }
                aim = Aim::Fixture(f);
            }
            Some(Target::Agent(a)) => {
                named = Some(a);
                let fallen = self.bi(a).is_some_and(|j| self.present(j) && self.motors[j].down.is_some());
                if heavy && fallen {
                    aim = Aim::Finish(a);
                }
            }
            None => {}
        }
        let windup = match aim {
            Aim::Finish(_) => FINISH_WINDUP as u32,
            _ if at_ease && !airborne => (spec.windup + AT_EASE_WINDUP_PENALTY) as u32,
            _ => spec.windup as u32,
        };
        let m = &mut self.motors[i];
        m.squared_until = now + SQUARED_TICKS;
        m.act = Act::Swing(Swing {
            t: 0,
            windup,
            active: spec.active as u32,
            recover: spec.recover as u32,
            damage: spec.damage,
            reach,
            stamina: spec.stamina,
            heavy,
            air: airborne,
            knocks_down: spec.knocks_down,
            weapon,
            at: named,
            aim,
            struck: Vec::new(),
            landed: false,
        });
    }

    /// Raise the guard; or, early in a heavy wind-up, pull the blow back (a feint).
    pub(crate) fn guard(&mut self, i: usize, now: Tick) {
        if let Act::Swing(s) = &self.motors[i].act {
            if !(s.heavy && s.t <= FEINT_WINDOW as u32 && s.t < s.windup) {
                return;
            }
            self.motors[i].act = Act::None;
            let (by, pos) = (self.bodies[i].id, self.bodies[i].pos);
            self.emit(EventKind::Feinted { by });
            self.sight(pos, Witnessed::Feinted { by: Some(by) }, false);
        }
        let m = &mut self.motors[i];
        if m.busy() || m.down.is_some() || m.air.is_some() {
            return;
        }
        m.guarding = true;
        m.squared_until = now + SQUARED_TICKS;
    }

    fn in_arc(&self, i: usize, j: usize, reach: f32) -> bool {
        let (a, t) = (&self.bodies[i], &self.bodies[j]);
        let along = (t.pos.x - a.pos.x) * a.facing;
        along >= -ARC_BACK && along <= reach && (t.pos.y - a.pos.y).abs() <= LANE_TOLERANCE
    }

    /// Whether body `j` has made out who `who` is during its current unbroken view of them.
    fn knows(&self, j: usize, who: AgentId) -> bool {
        self.motors[j].view.iter().any(|v| v.who == who && v.known)
    }

    pub(crate) fn resolve_blows(&mut self, now: Tick, order: &[usize]) {
        let n = self.bodies.len();
        let mut rank = vec![0usize; n];
        for (k, &i) in order.iter().enumerate() {
            rank[i] = k;
        }
        let mut blows: Vec<(usize, usize)> = Vec::new();
        let mut kills: Vec<(usize, usize)> = Vec::new();
        let mut smashes: Vec<(usize, usize)> = Vec::new();
        for &i in order {
            let Act::Swing(s) = &self.motors[i].act else { continue };
            if !self.present(i) || s.t < s.windup || s.t >= s.windup + s.active {
                continue;
            }
            match s.aim {
                Aim::Fixture(f) => {
                    let fi = self.fi(f).expect("aimed fixture exists");
                    if !s.landed && self.bodies[i].pos.dist(self.fixtures[fi].pos) <= s.reach + FIXTURE_PAD {
                        smashes.push((i, fi));
                    }
                }
                Aim::Finish(a) => {
                    let lying = |j: &usize| self.present(*j) && self.motors[*j].down.is_some() && self.in_arc(i, *j, s.reach);
                    if let Some(j) = self.bi(a).filter(lying).filter(|_| !s.landed) {
                        kills.push((i, j));
                    }
                }
                Aim::Bodies => {
                    if s.landed && !s.heavy {
                        continue;
                    }
                    // The fallen are never touched here, nor is anyone who has only just got up.
                    let open = |j: &usize| {
                        let j = *j;
                        j != i && self.present(j) && self.motors[j].down.is_none() && now >= self.motors[j].grace_until && !s.struck.contains(&self.bodies[j].id) && self.in_arc(i, j, s.reach)
                    };
                    let mut hit: Vec<(f32, usize)> = (0..n).filter(open).map(|j| (self.bodies[i].pos.dist(self.bodies[j].pos), j)).collect();
                    hit.sort_by(|a, b| a.0.total_cmp(&b.0).then(rank[a.1].cmp(&rank[b.1])));
                    if s.heavy {
                        blows.extend(hit.iter().map(|&(_, j)| (i, j)));
                    } else if let Some(&(_, j)) = hit.iter().find(|h| Some(self.bodies[h.1].id) == s.at).or(hit.first()) {
                        blows.push((i, j));
                    }
                }
            }
        }
        for &(i, j) in &blows {
            let on = self.bodies[j].id;
            if let Act::Swing(s) = &mut self.motors[i].act {
                s.landed = true;
                s.struck.push(on);
            }
        }
        for (i, j) in kills {
            if !self.bodies[j].alive {
                continue;
            }
            if let Act::Swing(s) = &mut self.motors[i].act {
                s.landed = true;
            }
            let (by, who, pos) = (self.bodies[i].id, self.bodies[j].id, self.bodies[j].pos);
            self.emit(EventKind::Finished { who, by });
            self.sight(pos, Witnessed::Finished { who: Some(who), by: Some(by) }, false);
            self.die(j, DeathCause::Finished, now);
            self.wear(i);
        }
        for (i, fi) in smashes {
            self.smash(i, fi, now);
        }
        // A swing whose time to land has passed with nothing struck.
        for i in 0..n {
            let Act::Swing(s) = &self.motors[i].act else { continue };
            if s.landed || s.t + 1 != s.windup + s.active {
                continue;
            }
            let b = &self.bodies[i];
            let (by, pos, at) = (b.id, b.pos, Vec2::new(b.pos.x + b.facing * s.reach, b.pos.y));
            self.emit(EventKind::Whiff { by, at });
            self.sight(pos, Witnessed::Whiff { by: Some(by) }, false);
        }

        // Every blow of this tick is weighed against the state before any of them landed.
        let mut taken: Vec<Taken> = (0..n).map(|_| Taken::default()).collect();
        for &(i, j) in &blows {
            let Act::Swing(s) = &self.motors[i].act else { continue };
            let (heavy, air, knocks, with) = (s.heavy, s.air, s.knocks_down, s.weapon.map(|w| w.1));
            let (a, t) = (&self.bodies[i], &self.bodies[j]);
            let (by, on, pos) = (a.id, t.id, t.pos);
            let from_behind = (a.pos.x - t.pos.x) * t.facing < 0.0;
            let bending = matches!(self.motors[j].act, Act::Bend { .. });
            let mut damage = s.damage * body_spec(a.body).strength * if bending { BEND_DAMAGE } else { 1.0 };
            let mut blocked = false;
            if self.motors[j].guarding && !from_behind {
                // A guard that cannot pay for the blow gives way.
                let cost = damage * BLOCK_STAMINA_PER_DAMAGE;
                blocked = t.stamina >= cost;
                self.bodies[j].stamina = (self.bodies[j].stamina - cost).max(0.0);
                if blocked {
                    damage *= GUARD_LEAK;
                }
            }
            let hurt = damage / body_spec(self.bodies[j].body).max_health;
            let knows = self.knows(j, by);
            self.emit(EventKind::Hit { by, on, heavy, with, blocked, damage: hurt, from_behind, target_was_bending: bending, airborne: air });
            self.sight(pos, Witnessed::Hit { by: Some(by), on: Some(on), heavy, with, blocked, from_behind, on_was_bending: bending, airborne: air }, false);
            self.motors[j].felt.push(Felt { by: knows.then_some(by), hurt, from_behind, knocked_down: false, blocked });
            let tk = &mut taken[j];
            tk.hurt += hurt;
            if !blocked {
                tk.open = true;
                tk.knocked |= knocks;
                tk.lights += u32::from(!knocks);
            }
            if tk.worst.is_none_or(|w| hurt > w.0) {
                tk.worst = Some((hurt, i));
            }
        }
        for &(i, _) in &blows {
            self.wear(i);
        }
        for (j, tk) in taken.into_iter().enumerate() {
            let Some((_, by)) = tk.worst else { continue };
            let b = &mut self.bodies[j];
            b.health = (b.health - tk.hurt).max(0.0);
            b.since_hit = 0;
            let spent = b.health <= 0.0;
            let m = &mut self.motors[j];
            m.idle_ticks = 0;
            if !(tk.open || spent) {
                continue;
            }
            m.light_hits.retain(|&h| h + STAGGER_WINDOW > now);
            m.light_hits.extend((0..tk.lights).map(|_| now));
            if tk.knocked || spent || m.air.is_some() || m.light_hits.len() >= STAGGER_HITS as usize {
                for f in m.felt.iter_mut().filter(|f| !f.blocked) {
                    f.knocked_down = true;
                }
                self.fall(j, by, now);
            } else {
                m.act = Act::Reel { until: now + REEL_TICKS };
            }
        }
    }

    fn fall(&mut self, j: usize, by: usize, now: Tick) {
        let out = self.bodies[j].health <= 0.0;
        let m = &mut self.motors[j];
        m.down = Some(Down { since: now, until: now + DOWN_TICKS, out });
        m.act = Act::None;
        m.air = None;
        m.light_hits.clear();
        self.bodies[j].z = 0.0;
        let (who, by, pos) = (self.bodies[j].id, self.bodies[by].id, self.bodies[j].pos);
        self.emit(EventKind::Downed { who, by: Some(by) });
        self.sight(pos, Witnessed::Downed { who: Some(who), by: Some(by) }, false);
    }

    /// A body dies where it lies. What it carried spills onto the ground beside it.
    pub(crate) fn die(&mut self, j: usize, cause: DeathCause, now: Tick) {
        let (who, pos) = (self.bodies[j].id, self.bodies[j].pos);
        let carried = self.carried_ids(j);
        let b = &mut self.bodies[j];
        b.alive = false;
        b.health = 0.0;
        b.z = 0.0;
        b.held = None;
        b.pouch = [None; POUCH_SLOTS];
        let cash = std::mem::take(&mut b.cash);
        let m = &mut self.motors[j];
        m.act = Act::None;
        m.air = None;
        m.down = None;
        m.died_at = Some(now);
        self.emit(EventKind::Died { who, cause });
        self.sight(pos, Witnessed::Died { who: Some(who) }, false);
        for (k, item) in carried.into_iter().enumerate() {
            let Some(ix) = self.ii(item) else { continue };
            let at = Vec2::new((pos.x + DROP_SPACING * (k as f32 - 1.5)).clamp(0.0, WORLD_W), pos.y);
            self.items[ix].place = Place::Ground(at);
            let kind = self.items[ix].kind;
            self.emit(EventKind::Placed { item, kind, cash: 0, pos: at });
        }
        if cash > 0 {
            let item = self.mint(ItemKind::Cash, Place::Ground(pos), None, cash, now);
            self.emit(EventKind::Placed { item, kind: ItemKind::Cash, cash, pos });
        }
    }

    /// A blow lands on a fixture. Enough of them break a machine open and its coins spill.
    fn smash(&mut self, i: usize, fi: usize, now: Tick) {
        let armed = match &mut self.motors[i].act {
            Act::Swing(s) => {
                s.landed = true;
                s.weapon.is_some()
            }
            _ => false,
        };
        let (by, fixture, at, kind) = (self.bodies[i].id, self.fixtures[fi].id, self.fixtures[fi].pos, self.fixtures[fi].kind);
        self.fixtures[fi].hits += 1;
        self.emit(EventKind::FixtureHit { by, fixture });
        self.trace(at, TraceKind::Crash);
        self.wear(i);
        let needed = if armed { VENDING_HITS_ARMED } else { VENDING_HITS_BARE };
        if kind != FixtureKind::Vending || self.fixtures[fi].broken || self.fixtures[fi].hits < needed {
            return;
        }
        self.fixtures[fi].broken = true;
        let spilled = std::mem::take(&mut self.fixtures[fi].cash);
        self.emit(EventKind::BrokeOpen { by, fixture, cash_spilled: spilled });
        self.sight(at, Witnessed::BrokeOpen { by: Some(by), fixture }, false);
        let mut rng = self.root.stream(Stream::Combat, (now ^ (now >> 32)) as u32).fork(fixture.0 as u64);
        let piles = spilled.min(SPILL_PILES);
        for k in 0..piles {
            let cash = spilled / piles + u32::from(k < spilled % piles);
            let (dx, dy) = (rng.range(-SPILL_SCATTER.0, SPILL_SCATTER.0), rng.range(-SPILL_SCATTER.1, SPILL_SCATTER.1));
            let pos = Vec2::new((at.x + dx).clamp(0.0, WORLD_W), (at.y + dy).clamp(0.0, WORLD_D));
            let item = self.mint(ItemKind::Cash, Place::Ground(pos), None, cash, now);
            self.emit(EventKind::Placed { item, kind: ItemKind::Cash, cash, pos });
        }
    }

    /// One more landed blow on the weapon in this swing; it breaks when worn through.
    fn wear(&mut self, i: usize) {
        let Act::Swing(s) = &self.motors[i].act else { return };
        let Some((item, kind)) = s.weapon else { return };
        let Some(ix) = self.ii(item) else { return };
        let k = match self.uses.iter().position(|u| u.0 == item) {
            Some(k) => k,
            None => {
                self.uses.push((item, 0));
                self.uses.len() - 1
            }
        };
        self.uses[k].1 += 1;
        let used = self.uses[k].1;
        if used < WEAPON_BREAKS_AT {
            self.items[ix].wear = wear_of(used);
            return;
        }
        self.uses.remove(k);
        self.unhand(i, item);
        self.items[ix].place = Place::Gone;
        if let Act::Swing(s) = &mut self.motors[i].act {
            s.weapon = None;
        }
        let held_by = Some(self.bodies[i].id);
        self.emit(EventKind::ItemBroke { item, kind, held_by });
    }
}

pub(crate) fn wear_of(used: u32) -> Wear {
    if used >= WEAR_FAILING_AT {
        Wear::Failing
    } else if used >= WEAR_WORN_AT {
        Wear::Worn
    } else {
        Wear::Good
    }
}
