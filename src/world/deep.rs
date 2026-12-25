//! The sunken kingdom: old holds of the sea people on the ocean floor. Like
//! villages they follow from the seed.

use glam::IVec3;

use crate::noise::hash;
use crate::world::block::Block;
use crate::world::chunk::SEA_LEVEL;
use crate::world::village::CELL;
use crate::world::worldgen::WorldGen;

/// How far a hold reaches from its palace.
pub const RADIUS: i32 = 27;
/// The floor of a hold lies at least this far down, to hold its dome.
const DEPTH: i32 = 15;
/// Height of the palace floor above the plaza, and the radius of its dome.
const FLOOR: i32 = 4;
const DOME: i32 = 8;
/// The treasure chest, from the centre.
const LOOT: IVec3 = IVec3::new(-5, FLOOR + 1, 0);

/// One town of the sunken kingdom.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hold {
    pub cell: (i32, i32),
    /// The middle of the plaza, a block of its pavement.
    pub centre: IVec3,
}

impl Hold {
    pub fn loot(&self) -> IVec3 {
        self.centre + LOOT
    }

    /// Whether a column is within `margin` of the town.
    pub fn covers(&self, x: i32, z: i32, margin: i32) -> bool {
        let (dx, dz) = (x - self.centre.x, z - self.centre.z);
        let reach = RADIUS + margin;
        dx * dx + dz * dz <= reach * reach
    }
}

/// The site of the hold in `cell`, if the sea is deep enough there.
pub(super) fn find(world: &WorldGen, seed: u64, cell: (i32, i32)) -> Option<Hold> {
    let margin = RADIUS + 3;
    let span = (CELL - 2 * margin) as u64;
    (0..10).find_map(|attempt| {
        let r = hash(seed ^ 0x5EA_DEE9, cell.0, attempt, cell.1);
        let x = cell.0 * CELL + margin + (r % span) as i32;
        let z = cell.1 * CELL + margin + ((r >> 20) % span) as i32;
        let mut heights = Vec::new();
        for dz in (-RADIUS..=RADIUS).step_by(9) {
            for dx in (-RADIUS..=RADIUS).step_by(9) {
                let height = world.column(x + dx, z + dz).height;
                if height > SEA_LEVEL - DEPTH + 3 {
                    return None;
                }
                heights.push(height);
            }
        }
        heights.sort_unstable();
        let y = heights[heights.len() / 2].min(SEA_LEVEL - DEPTH);
        Some(Hold { cell, centre: IVec3::new(x, y, z) })
    })
}

fn far(dx: i32, dz: i32) -> f32 {
    (dx as f32).hypot(dz as f32)
}

/// Every block the hold changes, in the order to lay them.
pub(super) fn blueprint(world: &WorldGen, hold: &Hold, put: &mut impl FnMut(IVec3, Block)) {
    let c = hold.centre;
    let roll = |dx: i32, n: i32, dz: i32| hash(0x71DE, c.x + dx, n, c.z + dz) % 100;
    // Level ground, paved round the palace and along four roads.
    for dz in -RADIUS..=RADIUS {
        for dx in -RADIUS..=RADIUS {
            let away = far(dx, dz);
            if away > RADIUS as f32 {
                continue;
            }
            let (x, z) = (c.x + dx, c.z + dz);
            let height = world.column(x, z).height;
            for y in c.y + 1..=height.max(c.y + 1) {
                put(IVec3::new(x, y, z), Block::Water);
            }
            for y in height.min(c.y - 3)..c.y {
                put(IVec3::new(x, y, z), Block::Gravel);
            }
            let road = dx.abs().min(dz.abs()) <= 1;
            let worn = roll(dx, 0, dz);
            let ground = if away < 11.5 && (away as i32) % 4 == 3 {
                Block::ShellColumn
            } else if away < 11.5 || road {
                if worn < 14 { Block::TideBrick } else { Block::TideTile }
            } else {
                Block::Sand
            };
            put(IVec3::new(x, c.y, z), ground);
            // Gardens between the houses.
            if away > 12.0 && !road {
                let bed = hash(0x6A2D, x.div_euclid(5), 0, z.div_euclid(5)) % 6;
                let plant = match (worn, bed) {
                    (0..34, 0) => Block::PinkCoral,
                    (0..34, 1) => Block::GoldCoral,
                    (0..34, 2) => Block::BlueCoral,
                    (0..34, 3) => Block::RedCoral,
                    (34..42, _) => Block::GlowPolyp,
                    (42..44, _) => Block::Clam,
                    (44..62, _) => Block::SeaGrass,
                    _ => continue,
                };
                put(IVec3::new(x, c.y + 1, z), plant);
            }
        }
    }
    let mut set = |dx: i32, dy: i32, dz: i32, block: Block| put(c + IVec3::new(dx, dy, dz), block);

    // The palace: a glass dome full of air on a ring of columns. The way in is
    // up through the pool in the middle of its floor.
    for dz in -DOME..=DOME {
        for dx in -DOME..=DOME {
            let away = far(dx, dz);
            if away > DOME as f32 + 0.3 {
                continue;
            }
            let pool = dx.abs() <= 1 && dz.abs() <= 1;
            let floor = if pool {
                Block::Water
            } else if dx.abs() <= 2 && dz.abs() <= 2 {
                Block::ShellColumn
            } else if (dx + dz).rem_euclid(2) == 0 {
                Block::TideTile
            } else {
                Block::TideBrick
            };
            set(dx, FLOOR, dz, floor);
            for dy in 1..=DOME {
                let out = away.hypot(dy as f32);
                let rib = dx == 0 || dz == 0 || dx.abs() == dz.abs() || dy == 1;
                if out < DOME as f32 - 0.7 {
                    set(dx, FLOOR + dy, dz, Block::Air);
                } else if out < DOME as f32 + 0.6 {
                    set(dx, FLOOR + dy, dz, if rib { Block::TideBrick } else { Block::Glass });
                }
            }
        }
    }
    set(0, FLOOR + DOME, 0, Block::TideLamp);
    set(0, FLOOR + DOME + 1, 0, Block::ShellColumn);
    for (dx, dz) in [(7, 0), (-7, 0), (0, 7), (0, -7), (5, 5), (5, -5), (-5, 5), (-5, -5)] {
        for dy in 1..FLOOR {
            set(dx, dy, dz, Block::ShellColumn);
        }
    }
    // Light under the floor shows the way up from outside.
    for (dx, dz) in [(3, 3), (3, -3), (-3, 3), (-3, -3)] {
        set(dx, FLOOR, dz, Block::TideLamp);
    }
    // A throne at one end and the treasure at the other.
    for dz in -1..=1 {
        set(5, FLOOR + 1, dz, Block::TideTile);
        set(6, FLOOR + 1, dz, Block::TideTile);
        set(6, FLOOR + 2, dz, if dz == 0 { Block::CoralRock } else { Block::ShellColumn });
    }
    set(6, FLOOR + 3, 0, Block::ShellColumn);
    set(6, FLOOR + 3, 1, Block::TideLamp);
    set(6, FLOOR + 3, -1, Block::TideLamp);
    set(LOOT.x, LOOT.y, LOOT.z, Block::Chest);
    for dz in [-2, 2] {
        set(LOOT.x, LOOT.y, dz, Block::ShellColumn);
        set(LOOT.x, LOOT.y + 1, dz, Block::TideLamp);
    }

    // Four watchtowers, each worn down to its own height.
    for (dx, dz) in [(15, 15), (15, -15), (-15, 15), (-15, -15)] {
        let tall = 8 + (roll(dx, 1, dz) % 5) as i32;
        for dy in 1..=tall {
            for z in -2..=2_i32 {
                for x in -2..=2_i32 {
                    let rim = x.abs() == 2 || z.abs() == 2;
                    if !rim || x.abs() == 2 && z.abs() == 2 {
                        continue;
                    }
                    let door = dy <= 2 && (x == 0 || z == 0);
                    let window = dy % 4 == 0 && (x == 0 || z == 0);
                    let gone = dy > tall - 3 && roll(dx + x, dy, dz + z) < 35;
                    if !door && !window && !gone {
                        set(dx + x, dy, dz + z, Block::TideBrick);
                    }
                }
            }
        }
        set(dx, 1, dz, Block::TideLamp);
        for (x, z) in [(2, 1), (-2, -1)] {
            set(dx + x, tall + 1, dz + z, Block::ShellColumn);
        }
    }

    // Eight houses along the roads, their walls and roofs half fallen in.
    for (hx, hz) in [(18_i32, 6_i32), (18, -6), (-18, 6), (-18, -6), (6, 18), (-6, 18), (6, -18), (-6, -18)] {
        let toward_x: i32 = if hx == 18 || hx == -18 { 0 } else { -hx.signum() };
        let toward_z: i32 = if toward_x == 0 { -hz.signum() } else { 0 };
        for z in -2..=2_i32 {
            for x in -2..=2_i32 {
                set(hx + x, 0, hz + z, Block::TideTile);
                for dy in 1..=5 {
                    let wall = x.abs() == 2 || z.abs() == 2;
                    let corner = x.abs() == 2 && z.abs() == 2;
                    let door = dy <= 2
                        && (toward_x != 0 && x == toward_x * 2 && z == 0
                            || toward_z != 0 && z == toward_z * 2 && x == 0);
                    let ruin = dy > 2 && roll(hx + x, dy, hz + z) < 9 * dy as u64;
                    let block = match dy {
                        _ if door || ruin => Block::Water,
                        1..=3 if corner => Block::ShellColumn,
                        3 if wall && (x == 0 || z == 0) => Block::Glass,
                        1..=3 if wall => Block::TideBrick,
                        4 => Block::TideTile,
                        5 if x.abs() < 2 && z.abs() < 2 => Block::TideTile,
                        _ => Block::Water,
                    };
                    set(hx + x, dy, hz + z, block);
                }
            }
        }
        set(hx, 1, hz, Block::GlowPolyp);
        set(hx + toward_z, 1, hz + toward_x, Block::Clam);
        set(hx, 3, hz, Block::Water);
    }

    // Lamps by the roads and an arch where each one leaves the town.
    for (ax, az) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for along in [12, 17, 22] {
            for side in [-2, 2] {
                let (dx, dz) = (ax * along + az * side, az * along + ax * side);
                set(dx, 1, dz, Block::ShellColumn);
                set(dx, 2, dz, Block::ShellColumn);
                set(dx, 3, dz, Block::TideLamp);
            }
        }
        for side in -3..=3_i32 {
            let (dx, dz) = (ax * 25 + az * side, az * 25 + ax * side);
            for dy in 1..=7 {
                let post = side.abs() == 3 && dy <= 6;
                let beam = dy == 6 && side.abs() < 3 || dy == 7 && side.abs() < 2;
                if post || beam {
                    let block = if dy == 7 && side == 0 {
                        Block::TideLamp
                    } else if post {
                        Block::ShellColumn
                    } else {
                        Block::TideTile
                    };
                    set(dx, dy, dz, block);
                }
            }
        }
    }
}
