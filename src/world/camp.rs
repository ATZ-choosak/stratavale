//! Bandit camps: where they stand and what they are built of. Like villages
//! they follow from the seed.

use glam::IVec3;

use crate::noise::hash;
use crate::world::block::Block;
use crate::world::chunk::{HEIGHT, SEA_LEVEL};
use crate::world::village::{CELL, RADIUS as TOWN};
use crate::world::worldgen::{Biome, WorldGen};

/// How far the palisade stands from the fire.
pub const RADIUS: i32 = 11;
/// No camp is made this near where a new player wakes.
const HOMELY: i32 = 100;
const ROUGHNESS: i32 = 8;

/// The loot chest, from the centre.
const LOOT: IVec3 = IVec3::new(0, 1, -6);
/// Where the bandits stand watch, from the centre, and whether each has a bow.
pub const WATCH: [(IVec3, bool); 5] = [
    (IVec3::new(0, 1, 3), false),
    (IVec3::new(-3, 1, 0), false),
    (IVec3::new(3, 1, 1), false),
    // Up in the tower.
    (IVec3::new(6, 5, -5), true),
    (IVec3::new(-3, 1, 6), true),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Camp {
    pub cell: (i32, i32),
    /// The ground block in the middle.
    pub centre: IVec3,
}

impl Camp {
    pub fn loot(&self) -> IVec3 {
        self.centre + LOOT
    }

    /// Whether a column is within `margin` of the palisade.
    pub fn covers(&self, x: i32, z: i32, margin: i32) -> bool {
        let (dx, dz) = (x - self.centre.x, z - self.centre.z);
        let reach = RADIUS + margin;
        dx * dx + dz * dz <= reach * reach
    }
}

/// The site of the camp in `cell`, if there is rough enough quiet ground.
pub(super) fn find(world: &WorldGen, seed: u64, cell: (i32, i32), spawn: (i32, i32)) -> Option<Camp> {
    let margin = RADIUS + 4;
    let span = (CELL - 2 * margin) as u64;
    // Only about every other square of the map has one.
    if hash(seed ^ 0x0BAD_0DD5, cell.0, 0, cell.1).is_multiple_of(2) {
        return None;
    }
    (0..16).find_map(|attempt| {
        let r = hash(seed ^ 0x0BAD_CA3F, cell.0, attempt, cell.1);
        let x = cell.0 * CELL + margin + (r % span) as i32;
        let z = cell.1 * CELL + margin + ((r >> 20) % span) as i32;
        let apart = |ax: i32, az: i32, by: i32| (ax - x).pow(2) + (az - z).pow(2) > by * by;
        if !apart(spawn.0, spawn.1, HOMELY) {
            return None;
        }
        let mut heights = Vec::new();
        for dz in (-RADIUS..=RADIUS).step_by(4) {
            for dx in (-RADIUS..=RADIUS).step_by(4) {
                let col = world.column(x + dx, z + dz);
                let wet = matches!(col.biome, Biome::Ocean | Biome::Beach | Biome::Mountains);
                if wet || col.height <= SEA_LEVEL + 1 {
                    return None;
                }
                heights.push(col.height);
            }
        }
        heights.sort_unstable();
        if heights[heights.len() - 1] - heights[0] > ROUGHNESS {
            return None;
        }
        // Well clear of any colony.
        let by = TOWN + RADIUS + 30;
        if world.villages_around(x, z, by).iter().any(|v| !apart(v.centre.x, v.centre.z, by)) {
            return None;
        }
        Some(Camp { cell, centre: IVec3::new(x, heights[heights.len() / 2], z) })
    })
}

/// Every block the camp changes, in the order to lay them.
pub(super) fn blueprint(world: &WorldGen, camp: &Camp, put: &mut impl FnMut(IVec3, Block)) {
    let c = camp.centre;
    for dz in -RADIUS..=RADIUS {
        for dx in -RADIUS..=RADIUS {
            if !camp.covers(c.x + dx, c.z + dz, 0) {
                continue;
            }
            let (x, z) = (c.x + dx, c.z + dz);
            let height = world.column(x, z).height;
            for y in c.y + 1..(height.max(c.y) + 12).min(HEIGHT) {
                put(IVec3::new(x, y, z), Block::Air);
            }
            for y in height.min(c.y - 3)..c.y {
                put(IVec3::new(x, y, z), Block::Dirt);
            }
            // Trodden earth.
            let bare = !hash(0x0D17, x, 0, z).is_multiple_of(3) && dx * dx + dz * dz < 64;
            put(IVec3::new(x, c.y, z), if bare { Block::Dirt } else { Block::Gravel });
        }
    }
    let mut set = |dx: i32, dy: i32, dz: i32, block: Block| put(c + IVec3::new(dx, dy, dz), block);

    // A stockade of ragged stakes, open north and south.
    let edge = RADIUS - 1;
    for dz in -edge..=edge {
        for dx in -edge..=edge {
            let far = dx * dx + dz * dz;
            if far > edge * edge || far <= (edge - 1) * (edge - 1) || dx.abs() <= 1 {
                continue;
            }
            for dy in 1..=2 + (dx + dz).rem_euclid(2) {
                set(dx, dy, dz, Block::Wood);
            }
        }
    }
    // Red rags over the gates.
    for dz in [-edge, edge] {
        for dx in [-2, 2] {
            for dy in 1..=4 {
                set(dx, dy, dz, Block::Wood);
            }
            set(dx, 5, dz, Block::RustPlate);
        }
    }

    // The fire and the logs to sit on.
    set(0, 1, 0, Block::Lantern);
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        set(dx, 0, dz, Block::Cobble);
    }
    for (dx, dz) in [(-2, -1), (-2, 0), (2, 0), (2, -1)] {
        set(dx, 1, dz, Block::Wood);
    }

    // Three tents, closed at the back.
    for (tx, tz) in [(0, -6), (-6, 2), (6, 2)] {
        for dz in -1..=1 {
            for (dx, dy) in [(-2, 1), (2, 1), (-1, 2), (1, 2), (0, 3)] {
                set(tx + dx, dy, tz + dz, Block::Canvas);
            }
        }
        for (dx, dy) in [(-1, 1), (0, 1), (1, 1), (0, 2)] {
            set(tx + dx, dy, tz - 1, Block::Canvas);
        }
    }
    // Its front toward whoever comes into the tent.
    set(LOOT.x, LOOT.y, LOOT.z, Block::Chest.turned(1));

    // The lookout.
    for dy in 1..=4 {
        for (dx, dz) in [(5, -6), (7, -6), (5, -4), (7, -4)] {
            set(dx, dy, dz, Block::Wood);
        }
    }
    for dz in -6..=-4 {
        for dx in 5..=7 {
            set(dx, 4, dz, Block::Planks);
        }
    }
    for (dx, dz) in [(5, -6), (7, -6), (5, -4), (7, -4)] {
        set(dx, 5, dz, Block::Wood);
    }

    // Plunder lying about.
    for (dx, dy, dz, block) in
        [(-6, 1, -3, Block::Crate), (-6, 2, -3, Block::Crate), (-5, 1, -4, Block::Barrel), (4, 1, 6, Block::Barrel)]
    {
        set(dx, dy, dz, block);
    }
}
