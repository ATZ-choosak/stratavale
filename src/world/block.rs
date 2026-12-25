//! Block types and their properties.

use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u16)]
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
    // Added in 2.3: where a village posts its work.
    JobBoard,
    // Parts and tools for building machines on a lift.
    PassengerSeat,
    EngineCopper,
    EngineIron,
    Pivot,
    LiftPost,
    Wrench,
    // The same parts turned to face south, west and north.
    ChestS,
    ChestW,
    ChestN,
    DriverSeatS,
    DriverSeatW,
    DriverSeatN,
    DriveWheelS,
    DriveWheelW,
    DriveWheelN,
    EngineS,
    EngineW,
    EngineN,
    PropellerS,
    PropellerW,
    PropellerN,
    PassengerSeatS,
    PassengerSeatW,
    PassengerSeatN,
    EngineCopperS,
    EngineCopperW,
    EngineCopperN,
    EngineIronS,
    EngineIronW,
    EngineIronN,
    // A door: quarter turns, then open, then the upper half.
    Door,
    Door1,
    Door2,
    Door3,
    Door4,
    Door5,
    Door6,
    Door7,
    Door8,
    Door9,
    Door10,
    Door11,
    Door12,
    Door13,
    Door14,
    Door15,
    // A bed: quarter turns, then the half with the pillow.
    Bed,
    Bed1,
    Bed2,
    Bed3,
    Bed4,
    Bed5,
    Bed6,
    Bed7,
    /// A chest with its lid up. The lid is drawn by the game while it moves.
    ChestOpen,
    // Things to build with.
    Brick,
    StoneBrick,
    PolishedSlate,
    ClayTile,
    SlateTile,
    Thatch,
    Plaster,
    TimberFrame,
    Cobble,
    Concrete,
    TinRoof,
    SteelPlate,
    RustPlate,
    Canvas,
    Crate,
    Barrel,
    Lantern,
    Paving,
    SolarPanel,
    Pipes,
    DryGrass,
    RedSand,
    Balloon,
    // Things that grow in the sea, each in a cell full of water.
    Kelp,
    SeaGrass,
    RedCoral,
    PinkCoral,
    GoldCoral,
    BlueCoral,
    GlowPolyp,
    Clam,
    // What the sunken kingdom is built of.
    CoralRock,
    TideBrick,
    TideTile,
    ShellColumn,
    TideLamp,
    Pearl,
    // Worn by whoever carries it.
    DiveMask,
    AirTank,
    Flippers,
    DiveSuit,
    ReefFishEgg,
    TangEgg,
    AngelfishEgg,
    SeahorseEgg,
    TurtleEgg,
    JellyfishEgg,
    RayEgg,
    DolphinEgg,
    SharkEgg,
    WhaleEgg,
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

/// Bits of `Block::traits`.
const SOLID: u8 = 1;
const OPAQUE: u8 = 2;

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
    pub(super) const ALL: [Block; 285] = {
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
            JobBoard,
            PassengerSeat,
            EngineCopper,
            EngineIron,
            Pivot,
            LiftPost,
            Wrench,
            ChestS,
            ChestW,
            ChestN,
            DriverSeatS,
            DriverSeatW,
            DriverSeatN,
            DriveWheelS,
            DriveWheelW,
            DriveWheelN,
            EngineS,
            EngineW,
            EngineN,
            PropellerS,
            PropellerW,
            PropellerN,
            PassengerSeatS,
            PassengerSeatW,
            PassengerSeatN,
            EngineCopperS,
            EngineCopperW,
            EngineCopperN,
            EngineIronS,
            EngineIronW,
            EngineIronN,
            Door,
            Door1,
            Door2,
            Door3,
            Door4,
            Door5,
            Door6,
            Door7,
            Door8,
            Door9,
            Door10,
            Door11,
            Door12,
            Door13,
            Door14,
            Door15,
            Bed,
            Bed1,
            Bed2,
            Bed3,
            Bed4,
            Bed5,
            Bed6,
            Bed7,
            ChestOpen,
            Brick,
            StoneBrick,
            PolishedSlate,
            ClayTile,
            SlateTile,
            Thatch,
            Plaster,
            TimberFrame,
            Cobble,
            Concrete,
            TinRoof,
            SteelPlate,
            RustPlate,
            Canvas,
            Crate,
            Barrel,
            Lantern,
            Paving,
            SolarPanel,
            Pipes,
            DryGrass,
            RedSand,
            Balloon,
            Kelp,
            SeaGrass,
            RedCoral,
            PinkCoral,
            GoldCoral,
            BlueCoral,
            GlowPolyp,
            Clam,
            CoralRock,
            TideBrick,
            TideTile,
            ShellColumn,
            TideLamp,
            Pearl,
            DiveMask,
            AirTank,
            Flippers,
            DiveSuit,
            ReefFishEgg,
            TangEgg,
            AngelfishEgg,
            SeahorseEgg,
            TurtleEgg,
            JellyfishEgg,
            RayEgg,
            DolphinEgg,
            SharkEgg,
            WhaleEgg,
        ]
    };

    /// Every block a player can hold, in the order the inventory shows them.
    pub const ITEMS: [Block; 158] = [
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
        Block::JobBoard,
        Block::PassengerSeat,
        Block::EngineCopper,
        Block::EngineIron,
        Block::Pivot,
        Block::Wrench,
        Block::Door,
        Block::Brick,
        Block::StoneBrick,
        Block::PolishedSlate,
        Block::ClayTile,
        Block::SlateTile,
        Block::Thatch,
        Block::Plaster,
        Block::TimberFrame,
        Block::Cobble,
        Block::Concrete,
        Block::TinRoof,
        Block::SteelPlate,
        Block::RustPlate,
        Block::Canvas,
        Block::Crate,
        Block::Barrel,
        Block::Lantern,
        Block::Paving,
        Block::SolarPanel,
        Block::Pipes,
        Block::DryGrass,
        Block::RedSand,
        Block::Bed,
        Block::Balloon,
        Block::Kelp,
        Block::SeaGrass,
        Block::RedCoral,
        Block::PinkCoral,
        Block::GoldCoral,
        Block::BlueCoral,
        Block::GlowPolyp,
        Block::Clam,
        Block::CoralRock,
        Block::TideBrick,
        Block::TideTile,
        Block::ShellColumn,
        Block::TideLamp,
        Block::Pearl,
        Block::DiveMask,
        Block::AirTank,
        Block::Flippers,
        Block::DiveSuit,
        Block::ReefFishEgg,
        Block::TangEgg,
        Block::AngelfishEgg,
        Block::SeahorseEgg,
        Block::TurtleEgg,
        Block::JellyfishEgg,
        Block::RayEgg,
        Block::DolphinEgg,
        Block::SharkEgg,
        Block::WhaleEgg,
    ];

    /// The parts that face one of four ways, by their first facing.
    const TURNING: [Block; 8] = [
        Block::Chest,
        Block::DriverSeat,
        Block::DriveWheel,
        Block::Engine,
        Block::Propeller,
        Block::PassengerSeat,
        Block::EngineCopper,
        Block::EngineIron,
    ];

    /// The block this is a turned or opened form of; itself for the rest.
    pub fn base(self) -> Block {
        let n = self as usize;
        let turned = Block::ChestS as usize;
        if (turned..turned + Self::TURNING.len() * 3).contains(&n) {
            Self::TURNING[(n - turned) / 3]
        } else if self.door_state().is_some() {
            Block::Door
        } else if self.bed_state().is_some() {
            Block::Bed
        } else if self == Block::ChestOpen {
            Block::Chest
        } else {
            self
        }
    }

    /// Which way the front looks, in quarter turns from +x toward +z.
    pub fn quarter(self) -> u8 {
        let n = self as usize;
        let turned = Block::ChestS as usize;
        if (turned..turned + Self::TURNING.len() * 3).contains(&n) {
            ((n - turned) % 3) as u8 + 1
        } else {
            self.door_state().map(|(q, ..)| q).or(self.bed_state().map(|(q, _)| q)).unwrap_or(0)
        }
    }

    /// Whether it can be set down facing different ways.
    pub fn is_directional(self) -> bool {
        Self::TURNING.contains(&self.base()) || matches!(self.base(), Block::Door | Block::Bed)
    }

    /// This part with its front turned to `quarter`; others are unchanged.
    pub fn turned(self, quarter: u8) -> Block {
        let quarter = quarter % 4;
        if let Some((_, open, top)) = self.door_state() {
            return Block::door(quarter, open, top);
        }
        if let Some((_, head)) = self.bed_state() {
            return Block::bunk(quarter, head);
        }
        let base = self.base();
        match Self::TURNING.iter().position(|&b| b == base) {
            Some(i) if quarter > 0 => Self::ALL[Block::ChestS as usize + i * 3 + quarter as usize - 1],
            _ => base,
        }
    }

    /// The plank of a shut door within its cell, as its low and high corners.
    /// It stands against the side its front looks away from.
    pub fn door_panel(self) -> Option<([f32; 3], [f32; 3])> {
        const THICK: f32 = 0.17;
        let (quarter, open, _) = self.door_state()?;
        if open {
            return None;
        }
        Some(match quarter {
            0 => ([0.0, 0.0, 0.0], [THICK, 1.0, 1.0]),
            1 => ([0.0, 0.0, 0.0], [1.0, 1.0, THICK]),
            2 => ([1.0 - THICK, 0.0, 0.0], [1.0, 1.0, 1.0]),
            _ => ([0.0, 0.0, 1.0 - THICK], [1.0, 1.0, 1.0]),
        })
    }

    /// Facing, and whether it is the half with the pillow, for a bed.
    pub fn bed_state(self) -> Option<(u8, bool)> {
        let n = (self as usize).checked_sub(Block::Bed as usize)?;
        (n < 8).then_some(((n % 4) as u8, n >= 4))
    }

    pub fn bunk(quarter: u8, head: bool) -> Block {
        Self::ALL[Block::Bed as usize + (quarter % 4) as usize + 4 * head as usize]
    }

    /// What is in the way within the cell, as its low and high corners, for a
    /// block that does not fill it: a shut door or a bed.
    pub fn partial_box(self) -> Option<([f32; 3], [f32; 3])> {
        if self.bed_state().is_some() {
            return Some(([0.0; 3], [1.0, 0.5625, 1.0]));
        }
        self.door_panel()
    }

    /// Facing, whether open and whether the upper half, for a door.
    pub fn door_state(self) -> Option<(u8, bool, bool)> {
        let n = (self as usize).checked_sub(Block::Door as usize)?;
        (n < 16).then_some(((n % 4) as u8, n / 4 % 2 == 1, n / 8 == 1))
    }

    pub fn door(quarter: u8, open: bool, top: bool) -> Block {
        Self::ALL[Block::Door as usize + (quarter % 4) as usize + 4 * open as usize + 8 * top as usize]
    }

    /// An engine's strength: 1 as built, more once upgraded.
    pub fn engine_power(self) -> Option<f32> {
        match self.base() {
            Block::Engine => Some(1.0),
            Block::EngineCopper => Some(1.7),
            Block::EngineIron => Some(2.6),
            _ => None,
        }
    }

    pub fn from_id(value: u16) -> Option<Block> {
        Self::ALL.get(value as usize).copied()
    }

    /// The fluid and its level; level 0 is a source.
    pub fn fluid(self) -> Option<(Fluid, u8)> {
        let n = self as u16;
        match self {
            Block::Water => Some((Fluid::Water, 0)),
            Block::Lava => Some((Fluid::Lava, 0)),
            _ if (Block::Water1 as u16..=Block::Water7 as u16).contains(&n) => {
                Some((Fluid::Water, (n - Block::Water1 as u16) as u8 + 1))
            }
            _ if (Block::Lava1 as u16..=Block::Lava3 as u16).contains(&n) => {
                Some((Fluid::Lava, (n - Block::Lava1 as u16) as u8 + 1))
            }
            // The cell round it is full of still water.
            _ if self.is_sea_life() => Some((Fluid::Water, 0)),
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
        if level == 0 { source } else { Self::ALL[first as usize + level as usize - 1] }
    }

    /// Grows under water and keeps the cell it stands in full of it.
    pub fn is_sea_life(self) -> bool {
        (Block::Kelp as u16..=Block::Clam as u16).contains(&(self as u16))
    }

    /// What is left where this was.
    pub fn remains(self) -> Block {
        if self.is_sea_life() { Block::Water } else { Block::Air }
    }

    pub fn is_water(self) -> bool {
        matches!(self.fluid(), Some((Fluid::Water, _)))
    }

    pub fn is_lava(self) -> bool {
        matches!(self.fluid(), Some((Fluid::Lava, _)))
    }

    /// Blocks the player collides with.
    pub fn is_solid(self) -> bool {
        self.traits() & SOLID != 0
    }

    /// The answers asked for millions of times while chunks are lit and
    /// meshed, worked out once for every block.
    fn traits(self) -> u8 {
        static TRAITS: LazyLock<Vec<u8>> = LazyLock::new(|| {
            let flag = |on: bool, bit: u8| if on { bit } else { 0 };
            let of = |b: &Block| flag(b.fills_cell(), SOLID) | flag(b.hides_faces(), OPAQUE);
            Block::ALL.iter().map(of).collect()
        });
        TRAITS[self as usize]
    }

    fn fills_cell(self) -> bool {
        let open_door = self.door_state().is_some_and(|(_, open, _)| open);
        self != Block::Air && self.fluid().is_none() && !self.is_flat() && !open_door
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

    /// Produce, clothes, vehicles and other goods.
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
                    | Block::Wrench
                    | Block::Pearl
                    | Block::DiveMask
                    | Block::AirTank
                    | Block::Flippers
                    | Block::DiveSuit
            )
            || self.is_egg()
            || self.is_vehicle()
    }

    /// A whole vehicle, carried as one thing until it is set down.
    pub fn is_vehicle(self) -> bool {
        matches!(self, Block::Cart | Block::Boat | Block::Motorboat | Block::Balloon)
    }

    /// Hatches an animal where it is used.
    pub fn is_egg(self) -> bool {
        matches!(
            self,
            Block::PigEgg | Block::CowEgg | Block::BearEgg | Block::FishEgg | Block::DeerEgg | Block::RabbitEgg
        ) || self as u16 >= Block::ReefFishEgg as u16
    }

    /// A piece that makes a built vehicle move, or the lift it is built on.
    pub fn is_part(self) -> bool {
        self.engine_power().is_some()
            || matches!(
                self.base(),
                Block::BuildLift
                    | Block::LiftPost
                    | Block::DriveWheel
                    | Block::Propeller
                    | Block::DriverSeat
                    | Block::PassengerSeat
                    | Block::Pivot
            )
    }

    /// Placed as a model of its own, not as a cube.
    pub fn is_shaped(self) -> bool {
        matches!(self.base(), Block::Chest | Block::Door | Block::Bed) || self.is_part() || self.is_sea_life()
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
            Block::Brick | Block::StoneBrick | Block::PolishedSlate | Block::Cobble | Block::Concrete => 1,
            Block::SteelPlate | Block::RustPlate | Block::Paving => 1,
            Block::CoralRock | Block::TideBrick | Block::TideTile | Block::ShellColumn => 1,
            Block::CopperOre => 2,
            Block::IronOre | Block::NiterOre => 3,
            Block::Lumen => 4,
            _ => 0,
        }
    }

    /// How many times faster than a bare hand `held` breaks this block.
    pub fn speed_with(self, held: Option<Block>) -> f32 {
        let wooden = matches!(
            self.base(),
            Block::Wood
                | Block::Planks
                | Block::Workbench
                | Block::AssemblyBench
                | Block::Chest
                | Block::Door
                | Block::Bed
                | Block::Crate
                | Block::Barrel
                | Block::TimberFrame
        );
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
        self.is_plant() || self == Block::Torch || self.is_sea_life()
    }

    pub fn is_leaves(self) -> bool {
        matches!(self, Block::Leaves | Block::AmberLeaves | Block::PineLeaves)
    }

    /// Whether the crosshair can pick this block out.
    pub fn is_targetable(self) -> bool {
        self.is_solid() || self.needs_support() || self.door_state().is_some()
    }

    pub fn supports_plants(self) -> bool {
        matches!(self, Block::Grass | Block::DryGrass | Block::Dirt)
    }

    /// Blocks that fully hide the faces behind them and stop light.
    pub fn is_opaque(self) -> bool {
        self.traits() & OPAQUE != 0
    }

    fn hides_faces(self) -> bool {
        !matches!(self.base(), Block::Glass | Block::Cactus | Block::Chest | Block::Door | Block::Bed)
            && !self.is_part()
            && self.fills_cell()
            && !self.is_leaves()
    }

    pub fn is_liquid(self) -> bool {
        self.fluid().is_some()
    }

    /// Light given off, 0..15.
    pub fn emission(self) -> u8 {
        match self {
            Block::Lumen => 11,
            Block::Lantern | Block::TideLamp => 14,
            Block::GlowPolyp => 10,
            Block::Torch => 14,
            _ if self.is_lava() => 14,
            _ => 0,
        }
    }

    pub fn name(self) -> &'static str {
        match self.base() {
            Block::Kelp => "Kelp",
            Block::SeaGrass => "Sea grass",
            Block::RedCoral => "Red coral",
            Block::PinkCoral => "Pink coral",
            Block::GoldCoral => "Golden coral",
            Block::BlueCoral => "Blue coral",
            Block::GlowPolyp => "Glowing polyp",
            Block::Clam => "Giant clam",
            Block::CoralRock => "Coral rock",
            Block::TideBrick => "Tide brick",
            Block::TideTile => "Tide tile",
            Block::ShellColumn => "Shell column",
            Block::TideLamp => "Tide lamp",
            Block::Pearl => "Pearl",
            Block::DiveMask => "Diving mask",
            Block::AirTank => "Air tank",
            Block::Flippers => "Flippers",
            Block::DiveSuit => "Diving suit",
            Block::ReefFishEgg => "Clownfish egg",
            Block::TangEgg => "Blue tang egg",
            Block::AngelfishEgg => "Angelfish egg",
            Block::SeahorseEgg => "Seahorse egg",
            Block::TurtleEgg => "Turtle egg",
            Block::JellyfishEgg => "Jellyfish egg",
            Block::RayEgg => "Ray egg",
            Block::DolphinEgg => "Dolphin egg",
            Block::SharkEgg => "Shark egg",
            Block::WhaleEgg => "Whale egg",
            Block::PassengerSeat => "Passenger seat",
            Block::EngineCopper => "Copper engine",
            Block::EngineIron => "Iron engine",
            Block::Pivot => "Steering pivot",
            Block::LiftPost => "Lift post",
            Block::Wrench => "Wrench",
            Block::Door => "Door",
            Block::Bed => "Bed",
            Block::Brick => "Brick wall",
            Block::StoneBrick => "Stone brick",
            Block::PolishedSlate => "Polished slate",
            Block::ClayTile => "Clay roof tile",
            Block::SlateTile => "Blue roof tile",
            Block::Thatch => "Thatch",
            Block::Plaster => "White plaster",
            Block::TimberFrame => "Timber frame",
            Block::Cobble => "Cobblestone",
            Block::Concrete => "Concrete",
            Block::TinRoof => "Corrugated tin",
            Block::SteelPlate => "Steel plate",
            Block::RustPlate => "Rusty plate",
            Block::Canvas => "Canvas",
            Block::Crate => "Crate",
            Block::Barrel => "Barrel",
            Block::Lantern => "Lantern",
            Block::Paving => "Paving slab",
            Block::SolarPanel => "Solar panel",
            Block::Pipes => "Pipe block",
            Block::DryGrass => "Dry grass",
            Block::RedSand => "Red sand",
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
            Block::Balloon => "Balloon",
            Block::BuildLift => "Build lift",
            Block::Engine => "Engine",
            Block::DriveWheel => "Drive wheel",
            Block::Propeller => "Propeller",
            Block::DriverSeat => "Driver seat",
            Block::JobBoard => "Job board",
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
        match self.base() {
            _ if self.is_sea_life() => Some(if self == Block::Clam { 1.2 } else { 0.1 }),
            Block::Door | Block::Bed | Block::Crate | Block::Barrel | Block::TimberFrame => Some(1.3),
            Block::Thatch | Block::Canvas | Block::Lantern => Some(0.6),
            Block::Air | Block::Bedrock => None,
            _ if self.is_liquid() => None,
            _ if self.needs_support() => Some(0.05),
            Block::Leaves | Block::AmberLeaves | Block::PineLeaves => Some(0.3),
            Block::Dirt
            | Block::Grass
            | Block::DryGrass
            | Block::Sand
            | Block::RedSand
            | Block::Snow
            | Block::Gravel
            | Block::Cactus => Some(0.6),
            _ if self.soil().is_some() => Some(0.6),
            Block::Glass => Some(0.4),
            Block::JobBoard
            | Block::Wood
            | Block::Sandstone
            | Block::Planks
            | Block::Workbench
            | Block::AssemblyBench => Some(1.3),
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
        match self.base() {
            Block::Kelp => ([74, 118, 52], MAT_PLAIN),
            Block::SeaGrass => ([64, 146, 88], MAT_PLAIN),
            Block::RedCoral => ([222, 66, 62], MAT_PLAIN),
            Block::PinkCoral => ([240, 126, 170], MAT_PLAIN),
            Block::GoldCoral => ([244, 184, 62], MAT_PLAIN),
            Block::BlueCoral => ([86, 122, 226], MAT_PLAIN),
            Block::GlowPolyp => ([110, 240, 214], MAT_PLAIN),
            Block::Clam => ([206, 178, 196], MAT_PLAIN),
            Block::CoralRock => ([206, 150, 140], MAT_PLAIN),
            Block::TideBrick => ([104, 164, 160], MAT_PLAIN),
            Block::TideTile => ([58, 108, 142], MAT_PLAIN),
            Block::ShellColumn => ([232, 214, 200], MAT_PLAIN),
            Block::TideLamp => ([176, 244, 236], MAT_PLAIN),
            Block::Pearl => ([240, 234, 238], MAT_PLAIN),
            Block::DiveMask => ([48, 54, 62], MAT_PLAIN),
            Block::AirTank => ([226, 178, 60], MAT_PLAIN),
            Block::Flippers => ([52, 120, 176], MAT_PLAIN),
            Block::DiveSuit => ([40, 58, 78], MAT_PLAIN),
            Block::ReefFishEgg => ([240, 122, 44], MAT_PLAIN),
            Block::TangEgg => ([44, 92, 214], MAT_PLAIN),
            Block::AngelfishEgg => ([246, 214, 76], MAT_PLAIN),
            Block::SeahorseEgg => ([236, 160, 92], MAT_PLAIN),
            Block::TurtleEgg => ([98, 142, 86], MAT_PLAIN),
            Block::JellyfishEgg => ([226, 164, 226], MAT_PLAIN),
            Block::RayEgg => ([66, 84, 112], MAT_PLAIN),
            Block::DolphinEgg => ([132, 158, 184], MAT_PLAIN),
            Block::SharkEgg => ([112, 122, 134], MAT_PLAIN),
            Block::WhaleEgg => ([62, 86, 120], MAT_PLAIN),
            Block::PassengerSeat => ([62, 108, 140], MAT_PLAIN),
            Block::EngineCopper => ([196, 122, 82], MAT_PLAIN),
            Block::EngineIron => ([188, 196, 210], MAT_PLAIN),
            Block::Pivot => ([92, 140, 108], MAT_PLAIN),
            Block::LiftPost => ([214, 168, 52], MAT_PLAIN),
            Block::Wrench => ([170, 178, 192], MAT_PLAIN),
            Block::Door => ([150, 106, 66], MAT_PLANKS),
            Block::Bed => ([170, 62, 54], MAT_PLANKS),
            Block::Brick => ([164, 86, 70], MAT_PLAIN),
            Block::StoneBrick => ([136, 132, 126], MAT_PLAIN),
            Block::PolishedSlate => ([96, 100, 112], MAT_PLAIN),
            Block::ClayTile => ([186, 96, 62], MAT_PLAIN),
            Block::SlateTile => ([82, 104, 134], MAT_PLAIN),
            Block::Thatch => ([190, 160, 88], MAT_PLAIN),
            Block::Plaster => ([220, 214, 198], MAT_PLAIN),
            Block::TimberFrame => ([206, 196, 172], MAT_PLAIN),
            Block::Cobble => ([122, 118, 112], MAT_PLAIN),
            Block::Concrete => ([158, 158, 154], MAT_PLAIN),
            Block::TinRoof => ([140, 152, 162], MAT_PLAIN),
            Block::SteelPlate => ([112, 122, 134], MAT_PLAIN),
            Block::RustPlate => ([150, 92, 62], MAT_PLAIN),
            Block::Canvas => ([208, 190, 150], MAT_PLAIN),
            Block::Crate => ([176, 134, 82], MAT_PLAIN),
            Block::Barrel => ([134, 92, 58], MAT_PLAIN),
            Block::Lantern => ([252, 206, 112], MAT_PLAIN),
            Block::Paving => ([170, 160, 144], MAT_PLAIN),
            Block::SolarPanel => ([46, 66, 118], MAT_PLAIN),
            Block::Pipes => ([176, 118, 78], MAT_PLAIN),
            Block::DryGrass if face_y == 1 => ([172, 150, 84], MAT_TURF),
            Block::DryGrass => (dirt, MAT_DIRT),
            Block::RedSand => ([190, 108, 66], MAT_SAND),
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
            Block::Sand => ([216, 196, 146], MAT_SAND),
            Block::Sandstone => ([166, 130, 90], MAT_SANDSTONE),
            Block::Snow => ([220, 226, 230], MAT_SNOW),
            Block::Wood if face_y == 0 => ([96, 72, 52], MAT_BARK),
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
            Block::Balloon => ([190, 70, 56], MAT_PLAIN),
            Block::BuildLift => ([214, 168, 52], MAT_PLAIN),
            Block::Engine => ([104, 108, 120], MAT_PLAIN),
            Block::DriveWheel => ([58, 54, 54], MAT_PLAIN),
            Block::Propeller => ([196, 150, 80], MAT_PLAIN),
            Block::DriverSeat => ([160, 62, 54], MAT_PLAIN),
            Block::JobBoard => ([140, 100, 62], MAT_PLANKS),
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
            assert_eq!(Block::from_id(i as u16), Some(block));
            if let Some((fluid, level)) = block.fluid().filter(|_| !block.is_sea_life()) {
                assert_eq!(Block::of_fluid(fluid, level), block);
            }
        }
        assert_eq!(Block::from_id(256), Some(Block::Balloon));
        // Numbers past 255 are not taken for the fluids 256 below them.
        let wet = Block::ALL.iter().skip(256).filter(|b| b.fluid().is_some());
        assert!(wet.clone().count() == 8 && wet.copied().all(Block::is_sea_life));
        let mut items = Block::ITEMS.to_vec();
        items.sort_by_key(|&b| b as u16);
        items.dedup();
        assert_eq!(items.len(), Block::ITEMS.len(), "listed twice");
        for &block in &Block::ALL {
            assert_eq!(block.base().turned(block.quarter()).base(), block.base(), "{block:?}");
        }
        assert_eq!(Block::EngineIron.turned(3).base(), Block::EngineIron);
        assert_eq!(Block::EngineIron.turned(3).quarter(), 3);
        assert_eq!(Block::door(2, true, true).door_state(), Some((2, true, true)));
    }
}
