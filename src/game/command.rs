//! What a player asks the game to do, apart from walking and the mouse
//! buttons. Keeping these as data is the first step toward playing over a
//! network: they can be sent as easily as they can be applied.

use crate::world::block::Block;

/// Which player in the world. There is only the first one for now.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PlayerId(pub u8);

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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Command {
    pub player: PlayerId,
    pub action: Action,
}
