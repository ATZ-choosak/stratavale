//! Block types and their properties.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Block {
    #[default]
    Air,
    Bedrock,
    Slate,
    Stone,
    Gravel,
    Dirt,
    Grass,
    Sand,
    Sandstone,
    Snow,
    /// A still water source.
    Water,
    /// A still lava source.
    Lava,
    Wood,
    Leaves,
    AmberLeaves,
    PineLeaves,
    Cactus,
    CoalOre,
    IronOre,
    Lumen,
    // Flowing fluid: the number is the distance from where it came.
    Water1,
    Water2,
    Water3,
    Water4,
    Water5,
    Water6,
    Water7,
    Lava1,
    Lava2,
    Lava3,
    // Plants, added after the fluids so saved worlds keep their numbers.
    TallGrass,
    RedFlower,
    YellowFlower,
    BlueFlower,
    // Items: carried, never placed in the world.
    Bucket,
    WaterBucket,
    LavaBucket,
    // Added in 1.6, at the end so saved worlds keep their numbers.
    /// Stands on a block and lights what is around it.
    Torch,
    Porkchop,
    Beef,
    BearMeat,
    RawFish,
    // Added in 1.7: copper, things to craft with and the places to do it.
    CopperOre,
    Planks,
    Workbench,
    Furnace,
    Anvil,
    Stick,
    CopperIngot,
    IronIngot,
    WoodPick,
    StonePick,
    CopperPick,
    IronPick,
    StoneAxe,
    IronAxe,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pick,
    Axe,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fluid {
    Water,
    Lava,
}

impl Fluid {
    /// Furthest a fluid spreads sideways from its source.
    pub fn reach(self) -> u8 {
        match self {
            Fluid::Water => 7,
            Fluid::Lava => 3,
        }
    }
}

/// Shader material ids.
pub const MAT_PLAIN: u8 = 0;
pub const MAT_GRASS_SIDE: u8 = 1;
pub const MAT_GLOW: u8 = 2;
pub const MAT_WATER: u8 = 3;
pub const MAT_ORE: u8 = 4;
pub const MAT_LAVA: u8 = 5;
pub const MAT_LEAVES: u8 = 6;
pub const MAT_BLADES: u8 = 7;
pub const MAT_FLOWER: u8 = 8;
pub const MAT_PLANKS: u8 = 9;
pub const MAT_BENCH: u8 = 10;
pub const MAT_FURNACE: u8 = 11;

pub const GRASS_TOP: [u8; 3] = [78, 166, 112];

impl Block {
    /// All blocks in numeric order, for reading saved games.
    const ALL: [Block; 56] = {
        use Block::*;
        [
            Air,
            Bedrock,
            Slate,
            Stone,
            Gravel,
            Dirt,
            Grass,
            Sand,
            Sandstone,
            Snow,
            Water,
            Lava,
            Wood,
            Leaves,
            AmberLeaves,
            PineLeaves,
            Cactus,
            CoalOre,
            IronOre,
            Lumen,
            Water1,
            Water2,
            Water3,
            Water4,
            Water5,
            Water6,
            Water7,
            Lava1,
            Lava2,
            Lava3,
            TallGrass,
            RedFlower,
            YellowFlower,
            BlueFlower,
            Bucket,
            WaterBucket,
            LavaBucket,
            Torch,
            Porkchop,
            Beef,
            BearMeat,
            RawFish,
            CopperOre,
            Planks,
            Workbench,
            Furnace,
            Anvil,
            Stick,
            CopperIngot,
            IronIngot,
            WoodPick,
            StonePick,
            CopperPick,
            IronPick,
            StoneAxe,
            IronAxe,
        ]
    };

    /// Every block a player can hold, in the order the inventory shows them.
    pub const ITEMS: [Block; 43] = [
        Block::Grass,
        Block::Dirt,
        Block::Stone,
        Block::Slate,
        Block::Gravel,
        Block::Sand,
        Block::Sandstone,
        Block::Snow,
        Block::Wood,
        Block::Leaves,
        Block::AmberLeaves,
        Block::PineLeaves,
        Block::Cactus,
        Block::CoalOre,
        Block::IronOre,
        Block::Lumen,
        Block::Bedrock,
        Block::TallGrass,
        Block::RedFlower,
        Block::YellowFlower,
        Block::BlueFlower,
        Block::Bucket,
        Block::WaterBucket,
        Block::LavaBucket,
        Block::Torch,
        Block::Porkchop,
        Block::Beef,
        Block::BearMeat,
        Block::RawFish,
        Block::CopperOre,
        Block::Planks,
        Block::Workbench,
        Block::Furnace,
        Block::Anvil,
        Block::Stick,
        Block::CopperIngot,
        Block::IronIngot,
        Block::WoodPick,
        Block::StonePick,
        Block::CopperPick,
        Block::IronPick,
        Block::StoneAxe,
        Block::IronAxe,
    ];

    pub fn from_u8(value: u8) -> Option<Block> {
        Self::ALL.get(value as usize).copied()
    }

    /// The fluid and its level; level 0 is a source.
    pub fn fluid(self) -> Option<(Fluid, u8)> {
        let n = self as u8;
        match self {
            Block::Water => Some((Fluid::Water, 0)),
            Block::Lava => Some((Fluid::Lava, 0)),
            _ if (Block::Water1 as u8..=Block::Water7 as u8).contains(&n) => {
                Some((Fluid::Water, n - Block::Water1 as u8 + 1))
            }
            _ if (Block::Lava1 as u8..=Block::Lava3 as u8).contains(&n) => {
                Some((Fluid::Lava, n - Block::Lava1 as u8 + 1))
            }
            _ => None,
        }
    }

    /// The block for a fluid at a level; levels past its reach are clamped.
    pub fn of_fluid(fluid: Fluid, level: u8) -> Block {
        let level = level.min(fluid.reach());
        let (source, first) = match fluid {
            Fluid::Water => (Block::Water, Block::Water1),
            Fluid::Lava => (Block::Lava, Block::Lava1),
        };
        if level == 0 { source } else { Self::ALL[(first as u8 + level - 1) as usize] }
    }

    pub fn is_water(self) -> bool {
        matches!(self.fluid(), Some((Fluid::Water, _)))
    }

    pub fn is_lava(self) -> bool {
        matches!(self.fluid(), Some((Fluid::Lava, _)))
    }

    /// Blocks the player collides with.
    pub fn is_solid(self) -> bool {
        self != Block::Air && self.fluid().is_none() && !self.is_flat()
    }

    /// Grass tufts and flowers: walked through, drawn as crossed cards.
    pub fn is_plant(self) -> bool {
        matches!(self, Block::TallGrass | Block::RedFlower | Block::YellowFlower | Block::BlueFlower)
    }

    pub fn is_bucket(self) -> bool {
        matches!(self, Block::Bucket | Block::WaterBucket | Block::LavaBucket)
    }

    /// Meat, and how much hunger it fills.
    pub fn food(self) -> Option<f32> {
        match self {
            Block::Porkchop => Some(6.0),
            Block::Beef => Some(8.0),
            Block::BearMeat => Some(7.0),
            Block::RawFish => Some(4.0),
            _ => None,
        }
    }

    /// Carried and used, but never put into the world.
    pub fn is_item(self) -> bool {
        self.is_bucket() || self.food().is_some() || self.tool().is_some() || self.is_material()
    }

    /// Something only there to be made into other things.
    pub fn is_material(self) -> bool {
        matches!(self, Block::Stick | Block::CopperIngot | Block::IronIngot)
    }

    /// What kind of tool this is, and how good: 1 wood up to 4 iron.
    pub fn tool(self) -> Option<(Tool, u8)> {
        match self {
            Block::WoodPick => Some((Tool::Pick, 1)),
            Block::StonePick => Some((Tool::Pick, 2)),
            Block::CopperPick => Some((Tool::Pick, 3)),
            Block::IronPick => Some((Tool::Pick, 4)),
            Block::StoneAxe => Some((Tool::Axe, 2)),
            Block::IronAxe => Some((Tool::Axe, 4)),
            _ => None,
        }
    }

    /// The pick it takes to get anything out of this block; 0 for bare hands.
    pub fn required_pick(self) -> u8 {
        match self {
            Block::Stone | Block::Slate | Block::Sandstone | Block::CoalOre | Block::Furnace | Block::Anvil => 1,
            Block::CopperOre => 2,
            Block::IronOre => 3,
            Block::Lumen => 4,
            _ => 0,
        }
    }

    /// How many times faster than a bare hand `held` breaks this block.
    pub fn speed_with(self, held: Option<Block>) -> f32 {
        let wooden = matches!(self, Block::Wood | Block::Planks | Block::Workbench);
        match held.and_then(Block::tool) {
            Some((Tool::Pick, tier)) if self.required_pick() > 0 => 1.0 + tier as f32 * 1.2,
            Some((Tool::Axe, tier)) if wooden => 1.0 + tier as f32 * 1.2,
            _ => 1.0,
        }
    }

    pub fn is_station(self) -> bool {
        matches!(self, Block::Workbench | Block::Furnace | Block::Anvil)
    }

    /// Not a full cube: walked through and stops no light.
    pub fn is_flat(self) -> bool {
        self.is_plant() || self.is_item() || self == Block::Torch
    }

    /// Things that stand on a block and fall when it goes.
    pub fn needs_support(self) -> bool {
        self.is_plant() || self == Block::Torch
    }

    pub fn is_leaves(self) -> bool {
        matches!(self, Block::Leaves | Block::AmberLeaves | Block::PineLeaves)
    }

    /// Whether the crosshair can pick this block out.
    pub fn is_targetable(self) -> bool {
        self.is_solid() || self.needs_support()
    }

    pub fn supports_plants(self) -> bool {
        matches!(self, Block::Grass | Block::Dirt)
    }

    /// Blocks that fully hide the faces behind them and stop light.
    pub fn is_opaque(self) -> bool {
        self.is_solid() && !self.is_leaves()
    }

    pub fn is_liquid(self) -> bool {
        self.fluid().is_some()
    }

    /// Light given off, 0..15.
    pub fn emission(self) -> u8 {
        match self {
            Block::Lumen => 11,
            Block::Torch => 14,
            _ if self.is_lava() => 14,
            _ => 0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Block::Air => "Air",
            Block::Bedrock => "Bedrock",
            Block::Slate => "Slate",
            Block::Stone => "Stone",
            Block::Gravel => "Gravel",
            Block::Dirt => "Dirt",
            Block::Grass => "Grass",
            Block::Sand => "Sand",
            Block::Sandstone => "Sandstone",
            Block::Snow => "Snow",
            Block::Wood => "Wood",
            Block::Leaves => "Leaves",
            Block::AmberLeaves => "Amber leaves",
            Block::PineLeaves => "Pine leaves",
            Block::Cactus => "Cactus",
            Block::TallGrass => "Tall grass",
            Block::RedFlower => "Red flower",
            Block::YellowFlower => "Yellow flower",
            Block::BlueFlower => "Blue flower",
            Block::Bucket => "Bucket",
            Block::WaterBucket => "Water bucket",
            Block::LavaBucket => "Lava bucket",
            Block::Torch => "Torch",
            Block::Porkchop => "Pork",
            Block::Beef => "Beef",
            Block::BearMeat => "Bear meat",
            Block::RawFish => "Fish meat",
            Block::CoalOre => "Coal ore",
            Block::IronOre => "Iron ore",
            Block::Lumen => "Lumen crystal",
            Block::CopperOre => "Copper ore",
            Block::Planks => "Planks",
            Block::Workbench => "Workbench",
            Block::Furnace => "Furnace",
            Block::Anvil => "Anvil",
            Block::Stick => "Stick",
            Block::CopperIngot => "Copper ingot",
            Block::IronIngot => "Iron ingot",
            Block::WoodPick => "Wooden pick",
            Block::StonePick => "Stone pick",
            Block::CopperPick => "Copper pick",
            Block::IronPick => "Iron pick",
            Block::StoneAxe => "Stone axe",
            Block::IronAxe => "Iron axe",
            _ if self.is_water() => "Water",
            _ => "Lava",
        }
    }

    /// Seconds to break by hand in survival, or None if unbreakable.
    pub fn hardness(self) -> Option<f32> {
        match self {
            Block::Air | Block::Bedrock => None,
            _ if self.is_liquid() => None,
            _ if self.needs_support() => Some(0.05),
            Block::Leaves | Block::AmberLeaves | Block::PineLeaves => Some(0.3),
            Block::Dirt | Block::Grass | Block::Sand | Block::Snow | Block::Gravel | Block::Cactus => Some(0.6),
            Block::Wood | Block::Sandstone | Block::Planks | Block::Workbench => Some(1.3),
            Block::Stone => Some(1.8),
            Block::Slate => Some(2.5),
            _ => Some(2.8),
        }
    }

    /// Color and shader material for one face. `face_y` is the y part of the normal.
    pub fn appearance(self, face_y: i32) -> ([u8; 3], u8) {
        let dirt = [134, 96, 68];
        match self {
            Block::Air => ([0, 0, 0], MAT_PLAIN),
            Block::Bedrock => ([48, 44, 52], MAT_PLAIN),
            Block::Slate => ([78, 80, 96], MAT_PLAIN),
            Block::Stone => ([134, 132, 130], MAT_PLAIN),
            Block::Gravel => ([142, 130, 122], MAT_PLAIN),
            Block::Dirt => (dirt, MAT_PLAIN),
            Block::Grass => match face_y {
                1 => (GRASS_TOP, MAT_PLAIN),
                -1 => (dirt, MAT_PLAIN),
                _ => (dirt, MAT_GRASS_SIDE),
            },
            Block::Sand => ([222, 196, 140], MAT_PLAIN),
            Block::Sandstone => ([196, 160, 108], MAT_PLAIN),
            Block::Snow => ([232, 240, 248], MAT_PLAIN),
            Block::Wood if face_y == 0 => ([104, 72, 52], MAT_PLAIN),
            Block::Wood => ([176, 136, 88], MAT_PLAIN),
            Block::Leaves => ([52, 128, 72], MAT_LEAVES),
            Block::AmberLeaves => ([206, 134, 52], MAT_LEAVES),
            Block::PineLeaves => ([40, 94, 86], MAT_LEAVES),
            Block::TallGrass => (GRASS_TOP, MAT_BLADES),
            Block::RedFlower => ([220, 62, 72], MAT_FLOWER),
            Block::YellowFlower => ([246, 206, 62], MAT_FLOWER),
            Block::BlueFlower => ([102, 134, 236], MAT_FLOWER),
            Block::Bucket | Block::WaterBucket | Block::LavaBucket => ([170, 178, 188], MAT_PLAIN),
            Block::Torch => ([150, 108, 68], MAT_PLAIN),
            Block::Porkchop => ([236, 140, 140], MAT_PLAIN),
            Block::Beef => ([186, 64, 60], MAT_PLAIN),
            Block::BearMeat => ([134, 62, 66], MAT_PLAIN),
            Block::RawFish => ([214, 150, 130], MAT_PLAIN),
            Block::Cactus => ([86, 142, 60], MAT_PLAIN),
            Block::CoalOre => ([38, 36, 38], MAT_ORE),
            Block::CopperOre => ([232, 126, 66], MAT_ORE),
            Block::Planks => ([188, 148, 96], MAT_PLANKS),
            Block::Workbench => ([162, 112, 68], MAT_BENCH),
            Block::Furnace => ([112, 108, 108], MAT_FURNACE),
            Block::Anvil => ([66, 68, 80], MAT_PLAIN),
            Block::Stick => ([150, 108, 68], MAT_PLAIN),
            Block::CopperIngot | Block::CopperPick => ([224, 132, 78], MAT_PLAIN),
            Block::IronIngot | Block::IronPick | Block::IronAxe => ([214, 220, 228], MAT_PLAIN),
            Block::WoodPick => ([188, 148, 96], MAT_PLAIN),
            Block::StonePick | Block::StoneAxe => ([144, 140, 136], MAT_PLAIN),
            Block::IronOre => ([212, 148, 108], MAT_ORE),
            Block::Lumen => ([96, 236, 224], MAT_GLOW),
            _ if self.is_water() => ([48, 112, 190], MAT_WATER),
            _ => ([240, 112, 32], MAT_LAVA),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_fluid_levels_round_trip() {
        for (i, &block) in Block::ALL.iter().enumerate() {
            assert_eq!(block as usize, i);
            assert_eq!(Block::from_u8(i as u8), Some(block));
            if let Some((fluid, level)) = block.fluid() {
                assert_eq!(Block::of_fluid(fluid, level), block);
            }
        }
        assert_eq!(Block::from_u8(200), None);
    }
}
