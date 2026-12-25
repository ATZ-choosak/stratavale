//! The blocks the game can touch, and finding the one being looked at.

use glam::{IVec3, Vec3};

use crate::world::World;
use crate::world::block::Block;
use crate::world::camp::Camp;
use crate::world::deep::Hold;
use crate::world::village::Village;
use crate::world::worldgen::Biome;

/// The part of the world the rules need.
pub trait Terrain {
    fn block(&self, p: IVec3) -> Block;
    /// Returns how many blocks changed.
    fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize;

    fn set_block(&mut self, p: IVec3, block: Block) -> bool {
        self.set_blocks(&[(p, block)]) > 0
    }

    /// Towns of the sunken kingdom within reach of a column.
    fn holds(&self, _x: i32, _z: i32, _reach: i32) -> Vec<Hold> {
        Vec::new()
    }

    /// Bandit camps within reach of a column.
    fn camps(&self, _x: i32, _z: i32, _reach: i32) -> Vec<Camp> {
        Vec::new()
    }

    /// Whether the terrain at `p` is known yet.
    fn biome(&self, _x: i32, _z: i32) -> Option<Biome> {
        None
    }

    /// Villages within about `reach` of a column.
    fn villages(&self, _x: i32, _z: i32, _reach: i32) -> Vec<Village> {
        Vec::new()
    }

    /// Whether the terrain at `p` is known yet.
    fn loaded(&self, _p: IVec3) -> bool {
        true
    }
}

impl Terrain for World {
    fn block(&self, p: IVec3) -> Block {
        World::block(self, p)
    }

    fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
        World::set_blocks(self, changes)
    }

    fn biome(&self, x: i32, z: i32) -> Option<Biome> {
        Some(self.column(x, z).biome)
    }

    fn villages(&self, x: i32, z: i32, reach: i32) -> Vec<Village> {
        self.generator.villages_around(x, z, reach)
    }

    fn holds(&self, x: i32, z: i32, reach: i32) -> Vec<Hold> {
        self.generator.holds_around(x, z, reach)
    }

    fn camps(&self, x: i32, z: i32, reach: i32) -> Vec<Camp> {
        self.generator.camps_around(x, z, reach)
    }

    fn loaded(&self, p: IVec3) -> bool {
        self.is_loaded(p.as_vec3())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hit {
    pub block: IVec3,
    /// The empty cell in front of the face that was hit.
    pub before: IVec3,
}

/// Walks the grid cell by cell along a ray until it meets a solid block.
pub fn raycast(origin: Vec3, direction: Vec3, reach: f32, terrain: &impl Terrain) -> Option<Hit> {
    raycast_until(origin, direction, reach, terrain, Block::is_targetable)
}

/// Like `raycast`, stopping at whatever `stop` accepts.
pub(super) fn raycast_until(
    origin: Vec3,
    direction: Vec3,
    reach: f32,
    terrain: &impl Terrain,
    stop: impl Fn(Block) -> bool,
) -> Option<Hit> {
    let dir = direction.normalize_or_zero();
    if dir == Vec3::ZERO {
        return None;
    }
    let mut cell = origin.floor().as_ivec3();
    let step = IVec3::new(dir.x.signum() as i32, dir.y.signum() as i32, dir.z.signum() as i32);
    let delta = dir.abs().recip();
    // Distance along the ray to the next boundary on each axis.
    let mut next = Vec3::ZERO;
    for a in 0..3 {
        let edge = if dir[a] > 0.0 { cell[a] as f32 + 1.0 - origin[a] } else { origin[a] - cell[a] as f32 };
        next[a] = if dir[a] == 0.0 { f32::INFINITY } else { edge * delta[a] };
    }
    loop {
        let axis = if next.x <= next.y && next.x <= next.z {
            0
        } else if next.y <= next.z {
            1
        } else {
            2
        };
        if next[axis] > reach {
            return None;
        }
        let before = cell;
        cell[axis] += step[axis];
        next[axis] += delta[axis];
        if stop(terrain.block(cell)) {
            return Some(Hit { block: cell, before });
        }
    }
}
