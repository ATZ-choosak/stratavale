//! Villages: where they stand and what they are built of. Like the rest of the
//! terrain they follow from the seed, so every chunk agrees about them.

use glam::IVec3;

use crate::noise::hash;
use crate::world::block::{Block, STAGES};
use crate::world::chunk::{HEIGHT, SEA_LEVEL};
use crate::world::crops::Crop;
use crate::world::worldgen::{Biome, WorldGen};

/// How far the buildings reach from the middle.
pub const RADIUS: i32 = 23;
/// There is at most one village in each square of this many blocks.
pub const CELL: i32 = 192;
/// How far the ground may rise and fall on a site.
const ROUGHNESS: i32 = 9;
/// Hill colonies are cut into rougher ground.
const HILL_ROUGHNESS: i32 = 18;
/// Ground at least this far above the sea is hill country.
const HILLS: i32 = 20;

/// What a village lives by. It sells its own cheaply and pays well for the rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Speciality {
    Farming,
    Fishing,
    Mining,
}

impl Speciality {
    pub fn name(self) -> &'static str {
        match self {
            Speciality::Farming => "farming",
            Speciality::Fishing => "fishing",
            Speciality::Mining => "mining",
        }
    }
}

/// The country a colony is built in, which decides what it is built of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    Open,
    Highland,
    Desert,
    Woodland,
}

impl Setting {
    pub fn word(self) -> &'static str {
        match self {
            Setting::Open => "",
            Setting::Highland => "hill ",
            Setting::Desert => "desert ",
            Setting::Woodland => "woodland ",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Village {
    pub setting: Setting,
    pub cell: (i32, i32),
    /// The ground block in the middle.
    pub centre: IVec3,
    pub speciality: Speciality,
}

impl Village {
    pub fn name(&self) -> String {
        const FIRST: [&str; 12] =
            ["Alder", "Bram", "Cinder", "Dun", "Elm", "Fen", "Gorse", "Hollow", "Larch", "Marl", "Reed", "Wren"];
        const LAST: [&str; 8] = ["stead", "ford", "wick", "field", "rest", "brook", "gate", "moor"];
        let r = hash(0x7A3E, self.cell.0, 0, self.cell.1);
        format!("{}{}", FIRST[r as usize % FIRST.len()], LAST[(r >> 8) as usize % LAST.len()])
    }

    /// Whether a column is within `margin` of the buildings.
    pub fn covers(&self, x: i32, z: i32, margin: i32) -> bool {
        let (dx, dz) = (x - self.centre.x, z - self.centre.z);
        let reach = RADIUS + margin;
        dx * dx + dz * dz <= reach * reach
    }
}

/// A shop: the middle of its counter, as (x, z) from the centre, and the way
/// its customers come from. The keeper stands one step behind the counter.
pub struct Stall {
    pub at: (i32, i32),
    pub front: (i32, i32),
}

/// The seed store, greengrocer, armoury, outfitter, engineer, builder's yard
/// and broker's depot, round the square.
pub const STALLS: [Stall; 7] = [
    Stall { at: (-11, -5), front: (1, 0) },
    Stall { at: (-11, 5), front: (1, 0) },
    Stall { at: (11, -5), front: (-1, 0) },
    Stall { at: (11, 5), front: (-1, 0) },
    Stall { at: (5, -11), front: (0, 1) },
    Stall { at: (-5, -11), front: (0, 1) },
    Stall { at: (0, 11), front: (0, -1) },
];
/// Where the job board stands.
pub const BOARD: (i32, i32) = (4, -3);
/// A column of a building, as (x, z).
type Spot = (i32, i32);

/// The beds in a house, three to each: where the foot lies across the house,
/// which way the pillow is, and the floor beside it. Depth is counted toward
/// the back wall, away from the door.
pub const BEDS: [(Spot, Spot, Spot); 3] =
    [((-2, 0), (0, 1), (-1, 0)), ((2, 0), (0, 1), (1, 0)), ((0, 1), (1, 0), (0, 0))];

/// A bed of the house at `(x, z)`: its foot, the way to its pillow and the
/// floor beside it, all from the colony's centre.
pub fn bed((x, z): (i32, i32), slot: usize) -> (IVec3, IVec3, IVec3) {
    let back = z.signum();
    let ((fx, fz), (dx, dz), (bx, bz)) = BEDS[slot % BEDS.len()];
    (IVec3::new(x + fx, 1, z + fz * back), IVec3::new(dx, 0, dz * back), IVec3::new(x + bx, 1, z + bz * back))
}

/// The middles of the four living quarters.
pub const HOUSES: [(i32, i32); 4] = [(-13, -13), (13, -13), (-13, 13), (13, 13)];

/// What a colony is built of, so that each kind is known from far off.
struct Style {
    /// The square and the streets.
    square: Block,
    street: Block,
    /// The ring wall, its posts, and whether a post stands on every other block.
    wall: Block,
    post: Block,
    /// Wall, corner and roof of the two kinds of living quarters.
    quarters: [[Block; 3]; 2],
    /// Roof over every shop.
    awning: Block,
}

impl Village {
    fn style(&self) -> Style {
        use Block::*;
        match self.setting {
            Setting::Open => self.speciality.style(),
            // Cut stone and slate roofs, walled against the wind.
            Setting::Highland => Style {
                square: PolishedSlate,
                street: Cobble,
                wall: Cobble,
                post: StoneBrick,
                quarters: [[StoneBrick, Slate, SlateTile], [Cobble, Wood, SlateTile]],
                awning: SlateTile,
            },
            // Flat pale houses under canvas.
            Setting::Desert => Style {
                square: Sandstone,
                street: Sandstone,
                wall: Sandstone,
                post: Sandstone,
                quarters: [[Sandstone, Plaster, Plaster], [Plaster, Sandstone, ClayTile]],
                awning: Canvas,
            },
            // Log houses behind a palisade, thatched with boughs.
            Setting::Woodland => Style {
                square: Planks,
                street: Gravel,
                wall: Wood,
                post: Wood,
                quarters: [[Wood, Planks, Leaves], [Planks, Wood, Thatch]],
                awning: PineLeaves,
            },
        }
    }
}

impl Speciality {
    fn style(self) -> Style {
        use Block::*;
        match self {
            // Timber and thatch behind a rail fence.
            Speciality::Farming => Style {
                square: Gravel,
                street: Gravel,
                wall: Air,
                post: Wood,
                quarters: [[Plaster, TimberFrame, Thatch], [Planks, Wood, Thatch]],
                awning: Thatch,
            },
            // Boards, canvas and blue tile round a boardwalk.
            Speciality::Fishing => Style {
                square: Planks,
                street: Planks,
                wall: Planks,
                post: Wood,
                quarters: [[Planks, Wood, SlateTile], [Plaster, TimberFrame, SlateTile]],
                awning: Canvas,
            },
            // Stone and iron behind a high wall.
            Speciality::Mining => Style {
                square: Paving,
                street: Cobble,
                wall: StoneBrick,
                post: StoneBrick,
                quarters: [[Brick, StoneBrick, TinRoof], [Concrete, SteelPlate, RustPlate]],
                awning: RustPlate,
            },
        }
    }
}

/// The site of the village in `cell`, if there is level dry ground for one.
pub(super) fn find(world: &WorldGen, seed: u64, cell: (i32, i32)) -> Option<Village> {
    let margin = RADIUS + 4;
    let span = (CELL - 2 * margin) as u64;
    (0..24).find_map(|attempt| {
        let r = hash(seed ^ 0x0071_11A6, cell.0, attempt, cell.1);
        let x = cell.0 * CELL + margin + (r % span) as i32;
        let z = cell.1 * CELL + margin + ((r >> 20) % span) as i32;
        let mut heights = Vec::new();
        for dz in (-RADIUS..=RADIUS).step_by(5) {
            for dx in (-RADIUS..=RADIUS).step_by(5) {
                let col = world.column(x + dx, z + dz);
                // Worlds from before terrain 4 keep their villages where they were.
                let fits = if world.version() >= 4 {
                    !matches!(col.biome, Biome::Ocean | Biome::Beach | Biome::Swamp)
                } else {
                    matches!(col.biome, Biome::Plains | Biome::Forest | Biome::Desert | Biome::Snowfield)
                };
                if !fits || col.height <= SEA_LEVEL + 1 {
                    return None;
                }
                heights.push(col.height);
            }
        }
        heights.sort_unstable();
        let middle = heights[heights.len() / 2];
        let hilly = world.version() >= 4 && middle >= SEA_LEVEL + HILLS;
        if heights[heights.len() - 1] - heights[0] > if hilly { HILL_ROUGHNESS } else { ROUGHNESS } {
            return None;
        }
        let setting = match world.column(x, z).biome {
            _ if world.version() < 4 => Setting::Open,
            _ if hilly => Setting::Highland,
            Biome::Desert | Biome::Badlands => Setting::Desert,
            Biome::Forest | Biome::Jungle | Biome::Taiga | Biome::AutumnWood => Setting::Woodland,
            _ => Setting::Open,
        };
        let speciality = match (r >> 40) % 3 {
            0 => Speciality::Farming,
            1 => Speciality::Fishing,
            _ => Speciality::Mining,
        };
        Some(Village { cell, centre: IVec3::new(x, middle, z), speciality, setting })
    })
}

/// Every block the colony changes, in the order to lay them.
pub(super) fn blueprint(world: &WorldGen, village: &Village, put: &mut impl FnMut(IVec3, Block)) {
    let c = village.centre;
    let middle = world.column(c.x, c.z);
    let ground = match middle.biome {
        Biome::Desert => Block::Sand,
        Biome::Badlands => Block::RedSand,
        Biome::Savanna => Block::DryGrass,
        Biome::Snowfield => Block::Snow,
        _ if village.setting == Setting::Highland && middle.height >= middle.snow_line => Block::Snow,
        _ => Block::Grass,
    };
    let under = match ground {
        Block::Sand | Block::RedSand => ground,
        _ if village.setting == Setting::Highland => Block::Stone,
        _ => Block::Dirt,
    };
    let style = village.style();
    // Level the site: cut what stands above and fill what lies below.
    for dz in -RADIUS..=RADIUS {
        for dx in -RADIUS..=RADIUS {
            let (x, z) = (c.x + dx, c.z + dz);
            if !village.covers(x, z, 0) {
                continue;
            }
            let height = world.column(x, z).height;
            for y in c.y + 1..(height.max(c.y) + 14).min(HEIGHT) {
                put(IVec3::new(x, y, z), Block::Air);
            }
            for y in height.min(c.y - 3)..c.y {
                put(IVec3::new(x, y, z), under);
            }
            // A paved square and four streets.
            let floor = if dx * dx + dz * dz <= 49 {
                style.square
            } else if dx.abs() <= 1 || dz.abs() <= 1 {
                style.street
            } else {
                ground
            };
            put(IVec3::new(x, c.y, z), floor);
        }
    }
    let mut set = |dx: i32, dy: i32, dz: i32, block: Block| put(c + IVec3::new(dx, dy, dz), block);

    ring(&mut set, &style);
    match village.speciality {
        Speciality::Farming => windmill(&mut set),
        Speciality::Fishing => lighthouse(&mut set),
        Speciality::Mining => chimney(&mut set),
    }
    for (i, stall) in STALLS.iter().enumerate() {
        shop(&mut set, i, stall, style.awning);
    }
    for (i, &(x, z)) in HOUSES.iter().enumerate() {
        quarters(&mut set, style.quarters[i % 2], x, z);
    }
    set(BOARD.0, 1, BOARD.1, Block::JobBoard);

    // A water point on the square.
    for dz in -1..=1 {
        for dx in -1..=1 {
            set(-4 + dx, 1, 3 + dz, if dx == 0 && dz == 0 { Block::Water } else { Block::StoneBrick });
        }
    }
    for (dx, dz) in [(-6, -6), (6, 6), (6, -6), (-6, 6)] {
        set(dx, 1, dz, Block::Wood);
        set(dx, 2, dz, Block::Wood);
        set(dx, 3, dz, Block::Lantern);
    }
    works(&mut set, village.speciality);
}

/// The wall all round, open where the streets leave.
fn ring(set: &mut impl FnMut(i32, i32, i32, Block), style: &Style) {
    let edge = RADIUS - 1;
    // A mining town's wall stands a course higher.
    let high = if matches!(style.wall, Block::StoneBrick | Block::Wood) { 2 } else { 1 };
    for dz in -edge..=edge {
        for dx in -edge..=edge {
            let far = dx * dx + dz * dz;
            if far > edge * edge || far <= (edge - 1) * (edge - 1) {
                continue;
            }
            let street = dx.abs().min(dz.abs());
            if street <= 2 {
                if street == 2 {
                    for dy in 1..=3 {
                        set(dx, dy, dz, style.post);
                    }
                    set(dx, 4, dz, Block::Lantern);
                }
                continue;
            }
            for dy in 1..=high {
                set(dx, dy, dz, style.wall);
            }
            if (dx + dz).rem_euclid(3) == 0 {
                set(dx, 1, dz, style.post);
                set(dx, high + 1, dz, style.post);
            }
        }
    }
}

/// The farmers' landmark: a mill with four canvas sails.
fn windmill(set: &mut impl FnMut(i32, i32, i32, Block)) {
    for dy in 1..=8 {
        let reach = i32::from(dy <= 3);
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                set(dx, dy, dz, if dy <= 3 { Block::Plaster } else { Block::TimberFrame });
            }
        }
    }
    set(0, 9, 0, Block::Thatch);
    // The sails face south, one cell out from the tower.
    set(0, 7, 1, Block::Wood);
    for out in 1..=4 {
        for (dx, dy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
            set(dx * out, 7 + dy * out, 2, Block::Wood);
            if out > 1 {
                set(dx * out, 7 + dy * (out - 1), 2, Block::Canvas);
            }
        }
    }
    set(0, 7, 2, Block::Wood);
}

/// The fishers' landmark: a white tower with a lamp room.
fn lighthouse(set: &mut impl FnMut(i32, i32, i32, Block)) {
    for dz in -1..=1_i32 {
        for dx in -1..=1_i32 {
            let corner = dx != 0 && dz != 0;
            for dy in 1..=10 {
                if !corner || dy <= 2 {
                    set(dx, dy, dz, if (dy - 1) / 2 % 2 == 0 { Block::Plaster } else { Block::Brick });
                }
            }
            set(dx, 11, dz, Block::Planks);
            set(dx, 12, dz, if corner { Block::Glass } else { Block::Lantern });
            set(dx, 13, dz, Block::SlateTile);
        }
    }
    set(0, 14, 0, Block::SlateTile);
}

/// The miners' landmark: the smokestack of the smelting works.
fn chimney(set: &mut impl FnMut(i32, i32, i32, Block)) {
    for dz in -1..=1 {
        for dx in -1..=1 {
            for dy in 1..=3 {
                let door = dz == 1 && dx == 0 && dy == 1;
                set(dx, dy, dz, if door { Block::Furnace } else { Block::Brick });
            }
            set(dx, 4, dz, Block::SteelPlate);
        }
    }
    for dy in 5..=12 {
        set(0, dy, 0, if dy % 4 == 0 { Block::SteelPlate } else { Block::Brick });
    }
    set(0, 13, 0, Block::RustPlate);
    for dy in 1..=6 {
        set(2, dy, 0, Block::Pipes);
    }
    set(1, 6, 0, Block::Pipes);
}

/// One shop: a counter under a roof, with its trade piled up behind.
fn shop(set: &mut impl FnMut(i32, i32, i32, Block), which: usize, stall: &Stall, awning: Block) {
    use Block::*;
    // Back wall, counter and two things for the shelves, which say what the
    // shop sells; the roof says what kind of colony it stands in.
    const DRESS: [[Block; 4]; 7] = [
        [TimberFrame, Crate, Barrel, Thatch],
        [Planks, Crate, Barrel, Pumpkin],
        [StoneBrick, SteelPlate, Crate, Anvil],
        [TimberFrame, Planks, Crate, Barrel],
        [SteelPlate, SteelPlate, Pipes, Engine],
        [Brick, StoneBrick, PolishedSlate, Plaster],
        [Planks, Crate, Crate, Barrel],
    ];
    let [wall, counter, first, second] = DRESS[which % DRESS.len()];
    let roof = awning;
    let (fx, fz) = stall.front;
    // Across the counter, and back from it.
    let mut put = |across: i32, back: i32, up: i32, block: Block| {
        let x = stall.at.0 - fx * back + fz.abs() * across;
        let z = stall.at.1 - fz * back + fx.abs() * across;
        set(x, up, z, block);
    };
    for across in -2..=2 {
        for back in -1..=3 {
            put(across, back, 0, Paving);
            put(across, back, 4, roof);
        }
        for up in 1..=3 {
            put(across, 3, up, wall);
        }
    }
    for across in -1..=1 {
        put(across, 0, 1, counter);
    }
    for across in [-2, 2] {
        for up in 1..=3 {
            put(across, 0, up, Wood);
        }
        put(across, -1, 3, Lantern);
    }
    put(-2, 2, 1, first);
    put(-2, 2, 2, second);
    put(2, 2, 1, second);
    put(1, 2, 1, first);
}

/// Living quarters: seven by five, with a door on the side toward the middle.
fn quarters(set: &mut impl FnMut(i32, i32, i32, Block), [wall, corner, roof]: [Block; 3], x: i32, z: i32) {
    use Block::*;
    let front = -z.signum() * 2;
    // Door panels hang on the outer face.
    let inward = if front > 0 { 3 } else { 1 };
    for dz in -2..=2_i32 {
        for dx in -3..=3_i32 {
            let (edge_x, edge_z) = (dx.abs() == 3, dz.abs() == 2);
            set(x + dx, 0, z + dz, Planks);
            for up in 1..=3 {
                let block = if edge_x && edge_z {
                    corner
                } else if dx == 0 && dz == front && up < 3 {
                    Block::door(inward, false, up == 2)
                } else if up == 2 && (edge_z && dx.abs() == 2 || edge_x && dz == 0) {
                    Glass
                } else if edge_x || edge_z {
                    wall
                } else {
                    Air
                };
                set(x + dx, up, z + dz, block);
            }
            set(x + dx, 4, z + dz, roof);
            if dx.abs() < 3 && dz.abs() < 2 {
                set(x + dx, 5, z + dz, roof);
            }
        }
    }
    set(x - 2, 1, z + front / 2, Crate);
    set(x + 2, 1, z + front / 2, Barrel);
    set(x - 2, 2, z + front / 2, Lantern);
    for slot in 0..BEDS.len() {
        let (foot, ahead, _) = bed((x, z), slot);
        let quarter = match (ahead.x, ahead.z) {
            (1, _) => 0,
            (_, 1) => 1,
            (-1, _) => 2,
            _ => 3,
        };
        let head = foot + ahead;
        set(foot.x, foot.y, foot.z, Block::bunk(quarter, false));
        set(head.x, head.y, head.z, Block::bunk(quarter, true));
    }
}

/// What the place lives by, at the far ends of the north and south sides.
fn works(set: &mut impl FnMut(i32, i32, i32, Block), speciality: Speciality) {
    match speciality {
        // Two glass houses of ripe crops.
        Speciality::Farming => {
            let crops = [Crop::Corn, Crop::Cabbage, Crop::Tomato, Crop::Carrot];
            for (i, side) in [1, -1].into_iter().enumerate() {
                for dz in 14..=19 {
                    for dx in 3..=7 {
                        let (x, z) = (dx * side, dz * side);
                        let edge = dx == 3 || dx == 7 || dz == 14 || dz == 19;
                        if edge {
                            let door = dx == 5 && dz == 14;
                            set(x, 1, z, if door { Block::Air } else { Block::TimberFrame });
                            set(x, 2, z, if door { Block::Air } else { Block::Glass });
                        } else if dx == 5 {
                            set(x, 0, z, Block::Water);
                        } else {
                            set(x, 0, z, Block::FarmWet);
                            let crop = crops[(i * 2 + (dx > 5) as usize) % crops.len()];
                            set(x, 1, z, crop.block(STAGES - 1));
                        }
                        set(x, 3, z, Block::Glass);
                    }
                }
            }
        }
        // A pond with a pier, and drying racks.
        Speciality::Fishing => {
            for dz in 14..=19 {
                for dx in 3..=8 {
                    set(dx, -1, dz, Block::Water);
                    set(dx, 0, dz, Block::Water);
                }
            }
            for dz in 14..=17 {
                set(5, 0, dz, Block::Planks);
            }
            for dx in [-7, -3] {
                for up in 1..=3 {
                    set(dx, up, -17, Block::Wood);
                }
            }
            for dx in -6..=-4 {
                set(dx, 3, -17, Block::Canvas);
            }
        }
        // A pit head with its winding tower, furnaces and spoil.
        Speciality::Mining => {
            for (dx, dz) in [(3, 15), (7, 15), (3, 19), (7, 19)] {
                for up in 1..=5 {
                    set(dx, up, dz, Block::Wood);
                }
            }
            for dz in 15..=19 {
                for dx in 3..=7 {
                    if dx == 3 || dx == 7 || dz == 15 || dz == 19 {
                        set(dx, 5, dz, Block::RustPlate);
                    }
                }
            }
            for up in 1..=5 {
                set(5, up, 17, Block::Pipes);
            }
            set(-4, 1, -16, Block::Furnace);
            set(-6, 1, -16, Block::Anvil);
            for (dx, dz, tall) in [(-4, -19, 2), (-5, -19, 3), (-6, -19, 1), (-3, -18, 1)] {
                for up in 1..=tall {
                    set(dx, up, dz, if up == tall { Block::Gravel } else { Block::Stone });
                }
            }
        }
    }
}
