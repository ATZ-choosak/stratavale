//! Fixed-size vertical column of blocks.

use std::sync::Arc;

use crate::world::block::Block;
use crate::world::worldgen::Column;

pub const SIZE: i32 = 16;
pub const HEIGHT: i32 = 128;
pub const SEA_LEVEL: i32 = 50;

/// Chunk coordinates on the horizontal plane.
pub type ChunkPos = (i32, i32);

#[derive(Clone)]
pub struct Chunk {
    blocks: Vec<Block>,
    /// One above the highest opaque block of each column, 0 for none.
    roofs: [u8; COLUMNS],
    /// The same for anything that keeps the rain off.
    covers: [u8; COLUMNS],
    /// Blocks that give light.
    lamps: Vec<(i32, i32, i32)>,
    /// Nothing has ever been placed at or above this height.
    top: i32,
    /// The lie of the land as generated.
    pub columns: Option<Arc<[Column]>>,
}

const COLUMNS: usize = (SIZE * SIZE) as usize;

fn covers(block: Block) -> bool {
    block != Block::Air && !block.needs_support()
}

fn index(x: i32, y: i32, z: i32) -> usize {
    debug_assert!((0..SIZE).contains(&x) && (0..HEIGHT).contains(&y) && (0..SIZE).contains(&z));
    ((y * SIZE + z) * SIZE + x) as usize
}

impl Chunk {
    pub fn empty() -> Self {
        Self {
            blocks: vec![Block::Air; (SIZE * SIZE * HEIGHT) as usize],
            roofs: [0; COLUMNS],
            covers: [0; COLUMNS],
            lamps: Vec::new(),
            top: 0,
            columns: None,
        }
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> Block {
        self.blocks[index(x, y, z)]
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, block: Block) {
        let old = std::mem::replace(&mut self.blocks[index(x, y, z)], block);
        if old == block {
            return;
        }
        if old.emission() > 0 {
            self.lamps.retain(|&at| at != (x, y, z));
        }
        if block.emission() > 0 {
            self.lamps.push((x, y, z));
        }
        if block != Block::Air {
            self.top = self.top.max(y + 1);
        }
        let column = (z * SIZE + x) as usize;
        let blocks = &self.blocks;
        let settle = |height: &mut u8, counts: fn(Block) -> bool| {
            if counts(block) {
                *height = (*height).max(y as u8 + 1);
            } else if i32::from(*height) == y + 1 {
                // The highest one is gone: find the next below.
                *height = (0..y).rev().find(|&y| counts(blocks[index(x, y, z)])).map_or(0, |y| y as u8 + 1);
            }
        };
        settle(&mut self.roofs[column], Block::is_opaque);
        settle(&mut self.covers[column], covers);
    }

    /// One above the highest opaque block of a column.
    pub fn roof(&self, x: i32, z: i32) -> i32 {
        i32::from(self.roofs[(z * SIZE + x) as usize])
    }

    /// One above the highest block of a column that rain does not pass.
    pub fn cover(&self, x: i32, z: i32) -> i32 {
        i32::from(self.covers[(z * SIZE + x) as usize])
    }

    pub fn lamps(&self) -> &[(i32, i32, i32)] {
        &self.lamps
    }

    pub fn top(&self) -> i32 {
        self.top
    }

    /// The blocks along x at one height and z.
    pub fn row(&self, y: i32, z: i32) -> &[Block] {
        let from = index(0, y, z);
        &self.blocks[from..from + SIZE as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_and_lamps_follow_every_change() {
        let mut chunk = Chunk::empty();
        chunk.set(3, 10, 4, Block::Stone);
        chunk.set(3, 20, 4, Block::Glass);
        chunk.set(3, 30, 4, Block::Torch);
        assert_eq!((chunk.roof(3, 4), chunk.cover(3, 4), chunk.top()), (11, 21, 31));
        assert_eq!(chunk.lamps(), [(3, 30, 4)]);
        chunk.set(3, 20, 4, Block::Air);
        chunk.set(3, 30, 4, Block::Air);
        assert_eq!((chunk.roof(3, 4), chunk.cover(3, 4)), (11, 11));
        assert!(chunk.lamps().is_empty());
        chunk.set(3, 10, 4, Block::Air);
        assert_eq!((chunk.roof(3, 4), chunk.cover(3, 4)), (0, 0));
    }
}
