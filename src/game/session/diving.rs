//! Diving: the gear, the sea people and what lies in their towns.

use super::*;
use crate::world::deep::Hold;

/// Kept with the marks of a bandit camp in the same cell of the map.
const SALVAGED: u8 = 8;

/// How far off the lights of a sunken town are made out.
const GLIMPSE: f32 = 220.0;

/// What the player has on for going under water. Carried is worn.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Gear {
    /// Clears the view.
    pub mask: bool,
    /// Makes the air last.
    pub tank: bool,
    /// Quickens swimming.
    pub fins: bool,
    /// Keeps the cold out and takes the edge off teeth and stings.
    pub suit: bool,
}

impl Gear {
    pub fn of(pack: &Inventory) -> Gear {
        let worn = |block| pack.count(block) > 0;
        Gear {
            mask: worn(Block::DiveMask),
            tank: worn(Block::AirTank),
            fins: worn(Block::Flippers),
            suit: worn(Block::DiveSuit),
        }
    }
}

impl Session {
    pub fn gear(&self) -> Gear {
        Gear::of(&self.inventory)
    }

    /// Notes coming into a town of the sunken kingdom.
    pub(super) fn look_below(&mut self, terrain: &impl Terrain) {
        let at = self.player.position.floor().as_ivec3();
        let here = terrain
            .holds(at.x, at.z, 0)
            .into_iter()
            .find(|h| h.covers(at.x, at.z, 0) && (h.centre.y - 2..h.centre.y + 18).contains(&at.y));
        if let Some(hold) = here
            && self.exploring != Some(hold.cell)
        {
            self.say("A town of the sunken kingdom".into());
            self.notice(GameEvent::FoundHold);
        }
        self.exploring = here.map(|h| h.cell);
        // Out at sea, by boat or swimming, the lights of a town show the way.
        let afloat = (0..3).any(|down| terrain.block(at - IVec3::Y * down).is_water());
        if here.is_some() || !afloat {
            return;
        }
        let far = |h: &Hold| (h.centre - at).with_y(0).as_vec3().length();
        let near = terrain.holds(at.x, at.z, GLIMPSE as i32).into_iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        if let Some(hold) = near.filter(|h| far(h) < GLIMPSE && self.glimpsed != Some(h.cell)) {
            self.glimpsed = Some(hold.cell);
            self.say(format!("Lights glimmer under the sea, {}", village::bearing(self.player.position, hold.centre)));
        }
    }

    /// Right button on one of the sea people: a pearl for something of theirs.
    pub(super) fn barter(&mut self, terrain: &impl Terrain) -> bool {
        let (eye, look) = (self.player.eye(), self.player.look_direction());
        let wall = self.target(terrain).map_or(REACH, |hit| (hit.block.as_vec3() + Vec3::splat(0.5) - eye).length());
        let Some((index, _)) = self.mobs.raycast(eye, look, wall.min(REACH) + 0.5) else { return false };
        let (kind, at) = (self.mobs.list[index].kind, self.mobs.list[index].position);
        if kind != mobs::Kind::Merfolk {
            return false;
        }
        let pearls = self.inventory.count(Block::Pearl);
        if pearls == 0 {
            self.say("\"Clams keep pearls. Bring me one\"".into());
            return true;
        }
        const WARES: [(Block, u32); 8] = [
            (Block::IronIngot, 3),
            (Block::TideLamp, 4),
            (Block::Lumen, 2),
            (Block::CopperIngot, 4),
            (Block::ShellColumn, 16),
            (Block::GlowPolyp, 6),
            (Block::TideTile, 24),
            (Block::GoldCoral, 8),
        ];
        self.barters += 1;
        let roll = noise::hash(0xBA47, at.x as i32, self.barters as i32, at.z as i32);
        let (block, count) = WARES[(roll % WARES.len() as u64) as usize];
        self.inventory.remove(Block::Pearl, 1);
        for _ in 0..count {
            if self.inventory.add(block) {
                continue;
            }
            self.drops.spawn(self.player.position.floor().as_ivec3(), block);
        }
        self.say(format!("A pearl for {count} {}", block.name()));
        self.cues.push((Cue::Pickup, None));
        self.start_swing();
        true
    }

    fn hold_of_chest(p: IVec3, terrain: &impl Terrain) -> Option<Hold> {
        terrain.holds(p.x, p.z, 0).into_iter().find(|h| h.loot() == p)
    }

    /// Whether `p` is a treasure chest nobody has opened yet.
    pub(super) fn sealed(&self, p: IVec3, terrain: &impl Terrain) -> bool {
        Self::hold_of_chest(p, terrain).is_some_and(|h| !self.camp_is(h.cell, SALVAGED))
    }

    /// Fills the treasure chest of a sunken town the first time it is opened.
    pub(super) fn salvage(&mut self, p: IVec3, terrain: &impl Terrain) {
        let Some(hold) = Self::hold_of_chest(p, terrain).filter(|h| !self.camp_is(h.cell, SALVAGED)) else { return };
        *self.camps.entry(hold.cell).or_default() |= SALVAGED;
        let roll = noise::hash(0x5EAC, hold.cell.0, 0, hold.cell.1);
        let prizes = [Block::AirTank, Block::DiveSuit, Block::Flippers];
        let mut chest = [None; CHEST_SLOTS];
        let loot = [
            (Block::Pearl, 5 + (roll % 4) as u32),
            (Block::IronIngot, 6),
            (Block::CopperIngot, 8),
            (Block::Lumen, 4),
            (Block::TideLamp, 6),
            (prizes[(roll >> 8) as usize % prizes.len()], 1),
        ];
        for (slot, (block, count)) in loot.into_iter().enumerate() {
            chest[slot] = Some(Stack { block, count });
        }
        self.chests.insert(p, chest);
        let coins = 80 + (roll >> 16) as u32 % 80;
        self.coins += coins;
        self.say(format!("The treasure of the sea people, {coins} coins with it"));
    }
}
