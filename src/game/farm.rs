//! Crops: when they grow, when they wither, and how stored food goes off.

use std::collections::HashMap;

use glam::IVec3;

use super::season::Season;
use super::{Inventory, Terrain};
use crate::world::block::{Block, Crop, STAGES};
use crate::world::chunk::HEIGHT;

/// Seconds between looks at the fields.
const BEAT: f32 = 1.0;
/// How far water soaks sideways into a field.
const SOAK: i32 = 4;

impl Crop {
    pub fn grows_in(self, season: Season) -> bool {
        use Season::*;
        match self {
            Crop::Rice => season == Rainy,
            Crop::Potato => season == Cool,
            Crop::Corn | Crop::Cotton => matches!(season, Summer | Rainy),
            Crop::Pumpkin => matches!(season, Summer | Cool),
            Crop::Mushroom => true,
        }
    }

    /// Seconds of good conditions for each stage.
    pub fn stage_seconds(self) -> f32 {
        match self {
            Crop::Potato => 300.0,
            Crop::Rice | Crop::Mushroom => 360.0,
            Crop::Corn | Crop::Cotton => 420.0,
            Crop::Pumpkin => 480.0,
        }
    }
}

/// Whether anything within `reach` sideways and one block down matches.
fn around(terrain: &impl Terrain, p: IVec3, reach: i32, wanted: Block) -> bool {
    let span = || -reach..=reach;
    (-1..=1).any(|y| span().any(|z| span().any(|x| terrain.block(p + IVec3::new(x, y, z)) == wanted)))
}

/// Whether anything solid is overhead; leaves and glass count as `through`.
fn covered(terrain: &impl Terrain, p: IVec3) -> bool {
    (p.y + 1..HEIGHT).any(|y| terrain.block(IVec3::new(p.x, y, p.z)).is_opaque())
}

/// A glass roof with a furnace to warm it keeps any season out.
pub fn greenhouse(terrain: &impl Terrain, p: IVec3) -> bool {
    (1..=8).any(|up| terrain.block(p + IVec3::Y * up) == Block::Glass) && around(terrain, p, 4, Block::Furnace)
}

/// Whether a crop here has the water and light it wants.
pub fn thriving(terrain: &impl Terrain, p: IVec3, crop: Crop, raining: bool) -> bool {
    let shaded = covered(terrain, p);
    if crop == Crop::Mushroom {
        return shaded || around(terrain, p, 0, Block::Stone);
    }
    let watered = around(terrain, p - IVec3::Y, SOAK, Block::Water) || (raining && !shaded);
    let lit = !shaded || around(terrain, p, 3, Block::Torch);
    watered && lit
}

/// The planted crops and how far each is into its stage. The stage itself is
/// the block in the world, so only that is saved.
#[derive(Default)]
pub struct Farm {
    crops: HashMap<IVec3, f32>,
    wait: f32,
}

impl Farm {
    /// Finds the crops of a loaded world among its changed blocks.
    pub fn restore(&mut self, edits: &[(IVec3, Block)]) {
        self.crops = edits.iter().filter(|(_, b)| b.crop().is_some()).map(|&(p, _)| (p, 0.0)).collect();
    }

    pub fn add(&mut self, p: IVec3) {
        self.crops.insert(p, 0.0);
    }

    /// Grows what can grow and clears what the season has killed, returning
    /// how many withered.
    pub fn tick(&mut self, dt: f32, terrain: &mut impl Terrain, season: Season, raining: bool) -> u32 {
        self.wait += dt;
        if self.wait < BEAT {
            return 0;
        }
        let passed = std::mem::take(&mut self.wait);
        let mut withered = 0;
        self.crops.retain(|&p, grown| {
            // A field out of sight waits.
            if !terrain.loaded(p) {
                return true;
            }
            let Some((crop, stage)) = terrain.block(p).crop() else { return false };
            if !crop.grows_in(season) && !greenhouse(terrain, p) {
                terrain.set_block(p, Block::Air);
                withered += 1;
                return false;
            }
            if stage + 1 < STAGES && thriving(terrain, p, crop, raining) {
                *grown += passed;
                if *grown >= crop.stage_seconds() {
                    *grown = 0.0;
                    terrain.set_block(p, crop.block(stage + 1));
                }
            }
            true
        });
        withered
    }
}

/// A night passes over the food in the pack. Fresh things go off, faster in
/// summer and not at all in the snow. Returns how many were lost.
pub fn spoil(inventory: &mut Inventory, season: Season) -> u32 {
    let mut lost = 0;
    for block in [Block::Porkchop, Block::Beef, Block::BearMeat, Block::RawFish, Block::Mushroom, Block::Corn] {
        let share = match (season, block.is_meat()) {
            (Season::Snow, _) => continue,
            (Season::Summer, true) => 2.0 / 3.0,
            (Season::Summer, false) => 0.5,
            (_, true) => 1.0 / 3.0,
            (_, false) => 0.25,
        };
        let count = (inventory.count(block) as f32 * share).ceil() as u32;
        inventory.remove(block, count);
        lost += count;
    }
    lost
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Mode;

    #[derive(Default)]
    struct Field(HashMap<IVec3, Block>);

    impl Terrain for Field {
        fn block(&self, p: IVec3) -> Block {
            self.0.get(&p).copied().unwrap_or(Block::Air)
        }

        fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
            self.0.extend(changes.iter().copied());
            changes.len()
        }
    }

    const BED: IVec3 = IVec3::new(0, 80, 0);

    fn grow(farm: &mut Farm, field: &mut Field, season: Season, seconds: u32) -> u32 {
        (0..seconds).map(|_| farm.tick(BEAT, field, season, false)).sum()
    }

    #[test]
    fn crops_need_water_and_the_right_season() {
        let (mut farm, mut field) = (Farm::default(), Field::default());
        field.set_block(BED, Crop::Potato.block(0));
        farm.add(BED);
        grow(&mut farm, &mut field, Season::Cool, 700);
        assert_eq!(field.block(BED), Crop::Potato.block(0), "dry ground");

        field.set_block(BED + IVec3::new(3, -1, 0), Block::Water);
        grow(&mut farm, &mut field, Season::Cool, 650);
        assert_eq!(field.block(BED), Crop::Potato.block(2));

        assert_eq!(grow(&mut farm, &mut field, Season::Summer, 2), 1);
        assert_eq!(field.block(BED), Block::Air);
    }

    #[test]
    fn a_heated_glass_house_grows_through_the_snow() {
        let (mut farm, mut field) = (Farm::default(), Field::default());
        field.set_block(BED, Crop::Corn.block(0));
        field.set_block(BED + IVec3::new(2, -1, 0), Block::Water);
        field.set_block(BED + IVec3::Y * 3, Block::Glass);
        field.set_block(BED + IVec3::new(-2, 0, 0), Block::Furnace);
        farm.add(BED);
        assert_eq!(grow(&mut farm, &mut field, Season::Snow, 430), 0);
        assert_eq!(field.block(BED), Crop::Corn.block(1));
    }

    #[test]
    fn fresh_food_goes_off_but_not_in_winter() {
        let mut inventory = Inventory::new(Mode::Survival);
        for _ in 0..6 {
            inventory.add(Block::Beef);
            inventory.add(Block::Potato);
        }
        assert_eq!(spoil(&mut inventory, Season::Snow), 0);
        assert_eq!(spoil(&mut inventory, Season::Cool), 2);
        assert_eq!((inventory.count(Block::Beef), inventory.count(Block::Potato)), (4, 6));
    }
}
