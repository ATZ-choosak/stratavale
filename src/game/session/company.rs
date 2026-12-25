//! More than one player in the same world.
//!
//! The rules are written for one player, whose things are fields of the
//! session. Everybody else's are kept in a `Body` each, and change places with
//! those fields while the rules are run for them.

use std::collections::VecDeque;

use super::storage::Hold;
use super::*;
use crate::game::Person;

/// What stood at the start of a step, to notice what became of it.
#[derive(Clone, Copy, Default)]
pub struct Moment {
    pub(super) grounded: bool,
    pub(super) sinking: f32,
    pub(super) wet: bool,
    pub(super) health: f32,
    pub(super) stride: f32,
    pub(super) fallen: f32,
}

/// What someone at another machine did in one step. They walk about on their
/// own machine, so that it answers at once; all the rest is worked out here.
#[derive(Clone, Copy, Debug)]
pub struct Report {
    /// How often they had been moved by the game when this was sent.
    pub jumps: u32,
    pub position: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub flying: bool,
    /// How far they fell, if they just landed.
    pub fallen: f32,
    pub input: Input,
    pub buttons: Buttons,
    pub selected: usize,
    pub headlamp: bool,
}

/// Reports kept waiting before the oldest are run together.
const WAITING: usize = 3;

/// Farther from the middle, or faster, than anyone honest gets.
const FAR_OFF: f32 = 1.0e7;
const FASTEST: f32 = 300.0;

/// Another player as they look.
#[derive(Clone, Debug)]
pub struct Peer {
    pub id: PlayerId,
    pub name: String,
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub stride: f32,
    pub gait: f32,
    pub swing: f32,
    pub held: Option<Block>,
    pub hurt: f32,
    pub flying: bool,
    pub swim: f32,
    pub stroke: f32,
    pub gear: Gear,
    pub headlamp: bool,
    pub nap: Option<Nap>,
    pub dead: bool,
}

macro_rules! body {
    ($($field:ident: $type:ty,)*) => {
        /// All that belongs to one player.
        pub struct Body {
            $(pub $field: $type,)*
        }

        impl From<Session> for Body {
            fn from(s: Session) -> Body {
                Body { $($field: s.$field,)* }
            }
        }

        impl Session {
            /// The player at hand and guest number `i` change places.
            fn swap(&mut self, i: usize) {
                let other = &mut self.guests[i];
                $(std::mem::swap(&mut self.$field, &mut other.$field);)*
            }
        }
    };
}

body! {
    id: PlayerId,
    name: String,
    settled: bool,
    reports: VecDeque<Report>,
    jumps: u32,
    was: Moment,
    keys: Input,
    hands: Buttons,
    stir: f32,
    headlamp: bool,
    heard_from: usize,
    mode: Mode,
    progress: Progress,
    can_water: u32,
    note: Option<(String, f32)>,
    making: Option<Making>,
    made: Option<Made>,
    heat: u32,
    stations: Stations,
    open_station: bool,
    sneaking: bool,
    placing_held: bool,
    night: bool,
    player: Player,
    inventory: Inventory,
    vitals: Vitals,
    mining: Option<(IVec3, f32)>,
    swing: f32,
    bob_phase: f32,
    bob_amount: f32,
    stride: f32,
    home: Option<IVec3>,
    nap: Option<Nap>,
    doze: f32,
    coins: u32,
    trading: Option<Trading>,
    open_trade: bool,
    open_colony: bool,
    compass: Option<String>,
    compass_wait: f32,
    visiting: Option<(i32, i32)>,
    exploring: Option<(i32, i32)>,
    glimpsed: Option<(i32, i32)>,
    barters: u32,
    riding: Option<usize>,
    passenger: Option<usize>,
    hold_open: Option<Hold>,
    hold_shown: bool,
    open_hold: bool,
    draw: f32,
    recoil: f32,
    reload: f32,
    ride_turn: f32,
    spotted: Option<(i32, i32)>,
    spot_wait: f32,
    wiring: Option<IVec3>,
    cues: Vec<Heard>,
    around: Surroundings,
    eating: f32,
    swim: f32,
    swim_phase: f32,
    prick_wait: f32,
    dig_wait: f32,
    stroke_wait: f32,
    equip: f32,
    placing: bool,
    held: Option<Block>,
    attack_wait: f32,
    place_wait: f32,
}

/// Sessions and bodies name these fields alike.
macro_rules! look {
    ($who:expr) => {
        Peer {
            id: $who.id,
            name: $who.name.clone(),
            position: $who.player.position,
            yaw: $who.player.yaw,
            pitch: $who.player.pitch,
            stride: $who.stride,
            gait: $who.bob_amount,
            swing: $who.swing,
            held: $who.inventory.selected_block(),
            hurt: if $who.mode == Mode::Survival { $who.vitals.flash() } else { 0.0 },
            flying: $who.player.flying,
            swim: $who.swim,
            stroke: $who.swim_phase,
            gear: Gear::of(&$who.inventory),
            headlamp: $who.headlamp,
            nap: $who.nap,
            dead: !$who.settled || $who.mode == Mode::Survival && $who.vitals.dead(),
        }
    };
}

impl Session {
    /// Does `f` for each player in turn.
    pub fn everyone(&mut self, mut f: impl FnMut(&mut Self)) {
        for slot in 0..=self.guests.len() {
            self.as_player(slot, &mut f);
        }
    }

    /// Does `f` as the player at hand, 0, or as a guest, counted from 1.
    pub fn as_player<R>(&mut self, slot: usize, f: impl FnOnce(&mut Self) -> R) -> R {
        if slot > 0 {
            self.swap(slot - 1);
        }
        let result = f(self);
        if slot > 0 {
            self.swap(slot - 1);
        }
        result
    }

    /// Alive, arrived and on ground that is there.
    pub(super) fn about(&self, terrain: &impl Terrain) -> bool {
        self.settled
            && !(self.mode == Mode::Survival && self.vitals.dead())
            && terrain.loaded(self.player.position.floor().as_ivec3())
    }

    /// Those about as the creatures see them, and which player each is.
    pub(super) fn people(&mut self, terrain: &impl Terrain) -> (Vec<usize>, Vec<Person>) {
        let (mut slots, mut people) = (Vec::new(), Vec::new());
        for slot in 0..=self.guests.len() {
            self.as_player(slot, |s| {
                // The dead are still there, but nothing goes for them.
                if s.settled && terrain.loaded(s.player.position.floor().as_ivec3()) {
                    slots.push(slot);
                    people.push(Person {
                        at: s.player.position,
                        survival: s.mode == Mode::Survival && !s.vitals.dead(),
                        stir: s.stir,
                        sneaking: s.sneaking,
                    });
                }
            });
        }
        (slots, people)
    }

    /// Tells everyone something about the world.
    pub fn announce(&mut self, text: String) {
        self.everyone(|s| s.say(text.clone()));
    }

    /// Whether anyone's body is in this cell.
    pub(super) fn crowded(&self, cell: IVec3) -> bool {
        self.player.overlaps(cell) || self.guests.iter().any(|g| g.player.overlaps(cell))
    }

    /// Everyone's feet.
    pub(super) fn feet(&self) -> impl Iterator<Item = Vec3> + '_ {
        std::iter::once(self.player.position).chain(self.guests.iter().map(|g| g.player.position))
    }

    /// Takes in what a guest has done lately.
    pub fn hear(&mut self, id: PlayerId, report: Report) {
        let Some(guest) = self.guests.iter_mut().find(|g| g.id == id) else { return };
        // Nowhere near the world is a mistake or a trick.
        if report.position.abs().max_element() > FAR_OFF || report.velocity.length() > FASTEST {
            return;
        }
        guest.reports.push_back(report);
        // When they come in faster than they are used, nothing done is lost.
        while guest.reports.len() > WAITING {
            let Some(old) = guest.reports.pop_front() else { break };
            let next = &mut guest.reports[0];
            next.fallen = next.fallen.max(old.fallen);
            next.buttons.attack |= old.buttons.attack;
            next.buttons.place |= old.buttons.place;
        }
    }

    /// Does what a guest asks for.
    pub fn obey(&mut self, command: Command, terrain: &impl Terrain) {
        let Some(i) = self.guests.iter().position(|g| g.id == command.player) else { return };
        self.as_player(i + 1, |s| {
            if !s.about(terrain) {
                return;
            }
            if matches!(command.action, Action::Craft(_)) {
                s.survey(terrain);
            }
            s.apply(command);
            if command.action == Action::Invite {
                s.look_over(terrain);
            }
        });
    }

    /// Wakes a guest who died.
    pub fn revive(&mut self, id: PlayerId, spawn: Vec3) {
        let Some(i) = self.guests.iter().position(|g| g.id == id) else { return };
        self.as_player(i + 1, |s| {
            if s.vitals.dead() {
                s.respawn(s.waking(spawn));
            }
        });
    }

    /// Carries what the guests are making forward.
    pub fn guests_work(&mut self, dt: f32, terrain: &impl Terrain) {
        for slot in 1..=self.guests.len() {
            self.as_player(slot, |s| {
                if s.about(terrain) {
                    s.work(dt, terrain);
                }
            });
        }
    }

    /// Puts a guest where they say they are, unless the game has moved them
    /// since. Returns how far they fell.
    pub(super) fn catch_up(&mut self) -> f32 {
        let Some(report) = self.reports.pop_front() else { return 0.0 };
        self.keys = report.input;
        self.hands = report.buttons;
        self.headlamp = report.headlamp;
        self.inventory.selected = report.selected.min(crate::game::HOTBAR - 1);
        self.player.yaw = report.yaw;
        self.player.pitch = report.pitch.clamp(-1.55, 1.55);
        if report.jumps != self.jumps {
            return 0.0;
        }
        self.settled = true;
        if self.riding.is_some() || self.nap.is_some() {
            return 0.0;
        }
        self.player.position = report.position;
        self.player.velocity = report.velocity;
        self.player.on_ground = report.on_ground;
        self.player.flying = report.flying && self.mode == Mode::Creative;
        report.fallen
    }

    /// What this step sounded like to the others.
    pub(super) fn share_cues(&mut self) {
        if self.guests.is_empty() {
            return;
        }
        let mut made: Vec<(PlayerId, Heard)> = Vec::new();
        self.everyone(|s| {
            let at = s.player.position + Vec3::Y;
            for &(cue, from) in s.cues.iter().skip(s.heard_from) {
                // What someone puts in their pack is their own affair.
                if cue != Cue::Pickup {
                    made.push((s.id, (cue, Some(from.unwrap_or(at)))));
                }
            }
        });
        self.everyone(|s| {
            let me = s.id;
            s.cues.extend(made.iter().filter(|(id, _)| *id != me).map(|&(_, heard)| heard));
        });
    }

    /// One step of a guest's own game: they walk, and hear about the rest.
    /// Returns what to tell the one who runs the world.
    pub fn follow(&mut self, input: Input, buttons: Buttons, dt: f32, terrain: &impl Terrain) -> Report {
        let still = self.nap.is_some() || self.mode == Mode::Survival && self.vitals.dead();
        let walk = if still { Input::default() } else { input };
        self.sneaking = walk.descend;
        let fallen = self.tread(walk, dt, terrain);
        self.limbs(dt);
        self.paddle(dt, terrain);
        self.follow_water(dt, terrain);
        Report {
            jumps: self.jumps,
            position: self.player.position,
            velocity: self.player.velocity,
            yaw: self.player.yaw,
            pitch: self.player.pitch,
            on_ground: self.player.on_ground,
            flying: self.player.flying,
            fallen,
            input,
            buttons,
            selected: self.inventory.selected,
            headlamp: self.headlamp,
        }
    }

    /// Keeps a guest in the seat of what they ride, as it is drawn.
    pub fn ride_along(&mut self, turned: f32) {
        let Some(index) = self.riding.filter(|&i| i < self.vehicles.len()) else { return };
        self.ride_turn = turned;
        self.player.yaw = (self.player.yaw + turned).rem_euclid(std::f32::consts::TAU);
        self.seat_rider(index);
    }

    /// The player at hand as the others see them.
    pub fn as_seen(&self) -> Peer {
        look!(self)
    }

    /// Everybody but the player at hand.
    pub fn others(&self) -> Vec<Peer> {
        if self.guests.is_empty() { self.peers.clone() } else { self.guests.iter().map(|g| look!(g)).collect() }
    }

    /// Takes in one more player.
    pub fn welcome(&mut self, mut body: Body, id: PlayerId, name: &str) {
        body.id = id;
        body.name = name.to_string();
        body.mode = self.mode;
        body.player.flying &= self.mode == Mode::Creative;
        body.settled = false;
        self.guests.push(body);
    }

    /// Lets one go, stepping off whatever they rode.
    pub fn part_with(&mut self, id: PlayerId, terrain: &impl Terrain) -> Option<Body> {
        let i = self.guests.iter().position(|g| g.id == id)?;
        self.as_player(i + 1, |s| {
            s.dismount(terrain);
            s.hold_open = None;
        });
        Some(self.guests.remove(i))
    }
}
