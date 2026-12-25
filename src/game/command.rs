//! What a player asks the game to do, apart from walking and the mouse
//! buttons. Being data, they can be sent from another machine as easily as
//! they can be applied.

use crate::world::block::Block;

/// Which player in the world; 0 is whoever's machine runs it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PlayerId(pub u8);

impl From<PlayerId> for u32 {
    fn from(id: PlayerId) -> u32 {
        u32::from(id.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Make the recipe with this number.
    Craft(usize),
    /// Keep a recipe on screen, or none.
    Pin(Option<Block>),
    MoveSlot(usize, usize),
    /// Creative: put a block from the catalogue in a slot.
    FillSlot(usize, Block),
    ClearSlot(usize),
    ThrowSlot(usize),
    ThrowHeld,
    ToggleFlight,
    /// Buy what is in this place on the stall.
    Buy(usize),
    /// Sell from this pack slot.
    Sell(usize),
    /// Hand in this job from the board.
    Deliver(usize),
    /// Take another settler into the colony.
    Invite,
    /// Give a settler the next job.
    NextJob(usize),
    /// Put a drawn bow down without loosing.
    LowerWeapon,
    /// Shut the chest or hold being looked into.
    CloseHold,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Command {
    pub player: PlayerId,
    pub action: Action,
}
