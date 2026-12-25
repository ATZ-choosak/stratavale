//! Carts, boats and the vehicles players build: where they are, what they
//! carry and how they move. Unlike animals they are saved with the world.

use crate::game::mobs::Kind;
use glam::{IVec3, Mat3, Vec3};

use super::mobs::ray_box;
use super::player::current_at;
use super::ripples::Ripples;
use super::{Stack, Terrain, fresh_id};
use crate::world::block::Block;

mod built;
mod water;
pub use built::{MAX_PARTS, Part, assemble, couple_all, steerable, steered, structure, take_apart};
pub use water::{Splash, SplashKind, surface_at};

/// Slots in the largest hold.
pub const CARGO: usize = 27;
const GRAVITY: f32 = 22.0;
/// Blocks a cow draws a cart on one mouthful.
pub const FODDER_REACH: f32 = 120.0;
/// Seconds an engine runs on one lump of coal.
pub const FUEL_SECONDS: f32 = 45.0;
/// How high a balloon will go.
const CEILING: f32 = 142.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Craft {
    Cart,
    Boat,
    Motorboat,
    /// A basket under a bag of hot air.
    Balloon,
    /// Put together block by block on a build lift.
    Built,
}

impl Craft {
    pub fn name(self) -> &'static str {
        match self {
            Craft::Cart => "Cart",
            Craft::Boat => "Rowing boat",
            Craft::Motorboat => "Motor boat",
            Craft::Built => "Machine",
            Craft::Balloon => "Balloon",
        }
    }

    /// What it is built as and packs back into.
    pub fn item(self) -> Block {
        match self {
            Craft::Cart => Block::Cart,
            Craft::Boat => Block::Boat,
            Craft::Motorboat => Block::Motorboat,
            Craft::Built => Block::BuildLift,
            Craft::Balloon => Block::Balloon,
        }
    }

    /// The vehicle set down from `item`.
    pub fn of(item: Block) -> Option<Craft> {
        match item {
            Block::Cart => Some(Craft::Cart),
            Block::Boat => Some(Craft::Boat),
            Block::Motorboat => Some(Craft::Motorboat),
            Block::Balloon => Some(Craft::Balloon),
            _ => None,
        }
    }

    /// A hull made to sit on water.
    pub fn is_boat(self) -> bool {
        matches!(self, Craft::Boat | Craft::Motorboat)
    }

    pub fn holds(self) -> usize {
        match self {
            Craft::Cart => CARGO,
            Craft::Boat | Craft::Motorboat => 18,
            Craft::Built => 0,
            Craft::Balloon => 9,
        }
    }

    pub fn strength(self) -> f32 {
        match self {
            Craft::Cart => 20.0,
            Craft::Boat => 14.0,
            Craft::Motorboat => 18.0,
            Craft::Built => 1000.0,
            Craft::Balloon => 16.0,
        }
    }
}

/// What changes about the look of a vehicle from step to step.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Pose {
    position: Vec3,
    yaw: f32,
    pitch: f32,
    roll: f32,
    stroke: f32,
    spin: f32,
    travel: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Vehicle {
    pub id: u32,
    pub kind: Craft,
    /// Centre of the bottom.
    pub position: Vec3,
    pub yaw: f32,
    /// At 0 it is broken and will not move until patched with planks.
    pub health: f32,
    /// A cow is hitched to the cart.
    pub ox: bool,
    pub cargo: [Option<Stack>; CARGO],
    /// Blocks still to go before the cow wants feeding.
    pub fodder: f32,
    /// What a built machine is made of; empty for the others.
    pub parts: Vec<Part>,
    /// Couplings between parts: engine to wheel or screw, seat to pivot.
    pub links: Vec<(u16, u16)>,
    /// Turns without a steering pivot: machines from before there were any.
    pub free_steer: bool,
    /// Animals sitting in passenger seats, by the seat's part.
    pub riders: Vec<(u16, Kind)>,
    /// Seconds the engine still runs on the coal it has taken.
    pub fuel: f32,
    pub speed: f32,
    /// Distance rolled or sailed, for wheels and legs.
    pub travel: f32,
    /// Blows taken toward packing it up, and how long they are remembered.
    pub knocks: u8,
    pub knock_time: f32,
    /// How fast the heading is changing.
    pub turning: f32,
    /// Lean of the hull, for drawing.
    pub pitch: f32,
    pub roll: f32,
    /// Where the oars are in their stroke, and how hard each is pulled.
    pub stroke: f32,
    pub oars: [f32; 2],
    /// Which way the oars are worked: 1 ahead, -1 astern.
    pub backing: f32,
    /// How hard the engine is running, 0..1, and how far the screw has turned.
    pub revs: f32,
    pub spin: f32,
    /// How it stood a step ago, for drawing between steps.
    was: Pose,
    /// Seconds it has existed, for the slap of the waves.
    age: f32,
    /// Distance sailed since the last mark of the wake.
    wake: f32,
    rise: f32,
    grounded: bool,
    /// What the burner of a balloon is asked: 1 to climb, -1 to vent, 0 to
    /// hold its height, and None with nobody at it.
    pub burner: Option<f32>,
    fall_peak: f32,
}

impl Vehicle {
    pub fn new(kind: Craft, position: Vec3, yaw: f32) -> Self {
        Self {
            id: fresh_id(),
            kind,
            position,
            yaw,
            health: kind.strength(),
            ox: false,
            cargo: [None; CARGO],
            fodder: 0.0,
            parts: Vec::new(),
            links: Vec::new(),
            free_steer: false,
            riders: Vec::new(),
            fuel: 0.0,
            speed: 0.0,
            travel: 0.0,
            knocks: 0,
            knock_time: 0.0,
            turning: 0.0,
            pitch: 0.0,
            roll: 0.0,
            stroke: 0.0,
            oars: [0.0; 2],
            backing: 1.0,
            revs: 0.0,
            spin: 0.0,
            was: Pose { position, yaw, ..Pose::default() },
            age: 0.0,
            wake: 0.0,
            rise: 0.0,
            grounded: false,
            burner: None,
            fall_peak: position.y,
        }
    }

    fn pose(&self) -> Pose {
        Pose {
            position: self.position,
            yaw: self.yaw,
            pitch: self.pitch,
            roll: self.roll,
            stroke: self.stroke,
            spin: self.spin,
            travel: self.travel,
        }
    }

    /// Where it was before the last step.
    pub fn last_position(&self) -> Vec3 {
        self.was.position
    }

    /// The vehicle as it looks `t` of the way from the step before to this one.
    pub fn between(&self, t: f32) -> Vehicle {
        let mut shown = self.clone();
        let was = self.was;
        // Jumps, such as being set down, are not blended.
        if was.position.distance_squared(self.position) > 1.0 {
            return shown;
        }
        let turn = |a: f32, b: f32| {
            let d = (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            a + d * t
        };
        shown.position = was.position.lerp(self.position, t);
        shown.yaw = turn(was.yaw, self.yaw);
        shown.stroke = turn(was.stroke, self.stroke);
        shown.spin = turn(was.spin, self.spin);
        shown.pitch = was.pitch + (self.pitch - was.pitch) * t;
        shown.roll = was.roll + (self.roll - was.roll) * t;
        shown.travel = was.travel + (self.travel - was.travel) * t;
        shown
    }

    pub fn forward(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin())
    }

    /// A point given forward, up and right of the bottom's centre, in the world.
    pub fn place(&self, local: Vec3) -> Vec3 {
        self.position + Mat3::from_rotation_y(-self.yaw) * local
    }

    pub fn loaded(&self) -> bool {
        self.cargo.iter().any(Option::is_some)
    }

    /// Reach from the centre and height of what it takes up.
    pub fn size(&self) -> (f32, f32) {
        match self.kind {
            Craft::Cart => (0.7, 1.1),
            Craft::Balloon => (0.7, 1.1),
            Craft::Boat | Craft::Motorboat => (0.6, 0.6),
            Craft::Built => built::size(&self.parts),
        }
    }

    /// Where a rider sits.
    pub fn seat_point(&self) -> Vec3 {
        match self.kind {
            Craft::Cart => self.position + Vec3::Y * 0.85,
            Craft::Boat => self.position + Vec3::Y * 0.35,
            Craft::Balloon => self.position + Vec3::Y * 0.2,
            Craft::Motorboat => self.place(Vec3::new(-0.3, 0.4, 0.0)),
            Craft::Built => {
                let seat = self.parts.iter().find(|p| p.block.base() == Block::DriverSeat);
                self.place(seat.map_or(Vec3::Y, |p| p.at))
            }
        }
    }

    /// Whether it has an engine that wants coal.
    pub fn motorised(&self) -> bool {
        self.kind == Craft::Motorboat || self.parts.iter().any(|p| p.block.engine_power().is_some())
    }

    /// Where someone on the part at `index` sits.
    pub fn part_point(&self, index: usize) -> Vec3 {
        self.place(self.parts.get(index).map_or(Vec3::Y, |p| p.at))
    }

    /// Where a passenger sits: in a seat of a machine, or behind the driver.
    pub fn passenger_point(&self, seat: usize) -> Vec3 {
        if self.kind == Craft::Built {
            return self.part_point(seat);
        }
        self.place(Vec3::new(-0.8, self.seat_point().y - self.position.y, 0.0))
    }

    /// The part of a machine a ray meets first.
    pub fn part_hit(&self, origin: Vec3, direction: Vec3) -> Option<usize> {
        let turn = Mat3::from_rotation_y(self.yaw);
        let (origin, direction) = (turn * (origin - self.position), turn * direction);
        let half = Vec3::splat(0.5);
        let parts = self.parts.iter().enumerate();
        let met = parts.filter_map(|(i, p)| Some((i, ray_box(origin, direction, p.at - half, p.at + half)?)));
        met.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    /// Distance along a ray to it, if the ray meets it.
    pub fn hit(&self, origin: Vec3, direction: Vec3) -> Option<f32> {
        if self.kind == Craft::Built {
            // The ray is turned into the machine's own frame.
            let turn = Mat3::from_rotation_y(self.yaw);
            let (origin, direction) = (turn * (origin - self.position), turn * direction);
            let half = Vec3::splat(0.5);
            let parts = self.parts.iter().filter_map(|p| ray_box(origin, direction, p.at - half, p.at + half));
            return parts.min_by(f32::total_cmp);
        }
        let (half, height) = self.size();
        let (lo, hi) = (Vec3::new(half, 0.0, half), Vec3::new(half, height, half));
        ray_box(origin, direction, self.position - lo, self.position + hi)
    }

    /// The fastest it can go here. `hungry` is a cow that has had no fodder.
    pub fn top_speed(&self, terrain: &impl Terrain, mud: bool, hungry: bool) -> f32 {
        if self.health <= 0.0 {
            return 0.0;
        }
        let at = |dy: f32| terrain.block((self.position + Vec3::Y * dy).floor().as_ivec3());
        let afloat = at(0.1).is_water() || at(-0.2).is_water();
        match self.kind {
            // Dragged over land.
            Craft::Boat => {
                if afloat {
                    6.5
                } else {
                    0.8
                }
            }
            Craft::Motorboat => match (afloat, self.fuel > 0.0) {
                (true, true) => 11.0,
                (true, false) => 1.0,
                (false, _) => 0.8,
            },
            Craft::Built => built::top_speed(self, terrain),
            Craft::Balloon => {
                if self.fuel > 0.0 {
                    6.0
                } else {
                    2.0
                }
            }
            Craft::Cart => {
                // Without a cow in front it is pushed along.
                let pull = if self.ox && !hungry { 7.5 } else { 1.6 };
                pull * match at(-0.3) {
                    Block::Gravel | Block::Planks | Block::Sandstone => 1.25,
                    Block::Snow => 0.6,
                    Block::Dirt | Block::Grass | Block::DryGrass if mud => 0.8,
                    _ => 1.0,
                }
            }
        }
    }

    /// Moves one step. `throttle` and `turn` run from -1 to 1 and `top` is
    /// the fastest it may go. Returns the distance covered over the ground and
    /// leaves what it did to the water in `splashes`.
    pub fn drive(
        &mut self,
        throttle: f32,
        turn: f32,
        top: f32,
        dt: f32,
        terrain: &impl Terrain,
        splashes: &mut Vec<Splash>,
    ) -> f32 {
        self.was = self.pose();
        self.age += dt;
        let water = |p: Vec3| terrain.block(p.floor().as_ivec3()).is_water();
        let was_afloat = self.floating(terrain);
        let sinking = self.rise;
        self.heave(dt, terrain);
        self.land(water(self.position));
        let afloat = self.floating(terrain);
        if afloat && !was_afloat && sinking < -3.0 {
            splashes.push(Splash::new(SplashKind::Plunge, self.position, -sinking / 8.0, terrain));
        }

        let before_speed = self.speed;
        self.propel(throttle, turn, top, afloat, dt, splashes, terrain);
        let turn = if self.kind == Craft::Built && !steerable(self) { 0.0 } else { turn };
        self.steer(turn, afloat, dt, terrain);

        let before = self.position;
        let mut step = self.forward() * self.speed * dt;
        if afloat {
            // Running water carries a hull along.
            step += current_at(self.position - Vec3::Y * 0.1, &|p| terrain.block(p)) * dt;
        }
        for part in [Vec3::new(step.x, 0.0, 0.0), Vec3::new(0.0, 0.0, step.z)] {
            let next = self.position + part;
            let drowned = self.kind == Craft::Cart && water(next + Vec3::Y * 0.6);
            if drowned {
                self.speed = 0.0;
            } else if !self.collides(next, self.yaw, terrain) {
                self.position = next;
            } else if self.grounded && !afloat && !self.collides(next + Vec3::Y * 1.02, self.yaw, terrain) {
                // Wheels and keels ride up a step of one block.
                self.position = next + Vec3::Y * 1.02;
            } else {
                self.speed *= 0.5;
            }
        }
        let moved = (self.position - before).with_y(0.0).length();
        self.travel += moved * self.speed.signum();
        self.lean((self.speed - before_speed) / dt.max(1e-4), afloat, dt);
        if afloat {
            self.wash(moved, dt, splashes, terrain);
        }
        moved
    }

    /// Whether a balloon is off the ground.
    /// Whether it rests on something, for telling another machine.
    pub fn resting(&self) -> bool {
        self.grounded
    }

    /// Takes on how it stands, having stood like `before` a step ago.
    pub fn told(&mut self, resting: bool, before: Option<&Vehicle>) {
        self.grounded = resting;
        self.was = before.unwrap_or(self).pose();
    }

    pub fn aloft(&self) -> bool {
        self.kind == Craft::Balloon && !self.grounded
    }

    /// Hot air lifts it, holds it or lets it sink softly.
    fn float(&mut self, dt: f32, terrain: &impl Terrain) {
        let hot = self.fuel > 0.0;
        let target = match self.burner {
            Some(ask) if ask < 0.0 => -3.0,
            Some(ask) if ask > 0.0 && hot && self.position.y < CEILING => 3.0,
            Some(_) if hot && !self.grounded => 0.0,
            _ => -1.5,
        };
        self.rise += (target - self.rise) * (dt * 1.5).min(1.0);
        // The basket settles on water and stays dry.
        let below = self.position + Vec3::Y * (self.rise * dt - 0.05);
        let wet = self.rise <= 0.0 && terrain.block(below.floor().as_ivec3()).is_water();
        if wet {
            self.rise = 0.0;
        }
        let under = self.position - Vec3::Y * 0.15;
        self.grounded = self.rise <= 0.05 && (wet || self.collides(under, self.yaw, terrain));
    }

    /// Falling, or riding the water like a float on a spring.
    fn heave(&mut self, dt: f32, terrain: &impl Terrain) {
        match self.kind {
            Craft::Boat | Craft::Motorboat => match surface_at(self.position + Vec3::Y * 0.15, terrain) {
                Some(surface) if self.position.y < surface + 0.1 => {
                    let swell = (self.age * 1.7).sin() * 0.025 + (self.age * 2.9).sin() * 0.012;
                    let sink = surface - 0.16 + swell - self.position.y;
                    self.rise += (sink.clamp(-0.6, 0.8) * 34.0 - self.rise * 5.0) * dt;
                }
                _ => self.rise = (self.rise - GRAVITY * dt).max(-20.0),
            },
            Craft::Built => self.rise = built::buoyancy(self, dt, terrain),
            Craft::Cart => self.rise = (self.rise - GRAVITY * dt).max(-20.0),
            Craft::Balloon => self.float(dt, terrain),
        }
        let next = self.position + Vec3::Y * self.rise * dt;
        if self.collides(next, self.yaw, terrain) {
            if self.rise < 0.0 {
                self.grounded = true;
                let lift = match self.kind {
                    Craft::Built => built::bottom(&self.parts),
                    _ => 0.0,
                };
                let floor = (next.y + lift).floor() + 1.0 - lift;
                if floor <= self.position.y && !self.collides(self.position.with_y(floor), self.yaw, terrain) {
                    self.position.y = floor;
                }
            }
            self.rise = 0.0;
        } else {
            if self.rise.abs() > 0.5 {
                self.grounded = false;
            }
            self.position = next;
        }
    }

    /// Changes the speed: oars pull in strokes and water drags, engines push
    /// steadily, wheels and cows answer at once.
    #[allow(clippy::too_many_arguments)]
    fn propel(
        &mut self,
        throttle: f32,
        turn: f32,
        top: f32,
        afloat: bool,
        dt: f32,
        splashes: &mut Vec<Splash>,
        terrain: &impl Terrain,
    ) {
        let wanted = throttle * top * if throttle < 0.0 { 0.4 } else { 1.0 };
        let running = self.motorised() && self.fuel > 0.0 && throttle != 0.0;
        if self.kind != Craft::Balloon {
            self.revs += (if running { 1.0 } else { 0.0 } - self.revs) * (dt * 3.0).min(1.0);
        }
        self.spin = (self.spin + self.revs * throttle.signum() * 22.0 * dt).rem_euclid(std::f32::consts::TAU);
        match self.kind {
            Craft::Boat if afloat => {
                // Turning on the spot works one oar alone.
                let pull = |side: f32| {
                    if throttle != 0.0 {
                        if turn * side > 0.0 { 0.35 } else { 1.0 }
                    } else if turn * side < 0.0 {
                        1.0
                    } else {
                        0.0
                    }
                };
                self.oars = [pull(-1.0), pull(1.0)];
                if throttle != 0.0 {
                    self.backing = throttle.signum();
                }
                let rowing = self.health > 0.0 && (throttle != 0.0 || turn != 0.0);
                let mut thrust = 0.0;
                if rowing {
                    let was = self.stroke;
                    self.stroke = (self.stroke + 3.6 * dt).rem_euclid(std::f32::consts::TAU);
                    // The blades bite for the first half of the stroke.
                    thrust = throttle * self.stroke.sin().max(0.0) * top * 0.8 * std::f32::consts::PI;
                    if was > self.stroke {
                        for (side, amount) in [-1.0, 1.0].into_iter().zip(self.oars) {
                            if amount > 0.0 {
                                let blade = self.place(Vec3::new(0.35 * self.backing, 0.1, side * 1.45));
                                splashes.push(Splash::new(SplashKind::Oar, blade, amount, terrain));
                            }
                        }
                    }
                } else {
                    self.oars = [0.0; 2];
                }
                // Held astern the oars brake harder than they drive.
                self.speed += (thrust - self.speed * 0.8) * dt;
            }
            Craft::Motorboat if afloat => {
                let gain = if running { 1.1 } else { 0.6 };
                self.speed += (wanted * self.revs.max(if running { 0.0 } else { 1.0 }) - self.speed) * gain * dt;
            }
            Craft::Built => {
                let ease = built::ease(self, afloat);
                self.speed += (wanted - self.speed) * (dt * ease).min(1.0);
                self.oars = [0.0; 2];
            }
            Craft::Balloon => {
                let burning = self.burner.is_some_and(|b| b > 0.0) && self.fuel > 0.0;
                self.revs += (if burning { 1.0 } else { 0.0 } - self.revs) * (dt * 6.0).min(1.0);
                // Heavy and slow to answer; it goes nowhere on the ground.
                let wanted = if self.aloft() { wanted } else { 0.0 };
                let ease = if self.aloft() { 0.7 } else { 4.0 };
                self.speed += (wanted - self.speed) * (dt * ease).min(1.0);
            }
            _ => {
                self.oars = [0.0; 2];
                self.speed += (wanted - self.speed) * (dt * 2.5).min(1.0);
            }
        }
    }

    /// Turns toward where A and D ask; a hull swings on a while.
    fn steer(&mut self, turn: f32, afloat: bool, dt: f32, terrain: &impl Terrain) {
        let rate = match self.kind {
            Craft::Cart => 1.7,
            Craft::Boat => 1.5,
            // A rudder needs water going past it.
            Craft::Motorboat => 0.5 + (self.speed.abs() / 6.0).min(1.0) * 1.1,
            Craft::Balloon => {
                if self.aloft() {
                    1.1
                } else {
                    0.0
                }
            }
            Craft::Built => built::turn_rate(self),
        };
        let wanted = if self.health > 0.0 { turn * rate } else { 0.0 };
        let answer = if afloat { 2.2 } else { 14.0 };
        self.turning += (wanted - self.turning) * (dt * answer).min(1.0);
        if self.turning.abs() > 1e-3 {
            let yaw = (self.yaw + self.turning * dt).rem_euclid(std::f32::consts::TAU);
            // A long machine cannot swing through a wall.
            if self.kind != Craft::Built || !self.collides(self.position, yaw, terrain) {
                self.yaw = yaw;
            } else {
                self.turning = 0.0;
            }
        }
    }

    /// Rocks a resting hull on whatever waves reach it. One under way would
    /// only be shaken by its own.
    pub fn ride(&mut self, waves: &Ripples, dt: f32) {
        if !self.kind.is_boat() {
            return;
        }
        let calm = (1.0 - self.speed.abs() / 2.0).max(0.0);
        let at = |forward: f32, right: f32| {
            let p = self.place(Vec3::new(forward, 0.0, right));
            waves.height_at(p.x, p.z)
        };
        let (bow, stern, left, right) = (at(1.0, 0.0), at(-1.0, 0.0), at(0.0, -0.8), at(0.0, 0.8));
        let ease = (dt * 4.0).min(1.0) * calm;
        self.pitch += ((bow - stern) * 0.9).clamp(-0.12, 0.12) * ease;
        self.roll += ((left - right) * 0.9).clamp(-0.12, 0.12) * ease;
        self.rise += (bow + stern + left + right) * 1.5 * dt * calm;
    }

    /// Bows up under way, leaning in the turns and rocking when still.
    fn lean(&mut self, gain: f32, afloat: bool, dt: f32) {
        let (mut pitch, mut roll) = (0.0, 0.0);
        if afloat {
            let size = if self.kind == Craft::Built { 0.35 } else { 1.0 };
            pitch = (gain * 0.018 + (self.speed / 11.0).max(0.0) * 0.07 + (self.age * 1.3).sin() * 0.02) * size;
            roll = (self.turning * self.speed * 0.018 + (self.age * 1.9).sin() * 0.025) * size;
        }
        let ease = (dt * 6.0).min(1.0);
        self.pitch += (pitch.clamp(-0.12, 0.16) - self.pitch) * ease;
        self.roll += (roll.clamp(-0.16, 0.16) - self.roll) * ease;
    }

    /// Leaves a wake behind, or rings while it sits.
    fn wash(&mut self, moved: f32, dt: f32, splashes: &mut Vec<Splash>, terrain: &impl Terrain) {
        let (half, _) = self.size();
        let still = self.speed.abs() < 0.6;
        self.wake += if still { dt * 0.25 } else { moved };
        if self.wake < 0.45 {
            return;
        }
        self.wake = 0.0;
        if still {
            splashes.push(Splash::new(SplashKind::Ring, self.position, half, terrain));
            return;
        }
        let stern = self.place(Vec3::new(-self.speed.signum() * (half + 0.15), 0.1, 0.0));
        let strength = (self.speed.abs() / 7.0).min(1.5);
        splashes.push(Splash::new(SplashKind::Wake, stern, strength, terrain));
        if self.revs > 0.5 {
            splashes.push(Splash::new(SplashKind::Churn, stern, self.revs, terrain));
        }
    }

    fn floating(&self, terrain: &impl Terrain) -> bool {
        match self.kind {
            Craft::Boat | Craft::Motorboat => {
                surface_at(self.position + Vec3::Y * 0.15, terrain).is_some_and(|s| self.position.y < s + 0.05)
            }
            Craft::Built => built::afloat(self, terrain),
            Craft::Cart | Craft::Balloon => false,
        }
    }

    /// A long drop onto hard ground cracks it.
    fn land(&mut self, wet: bool) {
        if self.grounded || wet {
            let fallen = self.fall_peak - self.position.y;
            if !wet && fallen > 3.0 && !matches!(self.kind, Craft::Built | Craft::Balloon) {
                self.health = (self.health - (fallen - 3.0) * 2.0).max(0.0);
            }
            self.fall_peak = self.position.y;
        } else {
            self.fall_peak = self.fall_peak.max(self.position.y);
        }
    }

    fn collides(&self, position: Vec3, yaw: f32, terrain: &impl Terrain) -> bool {
        let solid = |lo: Vec3, hi: Vec3| {
            let (lo, hi) = (lo.floor().as_ivec3(), hi.floor().as_ivec3());
            (lo.y..=hi.y)
                .any(|y| (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| terrain.block(IVec3::new(x, y, z)).is_solid())))
        };
        if self.kind == Craft::Built {
            let turn = Mat3::from_rotation_y(-yaw);
            return self.parts.iter().any(|part| {
                let centre = position + turn * part.at;
                let half = Vec3::new(0.42, 0.48, 0.42);
                solid(centre - half, centre + half.with_y(0.45))
            });
        }
        let (half, height) = self.size();
        solid(position - Vec3::new(half, 0.0, half), position + Vec3::new(half, height, half))
    }
}
