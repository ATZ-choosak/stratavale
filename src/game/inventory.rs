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

    /// Survival cannot craft yet, so it is always given one bucket.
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

    /// Selects the hotbar slot `steps` away, wrapping around.
    pub fn scroll(&mut self, steps: i32) {
        self.selected = (self.selected as i32 + steps).rem_euclid(HOTBAR as i32) as usize;
    }
}
