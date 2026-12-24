//! Crops: when they grow, when they wither, and how stored food goes off.

use std::collections::{HashMap, HashSet};

use glam::IVec3;

use super::season::Season;
use super::sky::DAY_SECONDS;
use super::{Inventory, Terrain};
use crate::world::block::{Block, Crop, Feed, STAGES};
use crate::world::chunk::HEIGHT;

/// Seconds between looks at the fields.
const BEAT: f32 = 1.0;
/// How far water soaks sideways into a paddy.
const SOAK: i32 = 4;
/// A plant left in dry earth this long dies: a day and a half.
const THIRST: f32 = DAY_SECONDS * 1.5;
/// How much faster fed soil brings a crop on.
const FED: f32 = 1.35;

impl Crop {
    pub fn grows_in(self, season: Season) -> bool {
        use Crop as C;
        use Season::*;
        match self {
            C::Watermelon | C::Corn | C::Pumpkin | C::LongBean | C::MorningGlory => season == Summer,
            C::Cotton => matches!(season, Summer | Rainy),
            C::Rice | C::Chili | C::Eggplant | C::Lemongrass => season == Rainy,
            C::Cabbage | C::Carrot | C::Tomato | C::Strawberry | C::Onion | C::Garlic | C::Potato => season == Cool,
            C::Banana | C::Papaya => season != Snow,
            C::Mushroom => true,
        }
    }

    /// Seconds of good conditions for each stage.
    pub fn stage_seconds(self) -> f32 {
        use Crop as C;
        match self {
            C::MorningGlory => 240.0,
            C::Potato | C::Carrot | C::Onion | C::Garlic | C::Lemongrass => 300.0,
            C::Rice | C::Mushroom | C::LongBean => 360.0,
            C::Corn | C::Cotton | C::Chili | C::Eggplant | C::Tomato | C::Cabbage => 420.0,
            C::Pumpkin | C::Watermelon | C::Strawberry => 480.0,
            C::Banana | C::Papaya => 720.0,
        }
    }

    /// Whether the plant stays after a harvest and fruits again.
    pub fn regrows(self) -> bool {
        use Crop as C;
        matches!(
            self,
            C::LongBean | C::MorningGlory | C::Chili | C::Eggplant | C::Tomato | C::Strawberry | C::Banana | C::Papaya
        )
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

/// Whether the bed under `p` is kept wet without anyone watering it: by rain,
/// by water beside it, or for rice by water a little way off.
fn soaked(terrain: &impl Terrain, p: IVec3, crop: Option<Crop>, raining: bool) -> bool {
    let reach = if crop == Some(Crop::Rice) { SOAK } else { 1 };
    around(terrain, p - IVec3::Y, reach, Block::Water) || (raining && !covered(terrain, p))
}

/// The planted crops: how far each is into its stage and how long it has been
/// dry. The stage and the bed are blocks in the world, so only those are saved.
#[derive(Default)]
pub struct Farm {
    crops: HashMap<IVec3, (f32, f32)>,
    /// Beds, so that they can dry out.
    beds: HashSet<IVec3>,
    wait: f32,
}

impl Farm {
    /// Finds the fields of a loaded world among its changed blocks.
    pub fn restore(&mut self, edits: &[(IVec3, Block)]) {
        self.crops = edits.iter().filter(|(_, b)| b.crop().is_some()).map(|&(p, _)| (p, (0.0, 0.0))).collect();
        self.beds = edits.iter().filter(|(_, b)| b.soil().is_some()).map(|&(p, _)| p).collect();
    }

    pub fn add(&mut self, p: IVec3) {
        self.crops.insert(p, (0.0, 0.0));
    }

    pub fn add_bed(&mut self, p: IVec3) {
        self.beds.insert(p);
    }

    /// Overnight the water drains from beds that nothing keeps wet.
    pub fn dry_out(&mut self, terrain: &mut impl Terrain, raining: bool) {
        self.beds.retain(|&p| {
            if !terrain.loaded(p) {
                return true;
            }
            let Some((feed, wet)) = terrain.block(p).soil() else { return false };
            let above = p + IVec3::Y;
            let crop = terrain.block(above).crop().map(|(c, _)| c);
            if wet && !soaked(terrain, above, crop, raining) {
                terrain.set_block(p, Block::bed(feed, false));
            }
            true
        });
    }

    /// Grows what can grow and clears what the season or the drought has
    /// killed, returning how many of each were lost.
    pub fn tick(&mut self, dt: f32, terrain: &mut impl Terrain, season: Season, raining: bool) -> (u32, u32) {
        self.wait += dt;
        if self.wait < BEAT {
            return (0, 0);
        }
        let passed = std::mem::take(&mut self.wait);
        let (mut withered, mut parched) = (0, 0);
        self.crops.retain(|&p, (grown, dry)| {
            // A field out of sight waits.
            if !terrain.loaded(p) {
                return true;
            }
            let Some((crop, stage)) = terrain.block(p).crop() else { return false };
            let sheltered = greenhouse(terrain, p);
            if !crop.grows_in(season) && !sheltered {
                terrain.set_block(p, Block::Air);
                withered += 1;
                return false;
            }
            let below = p - IVec3::Y;
            let soil = terrain.block(below).soil();
            let shaded = covered(terrain, p);
            let mut speed = 1.0;
            if crop == Crop::Mushroom {
                if !shaded && !around(terrain, p, 0, Block::Stone) {
                    return true;
                }
            } else {
                let Some((feed, mut wet)) = soil else { return true };
                if !wet && soaked(terrain, p, Some(crop), raining) {
                    terrain.set_block(below, Block::bed(feed, true));
                    wet = true;
                }
                if !wet {
                    *dry += passed;
                    if *dry >= THIRST {
                        terrain.set_block(p, Block::Air);
                        parched += 1;
                        return false;
                    }
                    return true;
                }
                *dry = 0.0;
                // Plants want the sun, or a torch in its place.
                if shaded && !around(terrain, p, 3, Block::Torch) {
                    return true;
                }
                if feed != Feed::Nothing {
                    speed = FED;
                }
            }
            if stage + 1 < STAGES {
                *grown += passed * speed;
                if *grown >= crop.stage_seconds() {
                    *grown = 0.0;
                    terrain.set_block(p, crop.block(stage + 1));
                }
            }
            true
        });
        (withered, parched)
    }
}

/// A night passes over the food in the pack. Fresh things go off, faster in
/// summer and not at all in the snow. Returns how many were lost.
pub fn spoil(inventory: &mut Inventory, season: Season) -> u32 {
    let mut lost = 0;
    let fresh = [
        Block::Porkchop,
        Block::Beef,
        Block::BearMeat,
        Block::RawFish,
        Block::Mushroom,
        Block::Corn,
        Block::Tomato,
        Block::Strawberry,
        Block::MorningGlory,
        Block::LongBean,
        Block::Eggplant,
        Block::Banana,
        Block::Papaya,
    ];
    for block in fresh {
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
        (0..seconds).map(|_| farm.tick(BEAT, field, season, false)).map(|(w, p)| w + p).sum()
    }

    #[test]
    fn crops_need_water_and_the_right_season() {
        let (mut farm, mut field) = (Farm::default(), Field::default());
        field.set_block(BED - IVec3::Y, Block::Farmland);
        field.set_block(BED, Crop::Potato.block(0));
        farm.add(BED);
        grow(&mut farm, &mut field, Season::Cool, 700);
        assert_eq!(field.block(BED), Crop::Potato.block(0), "dry ground");

        field.set_block(BED - IVec3::Y, Block::FarmWet);
        grow(&mut farm, &mut field, Season::Cool, 650);
        assert_eq!(field.block(BED), Crop::Potato.block(2));

        assert_eq!(grow(&mut farm, &mut field, Season::Summer, 2), 1);
        assert_eq!(field.block(BED), Block::Air);
    }

    #[test]
    fn a_heated_glass_house_grows_through_the_snow() {
        let (mut farm, mut field) = (Farm::default(), Field::default());
        field.set_block(BED - IVec3::Y, Block::FarmWet);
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

    #[test]
    fn a_dry_bed_kills_and_a_fed_one_hurries() {
        let (mut farm, mut field) = (Farm::default(), Field::default());
        let bed = BED - IVec3::Y;
        field.set_block(bed, Block::Farmland);
        field.set_block(BED, Crop::Carrot.block(0));
        farm.add(BED);
        assert_eq!(grow(&mut farm, &mut field, Season::Cool, 910), 1, "died of thirst");

        field.set_block(bed, Block::FarmCompostWet);
        field.set_block(BED, Crop::Carrot.block(0));
        farm.add(BED);
        farm.add_bed(bed);
        grow(&mut farm, &mut field, Season::Cool, 230);
        assert_eq!(field.block(BED), Crop::Carrot.block(1), "compost is quicker than 300 s");
        farm.dry_out(&mut field, false);
        assert_eq!(field.block(bed), Block::FarmCompost);
        farm.dry_out(&mut field, true);
        assert_eq!(field.block(bed), Block::FarmCompost, "rain wets it only as time passes");
    }

    #[test]
    fn every_crop_has_a_season_and_its_own_blocks() {
        use Season::*;
        for &crop in Crop::ALL {
            assert!([Summer, Rainy, Cool, Snow].into_iter().any(|s| crop.grows_in(s)), "{crop:?}");
            for stage in 0..STAGES {
                assert_eq!(crop.block(stage).crop(), Some((crop, stage)));
            }
            assert_eq!(crop.produce().planting(), Some(crop));
            assert_eq!(crop.produce().name(), crop.name());
        }
    }
}
