//! Dealing with villages: stalls, the job board and finding the way.

use super::raids;
use super::*;
use crate::game::folk::Role;
use crate::game::trade::{self, LOT};
use crate::world::village::Village;

/// How far off a village can be heard of.
const HEARSAY: i32 = 1200;

/// What is open for dealing.
#[derive(Clone, Debug, PartialEq)]
pub struct Trading {
    pub village: Village,
    /// The stall's keeper, or None at the job board.
    pub role: Option<Role>,
    /// The camp the board offers a price on.
    pub bounty: Option<Bounty>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bounty {
    pub camp: (i32, i32),
    /// Where it lies from the colony.
    pub way: String,
}

/// What the villages remember of the player's dealings.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Market {
    /// Units each village has taken of each thing lately.
    pub sold: HashMap<((i32, i32), u16), u32>,
    /// Jobs done, by village, day and place on the board.
    pub done: HashSet<((i32, i32), u32, usize)>,
    /// The day raiders last got into each colony.
    pub robbed: HashMap<(i32, i32), u32>,
}

impl Market {
    /// A new day: half of every glut is used up and old jobs are forgotten.
    fn turn(&mut self, day: u32) {
        self.sold.retain(|_, n| {
            *n /= 2;
            *n > 0
        });
        self.done.retain(|&(_, d, _)| d >= day);
    }
}

/// "230 blocks north-east".
pub(super) fn bearing(from: Vec3, place: IVec3) -> String {
    let to = place.as_vec3() - from;
    // Summer's sun rises toward +x, and +z is south.
    let turn = (to.x.atan2(-to.z) / std::f32::consts::TAU * 8.0).round() as i32;
    const WAYS: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    let far = (to.with_y(0.0).length() / 10.0).round() as i32 * 10;
    format!("{far} blocks {}", WAYS[turn.rem_euclid(8) as usize])
}

impl Session {
    pub fn day(&self) -> u32 {
        self.air.day
    }

    /// Keeps the villagers and the markets going.
    pub(super) fn live_villages(&mut self, dt: f32, terrain: &impl Terrain) {
        let feet: Vec<Vec3> = self.feet().collect();
        if let Some(colony) = &self.colony {
            let far = |p: &Vec3| p.distance_squared(colony.board.as_vec3());
            let at = feet.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or_default();
            self.folk.keep_settlers(colony, terrain, at, self.air.daylight < 0.3);
        } else {
            self.folk.keep_nobody();
        }
        self.folk.update(dt, terrain, &feet, self.air.daylight);
        if self.market_day != Some(self.air.day) {
            if self.market_day.is_some() {
                self.market.turn(self.air.day);
            }
            self.market_day = Some(self.air.day);
        }
    }

    /// Notes where the player is and which way the nearest villages lie.
    pub(super) fn look_about(&mut self, dt: f32, terrain: &impl Terrain) {
        let at = self.player.position;
        self.compass_wait -= dt;
        if self.compass_wait > 0.0 {
            return;
        }
        self.compass_wait = 1.0;
        self.look_below(terrain);
        let mut near = terrain.villages(at.x as i32, at.z as i32, HEARSAY);
        let far = |v: &Village| (v.centre.as_vec3() - at).with_y(0.0).length_squared();
        near.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let here = near.first().copied().filter(|v| v.covers(at.x as i32, at.z as i32, 2));
        if let Some(village) = here
            && self.visiting != Some(village.cell)
        {
            self.say(format!("{}, a {}{} colony", village.name(), village.setting.word(), village.speciality.name()));
            self.notice(GameEvent::FoundVillage);
        }
        let other = near.iter().find(|v| Some(v.cell) != here.map(|h| h.cell));
        let compass = other.map(|v| format!("{}: {}", v.name(), bearing(at, v.centre)));
        // Told once on arriving in the world.
        if self.compass.is_none()
            && here.is_none()
            && let Some(line) = &compass
        {
            self.say(format!("Travellers speak of {line}"));
        }
        self.visiting = here.map(|v| v.cell);
        self.compass = Some(compass.unwrap_or_default());
    }

    /// Swings the doors the villagers asked for.
    pub(super) fn folk_doors(&mut self, terrain: &mut impl Terrain) {
        for (low, open) in std::mem::take(&mut self.folk.doors) {
            let Some((quarter, was, _)) = terrain.block(low).door_state() else { continue };
            if was == open {
                continue;
            }
            terrain.set_block(low, Block::door(quarter, open, false));
            terrain.set_block(low + IVec3::Y, Block::door(quarter, open, true));
            self.cues.push((Cue::Place(Block::Planks), Some(low.as_vec3() + Vec3::splat(0.5))));
        }
    }

    /// Right button on a person or a job board. False if neither is meant.
    pub(super) fn greet(&mut self, terrain: &impl Terrain) -> bool {
        let (eye, look) = (self.player.eye(), self.player.look_direction());
        let block = self.target(terrain);
        let wall = block.map_or(REACH, |hit| (hit.block.as_vec3() + Vec3::splat(0.5) - eye).length() + 0.5);
        let person = self
            .folk
            .list
            .iter()
            .filter_map(|p| p.hit(eye, look).map(|d| (d, p.role, p.village, p.settler)))
            .filter(|&(d, ..)| d < wall.min(REACH))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((.., Some(index))) = person {
            if let Some(board) = self.colony.as_ref().map(|c| c.board) {
                if let Some(s) = self.colony.as_ref().and_then(|c| c.settlers.get(index)) {
                    let how = if s.hungry > 0 { "We are going without" } else { "All is well" };
                    self.say(format!("\"{how}\""));
                }
                self.open_colony(board, terrain);
            }
            return true;
        }
        if let Some((_, role, village, _)) = person {
            let dark = self.air.daylight < 0.3;
            if dark && role != Role::Neighbour {
                self.say("\"Come back in the morning\"".into());
            } else if role == Role::Neighbour {
                let line = match &self.compass {
                    Some(way) if !way.is_empty() => format!("\"Have you been to {way}?\""),
                    _ => "\"Good day to you.\"".to_string(),
                };
                self.say(line);
            } else {
                self.open_stall(Trading { village, role: Some(role), bounty: None });
            }
            return true;
        }
        let Some(hit) = block.filter(|hit| terrain.block(hit.block) == Block::JobBoard) else { return false };
        let village =
            terrain.villages(hit.block.x, hit.block.z, 0).into_iter().find(|v| v.covers(hit.block.x, hit.block.z, 0));
        match village {
            Some(village) => {
                let bounty = self.bounty(&village, terrain);
                self.open_stall(Trading { village, role: None, bounty });
            }
            None => self.open_colony(hit.block, terrain),
        }
        true
    }

    /// The nearest camp to a colony that nobody has been paid for.
    fn bounty(&self, village: &Village, terrain: &impl Terrain) -> Option<Bounty> {
        let c = village.centre;
        terrain
            .camps(c.x, c.z, 400)
            .into_iter()
            .filter(|camp| !self.camp_is(camp.cell, raids::PAID))
            .min_by_key(|camp| (camp.centre - c).as_i64vec3().length_squared())
            .map(|camp| Bounty { camp: camp.cell, way: bearing(c.as_vec3(), camp.centre) })
    }

    fn open_stall(&mut self, trading: Trading) {
        let cell = trading.village.cell;
        if trading.role.is_some() {
            if self.raid.as_ref().is_some_and(|r| r.colony == Some(cell)) {
                self.say("\"Bandits! Not now!\"".into());
                return;
            }
            if self.market.robbed.get(&cell) == Some(&self.air.day) {
                self.say("\"We were robbed. Come back tomorrow\"".into());
                return;
            }
        }
        self.trading = Some(trading);
        self.open_trade = true;
        self.cues.push((Cue::Pickup, None));
    }

    /// Buys one bundle of the stall's goods number `index`.
    pub(super) fn buy(&mut self, index: usize) -> bool {
        let Some(Trading { village, role: Some(role), .. }) = self.trading else { return false };
        let Some(&(block, count)) = trade::stock(role, village.speciality).get(index) else { return false };
        let free = self.mode == Mode::Creative;
        let cost = if free { 0 } else { trade::buy_price(block, village.speciality, self.air.season()) * count };
        if cost > self.coins {
            self.say("Not enough coins".into());
            return false;
        }
        if !self.inventory.has_room(block, count) {
            self.say("No room in your backpack".into());
            return false;
        }
        self.coins -= cost;
        for _ in 0..count {
            self.inventory.add(block);
        }
        self.cues.push((Cue::Pickup, None));
        true
    }

    /// Sells up to ten from a pack slot to the stall.
    pub(super) fn sell(&mut self, slot: usize) -> bool {
        let Some(Trading { village, role: Some(role), .. }) = self.trading else { return false };
        let Some(Some(stack)) = self.inventory.slots.get(slot).copied() else { return false };
        if trade::value(stack.block).is_none() {
            self.say(format!("Nobody here buys {}", stack.block.name()));
            return false;
        }
        let count = stack.count.min(LOT);
        let key = (village.cell, stack.block as u16);
        let share = trade::takes(role, stack.block, village.speciality);
        for _ in 0..count {
            let sold = self.market.sold.entry(key).or_default();
            let full = trade::sell_price(stack.block, village.speciality, *sold).unwrap_or(0);
            self.coins += ((full as f32 * share).round() as u32).max(1);
            *sold += 1;
        }
        let left = stack.count - count;
        self.inventory.slots[slot] = (left > 0).then_some(Stack { count: left, ..stack });
        self.cues.push((Cue::Pickup, None));
        true
    }

    /// Hands in the job in place `index` on the board.
    pub(super) fn deliver(&mut self, index: usize) -> bool {
        let Some(Trading { village, role: None, ref bounty }) = self.trading else { return false };
        // The bounty sits below the day's work.
        if index == trade::JOBS {
            let Some(camp) = bounty.as_ref().map(|b| b.camp) else { return false };
            if !self.camp_is(camp, raids::CLEARED) || self.camp_is(camp, raids::PAID) {
                return false;
            }
            *self.camps.entry(camp).or_default() |= raids::PAID;
            self.coins += raids::BOUNTY;
            self.cues.push((Cue::Pickup, None));
            return true;
        }
        let day = self.air.day;
        let Some(&job) = trade::jobs(village.cell, day).get(index) else { return false };
        let key = (village.cell, day, index);
        if self.market.done.contains(&key) || self.inventory.count(job.block) < job.count {
            return false;
        }
        self.inventory.remove(job.block, job.count);
        self.market.done.insert(key);
        self.coins += job.reward;
        self.cues.push((Cue::Pickup, None));
        true
    }
}
