//! Fighting the bandit camps, and what comes of clearing one.

use super::*;
use crate::game::bandits::RAIDERS;
use crate::world::camp::Camp;

/// What has been done about a camp.
pub const CLEARED: u8 = 1;
pub const PAID: u8 = 2;
pub const LOOTED: u8 = 4;
/// What a colony pays for a camp cleared.
pub const BOUNTY: u32 = 120;
/// What a colony gives for driving raiders off.
const THANKS: u32 = 60;
/// How near home or a colony the player must be for a raid to matter.
const WITNESS: f32 = 80.0;
/// How long raiders try before giving up.
const PATIENCE: f32 = 90.0;

#[derive(Clone, Debug)]
pub struct Raid {
    /// The colony under attack, or None for the player's home.
    pub colony: Option<(i32, i32)>,
    target: IVec3,
    age: f32,
    /// Set once they have what they came for and are running.
    fleeing: bool,
    loot: Vec<Stack>,
}

/// Ground a raider can stand on in this column, near the height of `y`.
fn footing(x: i32, y: i32, z: i32, terrain: &impl Terrain) -> Option<Vec3> {
    let solid = |y: i32| terrain.block(IVec3::new(x, y, z)).is_solid();
    (y - 8..=y + 12)
        .rev()
        .find(|&y| solid(y) && !solid(y + 1) && !solid(y + 2))
        .map(|y| Vec3::new(x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5))
}

impl Session {
    pub fn camp_is(&self, cell: (i32, i32), flag: u8) -> bool {
        self.camps.get(&cell).is_some_and(|f| f & flag != 0)
    }

    pub(super) fn live_bandits(&mut self, dt: f32, terrain: &impl Terrain) {
        let cleared = self.camps.iter().filter(|(_, f)| *f & CLEARED != 0).map(|(&c, _)| c).collect();
        let hostile = self.mode == Mode::Survival;
        let (slots, people) = self.people(terrain);
        let blows = self.bandits.update(dt, terrain, &cleared, &people);
        for (slot, harm) in slots.into_iter().zip(blows.harm).filter(|(_, h)| *h > 0.0) {
            self.as_player(slot, |s| s.vitals.hurt(harm));
        }
        for from in blows.loosed {
            self.cues.push((Cue::Twang, Some(from)));
        }
        self.press_raid(dt);
        // Raiders come, some nights, as the light goes.
        if hostile && self.air.daylight < 0.3 && self.raid_day != Some(self.air.day) {
            let first = self.raid_day.is_none();
            self.raid_day = Some(self.air.day);
            // Never on the night a world is opened.
            if !first && noise::hash(0x4A1D, self.air.day as i32, 0, 1).is_multiple_of(3) {
                self.plan_raid(terrain);
            }
        }
        if self.air.daylight > 0.7 && self.raid_day.is_none() {
            self.raid_day = Some(self.air.day.wrapping_sub(1));
        }
    }

    /// Picks what to rob: a player's home if they are near it, else a colony.
    fn plan_raid(&mut self, terrain: &impl Terrain) {
        for slot in 0..=self.guests.len() {
            self.as_player(slot, |s| s.draw_raid(terrain));
        }
    }

    fn draw_raid(&mut self, terrain: &impl Terrain) {
        let at = self.player.position;
        let near = |p: IVec3| (p.as_vec3() - at).with_y(0.0).length() < WITNESS;
        if let Some(home) = self.home.filter(|&h| near(h)) {
            self.start_raid(None, home, terrain);
            return;
        }
        let colony = terrain.villages(at.x as i32, at.z as i32, WITNESS as i32).into_iter().find(|v| near(v.centre));
        if let Some(village) = colony {
            self.start_raid(Some(village.cell), village.centre, terrain);
        }
    }

    pub(super) fn start_raid(&mut self, colony: Option<(i32, i32)>, target: IVec3, terrain: &impl Terrain) {
        if self.raid.is_some() {
            return;
        }
        let roll = noise::hash(0x4A1E, target.x, self.air.day as i32, target.z);
        let angle = (roll % 628) as f32 * 0.01;
        let from: Vec<Vec3> = (0..4)
            .filter_map(|i| {
                let a = angle + (i as f32 - 1.5) * 0.13;
                let x = target.x + (a.cos() * 27.0) as i32;
                let z = target.z + (a.sin() * 27.0) as i32;
                if !terrain.loaded(IVec3::new(x, target.y, z)) {
                    return None;
                }
                footing(x, target.y, z, terrain)
            })
            .collect();
        if from.len() < 2 {
            return;
        }
        self.bandits.raid(target, &from);
        self.raid = Some(Raid { colony, target, age: 0.0, fleeing: false, loot: Vec::new() });
        let what = if colony.is_some() { "the colony" } else { "your home" };
        self.announce(format!("Raiders are coming for {what}!"));
    }

    fn press_raid(&mut self, dt: f32) {
        let Some(mut raid) = self.raid.take() else { return };
        raid.age += dt;
        let standing: Vec<Vec3> =
            self.bandits.list.iter().filter(|b| b.raider() && b.dying.is_none()).map(|b| b.position).collect();
        // All gone: they got away, or the player wandered off.
        if standing.is_empty() {
            return;
        }
        let middle = raid.target.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
        let arrived = standing.iter().any(|p| (*p - middle).with_y(0.0).length() < 6.0);
        if !raid.fleeing && (arrived || raid.age > PATIENCE) {
            raid.fleeing = true;
            self.bandits.flee();
            if arrived {
                match raid.colony {
                    Some(cell) => {
                        self.market.robbed.insert(cell, self.air.day);
                        self.announce("The colony has been robbed. The shops are shut".into());
                    }
                    None => {
                        raid.loot = self.rob_home(raid.target);
                        self.announce(if raid.loot.is_empty() {
                            "The raiders found nothing to take".into()
                        } else {
                            "They are making off with your goods! Stop them".into()
                        });
                    }
                }
            }
        }
        // Runaways are gone once they are back where they came from.
        if raid.fleeing {
            self.bandits.escape();
        }
        if raid.fleeing && raid.age > PATIENCE + 20.0 {
            self.bandits.list.retain(|b| !b.raider());
            return;
        }
        self.raid = Some(raid);
    }

    /// Takes up to three stacks from the chests round the bed.
    fn rob_home(&mut self, home: IVec3) -> Vec<Stack> {
        let mut near: Vec<IVec3> =
            self.chests.keys().copied().filter(|p| (*p - home).abs().max_element() <= 16).collect();
        near.sort_by_key(|p| p.to_array());
        let mut loot = Vec::new();
        for at in near {
            let Some(chest) = self.chests.get_mut(&at) else { continue };
            for slot in chest.iter_mut() {
                if loot.len() < 3
                    && let Some(stack) = slot.take()
                {
                    loot.push(stack);
                }
            }
        }
        loot
    }

    /// The last raider fell: what they took is dropped, and thanks are due.
    fn repel(&mut self, at: IVec3) {
        let Some(raid) = self.raid.take() else { return };
        for stack in raid.loot {
            for _ in 0..stack.count {
                self.drops.spawn(at, stack.block);
            }
        }
        if raid.colony.is_some() && !raid.fleeing {
            self.everyone(|s| {
                s.coins += THANKS;
                s.say(format!("The colony is saved. They give you {THANKS} coins"));
            });
        } else {
            self.announce("The raiders are beaten".into());
        }
    }

    /// Lands a blow of some kind on a bandit.
    pub(super) fn wound_bandit(&mut self, index: usize, damage: f32) {
        let at = self.bandits.list[index].position + Vec3::Y;
        self.cues.push((Cue::Hit, Some(at)));
        let was_up = self.bandits.list[index].dying.is_none();
        let last = self.bandits.harm(index, damage);
        if was_up && self.bandits.list[index].dying.is_some() && self.mode == Mode::Survival {
            let cell = at.floor().as_ivec3();
            self.drops.spawn(cell, Block::Arrow);
            self.drops.spawn(cell, Block::SmokedMeat);
        }
        if let Some(camp) = last {
            if camp.cell == RAIDERS {
                self.repel(at.floor().as_ivec3());
                return;
            }
            *self.camps.entry(camp.cell).or_default() |= CLEARED;
            self.everyone(|s| {
                s.say("The camp is cleared. Its chest is yours".into());
                s.notice(GameEvent::CampCleared);
            });
        }
    }

    /// The camp whose loot chest stands at `p`.
    pub(super) fn camp_of_chest(p: IVec3, terrain: &impl Terrain) -> Option<Camp> {
        terrain.camps(p.x, p.z, 0).into_iter().find(|c| c.loot() == p)
    }

    /// Whether the chest at `p` may be opened, filling a camp's the first time.
    pub(super) fn unlock(&mut self, p: IVec3, terrain: &impl Terrain) -> bool {
        let Some(camp) = Self::camp_of_chest(p, terrain) else { return true };
        if self.camp_is(camp.cell, LOOTED) {
            return true;
        }
        // In creative there is nobody to beat.
        if self.mode == Mode::Survival && !self.camp_is(camp.cell, CLEARED) {
            self.say("Deal with the bandits first".into());
            return false;
        }
        *self.camps.entry(camp.cell).or_default() |= LOOTED;
        let roll = noise::hash(0x100D, camp.cell.0, 0, camp.cell.1);
        let prize = if roll.is_multiple_of(3) { Block::Musket } else { Block::EngineCopper };
        let mut chest = [None; CHEST_SLOTS];
        let loot = [
            (Block::IronIngot, 4),
            (Block::Gunpowder, 8),
            (Block::Bullet, 8),
            (Block::Arrow, 16),
            (Block::SmokedMeat, 4),
            (prize, 1),
        ];
        for (slot, (block, count)) in loot.into_iter().enumerate() {
            chest[slot] = Some(Stack { block, count });
        }
        self.chests.insert(p, chest);
        let coins = 60 + (roll >> 8) as u32 % 60;
        self.coins += coins;
        self.say(format!("{coins} coins in the chest, and more besides"));
        true
    }
}
