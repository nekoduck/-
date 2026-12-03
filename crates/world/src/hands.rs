//! Grab, Drop, Give, Use and Say: everything hands and mouths do. Each success is one ledger event.

use crate::state::*;
use crate::tune::*;
use crate::{Place, World};
use contract::*;
use truth::{EventKind, HealCause};

impl World {
    /// Start bending for something. What "nearest" means is settled here, once.
    pub(crate) fn begin_grab(&mut self, i: usize, from: GrabFrom) {
        let what = match from {
            GrabFrom::Nearest => match self.nearest_grab(i) {
                Some(w) => w,
                None => return self.refuse(i, Verb::Grab, Refusal::OutOfReach),
            },
            named => named,
        };
        match self.can_grab(i, what) {
            Ok(()) => self.motors[i].act = Act::Bend { what, t: 0 },
            Err(why) => self.refuse(i, Verb::Grab, why),
        }
    }

    /// What `Grab { from: Nearest }` would reach for right now, and why it would be refused if it would be.
    /// Truth-side: for a hint on screen, never for minds.
    pub fn grab_preview(&self, who: AgentId) -> Option<(GrabFrom, Option<Refusal>)> {
        let i = self.bi(who).filter(|&i| self.present(i))?;
        let what = self.nearest_grab(i)?;
        Some((what, self.can_grab(i, what).err()))
    }

    /// An item on the ground, else a fixture, else a fallen body; the nearest of its kind within reach.
    fn nearest_grab(&self, i: usize) -> Option<GrabFrom> {
        let me = self.bodies[i].pos;
        let near = |p: Vec2| Some(me.dist(p)).filter(|d| *d <= GRAB_REACH);
        let item = self.items.iter().filter_map(|it| match it.place {
            Place::Ground(p) => near(p).map(|d| (d, GrabFrom::Item(it.id))),
            _ => None,
        });
        let fixture = self.fixtures.iter().filter(|f| f.kind != FixtureKind::Doorway).filter_map(|f| near(f.pos).map(|d| (d, GrabFrom::Fixture(f.id))));
        let fallen = (0..self.bodies.len())
            .filter(|&j| j != i && self.present(j) && self.motors[j].down.is_some())
            .filter_map(|j| near(self.bodies[j].pos).map(|d| (d, GrabFrom::Body(self.bodies[j].id))));
        closest(item).or_else(|| closest(fixture)).or_else(|| closest(fallen))
    }

    /// The grab rows of the rule table. Checked when the bend starts and again when the hand closes.
    fn can_grab(&self, i: usize, what: GrabFrom) -> Result<(), Refusal> {
        let b = &self.bodies[i];
        let room = if self.has_room(i) { Ok(()) } else { Err(Refusal::HandsFull) };
        match what {
            GrabFrom::Nearest => Err(Refusal::OutOfReach),
            GrabFrom::Item(id) => {
                let it = self.ii(id).map(|ix| &self.items[ix]).ok_or(Refusal::OutOfReach)?;
                match it.place {
                    Place::Ground(p) if b.pos.dist(p) <= GRAB_REACH => {}
                    _ => return Err(Refusal::OutOfReach),
                }
                if it.kind == ItemKind::Cash {
                    Ok(())
                } else {
                    room
                }
            }
            GrabFrom::Fixture(f) => {
                let fx = self.fi(f).map(|fi| &self.fixtures[fi]).ok_or(Refusal::OutOfReach)?;
                if b.pos.dist(fx.pos) > GRAB_REACH {
                    return Err(Refusal::OutOfReach);
                }
                match fx.kind {
                    FixtureKind::Vending if fx.broken || fx.stock == 0 => Err(Refusal::Empty),
                    FixtureKind::Vending if b.cash < COIN_PRICE => Err(Refusal::NoCoin),
                    FixtureKind::Vending => room,
                    FixtureKind::Dumpster | FixtureKind::ClinicBox if fx.stock == 0 => Err(Refusal::Empty),
                    FixtureKind::Dumpster | FixtureKind::ClinicBox => room,
                    FixtureKind::Stash if !self.holds_key(i, f) => Err(Refusal::Locked),
                    FixtureKind::Stash if fx.cash > 0 => Ok(()),
                    FixtureKind::Stash if self.stashed_in(f).is_none() => Err(Refusal::Empty),
                    FixtureKind::Stash => room,
                    FixtureKind::Gate if b.cash < self.toll => Err(Refusal::NoCoin),
                    FixtureKind::Gate => Ok(()),
                    FixtureKind::Doorway => Err(Refusal::Nothing),
                }
            }
            GrabFrom::Body(a) => {
                let j = self.bi(a).filter(|&j| j != i && !self.bodies[j].left).ok_or(Refusal::OutOfReach)?;
                let t = &self.bodies[j];
                if b.pos.dist(t.pos) > GRAB_REACH {
                    return Err(Refusal::OutOfReach);
                }
                if t.alive && self.motors[j].down.is_none() {
                    // Only the fallen can be searched.
                    return Err(Refusal::Nothing);
                }
                if t.held.is_some() || t.pouch[0].is_some() {
                    room
                } else if t.cash > 0 {
                    Ok(())
                } else {
                    Err(Refusal::Empty)
                }
            }
        }
    }

    /// The first thing lying in a lockbox.
    fn stashed_in(&self, f: FixtureId) -> Option<ItemId> {
        self.items.iter().find(|it| it.place == Place::Stash(f)).map(|it| it.id)
    }

    pub(crate) fn complete_grab(&mut self, i: usize, what: GrabFrom) {
        if let Err(why) = self.can_grab(i, what) {
            return self.refuse(i, Verb::Grab, why);
        }
        let (by, pos) = (self.bodies[i].id, self.bodies[i].pos);
        match what {
            GrabFrom::Nearest => {}
            GrabFrom::Item(item) => {
                let ix = self.ii(item).expect("checked");
                let (kind, cash) = (self.items[ix].kind, self.items[ix].cash);
                if kind == ItemKind::Cash {
                    self.items[ix].place = Place::Gone;
                    self.bodies[i].cash += cash;
                } else {
                    self.stow(i, item, false);
                }
                self.emit(EventKind::Picked { by, item, kind, cash });
                self.sight(pos, Witnessed::Took { by: Some(by), what: kind, from_fixture: None }, true);
            }
            GrabFrom::Fixture(fixture) => {
                let fi = self.fi(fixture).expect("checked");
                let born = self.today();
                let took = match self.fixtures[fi].kind {
                    FixtureKind::Vending => {
                        self.bodies[i].cash -= COIN_PRICE;
                        self.fixtures[fi].cash += COIN_PRICE;
                        self.fixtures[fi].stock -= 1;
                        let item = self.mint(ItemKind::Food, Place::Gone, None, 0, born);
                        self.stow(i, item, false);
                        self.emit(EventKind::Bought { by, fixture, item, kind: ItemKind::Food, paid: COIN_PRICE });
                        ItemKind::Food
                    }
                    FixtureKind::Dumpster | FixtureKind::ClinicBox => {
                        let kind = self.fixtures[fi].gives.expect("gives something");
                        self.fixtures[fi].stock -= 1;
                        let item = self.mint(kind, Place::Gone, None, 0, born);
                        self.stow(i, item, false);
                        self.emit(EventKind::Scavenged { by, fixture, item, kind });
                        kind
                    }
                    FixtureKind::Stash => {
                        // One thing at a time, the cash first.
                        let cash = std::mem::take(&mut self.fixtures[fi].cash);
                        if cash > 0 {
                            self.bodies[i].cash += cash;
                            self.emit(EventKind::Retrieved { by, fixture, item: None, kind: ItemKind::Cash, cash });
                            ItemKind::Cash
                        } else {
                            let item = self.stashed_in(fixture).expect("checked");
                            let kind = self.kind_of(item).expect("exists");
                            self.stow(i, item, false);
                            self.emit(EventKind::Retrieved { by, fixture, item: Some(item), kind, cash: 0 });
                            kind
                        }
                    }
                    FixtureKind::Gate => return self.pass_gate(i, fi),
                    FixtureKind::Doorway => return,
                };
                self.sight(pos, Witnessed::Took { by: Some(by), what: took, from_fixture: Some(fixture) }, true);
            }
            GrabFrom::Body(from) => {
                // What is in the hand, else what is in the pouch, else the cash.
                let j = self.bi(from).expect("checked");
                let item = self.bodies[j].held.or(self.bodies[j].pouch[0]);
                let (kind, cash) = match item {
                    Some(id) => {
                        self.unhand(j, id);
                        self.stow(i, id, false);
                        (self.kind_of(id).expect("exists"), 0)
                    }
                    None => {
                        let cash = std::mem::take(&mut self.bodies[j].cash);
                        self.bodies[i].cash += cash;
                        (ItemKind::Cash, cash)
                    }
                };
                self.emit(EventKind::Looted { by, from, item, kind, cash });
                self.sight(pos, Witnessed::Looted { by: Some(by), from: Some(from), what: kind }, true);
            }
        }
    }

    /// Pay the toll and go: the one way off the street alive.
    fn pass_gate(&mut self, i: usize, fi: usize) {
        let (who, fixture) = (self.bodies[i].id, self.fixtures[fi].id);
        if self.toll > 0 {
            self.bodies[i].cash -= self.toll;
            self.fixtures[fi].cash += self.toll;
            self.emit(EventKind::PaidToll { by: who, fixture, paid: self.toll });
        }
        self.walk_off(i);
    }

    /// The body is gone from the street, and what it carries goes with it.
    pub(crate) fn walk_off(&mut self, i: usize) {
        let (who, pos) = (self.bodies[i].id, self.bodies[i].pos);
        let mut items = Vec::new();
        for id in self.carried_ids(i) {
            if let Some(ix) = self.ii(id) {
                items.push((id, self.items[ix].kind));
                self.items[ix].place = Place::Gone;
            }
        }
        let b = &mut self.bodies[i];
        b.left = true;
        b.held = None;
        b.pouch = [None; POUCH_SLOTS];
        let cash = b.cash;
        self.cash_out += cash as u64;
        self.motors[i].act = Act::None;
        self.emit(EventKind::Left { who, cash, items });
        self.sight(pos, Witnessed::Left { who: Some(who) }, false);
    }

    pub(crate) fn drop_it(&mut self, i: usize, what: Carry, into: Option<FixtureId>, now: Tick) {
        let (by, pos) = (self.bodies[i].id, self.bodies[i].pos);
        let amount = match what {
            Carry::Cash(n) if n == 0 || n > self.bodies[i].cash => return self.refuse(i, Verb::Drop, Refusal::Nothing),
            Carry::Cash(n) => n,
            _ => 0,
        };
        let item = self.carried(i, what);
        if amount == 0 && item.is_none() {
            return self.refuse(i, Verb::Drop, Refusal::Nothing);
        }
        let kind = item.and_then(|id| self.kind_of(id)).unwrap_or(ItemKind::Cash);
        let Some(fixture) = into else {
            // At the feet. Loose cash becomes a pile on the ground.
            let item = match item {
                Some(id) => {
                    self.unhand(i, id);
                    let ix = self.ii(id).expect("carried item exists");
                    self.items[ix].place = Place::Ground(pos);
                    id
                }
                None => {
                    self.bodies[i].cash -= amount;
                    self.mint(ItemKind::Cash, Place::Ground(pos), None, amount, now)
                }
            };
            self.emit(EventKind::Dropped { by, item: Some(item), kind, cash: amount, pos });
            return self.sight(pos, Witnessed::Dropped { by: Some(by), what: kind }, true);
        };
        // Into a lockbox: only one you stand at and carry the key to, and never a key.
        let Some(fi) = self.fi(fixture).filter(|&fi| self.fixtures[fi].kind == FixtureKind::Stash) else {
            return self.refuse(i, Verb::Drop, Refusal::Nothing);
        };
        if pos.dist(self.fixtures[fi].pos) > GRAB_REACH {
            return self.refuse(i, Verb::Drop, Refusal::OutOfReach);
        }
        if !self.holds_key(i, fixture) || kind == ItemKind::Key {
            return self.refuse(i, Verb::Drop, Refusal::Locked);
        }
        match item {
            Some(id) => {
                self.unhand(i, id);
                let ix = self.ii(id).expect("carried item exists");
                self.items[ix].place = Place::Stash(fixture);
            }
            None => {
                self.bodies[i].cash -= amount;
                self.fixtures[fi].cash += amount;
            }
        }
        self.emit(EventKind::Stashed { by, fixture, item, kind, cash: amount });
        self.sight(pos, Witnessed::Stashed { by: Some(by), fixture }, true);
    }

    pub(crate) fn give(&mut self, i: usize, to: AgentId, what: Carry) {
        let (by, pos) = (self.bodies[i].id, self.bodies[i].pos);
        if to == by {
            return self.refuse(i, Verb::Give, Refusal::Nothing);
        }
        let Some(j) = self.bi(to).filter(|&j| self.present(j) && pos.dist(self.bodies[j].pos) <= GIVE_REACH) else {
            return self.refuse(i, Verb::Give, Refusal::OutOfReach);
        };
        let (item, kind, cash, good) = match what {
            Carry::Cash(n) if n == 0 || n > self.bodies[i].cash => return self.refuse(i, Verb::Give, Refusal::Nothing),
            Carry::Cash(n) => {
                self.bodies[i].cash -= n;
                self.bodies[j].cash += n;
                (None, ItemKind::Cash, n, Good::Cash(n))
            }
            slot => {
                let Some(id) = self.carried(i, slot) else {
                    return self.refuse(i, Verb::Give, Refusal::Nothing);
                };
                self.unhand(i, id);
                if !self.stow(j, id, false) {
                    // Their hands and pouch are full: it falls at their feet.
                    let ix = self.ii(id).expect("carried item exists");
                    self.items[ix].place = Place::Ground(self.bodies[j].pos);
                }
                let kind = self.kind_of(id).expect("exists");
                (Some(id), kind, 0, Good::Items { kind, n: 1 })
            }
        };
        self.emit(EventKind::Gave { by, to, item, kind, cash });
        self.sight(pos, Witnessed::Gave { by: Some(by), to: Some(to), what: good }, true);
    }

    pub(crate) fn begin_use(&mut self, i: usize, what: Carry) {
        let Some(item) = self.carried(i, what) else {
            return self.refuse(i, Verb::Use, Refusal::Nothing);
        };
        match self.kind_of(item) {
            Some(k) if k.is_edible() => self.motors[i].act = Act::Use { item, t: 0, total: EAT_TICKS },
            Some(ItemKind::Medkit) => self.motors[i].act = Act::Use { item, t: 0, total: MEDKIT_TICKS },
            Some(_) if matches!(what, Carry::Pouch(_)) => {
                // A weapon or key in the pouch changes places with whatever the hand holds.
                let held = self.bodies[i].held;
                self.unhand(i, item);
                if let Some(h) = held {
                    self.bodies[i].held = None;
                    self.stow(i, h, true);
                }
                self.stow(i, item, false);
            }
            _ => self.refuse(i, Verb::Use, Refusal::Nothing),
        }
    }

    pub(crate) fn complete_use(&mut self, i: usize, item: ItemId, now: Tick) {
        let (by, pos) = (self.bodies[i].id, self.bodies[i].pos);
        // It may have been taken, or have rotted, while the body was busy with it.
        let Some(ix) = self.ii(item).filter(|_| self.carried_ids(i).contains(&item)) else {
            return self.refuse(i, Verb::Use, Refusal::Nothing);
        };
        let kind = self.items[ix].kind;
        self.unhand(i, item);
        self.items[ix].place = Place::Gone;
        self.emit(EventKind::Consumed { by, item, kind });
        self.sight(pos, Witnessed::Ate { who: Some(by), what: kind }, true);
        let b = &mut self.bodies[i];
        match kind {
            ItemKind::Food => b.hunger = (b.hunger - FOOD_VALUE).max(0.0),
            ItemKind::Scraps => b.hunger = (b.hunger - SCRAPS_VALUE).max(0.0),
            _ => {
                // Any rest healing still owed is folded in, so one second never sees two heal events.
                let owed = std::mem::take(&mut self.motors[i].rest_ticks) as f32 * REST_HEAL_PER_DAY / self.day_ticks as f32;
                let amount = (MEDKIT_HEALS + owed).min(1.0 - b.health);
                b.health += amount;
                if amount > 0.0 {
                    self.motors[i].healed_at = Some(now);
                    self.emit(EventKind::Healed { who: by, amount, cause: HealCause::Medkit });
                }
            }
        }
    }

    pub(crate) fn say(&mut self, i: usize, speech: &Speech, now: Tick) {
        if self.motors[i].said_at.is_some_and(|t| now < t + SAY_TICKS) {
            return self.refuse(i, Verb::Say, Refusal::Busy);
        }
        let (by, pos) = (self.bodies[i].id, self.bodies[i].pos);
        self.next_utterance += 1;
        let utterance = self.next_utterance;
        let m = &mut self.motors[i];
        m.said_at = Some(now);
        m.say_until = now + SAY_TICKS;
        // The ledger keeps how the story travelled; nobody on the street ever hears that part.
        let mut heard = speech.clone();
        if let SpeechAct::Tell { retells, .. } = &mut heard.act {
            *retells = None;
        }
        self.emit(EventKind::Said { utterance, by, speech: speech.clone(), pos });
        self.trace(pos, TraceKind::Voice { utterance, by, speech: heard });
    }
}

fn closest(it: impl Iterator<Item = (f32, GrabFrom)>) -> Option<GrabFrom> {
    it.min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
}
