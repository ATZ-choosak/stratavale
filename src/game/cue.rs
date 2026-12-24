//! Things that happened in the game that should be heard.

use glam::Vec3;

use super::mobs::Kind;
use crate::world::block::Block;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// A block was broken or put down.
    Break(Block),
    Place(Block),
    /// One knock on a block while mining it.
    Dig(Block),
    Step(Block),
    Land(Block),
    Splash,
    Stroke,
    Fill,
    Pour,
    Pickup,
    Hurt,
    /// One beat of a running engine.
    Chug,
    /// A bite of food.
    Eat,
    /// Something fell into lava.
    Burn,
    /// The player struck an animal.
    Hit,
    /// A bowstring, a musket and an arrow striking wood or stone.
    Twang,
    Shot,
    Thud,
    Call(Kind),
}

/// A cue and where it came from; `None` is the player.
pub type Heard = (Cue, Option<Vec3>);
