//! One player in one world: moving, breaking, placing and fighting.

use crate::game::colony::Colony;
use std::collections::{HashMap, HashSet, VecDeque};

use glam::{IVec3, Vec3};

use super::bandits::Bandits;
use super::climate::{self, Air, Surroundings};
use super::command::{Action, Command, PlayerId};
use super::craft::{RECIPES, Stations};
use super::cue::{Cue, Heard};
use super::drops::Drops;
use super::farm::{self, Farm};
use super::folk::Folk;
use super::mobs::{self, Mobs};
use super::player::{Input, Player};
use super::progress::{GameEvent, Progress};
use super::ripples::Ripples;
use super::season::Season;
use super::sky::Weather;
use super::terrain::raycast_until;
use super::vehicles::{Craft, Splash, Vehicle};
use company::Moment;

use super::{FELT, HUNGRY, Hit, Inventory, MAX_FOOD, Mode, Stack, Terrain, Vitals, raycast};
use crate::noise;
use crate::world::block::{Block, Feed, Fluid, Tool};
use crate::world::block::{Crop, STAGES};
use crate::world::chunk::HEIGHT;
use crate::world::fluid::Fluids;
use crate::world::supported;

mod comforts;
mod company;
mod crafting;
mod diving;
mod farming;
mod hands;
mod raids;
mod riding;
mod settling;
mod storage;
mod village;
mod weapons;
pub use comforts::{DOZE, Lid, NAP_FADE, NAP_WATCH, Nap};
pub use company::{Body, Peer, Report};
pub use raids::{BOUNTY, CLEARED, PAID, Raid};
pub use storage::{CHEST_SLOTS, Chest, Hold};
pub use village::{Bounty, Market, Trading};

pub use crafting::{Made, Making};
pub use diving::Gear;
pub use weapons::{Arrow, DRAW_SECONDS, RELOAD_SECONDS};

const REACH: f32 = 5.5;
/// Delay between repeated actions while a mouse button is held.
const REPEAT: f32 = 0.22;
/// Seconds one swing of the hand takes.
const SWING_SECONDS: f32 = 0.34;
/// Seconds to raise the hand with a newly chosen item.
const EQUIP_SECONDS: f32 = 0.22;
/// Delay between blows on an animal.
const STRIKE: f32 = 0.45;
/// Seconds of holding the button to finish a piece of meat.
const EAT_SECONDS: f32 = 1.3;
/// Beds one filling of the watering can will wet.
pub const CAN_HOLDS: u32 = 16;

/// Mouse buttons held this frame.
#[derive(Default, Clone, Copy, Debug)]
pub struct Buttons {
    pub attack: bool,
    pub place: bool,
}

/// Seconds a message about the world stays up.
const NOTE_SHOWN: f32 = 5.0;
/// Seconds the news of a finished craft stays up.
pub const MADE_SHOWN: f32 = 4.0;

/// One game in progress. What belongs to a player is that of the one at hand;
/// see `company` for how the others get their turn.
pub struct Session {
    /// Everyone else in the world, on the machine that runs it.
    pub guests: Vec<Body>,
    /// Everyone else as they look, on a machine that does not.
    pub peers: Vec<Peer>,
    pub name: String,
    /// False for a guest still loading the world.
    pub settled: bool,
    /// What a guest did that has not been worked through.
    reports: VecDeque<Report>,
    /// Times the game itself has moved the player.
    pub jumps: u32,
    was: Moment,
    /// Keys and buttons as of this step.
    keys: Input,
    hands: Buttons,
    /// How far the player's movements carry.
    stir: f32,
    pub headlamp: bool,
    /// Where in `cues` this step's begin.
    heard_from: usize,
    pub farm: Farm,
    /// Splashes left in the watering can.
    pub can_water: u32,
    /// A new day has begun and the beds have not yet drained.
    day_turned: bool,
    /// The last day seen, to notice a new one.
    day: Option<u32>,
    /// A short message about the world, with the time it has left.
    pub note: Option<(String, f32)>,
    pub making: Option<Making>,
    pub made: Option<Made>,
    pub id: PlayerId,
    pub mode: Mode,
    pub progress: Progress,
    /// Smelting left in the last lump of coal.
    pub heat: u32,
    /// Stations in reach, as of the last `survey`.
    pub stations: Stations,
    /// A station was right-clicked and wants its screen opened.
    pub open_station: bool,
    /// Holding the crouch key places blocks on stations instead of using them.
    sneaking: bool,
    /// Whether the place button was already down last step.
    placing_held: bool,
    night: bool,
    pub player: Player,
    pub inventory: Inventory,
    pub vitals: Vitals,
    pub fluids: Fluids,
    /// Block being mined and progress from 0 to 1.
    pub mining: Option<(IVec3, f32)>,
    /// Progress of the hand swing; 1 means the hand is at rest.
    pub swing: f32,
    /// Distance-driven angle of the walking motion, and its strength 0..1.
    pub bob_phase: f32,
    pub bob_amount: f32,
    /// Leg angle of the walk, for the third-person body.
    pub stride: f32,
    /// Blocks broken since last drained, for debris effects.
    pub broken: Vec<(IVec3, Block)>,
    pub mobs: Mobs,
    pub drops: Drops,
    /// The people of the villages near by.
    pub folk: Folk,
    pub bandits: Bandits,
    /// The foot of the bed the player calls home.
    pub home: Option<IVec3>,
    pub raid: Option<Raid>,
    /// The last day whose dusk has been looked at for a raid.
    raid_day: Option<u32>,
    /// Set on falling asleep; the app turns the night into morning.
    pub slept: bool,
    /// Set while the player lies in bed.
    pub nap: Option<Nap>,
    /// Seconds left of the darkness of sleep.
    pub doze: f32,
    pub lids: Vec<Lid>,
    /// Camps by cell, and what has been done about each.
    pub camps: HashMap<(i32, i32), u8>,
    pub coins: u32,
    /// The player's own colony, the free beds last seen there, and a wish to
    /// show it.
    pub colony: Option<Colony>,
    pub free_beds: Vec<IVec3>,
    pub open_colony: bool,
    colony_wait: f32,
    colony_day: Option<u32>,
    pub market: Market,
    /// The day the market last turned over.
    market_day: Option<u32>,
    /// The stall or board open, and a wish to show it.
    pub trading: Option<Trading>,
    pub open_trade: bool,
    /// The nearest other village and the way to it; empty if none is known.
    pub compass: Option<String>,
    compass_wait: f32,
    /// The village being walked in.
    visiting: Option<(i32, i32)>,
    /// The sunken town the player is in.
    exploring: Option<(i32, i32)>,
    /// The one whose lights were last pointed out.
    glimpsed: Option<(i32, i32)>,
    /// Pearls traded so far, which varies what they fetch.
    barters: u32,
    pub vehicles: Vec<Vehicle>,
    /// The vehicle being ridden.
    pub riding: Option<usize>,
    /// What each storage chest holds; a chest never filled has no entry.
    pub chests: HashMap<IVec3, Chest>,
    /// The chest or vehicle being looked into, and a wish to show it.
    pub hold_open: Option<Hold>,
    pub open_hold: bool,
    /// Whether the open chest has been shown since it was opened.
    hold_shown: bool,
    /// Arrows in the air.
    pub arrows: Vec<Arrow>,
    /// How long the bow has been drawn, 0 when it is not.
    pub draw: f32,
    /// The snap of a bowstring just loosed, 1 down to 0.
    pub recoil: f32,
    /// Time still needed to load the musket.
    pub reload: f32,
    /// What vehicles have done to the water since last drained.
    pub splashes: Vec<Splash>,
    /// Waves on the water near by.
    pub ripples: Ripples,
    /// How far the ridden vehicle turned in the last step.
    pub ride_turn: f32,
    /// The last colony seen from a balloon, and the wait till looking again.
    spotted: Option<(i32, i32)>,
    spot_wait: f32,
    /// Couplings made with the wrench between blocks in the world.
    pub links: Vec<(IVec3, IVec3)>,
    /// The engine or seat the wrench has hold of.
    pub wiring: Option<IVec3>,
    /// The passenger seat sat in, when not driving.
    pub passenger: Option<usize>,
    /// Time until the engine is heard again.
    chug_wait: f32,
    /// Musket shots since last drained, for the smoke.
    pub smoke: Vec<(Vec3, Vec3)>,
    /// Sounds to play, drained every frame.
    pub cues: Vec<Heard>,
    /// The weather outside, set by whoever runs the game.
    pub air: Air,
    /// What it is like where the player stands.
    pub around: Surroundings,
    /// Progress through a mouthful, 0 when not eating.
    pub eating: f32,
    /// How much the body is in swimming pose, 0..1, and the stroke angle.
    pub swim: f32,
    pub swim_phase: f32,
    prick_wait: f32,
    dig_wait: f32,
    stroke_wait: f32,
    /// 0 while the hand is lowered to change items, 1 when raised.
    pub equip: f32,
    /// Whether the current swing is putting a block down.
    pub placing: bool,
    held: Option<Block>,
    attack_wait: f32,
    place_wait: f32,
}

impl Session {
    pub fn new(mode: Mode, spawn: Vec3) -> Self {
        Self {
            guests: Vec::new(),
            peers: Vec::new(),
            name: String::new(),
            settled: true,
            reports: VecDeque::new(),
            jumps: 0,
            was: Moment::default(),
            keys: Input::default(),
            hands: Buttons::default(),
            stir: 0.0,
            headlamp: false,
            heard_from: 0,
            hold_shown: false,
            id: PlayerId::default(),
            mode,
            progress: Progress::default(),
            farm: Farm::default(),
            can_water: 0,
            day_turned: false,
            day: None,
            note: None,
            making: None,
            made: None,
            heat: 0,
            stations: Stations::default(),
            open_station: false,
            sneaking: false,
            placing_held: false,
            night: false,
            player: Player::new(spawn),
            inventory: Inventory::new(mode),
            vitals: Vitals::default(),
            fluids: Fluids::default(),
            mining: None,
            swing: 1.0,
            bob_phase: 0.0,
            bob_amount: 0.0,
            stride: 0.0,
            broken: Vec::new(),
            mobs: Mobs::default(),
            drops: Drops::default(),
            folk: Folk::default(),
            bandits: Bandits::default(),
            camps: HashMap::new(),
            home: None,
            raid: None,
            raid_day: None,
            slept: false,
            nap: None,
            doze: 0.0,
            lids: Vec::new(),
            coins: 0,
            colony: None,
            free_beds: Vec::new(),
            open_colony: false,
            colony_wait: 0.0,
            colony_day: None,
            market: Market::default(),
            market_day: None,
            trading: None,
            open_trade: false,
            compass: None,
            compass_wait: 0.0,
            visiting: None,
            exploring: None,
            glimpsed: None,
            barters: 0,
            vehicles: Vec::new(),
            riding: None,
            chests: HashMap::new(),
            hold_open: None,
            open_hold: false,
            arrows: Vec::new(),
            draw: 0.0,
            recoil: 0.0,
            reload: 0.0,
            splashes: Vec::new(),
            ripples: Ripples::default(),
            ride_turn: 0.0,
            spotted: None,
            spot_wait: 0.0,
            links: Vec::new(),
            wiring: None,
            passenger: None,
            chug_wait: 0.0,
            smoke: Vec::new(),
            cues: Vec::new(),
            air: Air::default(),
            around: Surroundings::default(),
            eating: 0.0,
            swim: 0.0,
            swim_phase: 0.0,
            prick_wait: 0.0,
            dig_wait: 0.0,
            stroke_wait: 0.0,
            equip: 1.0,
            placing: false,
            held: None,
            attack_wait: 0.0,
            place_wait: 0.0,
        }
    }

    /// Changes the rules, which are the same for everyone.
    pub fn set_mode(&mut self, mode: Mode) {
        self.everyone(|s| {
            s.mode = mode;
            s.mining = None;
            if mode == Mode::Survival {
                s.player.flying = false;
            }
        });
    }

    /// Looks for stations in reach, for the crafting screen.
    pub fn survey(&mut self, terrain: &impl Terrain) {
        self.stations = Stations::around(terrain, self.player.position.floor().as_ivec3());
    }

    /// Does what a player asked. Commands for someone else are ignored.
    pub fn apply(&mut self, command: Command) -> bool {
        if command.player != self.id {
            return false;
        }
        match command.action {
            Action::Craft(index) => return self.craft(index),
            Action::Pin(block) => self.progress.pinned = block,
            Action::MoveSlot(from, to) => self.move_stack(from, to),
            Action::FillSlot(slot, block) => {
                if self.mode != Mode::Creative {
                    return false;
                }
                let Some(slot) = self.inventory.slots.get_mut(slot) else { return false };
                *slot = Some(Stack { block, count: 1 });
            }
            Action::ClearSlot(slot) => {
                if let Some(slot) = self.stack_mut(slot) {
                    *slot = None;
                }
            }
            Action::ThrowSlot(slot) => self.throw_slot(slot),
            Action::ThrowHeld => self.throw_held(),
            Action::ToggleFlight => self.toggle_flight(),
            Action::Buy(index) => return self.buy(index),
            Action::Sell(slot) => return self.sell(slot),
            Action::Deliver(index) => return self.deliver(index),
            Action::Invite => return self.invite(),
            Action::LowerWeapon => self.lower_weapon(),
            Action::CloseHold => self.hold_open = None,
            Action::NextJob(index) => {
                let Some(colony) = &mut self.colony else { return false };
                colony.next_job(index);
            }
        }
        true
    }

    /// Tells the tutorial and achievements, which do not count in creative.
    pub(super) fn notice(&mut self, event: GameEvent) {
        if self.mode == Mode::Survival && self.progress.observe(event) {
            self.cues.push((Cue::Pickup, None));
        }
    }

    pub fn toggle_flight(&mut self) {
        if self.mode == Mode::Creative && self.riding.is_none() {
            self.player.flying = !self.player.flying;
            self.player.velocity = Vec3::ZERO;
        }
    }

    pub fn respawn(&mut self, spawn: Vec3) {
        self.riding = None;
        self.bandits.calm();
        self.player.teleport(spawn);
        self.jumps += 1;
        self.nap = None;
        self.vitals = Vitals::default();
        self.mining = None;
        self.making = None;
        self.lower_weapon();
    }

    /// Camera offset from walking: (sideways, upward) in blocks.
    pub fn head_bob(&self) -> (f32, f32) {
        let side = self.bob_phase.cos() * 0.035;
        let up = self.bob_phase.sin().abs() * 0.07;
        (side * self.bob_amount, up * self.bob_amount)
    }

    /// How red the screen should be.
    pub fn hurt_level(&self) -> f32 {
        if self.mode != Mode::Survival {
            return 0.0;
        }
        // A faint pulse stays on while health is very low.
        let low = if self.vitals.health <= 4.0 { 0.35 } else { 0.0 };
        self.vitals.flash().max(low)
    }

    pub fn target(&self, terrain: &impl Terrain) -> Option<Hit> {
        raycast(self.player.eye(), self.player.look_direction(), REACH, terrain)
    }

    pub(super) fn start_swing(&mut self) {
        if self.swing >= 1.0 {
            self.swing = 0.0;
        }
    }

    /// One step of the world and everyone in it. The keys and buttons are those
    /// of the player at hand; guests send their own.
    pub fn update(&mut self, input: Input, buttons: Buttons, dt: f32, terrain: &mut impl Terrain) {
        (self.keys, self.hands) = (input, buttons);
        self.everyone(|s| {
            s.heard_from = s.cues.len();
            s.set_off(dt, terrain);
        });
        self.roll_vehicles(dt, terrain);
        self.everyone(|s| {
            if s.about(terrain) {
                s.look_out(dt, terrain);
                s.limbs(dt);
                s.fare(dt, terrain);
            }
        });
        self.pass_time(dt, terrain);
        self.everyone(|s| {
            if s.about(terrain) {
                s.stir = s.noise();
                s.look_about(dt, terrain);
            }
        });
        self.live_colony(dt, terrain);
        self.live_villages(dt, terrain);
        self.folk_doors(terrain);
        self.swing_lids(dt, terrain);
        self.doze_off(dt);
        self.live_bandits(dt, terrain);
        self.live_mobs(dt, terrain);
        self.everyone(|s| {
            if s.about(terrain) {
                // The sleeper does not strike.
                let hands = if s.nap.is_some() { Buttons::default() } else { s.hands };
                s.attack(hands.attack, dt, terrain);
                s.place(hands.place, dt, terrain);
            }
        });
        self.fly_arrows(dt, terrain);
        self.fluids.tick(dt, terrain);
        self.gather(dt, terrain);
        self.everyone(|s| {
            if s.about(terrain) {
                s.paddle(dt, terrain);
                s.sound_out(dt, terrain);
            }
        });
        for (kind, at) in self.mobs.calls.drain(..) {
            self.cues.push((Cue::Call(kind), Some(at)));
        }
        self.share_cues();
    }

    /// The first part of a player's step: where they go.
    fn set_off(&mut self, dt: f32, terrain: &impl Terrain) {
        let was = Moment {
            grounded: self.player.on_ground,
            sinking: self.player.velocity.y,
            wet: terrain.block(self.player.position.floor().as_ivec3()).is_water(),
            health: self.vitals.health,
            stride: self.stride,
            fallen: 0.0,
        };
        // Someone at another machine has already walked there.
        let guest = self.id != PlayerId::default();
        let reported = if guest { self.catch_up() } else { 0.0 };
        self.was = was;
        if !self.about(terrain) {
            return;
        }
        // The sleeper neither walks nor strikes.
        let input = if self.nap.is_some() { Input::default() } else { self.keys };
        let survival = self.mode == Mode::Survival;
        // A fresh press of the crouch key steps off.
        // In the air Shift lets a balloon down instead.
        let aloft = self.riding.and_then(|i| self.vehicles.get(i)).is_some_and(|v| v.aloft());
        if input.descend && !self.sneaking && self.riding.is_some() && !aloft {
            self.dismount(terrain);
        }
        self.sneaking = input.descend;
        self.progress.tick(dt);
        if survival {
            self.watch_night(terrain);
        }
        self.was.fallen = if guest { reported } else { self.tread(input, dt, terrain) };
    }

    /// Walks, swims or flies. Returns how far the player fell if they landed.
    fn tread(&mut self, mut input: Input, dt: f32, terrain: &impl Terrain) -> f32 {
        let survival = self.mode == Mode::Survival;
        // Too hungry to run, and the cold stiffens the legs.
        input.sprint &= !survival || self.vitals.food > HUNGRY;
        self.player.pace = if survival && self.vitals.warmth < -FELT { 0.78 } else { 1.0 };
        // Creeping: crouched and on dry ground, slower and much quieter.
        if self.sneaking && self.player.on_ground {
            self.player.pace *= 0.4;
        }
        self.player.fins = if self.gear().fins { 1.45 } else { 1.0 };
        if self.riding.is_some() { 0.0 } else { self.player.update(input, dt, &|p| terrain.block(p)) }
    }

    /// How fast the player goes over the ground on their own legs.
    fn walking(&self) -> f32 {
        if self.riding.is_some() { 0.0 } else { self.player.velocity.with_y(0.0).length() }
    }

    /// Moves the legs, and the hand that holds things.
    fn limbs(&mut self, dt: f32) {
        let speed = self.walking();
        if self.player.on_ground && !self.player.flying && speed > 0.5 {
            self.bob_phase = (self.bob_phase + speed * dt * 1.7).rem_euclid(std::f32::consts::TAU);
            self.stride = (self.stride + speed * dt * 3.9).rem_euclid(std::f32::consts::TAU);
            self.bob_amount = (self.bob_amount + dt * 8.0).min(1.0);
        } else {
            self.bob_amount = (self.bob_amount - dt * 8.0).max(0.0);
        }
        self.swing = (self.swing + dt / SWING_SECONDS).min(1.0);
        let held = self.inventory.selected_block();
        if held != self.held {
            self.held = held;
            self.equip = 0.0;
            self.lower_weapon();
        }
        self.equip = (self.equip + dt / EQUIP_SECONDS).min(1.0);
    }

    /// What falls, water, hunger and the weather do to the body.
    fn fare(&mut self, dt: f32, terrain: &impl Terrain) {
        if self.mode != Mode::Survival {
            return;
        }
        let (gear, speed) = (self.gear(), self.walking());
        let feet = terrain.block(self.player.position.floor().as_ivec3());
        let waist = terrain.block((self.player.position + Vec3::Y * 0.9).floor().as_ivec3());
        let head = terrain.block(self.player.eye().floor().as_ivec3());
        self.vitals.update(dt, self.was.fallen, feet.is_lava() || waist.is_lava(), head.is_water(), gear.tank);
        let effort = if speed > 6.0 {
            3.0
        } else if speed > 0.5 {
            1.6
        } else {
            1.0
        };
        let heat = if self.vitals.warmth > FELT { 1.8 } else { 1.0 };
        self.vitals.digest(dt, effort * heat);
        let torch = self.inventory.selected_block() == Some(Block::Torch);
        self.around = climate::surroundings(terrain, self.player.position, self.air, torch);
        let swimming = self.riding.is_none() && (feet.is_water() || waist.is_water());
        // A coat carried is a coat worn, and fur is the warmer of the two.
        let coat: f32 = if self.inventory.count(Block::FurCoat) > 0 {
            0.6
        } else if self.inventory.count(Block::Coat) > 0 {
            0.35
        } else {
            0.0
        };
        // A diving suit holds the warmth in, out of the water too.
        let coat = if gear.suit { coat.max(0.45) } else { coat };
        if self.around.warmth < 0.0 {
            self.around.warmth = (self.around.warmth + coat).min(0.0);
        }
        self.vitals.feel(dt, self.around.warmth, swimming && !gear.suit, self.around.rained_on);
        self.prick_wait -= dt;
        if self.prick_wait <= 0.0 && climate::pricked(terrain, self.player.position, 0.3, 1.8) {
            self.prick_wait = 0.6;
            self.vitals.hurt(1.0);
        }
    }

    /// How far off animals hear the player.
    fn noise(&self) -> f32 {
        if self.mode != Mode::Survival {
            return 0.0;
        }
        let speed = self.walking();
        // A rumbling cart carries a long way; oars are quiet.
        let driven = self.riding.and_then(|i| self.vehicles.get(i)).filter(|v| v.speed.abs() > 0.5);
        if let Some(v) = driven {
            if v.kind == Craft::Cart || v.revs > 0.5 { 12.0 } else { 5.0 }
        } else if speed < 0.5 {
            3.0
        } else if self.sneaking {
            4.0
        } else if speed > 6.0 {
            16.0
        } else {
            9.0
        }
    }

    /// Moves the animals, and drops what the dead ones leave.
    fn live_mobs(&mut self, dt: f32, terrain: &impl Terrain) {
        let (slots, people) = self.people(terrain);
        let harm = self.mobs.live(dt, terrain, &people);
        for (slot, damage) in slots.into_iter().zip(harm).filter(|(_, d)| *d > 0.0) {
            self.as_player(slot, |s| {
                let submerged = terrain.block((s.player.position + Vec3::Y * 0.9).floor().as_ivec3()).is_water();
                s.vitals.hurt(if s.gear().suit && submerged { damage * 0.5 } else { damage });
            });
        }
        for (kind, at) in self.mobs.loot.drain(..) {
            let (meat, most) = kind.meat();
            let mut count = 1 + noise::hash(at.x.to_bits() as u64, at.z.to_bits() as i32, 5, 9) % u64::from(most);
            // Animals are fat in the cool season.
            count += (self.air.season() == Season::Cool) as u64;
            for _ in 0..count {
                self.drops.spawn((at + Vec3::Y * 0.2).floor().as_ivec3(), meat);
            }
            if kind.hides() > 0 {
                let hides =
                    1 + noise::hash(at.z.to_bits() as u64, at.x.to_bits() as i32, 6, 11) % u64::from(kind.hides());
                for _ in 0..hides {
                    self.drops.spawn((at + Vec3::Y * 0.2).floor().as_ivec3(), Block::Hide);
                }
            }
        }
    }

    /// Lets things on the ground fall, and into the packs of those near.
    fn gather(&mut self, dt: f32, terrain: &impl Terrain) {
        let mut slots = Vec::new();
        for slot in 0..=self.guests.len() {
            if self.as_player(slot, |s| s.about(terrain)) {
                slots.push(slot);
            }
        }
        let me = std::iter::once((&self.player, &mut self.inventory));
        let everyone = me.chain(self.guests.iter_mut().map(|g| (&g.player, &mut g.inventory)));
        let mut near: Vec<_> = everyone
            .enumerate()
            .filter(|(slot, _)| slots.contains(slot))
            .map(|(_, (player, pack))| (player.position, pack))
            .collect();
        self.drops.update(dt, terrain, &mut near);
        let taken = std::mem::take(&mut self.drops.taken);
        for (who, block) in taken {
            self.as_player(slots[who], |s| {
                if s.cues.last() != Some(&(Cue::Pickup, None)) {
                    s.cues.push((Cue::Pickup, None));
                }
                s.notice(GameEvent::Gathered(block, s.inventory.count(block)));
            });
        }
        for at in std::mem::take(&mut self.drops.burnt) {
            self.cues.push((Cue::Burn, Some(at)));
            self.notice(GameEvent::Burned);
        }
    }

    /// Eases into and out of the swimming pose.
    fn paddle(&mut self, dt: f32, terrain: &impl Terrain) {
        let afloat = terrain.block((self.player.position + Vec3::Y * 0.6).floor().as_ivec3()).is_water();
        let swimming = self.riding.is_none() && afloat && !self.player.on_ground && !self.player.flying;
        self.swim = (self.swim + if swimming { dt * 4.0 } else { -dt * 5.0 }).clamp(0.0, 1.0);
        if self.swim > 0.0 {
            // Treading water is slow; a swimmer under way strokes faster.
            let effort = 3.0 + self.player.velocity.length().min(5.0) * 0.8;
            self.swim_phase = (self.swim_phase + effort * dt).rem_euclid(std::f32::consts::TAU);
        }
    }

    /// The sounds of moving about.
    fn sound_out(&mut self, dt: f32, terrain: &impl Terrain) {
        let (feet, was, riding) = (self.player.position, self.was, self.riding.is_some());
        let under = terrain.block((feet - Vec3::Y * 0.1).floor().as_ivec3());
        let wet = terrain.block(feet.floor().as_ivec3()).is_water();
        // A foot lands every half turn of the legs.
        let half = std::f32::consts::PI;
        let stepped = (was.stride / half).floor() != (self.stride / half).floor();
        if self.player.on_ground && stepped && under.is_solid() {
            self.cues.push((Cue::Step(under), None));
        }
        if self.player.on_ground && !was.grounded && was.sinking < -7.0 && under.is_solid() {
            self.cues.push((Cue::Land(under), None));
        }
        if !riding && wet && !was.wet && was.sinking < -2.0 {
            self.cues.push((Cue::Splash, None));
        }
        self.stroke_wait -= dt;
        if !riding && wet && !self.player.on_ground && self.player.velocity.length() > 1.5 && self.stroke_wait <= 0.0 {
            self.stroke_wait = 0.75;
            self.cues.push((Cue::Stroke, None));
        }
        if self.vitals.health < was.health {
            self.cues.push((Cue::Hurt, None));
        }
    }

    /// Notices a night spent under cover, and the morning after.
    pub(super) fn watch_night(&mut self, terrain: &impl Terrain) {
        if self.air.daylight < 0.25 {
            let head = self.player.eye().floor().as_ivec3();
            let covered = (1..=6).any(|up| {
                let above = terrain.block(head + IVec3::Y * up);
                above.is_solid() && !above.is_leaves()
            });
            self.night = true;
            if covered {
                self.notice(GameEvent::Sheltered);
            }
        } else if self.night && self.air.daylight > 0.7 {
            self.night = false;
            self.notice(GameEvent::Survived);
        }
    }
}

#[cfg(test)]
mod tests;
