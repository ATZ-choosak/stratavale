//! Game rules and everything that lives in the world.

pub mod bandits;
pub mod climate;
pub mod colony;
pub mod command;
pub mod craft;
pub mod cue;
pub mod drops;
pub mod farm;
pub mod folk;
mod inventory;
pub mod mobs;
mod people;
pub mod player;
pub mod progress;
pub mod ripples;
pub mod season;
mod session;
pub mod sky;
mod terrain;
pub mod trade;
pub mod vehicles;
mod vitals;
mod walk;

pub use cue::Cue;
pub use inventory::{HOTBAR, Inventory, Mode, SLOTS, Stack};
pub use people::{Person, fresh_id, nearest};
pub use session::{Arrow, Body, Bounty, Gear, Making, Peer, Report};
pub use session::{
    BOUNTY, Buttons, CAN_HOLDS, CHEST_SLOTS, CLEARED, Chest, DOZE, DRAW_SECONDS, Hold, Lid, MADE_SHOWN, Made, Market,
    NAP_FADE, NAP_WATCH, Nap, PAID, RELOAD_SECONDS, Session, Trading,
};
pub use terrain::{Hit, Terrain, raycast};
pub use vitals::{FELT, HUNGRY, MAX_AIR, MAX_FOOD, Vitals};
