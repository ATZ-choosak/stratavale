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
    // Added in 1.8: farming.
    Farmland,
    Glass,
    // Each crop in three stages of growth, in the order of `Crop`.
    RiceSprout,
    RiceGrowing,
    RiceRipe,
    PotatoSprout,
    PotatoGrowing,
    PotatoRipe,
    CornSprout,
    CornGrowing,
    CornRipe,
    PumpkinSprout,
    PumpkinGrowing,
    PumpkinRipe,
    CottonSprout,
    CottonGrowing,
    CottonRipe,
    MushroomSprout,
    MushroomGrowing,
    MushroomRipe,
    Rice,
    Potato,
    Corn,
    Pumpkin,
    Cotton,
    Mushroom,
    Hoe,
    Coat,
    SmokedMeat,
    BakedPotato,
    // Added in 1.9: watered and fed soil, tools for it, and more crops.
    FarmWet,
    FarmCompost,
    FarmCompostWet,
    FarmRich,
    FarmRichWet,
    WateringCan,
    Compost,
    FishMeal,
    WatermelonSprout,
    WatermelonGrowing,
    WatermelonRipe,
    LongBeanSprout,
    LongBeanGrowing,
    LongBeanRipe,
    MorningGlorySprout,
    MorningGloryGrowing,
    MorningGloryRipe,
    ChiliSprout,
    ChiliGrowing,
    ChiliRipe,
    EggplantSprout,
    EggplantGrowing,
    EggplantRipe,
    LemongrassSprout,
    LemongrassGrowing,
    LemongrassRipe,
    CabbageSprout,
    CabbageGrowing,
    CabbageRipe,
    CarrotSprout,
    CarrotGrowing,
    CarrotRipe,
    TomatoSprout,
    TomatoGrowing,
    TomatoRipe,
    StrawberrySprout,
    StrawberryGrowing,
    StrawberryRipe,
    OnionSprout,
    OnionGrowing,
    OnionRipe,
    GarlicSprout,
    GarlicGrowing,
    GarlicRipe,
    BananaSprout,
    BananaGrowing,
    BananaRipe,
    PapayaSprout,
    PapayaGrowing,
    PapayaRipe,
    Watermelon,
    LongBean,
    MorningGlory,
    Chili,
    Eggplant,
    Lemongrass,
    Cabbage,
    Carrot,
    Tomato,
    Strawberry,
    Onion,
    Garlic,
    Banana,
    Papaya,
    // Added in 2.0: hunting.
    /// Saltpetre in the rock, for gunpowder.
    NiterOre,
    Rope,
    Gunpowder,
    Arrow,
    Bullet,
    Bow,
    Musket,
    Hide,
    FurCoat,
    Venison,
    RabbitMeat,
    // Added in 2.1: vehicles.
    AssemblyBench,
    WoodWheel,
    Cart,
    Boat,
    // Added after 2.1.
    Chest,
    // Added in 2.2: spawn eggs, then boats and parts to build vehicles from.
    PigEgg,
    CowEgg,
    BearEgg,
    FishEgg,
    DeerEgg,
    RabbitEgg,
    Motorboat,
    BuildLift,
    Engine,
    DriveWheel,
    Propeller,
    DriverSeat,
}

pub use super::crops::{Crop, STAGES};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pick,
    Axe,
    Hoe,
    /// A watering can.
    Can,
    Bow,
    Gun,
}

/// What has been dug into a bed to feed it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feed {
    Nothing,
    /// Rotted leaves: crops grow faster.
    Compost,
    /// Fish meal: faster still to fruit, and more of it.
    Rich,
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
pub const MAT_SOIL: u8 = 12;
pub const MAT_GLASS: u8 = 13;
pub const MAT_DIRT: u8 = 14;
pub const MAT_STONE: u8 = 15;
pub const MAT_SAND: u8 = 16;
pub const MAT_BARK: u8 = 17;
pub const MAT_SNOW: u8 = 18;
pub const MAT_GRAVEL: u8 = 19;
pub const MAT_SLATE: u8 = 20;
pub const MAT_SANDSTONE: u8 = 21;
pub const MAT_CACTUS: u8 = 22;
pub const MAT_TURF: u8 = 23;
pub const MAT_RINGS: u8 = 24;

pub const GRASS_TOP: [u8; 3] = [108, 128, 72];

impl Block {
    /// All blocks in numeric order, for reading saved games.
    pub(super) const ALL: [Block; 178] = {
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
            Farmland,
            Glass,
            RiceSprout,
            RiceGrowing,
            RiceRipe,
            PotatoSprout,
            PotatoGrowing,
            PotatoRipe,
            CornSprout,
            CornGrowing,
            CornRipe,
            PumpkinSprout,
            PumpkinGrowing,
            PumpkinRipe,
            CottonSprout,
            CottonGrowing,
            CottonRipe,
            MushroomSprout,
            MushroomGrowing,
            MushroomRipe,
            Rice,
            Potato,
            Corn,
            Pumpkin,
            Cotton,
            Mushroom,
            Hoe,
            Coat,
            SmokedMeat,
            BakedPotato,
            FarmWet,
            FarmCompost,
            FarmCompostWet,
            FarmRich,
            FarmRichWet,
            WateringCan,
            Compost,
            FishMeal,
            WatermelonSprout,
            WatermelonGrowing,
            WatermelonRipe,
            LongBeanSprout,
            LongBeanGrowing,
            LongBeanRipe,
            MorningGlorySprout,
            MorningGloryGrowing,
            MorningGloryRipe,
            ChiliSprout,
            ChiliGrowing,
            ChiliRipe,
            EggplantSprout,
            EggplantGrowing,
            EggplantRipe,
            LemongrassSprout,
            LemongrassGrowing,
            LemongrassRipe,
            CabbageSprout,
            CabbageGrowing,
            CabbageRipe,
            CarrotSprout,
            CarrotGrowing,
            CarrotRipe,
            TomatoSprout,
            TomatoGrowing,
            TomatoRipe,
            StrawberrySprout,
            StrawberryGrowing,
            StrawberryRipe,
            OnionSprout,
            OnionGrowing,
            OnionRipe,
            GarlicSprout,
            GarlicGrowing,
            GarlicRipe,
            BananaSprout,
            BananaGrowing,
            BananaRipe,
            PapayaSprout,
            PapayaGrowing,
            PapayaRipe,
            Watermelon,
            LongBean,
            MorningGlory,
            Chili,
            Eggplant,
            Lemongrass,
            Cabbage,
            Carrot,
            Tomato,
            Strawberry,
            Onion,
            Garlic,
            Banana,
            Papaya,
            NiterOre,
            Rope,
            Gunpowder,
            Arrow,
            Bullet,
            Bow,
            Musket,
            Hide,
            FurCoat,
            Venison,
            RabbitMeat,
            AssemblyBench,
            WoodWheel,
            Cart,
            Boat,
            Chest,
            PigEgg,
            CowEgg,
            BearEgg,
            FishEgg,
            DeerEgg,
            RabbitEgg,
            Motorboat,
            BuildLift,
            Engine,
            DriveWheel,
            Propeller,
            DriverSeat,
        ]
    };

    /// Every block a player can hold, in the order the inventory shows them.
    pub const ITEMS: [Block; 99] = [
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
        Block::Glass,
        Block::Rice,
        Block::Potato,
        Block::Corn,
        Block::Pumpkin,
        Block::Cotton,
        Block::Mushroom,
        Block::Hoe,
        Block::Coat,
        Block::SmokedMeat,
        Block::BakedPotato,
        Block::WateringCan,
        Block::Compost,
        Block::FishMeal,
        Block::Watermelon,
        Block::LongBean,
        Block::MorningGlory,
        Block::Chili,
        Block::Eggplant,
        Block::Lemongrass,
        Block::Cabbage,
        Block::Carrot,
        Block::Tomato,
        Block::Strawberry,
        Block::Onion,
        Block::Garlic,
        Block::Banana,
        Block::Papaya,
        Block::NiterOre,
        Block::Rope,
        Block::Gunpowder,
        Block::Arrow,
        Block::Bullet,
        Block::Bow,
        Block::Musket,
        Block::Hide,
        Block::FurCoat,
        Block::Venison,
        Block::RabbitMeat,
        Block::AssemblyBench,
        Block::WoodWheel,
        Block::Cart,
        Block::Boat,
        Block::Chest,
        Block::PigEgg,
        Block::CowEgg,
        Block::BearEgg,
        Block::FishEgg,
        Block::DeerEgg,
        Block::RabbitEgg,
        Block::Motorboat,
        Block::BuildLift,
        Block::Engine,
        Block::DriveWheel,
        Block::Propeller,
        Block::DriverSeat,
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
            || self.crop().is_some()
    }

    /// The crop growing here and how far along it is.
    pub fn crop(self) -> Option<(Crop, u8)> {
        Crop::of(self)
    }

    /// The bed this is: what feeds it and whether it is wet.
    pub fn soil(self) -> Option<(Feed, bool)> {
        match self {
            Block::Farmland => Some((Feed::Nothing, false)),
            Block::FarmWet => Some((Feed::Nothing, true)),
            Block::FarmCompost => Some((Feed::Compost, false)),
            Block::FarmCompostWet => Some((Feed::Compost, true)),
            Block::FarmRich => Some((Feed::Rich, false)),
            Block::FarmRichWet => Some((Feed::Rich, true)),
            _ => None,
        }
    }

    pub fn bed(feed: Feed, wet: bool) -> Block {
        match (feed, wet) {
            (Feed::Nothing, false) => Block::Farmland,
            (Feed::Nothing, true) => Block::FarmWet,
            (Feed::Compost, false) => Block::FarmCompost,
            (Feed::Compost, true) => Block::FarmCompostWet,
            (Feed::Rich, false) => Block::FarmRich,
            (Feed::Rich, true) => Block::FarmRichWet,
        }
    }

    /// The crop that grows from this, if it can be planted.
    pub fn planting(self) -> Option<Crop> {
        Crop::ALL.iter().copied().find(|c| c.produce() == self)
    }

    /// Produce and other soft goods, carried and shown as flat pictures.
    pub fn is_goods(self) -> bool {
        self.planting().is_some()
            || matches!(
                self,
                Block::Coat
                    | Block::BakedPotato
                    | Block::Compost
                    | Block::FishMeal
                    | Block::Rope
                    | Block::Gunpowder
                    | Block::Arrow
                    | Block::Bullet
                    | Block::Hide
                    | Block::FurCoat
                    | Block::WoodWheel
                    | Block::Cart
                    | Block::Boat
                    | Block::Motorboat
            )
            || self.is_egg()
    }

    /// Hatches an animal where it is used.
    pub fn is_egg(self) -> bool {
        matches!(
            self,
            Block::PigEgg | Block::CowEgg | Block::BearEgg | Block::FishEgg | Block::DeerEgg | Block::RabbitEgg
        )
    }

    /// A piece that makes a built vehicle move, or the lift it is built on.
    pub fn is_part(self) -> bool {
        matches!(self, Block::BuildLift | Block::Engine | Block::DriveWheel | Block::Propeller | Block::DriverSeat)
    }

    /// Placed as a model of its own, not as a cube.
    pub fn is_shaped(self) -> bool {
        self == Block::Chest || self.is_part()
    }

    /// A cut of meat or fish.
    pub fn is_meat(self) -> bool {
        matches!(
            self,
            Block::Porkchop
                | Block::Beef
                | Block::BearMeat
                | Block::RawFish
                | Block::SmokedMeat
                | Block::Venison
                | Block::RabbitMeat
        )
    }

    pub fn is_bucket(self) -> bool {
        matches!(self, Block::Bucket | Block::WaterBucket | Block::LavaBucket)
    }

    /// How much hunger eating this fills.
    pub fn food(self) -> Option<f32> {
        match self {
            Block::Porkchop => Some(6.0),
            Block::Beef => Some(8.0),
            Block::BearMeat => Some(7.0),
            Block::RawFish => Some(4.0),
            Block::Venison => Some(8.0),
            Block::RabbitMeat => Some(4.0),
            Block::SmokedMeat => Some(9.0),
            Block::BakedPotato => Some(7.0),
            _ => self.planting().and_then(Crop::food),
        }
    }

    /// Carried and used, but never put into the world.
    pub fn is_item(self) -> bool {
        self.is_bucket() || self.food().is_some() || self.tool().is_some() || self.is_material() || self.is_goods()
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
            Block::Hoe => Some((Tool::Hoe, 2)),
            Block::WateringCan => Some((Tool::Can, 1)),
            Block::Bow => Some((Tool::Bow, 1)),
            Block::Musket => Some((Tool::Gun, 1)),
            _ => None,
        }
    }

    /// The pick it takes to get anything out of this block; 0 for bare hands.
    pub fn required_pick(self) -> u8 {
        match self {
            Block::Stone | Block::Slate | Block::Sandstone | Block::CoalOre | Block::Furnace | Block::Anvil => 1,
            Block::CopperOre => 2,
            Block::IronOre | Block::NiterOre => 3,
            Block::Lumen => 4,
            _ => 0,
        }
    }

    /// How many times faster than a bare hand `held` breaks this block.
    pub fn speed_with(self, held: Option<Block>) -> f32 {
        let wooden =
            matches!(self, Block::Wood | Block::Planks | Block::Workbench | Block::AssemblyBench | Block::Chest);
        match held.and_then(Block::tool) {
            Some((Tool::Pick, tier)) if self.required_pick() > 0 => 1.0 + tier as f32 * 1.2,
            Some((Tool::Axe, tier)) if wooden => 1.0 + tier as f32 * 1.2,
            _ => 1.0,
        }
    }

    pub fn is_station(self) -> bool {
        matches!(self, Block::Workbench | Block::Furnace | Block::Anvil | Block::AssemblyBench)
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
        !matches!(self, Block::Glass | Block::Cactus | Block::Chest)
            && !self.is_part()
            && self.is_solid()
            && !self.is_leaves()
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
            Block::NiterOre => "Saltpetre ore",
            Block::Rope => "Rope",
            Block::AssemblyBench => "Assembly bench",
            Block::WoodWheel => "Wooden wheel",
            Block::Cart => "Cart",
            Block::Boat => "Rowing boat",
            Block::Chest => "Chest",
            Block::PigEgg => "Pig egg",
            Block::CowEgg => "Cow egg",
            Block::BearEgg => "Bear egg",
            Block::FishEgg => "Fish egg",
            Block::DeerEgg => "Deer egg",
            Block::RabbitEgg => "Rabbit egg",
            Block::Motorboat => "Motor boat",
            Block::BuildLift => "Build lift",
            Block::Engine => "Engine",
            Block::DriveWheel => "Drive wheel",
            Block::Propeller => "Propeller",
            Block::DriverSeat => "Driver seat",
            Block::Gunpowder => "Gunpowder",
            Block::Arrow => "Arrow",
            Block::Bullet => "Musket ball",
            Block::Bow => "Bow",
            Block::Musket => "Musket",
            Block::Hide => "Hide",
            Block::FurCoat => "Fur coat",
            Block::Venison => "Venison",
            Block::RabbitMeat => "Rabbit meat",
            Block::Planks => "Planks",
            Block::Workbench => "Workbench",
            Block::Furnace => "Furnace",
            Block::Anvil => "Anvil",
            Block::Glass => "Glass",
            _ if self.planting().is_some() => self.planting().map_or("", Crop::name),
            _ if self.soil().is_some() => "Farmland",
            Block::WateringCan => "Watering can",
            Block::Compost => "Compost",
            Block::FishMeal => "Fish meal",
            Block::Hoe => "Hoe",
            Block::Coat => "Warm coat",
            Block::SmokedMeat => "Smoked meat",
            Block::BakedPotato => "Baked potato",
            _ if self.crop().is_some() => self.crop().map_or("", |(c, _)| c.name()),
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
            _ if self.soil().is_some() => Some(0.6),
            Block::Glass => Some(0.4),
            Block::Wood | Block::Sandstone | Block::Planks | Block::Workbench | Block::AssemblyBench => Some(1.3),
            Block::Chest => Some(1.3),
            _ if self.is_part() => Some(1.0),
            Block::Stone => Some(1.8),
            Block::Slate => Some(2.5),
            _ => Some(2.8),
        }
    }

    /// Color and shader material for one face. `face_y` is the y part of the normal.
    pub fn appearance(self, face_y: i32) -> ([u8; 3], u8) {
        let dirt = [112, 86, 62];
        match self {
            Block::Air => ([0, 0, 0], MAT_PLAIN),
            Block::Bedrock => ([48, 46, 48], MAT_SLATE),
            Block::Slate => ([80, 82, 86], MAT_SLATE),
            Block::Stone => ([124, 118, 108], MAT_STONE),
            Block::Gravel => ([128, 118, 106], MAT_GRAVEL),
            Block::Dirt => (dirt, MAT_DIRT),
            Block::Grass => match face_y {
                1 => (GRASS_TOP, MAT_TURF),
                -1 => (dirt, MAT_DIRT),
                _ => (dirt, MAT_GRASS_SIDE),
            },
            Block::Sand => ([190, 166, 120], MAT_SAND),
            Block::Sandstone => ([166, 130, 90], MAT_SANDSTONE),
            Block::Snow => ([220, 226, 230], MAT_SNOW),
            Block::Wood if face_y == 0 => ([94, 72, 54], MAT_BARK),
            Block::Wood => ([162, 128, 86], MAT_RINGS),
            Block::Leaves => ([72, 104, 56], MAT_LEAVES),
            Block::AmberLeaves => ([170, 112, 46], MAT_LEAVES),
            Block::PineLeaves => ([48, 80, 62], MAT_LEAVES),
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
            Block::Cactus => ([92, 122, 70], MAT_CACTUS),
            Block::CoalOre => ([38, 36, 38], MAT_ORE),
            Block::CopperOre => ([232, 126, 66], MAT_ORE),
            Block::NiterOre => ([232, 230, 206], MAT_ORE),
            Block::Rope => ([180, 160, 104], MAT_PLAIN),
            Block::AssemblyBench => ([128, 100, 82], MAT_BENCH),
            Block::WoodWheel => ([150, 108, 68], MAT_PLAIN),
            Block::Cart => ([156, 112, 70], MAT_PLAIN),
            Block::Boat => ([140, 96, 58], MAT_PLAIN),
            Block::Chest => ([156, 108, 62], MAT_PLANKS),
            Block::PigEgg => ([236, 150, 160], MAT_PLAIN),
            Block::CowEgg => ([150, 98, 62], MAT_PLAIN),
            Block::BearEgg => ([92, 62, 46], MAT_PLAIN),
            Block::FishEgg => ([96, 150, 200], MAT_PLAIN),
            Block::DeerEgg => ([182, 126, 76], MAT_PLAIN),
            Block::RabbitEgg => ([206, 196, 182], MAT_PLAIN),
            Block::Motorboat => ([150, 96, 62], MAT_PLAIN),
            Block::BuildLift => ([214, 168, 52], MAT_PLAIN),
            Block::Engine => ([104, 108, 120], MAT_PLAIN),
            Block::DriveWheel => ([58, 54, 54], MAT_PLAIN),
            Block::Propeller => ([196, 150, 80], MAT_PLAIN),
            Block::DriverSeat => ([160, 62, 54], MAT_PLAIN),
            Block::Gunpowder => ([78, 74, 80], MAT_PLAIN),
            Block::Arrow => ([162, 122, 78], MAT_PLAIN),
            Block::Bullet => ([148, 150, 162], MAT_PLAIN),
            Block::Bow => ([152, 104, 62], MAT_PLAIN),
            Block::Musket => ([120, 124, 138], MAT_PLAIN),
            Block::Hide => ([170, 122, 80], MAT_PLAIN),
            Block::FurCoat => ([112, 78, 54], MAT_PLAIN),
            Block::Venison => ([160, 56, 52], MAT_PLAIN),
            Block::RabbitMeat => ([222, 160, 140], MAT_PLAIN),
            Block::Planks => ([160, 122, 80], MAT_PLANKS),
            Block::Workbench => ([162, 112, 68], MAT_BENCH),
            Block::Furnace => ([112, 108, 108], MAT_FURNACE),
            Block::Anvil => ([66, 68, 80], MAT_PLAIN),
            _ if self.soil().is_some() => match (face_y, self.soil()) {
                (1, Some((feed, wet))) => {
                    let top = match feed {
                        Feed::Nothing => [116, 86, 60],
                        Feed::Compost => [92, 76, 46],
                        Feed::Rich => [96, 66, 62],
                    };
                    (if wet { top.map(|c: u8| (c as u16 * 3 / 5) as u8) } else { top }, MAT_SOIL)
                }
                _ => (dirt, MAT_DIRT),
            },
            Block::WateringCan => ([132, 146, 150], MAT_PLAIN),
            Block::Compost => ([104, 88, 52], MAT_PLAIN),
            Block::FishMeal => ([176, 156, 132], MAT_PLAIN),
            Block::Glass => ([198, 226, 236], MAT_GLASS),
            _ if self.planting().is_some() => (self.planting().map_or([0; 3], Crop::color), MAT_PLAIN),
            Block::Hoe => ([150, 148, 146], MAT_PLAIN),
            Block::Coat => ([150, 92, 70], MAT_PLAIN),
            Block::SmokedMeat => ([128, 76, 48], MAT_PLAIN),
            Block::BakedPotato => ([226, 170, 76], MAT_PLAIN),
            _ if self.crop().is_some() => match self.crop() {
                Some((crop, stage)) if stage + 1 == STAGES => (crop.color(), MAT_PLAIN),
                _ => ([86, 126, 62], MAT_PLAIN),
            },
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
