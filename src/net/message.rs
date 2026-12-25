//! What the machines say to each other.

use glam::{IVec3, Vec3};

use super::wire::{Reader, Wire, fields, listed, variants};
use crate::game::colony::{Colony, Job, Settler};
use crate::game::command::{Action, PlayerId};
use crate::game::cue::{Cue, Heard};
use crate::game::folk::Role;
use crate::game::mobs::Kind;
use crate::game::player::Input;
use crate::game::sky::Weather;
use crate::game::vehicles::{Craft, Part, Splash, SplashKind};
use crate::game::{Bounty, Buttons, Gear, Hold, Lid, Made, Making, Market, Mode, Nap, Peer, Report, Stack, Trading};
use crate::world::block::Block;
use crate::world::camp::Camp;
use crate::world::village::{Setting, Speciality, Village};

/// Raised whenever any message changes, as only like versions can talk.
pub const VERSION: u32 = 1;
const MAGIC: u32 = u32::from_le_bytes(*b"STRV");

/// The first words of someone who wants to join.
pub struct Hello {
    magic: u32,
    pub version: u32,
    pub name: String,
}

impl Hello {
    pub fn new(name: &str) -> Self {
        Self { magic: MAGIC, version: VERSION, name: name.to_string() }
    }

    pub fn is_ours(&self) -> bool {
        self.magic == MAGIC
    }
}

/// From a guest to the host.
pub enum Ask {
    /// One step of walking and what the hands did.
    Step(Report),
    Do(Action),
    Respawn,
    /// Nothing to say, but still there.
    Still,
}

/// From the host to a guest.
pub enum Tell {
    Welcome(Box<Welcome>),
    Refused(String),
    Update(Box<Update>),
}

/// Everything needed to build the same world.
pub struct Welcome {
    pub id: u8,
    pub name: String,
    pub world: String,
    pub seed: u64,
    pub terrain: u32,
    pub mode: Mode,
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub selected: usize,
    pub edits: Vec<(IVec3, Block)>,
}

/// What is new since the last one.
#[derive(Default)]
pub struct Update {
    /// The parts of the picture that changed; see `view`.
    pub parts: Vec<(u8, Vec<u8>)>,
    pub blocks: Vec<(IVec3, Block)>,
    pub events: Events,
}

/// Things that happened once.
#[derive(Default, Clone)]
pub struct Events {
    pub broken: Vec<(IVec3, Block)>,
    pub cues: Vec<Heard>,
    pub splashes: Vec<Splash>,
    pub smoke: Vec<(Vec3, Vec3)>,
    pub died: Vec<(Kind, Vec3)>,
    /// Screens to open: station, trade, colony and hold, one bit each.
    pub open: u8,
}

/// The question sent out to find games, and the answer.
pub struct Query {
    magic: u32,
    pub version: u32,
}

impl Query {
    pub fn new() -> Self {
        Self { magic: MAGIC, version: VERSION }
    }

    pub fn is_ours(&self) -> bool {
        self.magic == MAGIC
    }
}

pub struct Offer {
    pub query: Query,
    pub port: u16,
    pub world: String,
    pub players: u8,
}

fields! {
    Hello { magic, version, name }
    Welcome { id, name, world, seed, terrain, mode, position, yaw, pitch, selected, edits }
    Update { parts, blocks, events }
    Events { broken, cues, splashes, smoke, died, open }
    Query { magic, version }
    Offer { query, port, world, players }
    Report {
        jumps, position, velocity, yaw, pitch, on_ground, flying, fallen, input, buttons, selected, headlamp,
    }
    Input { forward, back, left, right, jump, descend, sprint }
    Buttons { attack, place }
    Splash { kind, at, strength }
    Stack { block, count }
    Making { recipe, done }
    Made { recipe, slot, age }
    Nap { foot, ahead, age }
    Lid { at, quarter, lift }
    Gear { mask, tank, fins, suit }
    Peer {
        id, name, position, yaw, pitch, stride, gait, swing, held, hurt, flying, swim, stroke, gear, headlamp, nap,
        dead,
    }
    Part { at, block }
    Village { setting, cell, centre, speciality }
    Camp { cell, centre }
    Bounty { camp, way }
    Trading { village, role, bounty }
    Market { sold, done, robbed }
    Settler { bed, job, hungry }
    Colony { board, day, since, warmth, settlers, chests, plots }
}

variants! {
    Ask { 1 Step(report), 2 Do(action), 3 Respawn, 4 Still }
    Tell { 1 Welcome(welcome), 2 Refused(why), 3 Update(update) }
    Hold { 1 Vehicle(index), 2 Chest(at) }
    Action {
        1 Craft(index), 2 Pin(block), 3 MoveSlot(from_slot, to), 4 FillSlot(slot, block), 5 ClearSlot(slot),
        6 ThrowSlot(slot), 7 ThrowHeld, 8 ToggleFlight, 9 Buy(index), 10 Sell(slot), 11 Deliver(index), 12 Invite,
        13 NextJob(index), 14 LowerWeapon, 15 CloseHold,
    }
    Cue {
        1 Break(block), 2 Place(block), 3 Dig(block), 4 Step(block), 5 Land(block), 6 Splash, 7 Stroke, 8 Fill,
        9 Pour, 10 Pickup, 11 Hurt, 12 Chug, 13 Eat, 14 Burn, 15 Hit, 16 Twang, 17 Shot, 18 Thud, 19 Call(kind),
    }
}

listed! {
    Mode: [Mode::Survival, Mode::Creative],
    Kind: Kind::ALL,
    Role: Role::ALL,
    Job: Job::ALL,
    Weather: Weather::ALL,
    Craft: [Craft::Cart, Craft::Boat, Craft::Motorboat, Craft::Balloon, Craft::Built],
    Setting: [Setting::Open, Setting::Highland, Setting::Desert, Setting::Woodland],
    Speciality: [Speciality::Farming, Speciality::Fishing, Speciality::Mining],
    SplashKind: [SplashKind::Wake, SplashKind::Churn, SplashKind::Oar, SplashKind::Ring, SplashKind::Plunge],
}

impl Wire for PlayerId {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(self.0);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        u8::get(from).map(PlayerId)
    }
}

impl<T: Wire> Wire for Box<T> {
    fn put(&self, out: &mut Vec<u8>) {
        (**self).put(out);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        T::get(from).map(Box::new)
    }
}
