//! Recipes, and turning what is carried into something else.

use glam::IVec3;

use super::{Inventory, Terrain};
use crate::world::block::Block;

/// How far a workbench, furnace or anvil can be and still be used.
const NEAR: i32 = 4;
/// Things smelted by one lump of coal.
pub const HEAT_PER_COAL: u32 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Station {
    Hand,
    Workbench,
    Furnace,
    Anvil,
    Assembly,
}

impl Station {
    pub fn name(self) -> &'static str {
        match self {
            Station::Hand => "By hand",
            Station::Workbench => "Workbench",
            Station::Furnace => "Furnace",
            Station::Anvil => "Anvil",
            Station::Assembly => "Assembly bench",
        }
    }

    fn block(self) -> Option<Block> {
        match self {
            Station::Hand => None,
            Station::Workbench => Some(Block::Workbench),
            Station::Furnace => Some(Block::Furnace),
            Station::Anvil => Some(Block::Anvil),
            Station::Assembly => Some(Block::AssemblyBench),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Category {
    #[default]
    Basics,
    Tools,
    Food,
    Stations,
    Hunting,
    Building,
}

impl Category {
    pub const ALL: [Category; 6] =
        [Category::Basics, Category::Tools, Category::Food, Category::Stations, Category::Hunting, Category::Building];

    pub fn name(self) -> &'static str {
        match self {
            Category::Basics => "Basics",
            Category::Tools => "Tools",
            Category::Food => "Food",
            Category::Stations => "Stations",
            Category::Hunting => "Hunting",
            Category::Building => "Build",
        }
    }
}

pub struct Recipe {
    pub out: Block,
    pub count: u32,
    pub needs: &'static [(Block, u32)],
    pub station: Station,
    pub category: Category,
}

const fn recipe(
    out: Block,
    count: u32,
    needs: &'static [(Block, u32)],
    station: Station,
    category: Category,
) -> Recipe {
    Recipe { out, count, needs, station, category }
}

pub const RECIPES: [Recipe; 83] = {
    use Block::*;
    use Category::*;
    use Station as S;
    [
        recipe(Planks, 4, &[(Wood, 1)], S::Hand, Basics),
        recipe(Stick, 4, &[(Planks, 2)], S::Hand, Basics),
        recipe(Torch, 4, &[(CoalOre, 1), (Stick, 1)], S::Workbench, Basics),
        recipe(CopperIngot, 1, &[(CopperOre, 1)], S::Furnace, Basics),
        recipe(IronIngot, 1, &[(IronOre, 1)], S::Furnace, Basics),
        recipe(WoodPick, 1, &[(Planks, 3), (Stick, 2)], S::Workbench, Tools),
        recipe(StonePick, 1, &[(Stone, 3), (Stick, 2)], S::Workbench, Tools),
        recipe(CopperPick, 1, &[(CopperIngot, 3), (Stick, 2)], S::Workbench, Tools),
        recipe(IronPick, 1, &[(IronIngot, 3), (Stick, 2)], S::Anvil, Tools),
        recipe(StoneAxe, 1, &[(Stone, 3), (Stick, 2)], S::Workbench, Tools),
        recipe(IronAxe, 1, &[(IronIngot, 3), (Stick, 2)], S::Anvil, Tools),
        recipe(Workbench, 1, &[(Planks, 4)], S::Hand, Stations),
        recipe(Furnace, 1, &[(Stone, 8)], S::Workbench, Stations),
        recipe(Anvil, 1, &[(IronIngot, 6)], S::Workbench, Stations),
        // Added in 1.8.
        recipe(Glass, 1, &[(Sand, 1)], S::Furnace, Basics),
        recipe(Hoe, 1, &[(Planks, 2), (Stick, 2)], S::Workbench, Tools),
        recipe(Coat, 1, &[(Cotton, 6)], S::Workbench, Tools),
        // Smoked and baked food keeps.
        recipe(SmokedMeat, 1, &[(Porkchop, 1)], S::Furnace, Food),
        recipe(SmokedMeat, 1, &[(Beef, 1)], S::Furnace, Food),
        recipe(SmokedMeat, 1, &[(BearMeat, 1)], S::Furnace, Food),
        recipe(SmokedMeat, 1, &[(RawFish, 1)], S::Furnace, Food),
        recipe(BakedPotato, 1, &[(Potato, 1)], S::Furnace, Food),
        // Added in 1.9.
        recipe(WateringCan, 1, &[(Planks, 3), (Stick, 1)], S::Workbench, Tools),
        recipe(Compost, 2, &[(Leaves, 3)], S::Workbench, Basics),
        recipe(Compost, 2, &[(PineLeaves, 3)], S::Workbench, Basics),
        recipe(FishMeal, 2, &[(RawFish, 1), (Compost, 1)], S::Workbench, Basics),
        // Added in 2.0.
        recipe(Rope, 1, &[(TallGrass, 3)], S::Hand, Hunting),
        recipe(Bow, 1, &[(Stick, 3), (Rope, 2)], S::Workbench, Hunting),
        recipe(Arrow, 4, &[(Stone, 1), (Stick, 1)], S::Workbench, Hunting),
        recipe(Gunpowder, 4, &[(CoalOre, 1), (NiterOre, 2)], S::Workbench, Hunting),
        recipe(Bullet, 4, &[(CopperIngot, 1), (Gunpowder, 1)], S::Workbench, Hunting),
        recipe(Musket, 1, &[(IronIngot, 5), (Planks, 3)], S::Anvil, Hunting),
        recipe(FurCoat, 1, &[(Hide, 4), (Rope, 1)], S::Workbench, Hunting),
        recipe(SmokedMeat, 1, &[(Venison, 1)], S::Furnace, Food),
        recipe(SmokedMeat, 1, &[(RabbitMeat, 1)], S::Furnace, Food),
        // Added in 2.1.
        recipe(AssemblyBench, 1, &[(Planks, 20), (IronIngot, 4)], S::Workbench, Stations),
        recipe(WoodWheel, 1, &[(Planks, 6), (Stick, 2)], S::Workbench, Tools),
        recipe(Cart, 1, &[(Planks, 16), (Rope, 4), (WoodWheel, 2)], S::Assembly, Tools),
        recipe(Boat, 1, &[(Planks, 12)], S::Assembly, Tools),
        // Added after 2.1.
        recipe(Chest, 1, &[(Planks, 8)], S::Workbench, Stations),
        // Added in 2.2.
        recipe(BuildLift, 1, &[(Planks, 4), (IronIngot, 3)], S::Workbench, Stations),
        recipe(Engine, 1, &[(IronIngot, 4), (CopperIngot, 2)], S::Anvil, Tools),
        recipe(DriveWheel, 1, &[(Planks, 4), (IronIngot, 1)], S::Workbench, Tools),
        recipe(Propeller, 1, &[(CopperIngot, 3)], S::Anvil, Tools),
        recipe(DriverSeat, 1, &[(Planks, 4)], S::Workbench, Tools),
        recipe(Wrench, 1, &[(IronIngot, 2)], S::Anvil, Tools),
        recipe(PassengerSeat, 1, &[(Planks, 3), (Cotton, 1)], S::Workbench, Tools),
        recipe(Pivot, 1, &[(IronIngot, 2), (Planks, 2)], S::Workbench, Tools),
        recipe(EngineCopper, 1, &[(Engine, 1), (CopperIngot, 4)], S::Anvil, Tools),
        recipe(EngineIron, 1, &[(EngineCopper, 1), (IronIngot, 5)], S::Anvil, Tools),
        recipe(Door, 1, &[(Planks, 6)], S::Workbench, Building),
        recipe(JobBoard, 1, &[(Planks, 6), (Stick, 2)], S::Workbench, Stations),
        recipe(Bed, 1, &[(Planks, 3), (Cotton, 3)], S::Workbench, Building),
        recipe(Brick, 4, &[(Dirt, 4), (Sand, 1)], S::Furnace, Building),
        recipe(StoneBrick, 4, &[(Stone, 4)], S::Workbench, Building),
        recipe(PolishedSlate, 4, &[(Slate, 4)], S::Workbench, Building),
        recipe(ClayTile, 4, &[(Dirt, 4)], S::Furnace, Building),
        recipe(SlateTile, 4, &[(Slate, 2), (Dirt, 2)], S::Furnace, Building),
        recipe(Thatch, 4, &[(TallGrass, 4)], S::Hand, Building),
        recipe(Plaster, 4, &[(Sand, 2), (Gravel, 2)], S::Furnace, Building),
        recipe(TimberFrame, 4, &[(Planks, 4), (Stick, 2)], S::Workbench, Building),
        recipe(Cobble, 4, &[(Gravel, 4)], S::Hand, Building),
        recipe(Concrete, 4, &[(Gravel, 2), (Sand, 2)], S::Workbench, Building),
        recipe(TinRoof, 4, &[(IronIngot, 1)], S::Anvil, Building),
        recipe(SteelPlate, 2, &[(IronIngot, 2)], S::Anvil, Building),
        recipe(RustPlate, 4, &[(IronOre, 2)], S::Workbench, Building),
        recipe(Canvas, 2, &[(Cotton, 2)], S::Workbench, Building),
        recipe(Crate, 2, &[(Planks, 4)], S::Workbench, Building),
        recipe(Barrel, 2, &[(Planks, 4), (IronIngot, 1)], S::Workbench, Building),
        recipe(Lantern, 2, &[(Glass, 1), (IronIngot, 1), (Torch, 2)], S::Workbench, Building),
        recipe(Paving, 4, &[(Sandstone, 4)], S::Workbench, Building),
        recipe(SolarPanel, 1, &[(Glass, 2), (CopperIngot, 2)], S::Anvil, Building),
        recipe(Pipes, 2, &[(CopperIngot, 2)], S::Anvil, Building),
        recipe(DiveMask, 1, &[(Glass, 2), (Hide, 1), (Rope, 1)], S::Workbench, Tools),
        recipe(Flippers, 1, &[(Hide, 3), (Rope, 2)], S::Workbench, Tools),
        recipe(DiveSuit, 1, &[(Hide, 5), (Cotton, 4), (Rope, 2)], S::Workbench, Tools),
        recipe(AirTank, 1, &[(CopperIngot, 6), (IronIngot, 2)], S::Anvil, Tools),
        recipe(TideBrick, 4, &[(Stone, 4), (SeaGrass, 1)], S::Workbench, Building),
        recipe(TideTile, 4, &[(TideBrick, 4)], S::Workbench, Building),
        recipe(ShellColumn, 4, &[(Stone, 3), (Clam, 1)], S::Workbench, Building),
        recipe(TideLamp, 1, &[(GlowPolyp, 2), (Glass, 1)], S::Workbench, Building),
        recipe(Balloon, 1, &[(Canvas, 24), (Rope, 8), (Lumen, 2)], S::Assembly, Tools),
        recipe(Motorboat, 1, &[(Planks, 12), (Engine, 1), (Propeller, 1)], S::Assembly, Tools),
    ]
};

impl Recipe {
    /// How long the work takes.
    pub fn seconds(&self) -> f32 {
        match self.out {
            Block::Planks | Block::Stick | Block::Torch | Block::Rope | Block::Arrow => 0.5,
            Block::Anvil
            | Block::Musket
            | Block::AssemblyBench
            | Block::Cart
            | Block::Boat
            | Block::Motorboat
            | Block::Balloon => 1.5,
            _ => 0.8,
        }
    }
}

/// The recipe that makes `block`.
pub fn recipe_for(block: Block) -> Option<usize> {
    RECIPES.iter().position(|r| r.out == block)
}

/// Where to go looking for an ingredient.
pub fn where_found(block: Block) -> &'static str {
    match block {
        Block::Wood => "Chop down trees",
        Block::Stone => "Dig with any pick",
        Block::CoalOre => "Caves and cliffs. Needs a pick",
        Block::CopperOre => "Shallow caves. Needs a stone pick",
        Block::IronOre => "Deeper caves. Needs a copper pick",
        Block::Sand => "Deserts and shores",
        Block::RedSand => "Badlands",
        Block::DryGrass => "Savannas",
        Block::Porkchop | Block::Beef | Block::BearMeat | Block::RawFish => "Hunt animals",
        Block::Venison | Block::RabbitMeat => "Hunt deer and rabbits",
        Block::Hide => "Hunt deer, cows and bears",
        Block::TallGrass => "Break tall grass",
        Block::NiterOre => "Deeper caves. Needs a copper pick",
        Block::Cotton | Block::Potato => "Grow it. Seed hides in tall grass",
        Block::Leaves | Block::PineLeaves => "Cut from trees",
        _ => "Craft it",
    }
}

/// Which stations are within reach of someone at `p`.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Stations([bool; 4]);

impl Stations {
    pub fn around(terrain: &impl Terrain, p: IVec3) -> Self {
        let mut found = [false; 4];
        for y in -3..=3 {
            for z in -NEAR..=NEAR {
                for x in -NEAR..=NEAR {
                    match terrain.block(p + IVec3::new(x, y, z)) {
                        Block::Workbench => found[0] = true,
                        Block::Furnace => found[1] = true,
                        Block::Anvil => found[2] = true,
                        Block::AssemblyBench => found[3] = true,
                        _ => {}
                    }
                }
            }
        }
        Self(found)
    }

    pub fn has(self, station: Station) -> bool {
        station.block().is_none_or(|block| {
            let i =
                [Block::Workbench, Block::Furnace, Block::Anvil, Block::AssemblyBench].iter().position(|&b| b == block);
            i.is_some_and(|i| self.0[i])
        })
    }
}

impl Recipe {
    pub fn smelts(&self) -> bool {
        self.station == Station::Furnace
    }

    /// Whether everything needed is carried; the station is checked apart.
    pub fn affordable(&self, inventory: &Inventory, heat: u32) -> bool {
        let fuel = !self.smelts() || heat > 0 || inventory.count(Block::CoalOre) > 0;
        fuel && self.needs.iter().all(|&(block, n)| inventory.count(block) >= n)
    }

    /// Uses up the ingredients and adds the result. Changes nothing and says
    /// no if something is missing or there is no room.
    pub fn make(&self, inventory: &mut Inventory, heat: &mut u32) -> bool {
        if !self.affordable(inventory, *heat) {
            return false;
        }
        let mut after = inventory.clone();
        let mut left = *heat;
        for &(block, n) in self.needs {
            after.remove(block, n);
        }
        if self.smelts() {
            if left == 0 {
                after.remove(Block::CoalOre, 1);
                left = HEAT_PER_COAL;
            }
            left -= 1;
        }
        if !(0..self.count).all(|_| after.add(self.out)) {
            return false;
        }
        *inventory = after;
        *heat = left;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Mode, Stack};

    #[test]
    fn crafting_uses_ingredients_and_coal_heats_eight_smelts() {
        let mut inventory = Inventory::new(Mode::Survival);
        let mut heat = 0;
        let planks = &RECIPES[recipe_for(Block::Planks).unwrap()];
        assert!(!planks.make(&mut inventory, &mut heat));
        inventory.add(Block::Wood);
        assert!(planks.make(&mut inventory, &mut heat));
        assert_eq!((inventory.count(Block::Wood), inventory.count(Block::Planks)), (0, 4));

        inventory.slots[0] = Some(Stack { block: Block::CopperOre, count: 9 });
        inventory.slots[1] = Some(Stack { block: Block::CoalOre, count: 2 });
        let ingot = &RECIPES[recipe_for(Block::CopperIngot).unwrap()];
        assert!((0..9).all(|_| ingot.make(&mut inventory, &mut heat)));
        assert_eq!((inventory.count(Block::CoalOre), heat), (0, 7));
        assert!(!ingot.make(&mut inventory, &mut heat), "the ore ran out");
    }

    /// Every ingredient can be had: found in the world or made from what can.
    #[test]
    fn everything_can_be_reached_from_bare_hands() {
        // Dug by hand, hunted or grown.
        use Block::{BearMeat, Beef, Cotton, Porkchop, Potato, RawFish, Sand, Wood};
        use Block::{Dirt, Gravel, Hide, RabbitMeat, TallGrass, Venison};
        let mut have =
            vec![Wood, Sand, Porkchop, Beef, BearMeat, RawFish, Cotton, Potato, Block::Leaves, Block::PineLeaves];
        have.extend([Hide, RabbitMeat, TallGrass, Venison, Dirt, Gravel]);
        // Gathered from the sea floor.
        have.extend([Block::SeaGrass, Block::GlowPolyp, Block::Clam, Block::Pearl]);
        let mut stations = vec![Station::Hand];
        let mut pick = 0;
        for _ in 0..RECIPES.len() {
            for found in [
                Block::Stone,
                Block::Slate,
                Block::Sandstone,
                Block::CoalOre,
                Block::CopperOre,
                Block::IronOre,
                Block::NiterOre,
                Block::Lumen,
            ] {
                if found.required_pick() <= pick && !have.contains(&found) {
                    have.push(found);
                }
            }
            for r in &RECIPES {
                if stations.contains(&r.station) && r.needs.iter().all(|(b, _)| have.contains(b)) {
                    have.push(r.out);
                    if let Some((crate::world::block::Tool::Pick, tier)) = r.out.tool() {
                        pick = pick.max(tier);
                    }
                    for s in [Station::Workbench, Station::Furnace, Station::Anvil, Station::Assembly] {
                        if s.block() == Some(r.out) {
                            stations.push(s);
                        }
                    }
                }
            }
        }
        for r in &RECIPES {
            assert!(have.contains(&r.out), "cannot reach {:?}", r.out);
        }
        assert_eq!(pick, 4);
    }
}
