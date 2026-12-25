//! Looking into storage chests and the holds of vehicles, and moving stacks
//! between them and the pack.

use super::*;
use crate::game::SLOTS;

pub const CHEST_SLOTS: usize = 27;

/// What one chest holds.
pub type Chest = [Option<Stack>; CHEST_SLOTS];

/// The thing being looked into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold {
    Vehicle(usize),
    Chest(IVec3),
}

impl Session {
    pub(super) fn open_chest(&mut self, at: IVec3) {
        // The screen comes up once the lid has.
        self.hold_open = Some(Hold::Chest(at));
        self.cues.push((Cue::Place(Block::Planks), Some(at.as_vec3() + Vec3::splat(0.5))));
    }

    /// Forgets an empty chest. False, changing nothing, if it holds anything.
    pub(super) fn clear_chest(&mut self, at: IVec3) -> bool {
        if self.chests.get(&at).is_some_and(|chest| chest.iter().any(Option::is_some)) {
            return false;
        }
        self.chests.remove(&at);
        true
    }

    /// The name of what is open and how many stacks it takes.
    pub fn hold(&self) -> Option<(&'static str, usize)> {
        match self.hold_open? {
            Hold::Vehicle(i) => self.vehicles.get(i).map(|v| (v.kind.name(), v.kind.holds())),
            Hold::Chest(_) => Some(("Chest", CHEST_SLOTS)),
        }
    }

    /// The stack in a pack slot, or past those in what is open.
    pub fn stack(&self, slot: usize) -> Option<Stack> {
        let Some(i) = slot.checked_sub(SLOTS) else { return *self.inventory.slots.get(slot)? };
        match self.hold_open? {
            Hold::Vehicle(v) => *self.vehicles.get(v)?.cargo.get(i)?,
            Hold::Chest(at) => *self.chests.get(&at)?.get(i)?,
        }
    }

    pub(super) fn stack_mut(&mut self, slot: usize) -> Option<&mut Option<Stack>> {
        let Some(i) = slot.checked_sub(SLOTS) else { return self.inventory.slots.get_mut(slot) };
        match self.hold_open? {
            Hold::Vehicle(v) => {
                let vehicle = self.vehicles.get_mut(v)?;
                vehicle.cargo[..vehicle.kind.holds()].get_mut(i)
            }
            Hold::Chest(at) => self.chests.entry(at).or_insert([None; CHEST_SLOTS]).get_mut(i),
        }
    }

    /// Drags between pack and hold: like stacks merge, others change places.
    pub(super) fn move_stack(&mut self, from: usize, to: usize) {
        if from < SLOTS && to < SLOTS {
            self.inventory.move_slot(from, to);
            return;
        }
        if from == to || self.stack_mut(to).is_none() {
            return;
        }
        let (Some(a), b) = (self.stack(from), self.stack(to)) else { return };
        let (left, right) = match b {
            Some(b) if b.block == a.block && b.count + a.count <= 999 => {
                (None, Some(Stack { block: a.block, count: a.count + b.count }))
            }
            _ => (b, Some(a)),
        };
        if let Some(slot) = self.stack_mut(from) {
            *slot = left;
        }
        if let Some(slot) = self.stack_mut(to) {
            *slot = right;
        }
    }
}
