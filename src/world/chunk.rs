//! Fixed-size vertical column of blocks.

use crate::world::block::Block;

pub const SIZE: i32 = 16;
pub const HEIGHT: i32 = 128;
pub const SEA_LEVEL: i32 = 50;

/// Chunk coordinates on the horizontal plane.
pub type ChunkPos = (i32, i32);

#[derive(Clone)]
pub struct Chunk {
    blocks: Vec<Block>,
}

fn index(x: i32, y: i32, z: i32) -> usize {
    debug_assert!((0..SIZE).contains(&x) && (0..HEIGHT).contains(&y) && (0..SIZE).contains(&z));
    ((y * SIZE + z) * SIZE + x) as usize
}

impl Chunk {
    pub fn empty() -> Self {
        Self { blocks: vec![Block::Air; (SIZE * SIZE * HEIGHT) as usize] }
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> Block {
        self.blocks[index(x, y, z)]
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, block: Block) {
        self.blocks[index(x, y, z)] = block;
    }
}
