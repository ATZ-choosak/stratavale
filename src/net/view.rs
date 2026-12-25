//! The game as one guest sees it, cut into parts that are sent again only when
//! they change.

use glam::{IVec3, Vec3};

use super::wire::{Reader, Wire, encode, fields};
use crate::game::bandits::Bandit;
use crate::game::craft::RECIPES;
use crate::game::drops::Drop;
use crate::game::folk::Villager;
use crate::game::mobs::{Kind, Mob};
use crate::game::progress::Progress;
use crate::game::sky::{Bolt, Environment};
use crate::game::vehicles::{Craft, Part, Vehicle};
use crate::game::{Arrow, Mode, Peer, SLOTS, Session, Stack, Vitals};

/// How far off the things that move are told about.
const SIGHT: f32 = 110.0;

/// Something that moves, shown gliding from one report to the next.
pub trait Moving: Clone {
    fn id(&self) -> u32;
    fn at(&self) -> Vec3;
    /// Goes back toward how it was: at `t` 0 all the way, at 1 not at all.
    fn ease(&mut self, was: &Self, t: f32);
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Between two angles, the short way round.
fn turn(a: f32, b: f32, t: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    a + ((b - a + PI).rem_euclid(TAU) - PI) * t
}

macro_rules! moving {
    ($($t:ty { mix $($m:ident)*; turn $($a:ident)* })*) => {$(
        impl Moving for $t {
            fn id(&self) -> u32 {
                u32::from(self.id)
            }
            fn at(&self) -> Vec3 {
                self.position
            }
            fn ease(&mut self, was: &Self, t: f32) {
                self.position = was.position.lerp(self.position, t);
                $(self.$m = mix(was.$m, self.$m, t);)*
                $(self.$a = turn(was.$a, self.$a, t);)*
            }
        }
    )*};
}

moving! {
    Mob { mix walk gait head_yaw head_pitch; turn yaw heading }
    Villager { mix gait; turn yaw stride }
    Bandit { mix gait; turn yaw stride }
    Drop { mix age; turn }
    Arrow { mix; turn }
    Vehicle { mix travel pitch roll speed revs; turn yaw stroke spin }
    Peer { mix gait swim pitch; turn yaw stride stroke }
}

/// Writes something whose private side starts afresh on the other machine.
macro_rules! told {
    ($($t:ident($($h:ident),*) = $make:expr => { $($f:ident),* })*) => {$(
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                $(self.$h.put(out);)*
                $(self.$f.put(out);)*
            }
            #[allow(unused_mut)]
            fn get(from: &mut Reader) -> Option<Self> {
                $(let $h = Wire::get(from)?;)*
                let mut it = $make;
                $(it.$f = Wire::get(from)?;)*
                Some(it)
            }
        }
    )*};
}

told! {
    Mob(kind, position) = Mob::new(kind, position)
        => { id, yaw, heading, gait, head_yaw, head_pitch, dying, walk, hurt }
    Villager(id, role, village, position) = Villager::told(id, role, village, position)
        => { yaw, stride, gait, settler, asleep, bed }
    Bandit(id, camp, archer, position) = Bandit::told(id, camp, archer, position)
        => { yaw, stride, gait, hurt, dying }
    Drop(id, block, position, age) = Drop::told(id, block, position, age) => { }
}

/// What seldom changes about a vehicle.
struct Hull {
    id: u32,
    kind: Craft,
    health: f32,
    ox: bool,
    cargo: Vec<Option<Stack>>,
    parts: Vec<Part>,
    links: Vec<(u16, u16)>,
    free_steer: bool,
    riders: Vec<(u16, Kind)>,
}

/// How a vehicle stands.
#[derive(Clone)]
struct Stand {
    position: Vec3,
    yaw: f32,
    pitch: f32,
    roll: f32,
    speed: f32,
    travel: f32,
    turning: f32,
    stroke: f32,
    oars: [f32; 2],
    backing: f32,
    revs: f32,
    spin: f32,
    fuel: f32,
    burner: Option<f32>,
    resting: bool,
}

struct Heavens {
    time: f32,
    day: u32,
    weather: crate::game::sky::Weather,
    rain: f32,
    storm: f32,
    snow_cover: f32,
    bolt: Option<Bolt>,
}

fields! {
    Arrow { id, position, velocity, age }
    Hull { id, kind, health, ox, cargo, parts, links, free_steer, riders }
    Stand {
        position, yaw, pitch, roll, speed, travel, turning, stroke, oars, backing, revs, spin, fuel, burner, resting,
    }
    Heavens { time, day, weather, rain, storm, snow_cover, bolt }
    Bolt { angle, distance, seed, age }
}

/// What the guest's own body is up to, field by field.
macro_rules! own {
    ($($f:ident),* $(,)?) => {
        fn put_own(s: &Session, out: &mut Vec<u8>) {
            $(s.$f.put(out);)*
        }
        fn get_own(s: &mut Session, from: &mut Reader) -> Option<()> {
            $(s.$f = Wire::get(from)?;)*
            Some(())
        }
    };
}

own!(
    note, heat, can_water, home, nap, doze, coins, compass, hold_open, riding, passenger, mining, draw, recoil, reload,
    placing, eating, wiring, making, made,
);

// The numbers the parts go by.
const OWN: u8 = 1;
const PACK: u8 = 2;
const PROGRESS: u8 = 3;
const TRADE: u8 = 4;
const COLONY: u8 = 5;
const CHESTS: u8 = 6;
const HULLS: u8 = 7;
const STANDS: u8 = 8;
const MOBS: u8 = 9;
const FOLK: u8 = 10;
const BANDITS: u8 = 11;
const ARROWS: u8 = 12;
const DROPS: u8 = 13;
const PEERS: u8 = 14;
const HEAVENS: u8 = 15;
const LIDS: u8 = 16;
const LINKS: u8 = 17;

/// Those of `all` near enough to matter.
fn near<'a, T: Moving + Wire + 'a>(all: impl Iterator<Item = &'a T>, eye: Vec3) -> Vec<u8> {
    let mut out = Vec::new();
    let seen: Vec<&T> = all.filter(|m| m.at().distance(eye) < SIGHT).collect();
    seen.len().put(&mut out);
    for one in seen {
        one.put(&mut out);
    }
    out
}

/// All the parts of what the player at hand sees.
pub fn describe(s: &Session, env: &Environment) -> Vec<(u8, Vec<u8>)> {
    let eye = s.player.position;
    let vitals = &s.vitals;
    let mut own = Vec::new();
    // Whether they may fly and where the game has put them come first.
    (s.mode, s.jumps, s.player.position).put(&mut own);
    [vitals.health, vitals.air, vitals.food, vitals.warmth, vitals.wet, vitals.flash()].put(&mut own);
    (s.swing, s.around.warmth, s.around.rained_on).put(&mut own);
    put_own(s, &mut own);
    let progress = &s.progress;
    let news = progress.news();
    let hulls: Vec<Hull> = s
        .vehicles
        .iter()
        .map(|v| Hull {
            id: v.id,
            kind: v.kind,
            health: v.health,
            ox: v.ox,
            cargo: v.cargo.to_vec(),
            parts: v.parts.clone(),
            links: v.links.clone(),
            free_steer: v.free_steer,
            riders: v.riders.clone(),
        })
        .collect();
    let stands: Vec<Stand> = s
        .vehicles
        .iter()
        .map(|v| Stand {
            position: v.position,
            yaw: v.yaw,
            pitch: v.pitch,
            roll: v.roll,
            speed: v.speed,
            travel: v.travel,
            turning: v.turning,
            stroke: v.stroke,
            oars: v.oars,
            backing: v.backing,
            revs: v.revs,
            spin: v.spin,
            fuel: v.fuel,
            burner: v.burner,
            resting: v.resting(),
        })
        .collect();
    let heavens = Heavens {
        time: env.time,
        day: env.day,
        weather: env.weather,
        rain: env.rain,
        storm: env.storm,
        snow_cover: env.snow_cover,
        bolt: env.bolt,
    };
    let mut trade = encode(&s.trading);
    s.market.put(&mut trade);
    let mut colony = encode(&s.colony);
    (s.camps.clone(), s.free_beds.clone()).put(&mut colony);
    vec![
        (OWN, own),
        (PACK, encode(&s.inventory.slots)),
        (PROGRESS, encode(&((progress.goals, progress.earned), (progress.pinned, news)))),
        (TRADE, trade),
        (COLONY, colony),
        (
            CHESTS,
            encode(&s.chests.iter().map(|(at, c)| (at.to_array(), *c)).collect::<std::collections::HashMap<_, _>>()),
        ),
        (HULLS, encode(&hulls)),
        (STANDS, encode(&stands)),
        (MOBS, near(s.mobs.list.iter(), eye)),
        (FOLK, near(s.folk.list.iter(), eye)),
        (BANDITS, near(s.bandits.list.iter(), eye)),
        (ARROWS, near(s.arrows.iter().chain(&s.bandits.arrows), eye)),
        (DROPS, near(s.drops.list.iter(), eye)),
        (PEERS, encode(&s.others())),
        (HEAVENS, encode(&heavens)),
        (LIDS, encode(&s.lids)),
        (LINKS, encode(&s.links)),
    ]
}

/// A crowd of moving things: as last shown, and as last told.
struct Crowd<T> {
    from: Vec<T>,
    to: Vec<T>,
}

impl<T> Default for Crowd<T> {
    fn default() -> Self {
        Self { from: Vec::new(), to: Vec::new() }
    }
}

impl<T: Moving> Crowd<T> {
    /// Each on its way from how it was shown to how it was told to be.
    fn shown(&self, t: f32) -> Vec<T> {
        let mut all = self.to.clone();
        for one in &mut all {
            let was = self.from.iter().find(|w| w.id() == one.id());
            // Jumps are not glided over.
            if let Some(was) = was.filter(|w| w.at().distance_squared(one.at()) < 16.0) {
                one.ease(was, t);
            }
        }
        all
    }
}

/// What a guest has been told, kept so that it can be shown smoothly.
#[derive(Default)]
pub struct Picture {
    hulls: Vec<Hull>,
    stands: Vec<Stand>,
    vehicles: Crowd<Vehicle>,
    mobs: Crowd<Mob>,
    folk: Crowd<Villager>,
    bandits: Crowd<Bandit>,
    arrows: Crowd<Arrow>,
    drops: Crowd<Drop>,
    peers: Crowd<Peer>,
}

impl Picture {
    /// What is shown now is where the next glide starts.
    pub fn begin(&mut self, s: &Session) {
        self.vehicles.from = s.vehicles.clone();
        self.mobs.from = s.mobs.list.clone();
        self.folk.from = s.folk.list.clone();
        self.bandits.from = s.bandits.list.clone();
        self.arrows.from = s.arrows.clone();
        self.drops.from = s.drops.list.clone();
        self.peers.from = s.peers.clone();
    }

    /// Takes in one part. None if it makes no sense.
    pub fn take(&mut self, part: u8, bytes: &[u8], s: &mut Session, env: &mut Environment) -> Option<()> {
        let from = &mut Reader(bytes);
        match part {
            OWN => {
                let (mode, jumps, position): (Mode, u32, Vec3) = Wire::get(from)?;
                if mode != s.mode {
                    s.set_mode(mode);
                }
                if jumps != s.jumps {
                    s.jumps = jumps;
                    s.player.teleport(position);
                }
                s.vitals = Vitals::told(Wire::get(from)?);
                let (swing, warmth, rained_on): (f32, f32, bool) = Wire::get(from)?;
                // The arm is moved here; only the start of a blow is news.
                if swing + 0.3 < s.swing {
                    s.swing = swing;
                }
                (s.around.warmth, s.around.rained_on) = (warmth, rained_on);
                get_own(s, from)?;
                s.making = s.making.filter(|m| m.recipe < RECIPES.len());
                s.made = s.made.filter(|m| m.recipe < RECIPES.len() && m.slot.is_none_or(|i| i < SLOTS));
                if s.riding.is_some() {
                    s.player.flying = false;
                }
            }
            PACK => s.inventory.slots = Wire::get(from)?,
            PROGRESS => {
                let ((goals, earned), (pinned, news)) = Wire::get(from)?;
                s.progress = Progress::default();
                (s.progress.goals, s.progress.earned, s.progress.pinned) = (goals, earned, pinned);
                s.progress.tell(news);
            }
            TRADE => {
                s.trading = Wire::get(from)?;
                s.market = Wire::get(from)?;
            }
            COLONY => {
                s.colony = Wire::get(from)?;
                (s.camps, s.free_beds) = Wire::get(from)?;
            }
            CHESTS => {
                let chests: Vec<([i32; 3], _)> = Wire::get(from)?;
                s.chests = chests.into_iter().map(|(at, c)| (IVec3::from_array(at), c)).collect();
            }
            HULLS => {
                self.hulls = Wire::get(from)?;
                self.assemble();
            }
            STANDS => {
                self.stands = Wire::get(from)?;
                self.assemble();
            }
            MOBS => self.mobs.to = Wire::get(from)?,
            FOLK => self.folk.to = Wire::get(from)?,
            BANDITS => self.bandits.to = Wire::get(from)?,
            ARROWS => self.arrows.to = Wire::get(from)?,
            DROPS => self.drops.to = Wire::get(from)?,
            PEERS => self.peers.to = Wire::get(from)?,
            HEAVENS => {
                let told = Heavens::get(from)?;
                (env.time, env.day, env.weather) = (told.time.rem_euclid(1.0), told.day, told.weather);
                (env.rain, env.storm, env.snow_cover) = (told.rain, told.storm, told.snow_cover);
                env.bolt = told.bolt;
            }
            LIDS => s.lids = Wire::get(from)?,
            LINKS => s.links = Wire::get(from)?,
            _ => return None,
        }
        from.0.is_empty().then_some(())
    }

    /// Puts the two halves of the vehicles together.
    fn assemble(&mut self) {
        let whole = self.hulls.iter().zip(&self.stands).map(|(hull, stand)| {
            let mut v = Vehicle::new(hull.kind, stand.position, stand.yaw);
            let parts = hull.parts.len() as u16;
            (v.id, v.health, v.ox, v.free_steer) = (hull.id, hull.health, hull.ox, hull.free_steer);
            for (slot, stack) in v.cargo.iter_mut().zip(&hull.cargo) {
                *slot = *stack;
            }
            v.parts = hull.parts.clone();
            v.links = hull.links.iter().copied().filter(|&(a, b)| a < parts && b < parts).collect();
            v.riders = hull.riders.iter().copied().filter(|&(seat, _)| seat < parts).collect();
            (v.pitch, v.roll, v.speed, v.travel) = (stand.pitch, stand.roll, stand.speed, stand.travel);
            (v.turning, v.stroke, v.oars, v.backing) = (stand.turning, stand.stroke, stand.oars, stand.backing);
            (v.revs, v.spin, v.fuel, v.burner) = (stand.revs, stand.spin, stand.fuel, stand.burner);
            v.told(stand.resting, None);
            v
        });
        self.vehicles.to = whole.collect();
    }

    /// Shows everything `t` of the way to where it was told to be.
    pub fn show(&self, t: f32, s: &mut Session) {
        s.mobs.list = self.mobs.shown(t);
        s.folk.list = self.folk.shown(t);
        s.bandits.list = self.bandits.shown(t);
        s.arrows = self.arrows.shown(t);
        s.drops.list = self.drops.shown(t);
        s.peers = self.peers.shown(t);
        let before = std::mem::replace(&mut s.vehicles, self.vehicles.shown(t));
        for v in &mut s.vehicles {
            let resting = v.resting();
            v.told(resting, before.iter().find(|b| b.id == v.id));
        }
        // Neither a seat nor a vehicle that is not there.
        s.riding = s.riding.filter(|&i| i < s.vehicles.len());
        let ridden = s.riding.map(|i| &s.vehicles[i]);
        s.passenger = s.passenger.filter(|&p| ridden.is_some_and(|v| v.kind != Craft::Built || p < v.parts.len()));
        if let Some(i) = s.riding {
            let yaw = before.iter().find(|b| b.id == s.vehicles[i].id).map(|b| b.yaw);
            let turned = yaw.map_or(0.0, |yaw| turn(0.0, s.vehicles[i].yaw - yaw, 1.0));
            s.ride_along(turned);
        } else {
            s.ride_turn = 0.0;
        }
    }
}
