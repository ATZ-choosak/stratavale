//! Game modes and what the player carries.

use crate::world::block::Block;

pub const HOTBAR: usize = 9;
pub const SLOTS: usize = HOTBAR * 4;
const MAX_STACK: u32 = 999;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Survival,
    Creative,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Survival => "Survival",
            Mode::Creative => "Creative",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub block: Block,
    pub count: u32,
}

#[derive(Clone)]
pub struct Inventory {
    /// The first `HOTBAR` slots are the hotbar.
    pub slots: [Option<Stack>; SLOTS],
    pub selected: usize,
}

impl Inventory {
    /// Creative starts with building blocks ready; survival starts empty.
    pub fn new(mode: Mode) -> Self {
        let mut slots = [None; SLOTS];
        if mode == Mode::Creative {
            for (slot, &block) in slots.iter_mut().take(HOTBAR).zip(Block::ITEMS.iter()) {
                *slot = Some(Stack { block, count: 1 });
            }
        }

        let mut inventory = Self { slots, selected: 0 };
        inventory.ensure_bucket(mode);
        inventory
    }

    pub fn selected_block(&self) -> Option<Block> {
        self.slots[self.selected].map(|s| s.block)
    }

    pub fn add(&mut self, block: Block) -> bool {
        if let Some(stack) = self.slots.iter_mut().flatten().find(|s| s.block == block && s.count < MAX_STACK) {
            stack.count += 1;
            return true;
        }
        match self.slots.iter_mut().find(|s| s.is_none()) {
            Some(slot) => {
                *slot = Some(Stack { block, count: 1 });
                true
            }
            None => false,
        }
    }

    /// Whether `count` more of `block` would fit.
    pub fn has_room(&self, block: Block, count: u32) -> bool {
        self.slots.iter().any(|s| s.is_none_or(|s| s.block == block && s.count + count <= MAX_STACK))
    }

    /// How many of `block` are carried.
    pub fn count(&self, block: Block) -> u32 {
        self.slots.iter().flatten().filter(|s| s.block == block).map(|s| s.count).sum()
    }

    /// Takes away up to `count` of `block`.
    pub fn remove(&mut self, block: Block, mut count: u32) {
        for slot in &mut self.slots {
            if let Some(stack) = slot
                && stack.block == block
            {
                let taken = stack.count.min(count);
                stack.count -= taken;
                count -= taken;
                if stack.count == 0 {
                    *slot = None;
                }
            }
        }
    }

    /// Buckets cannot be crafted yet, so survival is always given one.
    pub(super) fn ensure_bucket(&mut self, mode: Mode) {
        let has = self.slots.iter().flatten().any(|s| s.block.is_bucket());
        if mode == Mode::Survival
            && !has
            && let Some(slot) = self.slots[..HOTBAR].iter_mut().rev().find(|s| s.is_none())
        {
            *slot = Some(Stack { block: Block::Bucket, count: 1 });
        }
    }

    /// Brings an inventory from an older version up to date.
    pub fn upgrade(&mut self, mode: Mode) {
        for stack in self.slots.iter_mut().flatten() {
            stack.block = match stack.block {
                Block::Water => Block::WaterBucket,
                Block::Lava => Block::LavaBucket,
                other => other,
            };
        }
        self.ensure_bucket(mode);
    }

    /// Turns one of the held item into `into`. False if there is no room.
    pub(super) fn swap_selected(&mut self, into: Block) -> bool {
        match self.slots[self.selected] {
            Some(Stack { count: 1, .. }) => {
                self.slots[self.selected] = Some(Stack { block: into, count: 1 });
                true
            }
            Some(_) => {
                if !self.add(into) {
                    return false;
                }
                self.use_selected();
                true
            }
            _ => false,
        }
    }

    pub fn use_selected(&mut self) {
        if let Some(stack) = &mut self.slots[self.selected] {
            stack.count -= 1;
            if stack.count == 0 {
                self.slots[self.selected] = None;
            }
        }
    }

    /// Drags one slot onto another: like stacks merge, others change places.
    pub fn move_slot(&mut self, from: usize, to: usize) {
        if from == to {
            return;
        }
        match (self.slots[from], self.slots[to]) {
            (Some(a), Some(b)) if a.block == b.block && a.count + b.count <= MAX_STACK => {
                self.slots[to] = Some(Stack { block: a.block, count: a.count + b.count });
                self.slots[from] = None;
            }
            _ => self.slots.swap(from, to),
        }
    }

    /// Selects the hotbar slot `steps` away, wrapping around.
    pub fn scroll(&mut self, steps: i32) {
        self.selected = (self.selected as i32 + steps).rem_euclid(HOTBAR as i32) as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_merges_like_stacks_and_swaps_others() {
        let mut inventory = Inventory::new(Mode::Survival);
        let stack = |block, count| Some(Stack { block, count });
        inventory.slots[0] = stack(Block::Dirt, 3);
        inventory.slots[1] = stack(Block::Dirt, 2);
        inventory.slots[2] = stack(Block::Stone, 1);
        inventory.move_slot(0, 1);
        assert_eq!((inventory.slots[0], inventory.slots[1]), (None, stack(Block::Dirt, 5)));
        inventory.move_slot(1, 2);
        assert_eq!((inventory.slots[1], inventory.slots[2]), (stack(Block::Stone, 1), stack(Block::Dirt, 5)));
    }
}
