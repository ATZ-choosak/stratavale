//! Everything that can be grown: its names, looks and worth as food.

use super::block::Block;

/// Growth stages of a crop; the last is ready to harvest.
pub const STAGES: u8 = 3;

/// The form a crop takes, in the bed and in the hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// Many thin stalks with heavy heads.
    Grain,
    /// A tall cane with long leaves and cobs.
    Cane,
    /// A leafy bush hung with fruit.
    Bush,
    /// Fruit that hangs long and thin from poles.
    Pods,
    /// A tight head inside broad leaves.
    Head,
    /// A tuft of leaves over something in the ground.
    Root,
    /// Trailing leaves round one big fruit.
    Gourd,
    /// Low leaves with small fruit among them.
    Ground,
    /// A clump of long blades or shoots.
    Clump,
    /// A small tree.
    Tree,
    Mushroom,
}

macro_rules! crops {
    ($($crop:ident: $name:literal, $food:expr, $shape:ident, $color:expr;)*) => {
        /// What can be grown.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Crop {
            $($crop,)*
        }

        impl Crop {
            pub const ALL: &'static [Crop] = &[$(Crop::$crop,)*];

            /// The name of what is harvested.
            pub fn name(self) -> &'static str {
                match self {
                    $(Crop::$crop => $name,)*
                }
            }

            /// How much hunger the harvest fills, if it can be eaten raw.
            pub fn food(self) -> Option<f32> {
                match self {
                    $(Crop::$crop => $food,)*
                }
            }

            pub fn shape(self) -> Shape {
                match self {
                    $(Crop::$crop => Shape::$shape,)*
                }
            }

            /// The colour of what is harvested.
            pub fn color(self) -> [u8; 3] {
                match self {
                    $(Crop::$crop => $color,)*
                }
            }
        }
    };
}

// The first six are in the order their blocks were added in 1.8, and the rest
// in the order of theirs.
crops! {
    Rice: "Rice", Some(2.0), Grain, [222, 196, 112];
    Potato: "Potato", Some(3.0), Root, [178, 140, 92];
    Corn: "Corn", Some(4.0), Cane, [226, 186, 60];
    Pumpkin: "Pumpkin", Some(5.0), Gourd, [208, 112, 36];
    Cotton: "Cotton", None, Bush, [230, 228, 220];
    Mushroom: "Mushroom", Some(2.0), Mushroom, [168, 98, 72];
    Watermelon: "Watermelon", Some(6.0), Gourd, [62, 112, 58];
    LongBean: "Long bean", Some(3.0), Pods, [118, 148, 62];
    MorningGlory: "Morning glory", Some(2.0), Clump, [88, 138, 66];
    Chili: "Chili", Some(1.0), Bush, [188, 46, 34];
    Eggplant: "Eggplant", Some(3.0), Bush, [100, 62, 124];
    Lemongrass: "Lemongrass", Some(1.0), Clump, [168, 180, 112];
    Cabbage: "Cabbage", Some(4.0), Head, [150, 182, 116];
    Carrot: "Carrot", Some(3.0), Root, [212, 116, 40];
    Tomato: "Tomato", Some(3.0), Bush, [196, 62, 46];
    Strawberry: "Strawberry", Some(3.0), Ground, [192, 40, 58];
    Onion: "Onion", Some(2.0), Root, [186, 140, 106];
    Garlic: "Garlic", Some(1.0), Root, [218, 208, 190];
    Banana: "Banana", Some(5.0), Tree, [218, 186, 66];
    Papaya: "Papaya", Some(5.0), Tree, [220, 132, 48];
}

/// How many of the crops came before the others were added.
const FIRST: usize = 6;

impl Crop {
    /// Where this crop's stages begin among the blocks.
    fn stages_from(self) -> usize {
        let i = self as usize;
        let (base, past) = if i < FIRST { (Block::RiceSprout, i) } else { (Block::WatermelonSprout, i - FIRST) };
        base as usize + past * STAGES as usize
    }

    pub fn block(self, stage: u8) -> Block {
        Block::ALL[self.stages_from() + stage.min(STAGES - 1) as usize]
    }

    /// What a harvest gives, which is also what gets planted.
    pub fn produce(self) -> Block {
        let i = self as usize;
        let (base, past) = if i < FIRST { (Block::Rice, i) } else { (Block::Watermelon, i - FIRST) };
        Block::ALL[base as usize + past]
    }

    /// The crop whose stages include this block, and which stage it is.
    pub fn of(block: Block) -> Option<(Crop, u8)> {
        let n = block as usize;
        let stages = STAGES as usize;
        let (first, past) = if (Block::RiceSprout as usize..Block::Rice as usize).contains(&n) {
            (0, n - Block::RiceSprout as usize)
        } else if (Block::WatermelonSprout as usize..Block::Watermelon as usize).contains(&n) {
            (FIRST, n - Block::WatermelonSprout as usize)
        } else {
            return None;
        };
        Some((Crop::ALL[first + past / stages], (past % stages) as u8))
    }
}
