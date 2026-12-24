//! The ox cart and the rowing boat: where they are, what they carry and how
//! they move. Unlike animals they are saved with the world.

use glam::{IVec3, Vec3};

use super::mobs::ray_box;
use super::{Stack, Terrain};
use crate::world::block::Block;

/// Slots in the largest hold.
pub const CARGO: usize = 27;
const GRAVITY: f32 = 22.0;
/// Blocks a cow draws a cart on one mouthful.
pub const FODDER_REACH: f32 = 120.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Craft {
    Cart,
    Boat,
}

impl Craft {
    pub fn name(self) -> &'static str {
        match self {
            Craft::Cart => "Cart",
            Craft::Boat => "Rowing boat",
        }
    }

    /// What it is built as and packs back into.
    pub fn item(self) -> Block {
        match self {
            Craft::Cart => Block::Cart,
            Craft::Boat => Block::Boat,
        }
    }

    pub fn of(item: Block) -> Option<Craft> {
        match item {
            Block::Cart => Some(Craft::Cart),
            Block::Boat => Some(Craft::Boat),
            _ => None,
        }
    }

    /// Half width and height of the box it collides with.
    pub fn size(self) -> (f32, f32) {
        match self {
            Craft::Cart => (0.7, 1.1),
            Craft::Boat => (0.6, 0.6),
        }
    }

    /// Height of the seat above the bottom.
    pub fn seat(self) -> f32 {
        match self {
            Craft::Cart => 0.85,
            Craft::Boat => 0.35,
        }
    }

    pub fn holds(self) -> usize {
        match self {
            Craft::Cart => CARGO,
            Craft::Boat => 18,
        }
    }

    pub fn strength(self) -> f32 {
        match self {
            Craft::Cart => 20.0,
            Craft::Boat => 14.0,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Vehicle {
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
    pub speed: f32,
    /// Distance rolled or rowed, for wheels, oars and legs.
    pub travel: f32,
    /// Blows taken toward packing it up, and how long they are remembered.
    pub knocks: u8,
    pub knock_time: f32,
    rise: f32,
    grounded: bool,
    fall_peak: f32,
}

impl Vehicle {
    pub fn new(kind: Craft, position: Vec3, yaw: f32) -> Self {
        Self {
            kind,
            position,
            yaw,
            health: kind.strength(),
            ox: false,
            cargo: [None; CARGO],
            fodder: 0.0,
            speed: 0.0,
            travel: 0.0,
            knocks: 0,
            knock_time: 0.0,
            rise: 0.0,
            grounded: false,
            fall_peak: position.y,
        }
    }

    pub fn forward(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin())
    }

    pub fn loaded(&self) -> bool {
        self.cargo.iter().any(Option::is_some)
    }

    /// Distance along a ray to it, if the ray meets it.
    pub fn hit(&self, origin: Vec3, direction: Vec3) -> Option<f32> {
        let (half, height) = self.kind.size();
        let (lo, hi) = (Vec3::new(half, 0.0, half), Vec3::new(half, height, half));
        ray_box(origin, direction, self.position - lo, self.position + hi)
    }

    /// The fastest it can go here. `hungry` is a cow that has had no fodder.
    pub fn top_speed(&self, terrain: &impl Terrain, mud: bool, hungry: bool) -> f32 {
        if self.health <= 0.0 {
            return 0.0;
        }
        let at = |dy: f32| terrain.block((self.position + Vec3::Y * dy).floor().as_ivec3());
        match self.kind {
            Craft::Boat => {
                if at(0.1).is_water() || at(-0.2).is_water() {
                    6.5
                } else {
                    // Dragged over land.
                    0.8
                }
            }
            Craft::Cart => {
                // Without a cow in front it is pushed along.
                let pull = if self.ox && !hungry { 7.5 } else { 1.6 };
                pull * match at(-0.3) {
                    Block::Gravel | Block::Planks | Block::Sandstone => 1.25,
                    Block::Snow => 0.6,
                    Block::Dirt | Block::Grass if mud => 0.8,
                    _ => 1.0,
                }
            }
        }
    }

    /// Moves one step. `throttle` and `turn` run from -1 to 1 and `top` is
    /// the fastest it may go. Returns the distance covered over the ground.
    pub fn drive(&mut self, throttle: f32, turn: f32, top: f32, dt: f32, terrain: &impl Terrain) -> f32 {
        let water = |p: Vec3| terrain.block(p.floor().as_ivec3()).is_water();
        if self.health > 0.0 {
            self.yaw = (self.yaw + turn * 1.7 * dt).rem_euclid(std::f32::consts::TAU);
        }
        let target = throttle * top * if throttle < 0.0 { 0.4 } else { 1.0 };
        self.speed += (target - self.speed) * (dt * 2.5).min(1.0);

        let floats = self.kind == Craft::Boat;
        let afloat = floats && water(self.position - Vec3::Y * 0.05);
        if floats && water(self.position + Vec3::Y * 0.25) {
            self.rise = 1.5;
        } else if afloat {
            self.rise = 0.0;
        } else {
            self.rise = (self.rise - GRAVITY * dt).max(-20.0);
        }
        let next = self.position + Vec3::Y * self.rise * dt;
        if self.collides(next, terrain) {
            if self.rise < 0.0 {
                self.grounded = true;
                let floor = next.y.floor() + 1.0;
                if floor <= self.position.y && !self.collides(self.position.with_y(floor), terrain) {
                    self.position.y = floor;
                }
            }
            self.rise = 0.0;
        } else {
            if self.rise < 0.0 {
                self.grounded = false;
            }
            self.position = next;
        }
        self.land(water(self.position));

        let before = self.position;
        let step = self.forward() * self.speed * dt;
        for part in [Vec3::new(step.x, 0.0, 0.0), Vec3::new(0.0, 0.0, step.z)] {
            let next = self.position + part;
            let drowned = self.kind == Craft::Cart && water(next + Vec3::Y * 0.6);
            if drowned {
                self.speed = 0.0;
            } else if !self.collides(next, terrain) {
                self.position = next;
            } else if (self.grounded || afloat) && !self.collides(next + Vec3::Y * 1.02, terrain) {
                // Wheels and keels ride up a step of one block.
                self.position = next + Vec3::Y * 1.02;
            } else {
                self.speed *= 0.5;
            }
        }
        let moved = (self.position - before).with_y(0.0).length();
        self.travel += moved * self.speed.signum();
        moved
    }

    /// A long drop onto hard ground cracks it.
    fn land(&mut self, wet: bool) {
        if self.grounded || wet {
            let fallen = self.fall_peak - self.position.y;
            if !wet && fallen > 3.0 {
                self.health = (self.health - (fallen - 3.0) * 2.0).max(0.0);
            }
            self.fall_peak = self.position.y;
        } else {
            self.fall_peak = self.fall_peak.max(self.position.y);
        }
    }

    fn collides(&self, position: Vec3, terrain: &impl Terrain) -> bool {
        let (half, height) = self.kind.size();
        let lo = (position - Vec3::new(half, 0.0, half)).floor().as_ivec3();
        let hi = (position + Vec3::new(half, height, half)).floor().as_ivec3();
        (lo.y..=hi.y)
            .any(|y| (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| terrain.block(IVec3::new(x, y, z)).is_solid())))
    }
}
