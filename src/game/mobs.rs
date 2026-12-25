//! Animals: pigs, cows, deer and rabbits on grass, fish in water, and bears
//! and rabbits on snow. They wander near the player and are not saved.

use glam::{IVec3, Vec3};

use crate::game::Terrain;
use crate::game::climate::pricked;
use crate::noise;
use crate::world::block::Block;
use crate::world::chunk::{HEIGHT, SEA_LEVEL};
use crate::world::worldgen::Biome;

const GRAVITY: f32 = 24.0;
const JUMP: f32 = 7.6;
/// Animals appear between these distances from the player and vanish past the last.
const SPAWN_NEAR: f32 = 12.0;
const SPAWN_FAR: f32 = 48.0;
const DESPAWN: f32 = 72.0;
const BLOW: f32 = 4.0;
const BEAR_BITE: f32 = 4.0;
/// Length of the fall-over before a dead animal vanishes.
pub const DEATH_SECONDS: f32 = 1.4;
/// Furthest a leg swings from upright, in radians.
pub const LEG_SWING: f32 = 0.55;
/// How far a gunshot is heard, how long animals keep running from it and how
/// long none come back.
const BANG_CARRIES: f32 = 48.0;
const BANG_FLIGHT: f32 = 20.0;
const BANG_QUIET: f32 = 90.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Pig,
    Cow,
    Fish,
    Bear,
    Deer,
    Rabbit,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Pig, Kind::Cow, Kind::Fish, Kind::Bear, Kind::Deer, Kind::Rabbit];

    /// The animal that hatches from `egg`.
    pub fn of_egg(egg: Block) -> Option<Kind> {
        match egg {
            Block::PigEgg => Some(Kind::Pig),
            Block::CowEgg => Some(Kind::Cow),
            Block::BearEgg => Some(Kind::Bear),
            Block::FishEgg => Some(Kind::Fish),
            Block::DeerEgg => Some(Kind::Deer),
            Block::RabbitEgg => Some(Kind::Rabbit),
            _ => None,
        }
    }

    /// Half width and height of the collision box.
    pub fn size(self) -> (f32, f32) {
        match self {
            Kind::Pig => (0.4, 0.9),
            Kind::Cow => (0.45, 1.3),
            Kind::Fish => (0.22, 0.3),
            Kind::Bear => (0.6, 1.35),
            Kind::Deer => (0.4, 1.3),
            Kind::Rabbit => (0.22, 0.45),
        }
    }

    pub fn leg(self) -> f32 {
        match self {
            Kind::Pig => 0.32,
            Kind::Cow => 0.52,
            Kind::Bear => 0.5,
            Kind::Fish => 0.2,
            Kind::Deer => 0.62,
            Kind::Rabbit => 0.14,
        }
    }

    fn health(self) -> f32 {
        match self {
            Kind::Pig | Kind::Cow => 10.0,
            Kind::Fish | Kind::Rabbit => 3.0,
            Kind::Bear => 30.0,
            Kind::Deer => 12.0,
        }
    }

    fn speed(self) -> f32 {
        match self {
            Kind::Pig => 1.4,
            Kind::Cow => 1.2,
            Kind::Fish => 1.8,
            Kind::Bear => 1.6,
            Kind::Deer => 1.6,
            Kind::Rabbit => 1.5,
        }
    }

    /// How many times faster it goes when running for its life.
    fn bolt(self) -> f32 {
        match self {
            Kind::Deer => 3.6,
            Kind::Rabbit => 3.4,
            _ => 2.2,
        }
    }

    /// How easily the player's movements scare it off; 0 for tame or bold ones.
    fn wariness(self) -> f32 {
        match self {
            Kind::Deer => 1.0,
            Kind::Rabbit => 0.7,
            _ => 0.0,
        }
    }

    /// The most hides one leaves; 0 for none.
    pub fn hides(self) -> u32 {
        match self {
            Kind::Cow | Kind::Deer => 2,
            Kind::Bear => 3,
            _ => 0,
        }
    }

    fn limit(self) -> usize {
        match self {
            Kind::Pig | Kind::Cow => 5,
            Kind::Fish => 10,
            Kind::Bear | Kind::Deer => 3,
            Kind::Rabbit => 4,
        }
    }

    /// The meat one leaves, and how many pieces at most.
    pub fn meat(self) -> (Block, u32) {
        match self {
            Kind::Pig => (Block::Porkchop, 3),
            Kind::Cow => (Block::Beef, 3),
            Kind::Fish => (Block::RawFish, 1),
            Kind::Bear => (Block::BearMeat, 3),
            Kind::Deer => (Block::Venison, 3),
            Kind::Rabbit => (Block::RabbitMeat, 1),
        }
    }

    /// Colour of the bits that fly off when one dies.
    pub fn color(self) -> [u8; 3] {
        match self {
            Kind::Pig => [236, 150, 160],
            Kind::Cow => [112, 76, 56],
            Kind::Fish => [240, 140, 60],
            Kind::Bear => [236, 238, 232],
            Kind::Deer => [166, 118, 76],
            Kind::Rabbit => [176, 160, 140],
        }
    }
}

pub struct Mob {
    pub kind: Kind,
    /// Centre of the feet.
    pub position: Vec3,
    pub yaw: f32,
    pub health: f32,
    /// Where it is turning to; `yaw` follows smoothly.
    pub heading: f32,
    /// How much the legs are swinging, 0..1.
    pub gait: f32,
    pub head_yaw: f32,
    pub head_pitch: f32,
    glance: (f32, f32),
    /// Seconds since it was killed.
    pub dying: Option<f32>,
    avoid_wait: f32,
    /// Distance-driven angle for leg and tail motion.
    pub walk: f32,
    /// Time left showing the red tint after a blow.
    pub hurt: f32,
    velocity: Vec3,
    moving: bool,
    think: f32,
    /// Time left running from the player, or chasing them.
    scared: f32,
    angry: f32,
    bite_wait: f32,
    on_ground: bool,
    harm_wait: f32,
    /// Highest point since last standing, for fall damage.
    fall_peak: f32,
}

impl Mob {
    pub fn new(kind: Kind, position: Vec3) -> Self {
        Self {
            kind,
            position,
            yaw: 0.0,
            heading: 0.0,
            gait: 0.0,
            head_yaw: 0.0,
            head_pitch: 0.0,
            glance: (0.0, 0.0),
            dying: None,
            avoid_wait: 0.0,
            health: kind.health(),
            walk: 0.0,
            hurt: 0.0,
            velocity: Vec3::ZERO,
            moving: false,
            think: 0.0,
            scared: 0.0,
            angry: 0.0,
            bite_wait: 0.0,
            on_ground: false,
            harm_wait: 0.0,
            fall_peak: position.y,
        }
    }

    pub fn forward(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin())
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        let (half, height) = self.kind.size();
        (self.position - Vec3::new(half, 0.0, half), self.position + Vec3::new(half, height, half))
    }
}

fn collides(kind: Kind, position: Vec3, terrain: &impl Terrain) -> bool {
    let (half, height) = kind.size();
    let lo = (position - Vec3::new(half, 0.0, half)).floor().as_ivec3();
    let hi = (position + Vec3::new(half, height, half)).floor().as_ivec3();
    (lo.y..=hi.y).any(|y| (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| terrain.block(IVec3::new(x, y, z)).is_solid())))
}

fn water_at(p: Vec3, terrain: &impl Terrain) -> bool {
    terrain.block(p.floor().as_ivec3()).is_water()
}

/// Distance along a ray to a box, if it is hit.
pub fn ray_box(origin: Vec3, direction: Vec3, lo: Vec3, hi: Vec3) -> Option<f32> {
    let inverse = direction.recip();
    let (a, b) = ((lo - origin) * inverse, (hi - origin) * inverse);
    let enter = a.min(b).max_element().max(0.0);
    let leave = a.max(b).min_element();
    (enter <= leave).then_some(enter)
}

/// Where an animal of this kind could appear in one column.
fn spot(kind: Kind, x: i32, z: i32, terrain: &impl Terrain) -> Option<Vec3> {
    let biome = terrain.biome(x, z)?;
    let block = |y: i32| terrain.block(IVec3::new(x, y, z));
    let centre = |y: i32| Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
    if kind == Kind::Fish {
        let y = SEA_LEVEL - 1;
        return (block(y).is_water() && block(y - 1).is_water()).then(|| centre(y - 1));
    }
    let ground = (1..HEIGHT - 3).rev().find(|&y| {
        let b = block(y);
        b != Block::Air && !b.needs_support()
    })?;
    let grass = |also: Biome| {
        let turf = matches!(block(ground), Block::Grass | Block::DryGrass);
        let green = matches!(
            biome,
            Biome::Plains
                | Biome::Forest
                | Biome::Taiga
                | Biome::AutumnWood
                | Biome::Meadow
                | Biome::Savanna
                | Biome::Jungle
                | Biome::Swamp
        );
        turf && (green || biome == also)
    };
    let snow = block(ground) == Block::Snow && matches!(biome, Biome::Snowfield | Biome::Mountains);
    let fits = match kind {
        Kind::Pig | Kind::Cow => grass(Biome::Plains),
        Kind::Deer => grass(Biome::Mountains),
        Kind::Rabbit => grass(Biome::Plains) || snow,
        _ => snow,
    };
    let at = centre(ground + 1);
    (fits && !collides(kind, at, terrain)).then_some(at)
}

#[derive(Default)]
pub struct Mobs {
    pub list: Vec<Mob>,
    /// Kind and position of animals killed since last drained, for effects.
    pub died: Vec<(Kind, Vec3)>,
    /// The same deaths, for the meat they leave.
    pub loot: Vec<(Kind, Vec3)>,
    /// Animals that made a noise since last drained.
    pub calls: Vec<(Kind, Vec3)>,
    /// How far the player's movements carry this moment, for the wary ones.
    pub stir: f32,
    /// Places a gunshot has emptied, with the time each stays so.
    quiet: Vec<(Vec3, f32)>,
    spawn_wait: f32,
    rolls: u64,
}

impl Mobs {
    /// A number in 0..1 from a fixed sequence.
    fn roll(&mut self) -> f32 {
        self.rolls += 1;
        (noise::hash(self.rolls, 17, 29, 43) % 10_000) as f32 / 10_000.0
    }

    fn spawn(&mut self, player: Vec3, terrain: &impl Terrain) {
        for _ in 0..12 {
            let kind = Kind::ALL[(self.roll() * Kind::ALL.len() as f32) as usize % Kind::ALL.len()];
            if self.list.iter().filter(|m| m.kind == kind).count() >= kind.limit() {
                continue;
            }
            let angle = self.roll() * std::f32::consts::TAU;
            let distance = SPAWN_NEAR + self.roll() * (SPAWN_FAR - SPAWN_NEAR);
            let x = (player.x + angle.cos() * distance).floor() as i32;
            let z = (player.z + angle.sin() * distance).floor() as i32;
            let near = |&(at, _): &(Vec3, f32)| (at.x - x as f32).hypot(at.z - z as f32) < BANG_CARRIES;
            if !terrain.loaded(IVec3::new(x, 0, z)) || self.quiet.iter().any(near) {
                continue;
            }
            // Bears keep away from where people live.
            if kind == Kind::Bear && terrain.villages(x, z, 40).iter().any(|v| v.covers(x, z, 24)) {
                continue;
            }
            if let Some(at) = spot(kind, x, z, terrain) {
                let mut mob = Mob::new(kind, at);
                mob.yaw = self.roll() * std::f32::consts::TAU;
                mob.heading = mob.yaw;
                self.list.push(mob);
            }
        }
    }

    /// Moves every animal and returns the damage done to the player.
    pub fn update(&mut self, dt: f32, terrain: &impl Terrain, player: Vec3, survival: bool) -> f32 {
        self.quiet.retain_mut(|(_, left)| {
            *left -= dt;
            *left > 0.0
        });
        self.spawn_wait -= dt;
        if self.spawn_wait <= 0.0 {
            self.spawn_wait = 0.5;
            self.spawn(player, terrain);
        }
        self.list.retain(|m| m.position.distance(player) < DESPAWN && m.position.y > -10.0);

        let mut damage = 0.0;
        for i in 0..self.list.len() {
            let [turn, choice, time, look] = std::array::from_fn(|_| self.roll());
            let mob = &mut self.list[i];
            if !terrain.loaded(mob.position.floor().as_ivec3()) {
                continue;
            }
            mob.hurt = (mob.hurt - dt).max(0.0);
            mob.scared = (mob.scared - dt).max(0.0);
            mob.angry = (mob.angry - dt).max(0.0);
            mob.bite_wait = (mob.bite_wait - dt).max(0.0);
            mob.avoid_wait = (mob.avoid_wait - dt).max(0.0);
            mob.harm_wait = (mob.harm_wait - dt).max(0.0);
            if let Some(age) = &mut mob.dying {
                *age += dt;
                if mob.kind != Kind::Fish {
                    walk(mob, 0.0, dt, terrain);
                }
                continue;
            }

            let harm = suffer(mob, terrain);
            if harm > 0.0 {
                self.calls.push((mob.kind, mob.position));
                wound(mob, harm);
                if mob.dying.is_some() {
                    continue;
                }
                mob.scared = mob.scared.max(2.0);
            }

            // About one call every quarter of a minute from each animal.
            if mob.kind != Kind::Fish && choice < dt / 15.0 {
                self.calls.push((mob.kind, mob.position));
            }
            mob.think -= dt;
            if mob.think <= 0.0 {
                mob.think = 2.0 + time * 3.5;
                mob.moving = mob.kind == Kind::Fish || choice < 0.55;
                if mob.moving {
                    mob.heading = turn * std::f32::consts::TAU;
                    mob.glance = (0.0, 0.0);
                } else {
                    // Standing still: look about, or put the head down to graze.
                    let graze = mob.kind != Kind::Bear && look < 0.5;
                    mob.glance = if graze { (0.0, -0.75) } else { ((turn - 0.5) * 1.4, (time - 0.5) * 0.4) };
                }
            }

            let away = mob.position - player;
            if away.length() < self.stir * mob.kind.wariness() {
                mob.scared = mob.scared.max(2.5);
            }
            let mut speed = if mob.moving { mob.kind.speed() } else { 0.0 };
            if mob.scared > 0.0 {
                mob.heading = away.z.atan2(away.x);
                mob.glance = (0.0, 0.0);
                speed = mob.kind.speed() * mob.kind.bolt();
            }
            if mob.angry > 0.0 && survival {
                mob.heading = (-away.z).atan2(-away.x);
                mob.glance = (0.0, 0.0);
                let close = away.x.hypot(away.z) < 1.7 && away.y.abs() < 2.0;
                speed = if close { 0.0 } else { 3.6 };
                if close && mob.bite_wait <= 0.0 {
                    mob.bite_wait = 1.2;
                    damage += BEAR_BITE;
                }
            }

            let ease = (dt * 6.0).min(1.0);
            mob.head_yaw += (mob.glance.0 - mob.head_yaw) * ease * 0.6;
            mob.head_pitch += (mob.glance.1 - mob.head_pitch) * ease * 0.6;
            if mob.kind == Kind::Fish {
                swim(mob, speed, dt, terrain);
            } else {
                walk(mob, speed, dt, terrain);
            }
        }

        let (died, loot) = (&mut self.died, &mut self.loot);
        self.list.retain(|m| {
            let gone = m.dying.is_some_and(|age| age >= DEATH_SECONDS);
            if gone {
                died.push((m.kind, m.position));
                loot.push((m.kind, m.position));
            }
            !gone
        });
        damage
    }

    /// The nearest living animal along a ray: its index and distance.
    pub fn raycast(&self, origin: Vec3, direction: Vec3, reach: f32) -> Option<(usize, f32)> {
        self.list
            .iter()
            .enumerate()
            .filter(|(_, m)| m.dying.is_none())
            .filter_map(|(i, m)| {
                let (lo, hi) = m.bounds();
                ray_box(origin, direction, lo, hi).map(|d| (i, d))
            })
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Hits an animal from `from`: bears fight back, the others run.
    pub fn strike(&mut self, index: usize, from: Vec3) {
        self.harm(index, from, BLOW, 1.0);
    }

    /// An arrow or ball arriving. True if it felled an unhurt animal at once.
    pub fn shoot(&mut self, index: usize, from: Vec3, damage: f32) -> bool {
        let whole = self.list[index].health >= self.list[index].kind.health();
        self.harm(index, from, damage, 0.4) && whole
    }

    /// Wounds an animal and throws it back; true if that killed it.
    fn harm(&mut self, index: usize, from: Vec3, damage: f32, shove: f32) -> bool {
        let mob = &mut self.list[index];
        if mob.dying.is_some() {
            return false;
        }
        self.calls.push((mob.kind, mob.position));
        if mob.kind == Kind::Bear {
            mob.angry = 10.0;
        } else {
            mob.scared = mob.scared.max(4.0);
        }
        let push = (mob.position - from).with_y(0.0).normalize_or_zero();
        mob.velocity = (push * 5.0 + Vec3::Y * 4.0) * shove;
        mob.on_ground = false;
        wound(mob, damage);
        mob.dying.is_some()
    }

    /// Startles everything on land within `reach` of a noise for a while.
    pub fn startle(&mut self, at: Vec3, reach: f32, seconds: f32) {
        for mob in &mut self.list {
            if mob.kind != Kind::Fish && mob.angry == 0.0 && mob.position.distance(at) < reach {
                mob.scared = mob.scared.max(seconds);
            }
        }
    }

    /// A gunshot: game runs, and stays away from there for a while.
    pub fn bang(&mut self, at: Vec3) {
        self.startle(at, BANG_CARRIES, BANG_FLIGHT);
        self.quiet.push((at, BANG_QUIET));
    }
}

/// What the surroundings are doing to an animal right now.
fn suffer(mob: &mut Mob, terrain: &impl Terrain) -> f32 {
    let (half, height) = mob.kind.size();
    let cell = |up: f32| terrain.block((mob.position + Vec3::Y * up).floor().as_ivec3());
    let soft = cell(0.1).is_liquid() || mob.kind == Kind::Fish;
    let mut fallen = 0.0;
    if soft || mob.on_ground {
        fallen = if soft { 0.0 } else { mob.fall_peak - mob.position.y };
        mob.fall_peak = mob.position.y;
    } else {
        mob.fall_peak = mob.fall_peak.max(mob.position.y);
    }
    let mut harm = (fallen - 3.0).floor().max(0.0);

    if mob.harm_wait == 0.0 {
        let steady = if cell(0.1).is_lava() || cell(height * 0.5).is_lava() {
            4.0
        } else if cell(height * 0.8).is_opaque() {
            2.0
        } else if (mob.kind == Kind::Fish && !cell(0.15).is_water()) || pricked(terrain, mob.position, half, height) {
            1.0
        } else {
            0.0
        };
        if steady > 0.0 {
            mob.harm_wait = 0.6;
            harm += steady;
        }
    }
    harm
}

fn wound(mob: &mut Mob, amount: f32) {
    mob.health -= amount;
    mob.hurt = 0.35;
    if mob.health <= 0.0 {
        mob.dying = Some(0.0);
        mob.scared = 0.0;
        mob.angry = 0.0;
    }
}

/// Turns toward the wanted heading at no more than `rate` radians a second,
/// returning how far there still is to go.
fn steer(mob: &mut Mob, rate: f32, dt: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let off = (mob.heading - mob.yaw + PI).rem_euclid(TAU) - PI;
    let step = off.clamp(-rate * dt, rate * dt);
    mob.yaw = (mob.yaw + step).rem_euclid(TAU);
    off - step
}

fn walk(mob: &mut Mob, speed: f32, dt: f32, terrain: &impl Terrain) {
    let height = mob.kind.size().1;
    let wet = water_at(mob.position + Vec3::Y * 0.2, terrain);
    let hurried = mob.scared > 0.0 || mob.angry > 0.0;
    let off = steer(mob, if hurried { 7.0 } else { 2.8 }, dt);
    // Turn on the spot before setting off the other way.
    let mut speed = speed * off.cos().max(0.0);

    // Do not stroll into water.
    let ahead = mob.position + mob.forward() * (mob.kind.size().0 + 0.6);
    let below = terrain.block((ahead - Vec3::Y * 0.5).floor().as_ivec3());
    let burning = terrain.block(mob.position.floor().as_ivec3()).is_lava();
    if !wet && speed > 0.0 && mob.scared == 0.0 && (below.is_water() || below.is_lava()) {
        speed = 0.0;
        if mob.avoid_wait == 0.0 {
            mob.avoid_wait = 2.5;
            mob.heading = mob.yaw + std::f32::consts::PI;
            mob.think = mob.think.max(2.5);
        }
    }

    // A rabbit covers ground in the air and all but stops between hops.
    let surge = if mob.kind == Kind::Rabbit && !wet { 0.25 + mob.walk.sin().abs() * 1.2 } else { 1.0 };
    let want = mob.forward() * speed * surge * if wet { 0.7 } else { 1.0 };
    // A blow throws the animal; its own legs take over as that wears off.
    if mob.hurt <= 0.2 {
        let grip = (dt * 10.0).min(1.0);
        mob.velocity.x += (want.x - mob.velocity.x) * grip;
        mob.velocity.z += (want.z - mob.velocity.z) * grip;
    }
    if wet && mob.velocity.y < 3.0 {
        // Float with the back out of the water, settling gently.
        let sunk = water_at(mob.position + Vec3::Y * height * 0.55, terrain);
        let target = if sunk { 0.9 } else { -0.25 };
        mob.velocity.y += (target - mob.velocity.y) * (dt * 5.0).min(1.0);
    } else {
        mob.velocity.y = (mob.velocity.y - GRAVITY * dt).max(if burning { -1.0 } else { -30.0 });
    }

    let before = mob.position;
    let mut blocked = false;
    for axis in [0, 2, 1] {
        let mut next = mob.position;
        next[axis] += mob.velocity[axis] * dt;
        if !collides(mob.kind, next, terrain) {
            mob.position = next;
            if axis == 1 {
                mob.on_ground = false;
            }
        } else if axis == 1 {
            if mob.velocity.y < 0.0 {
                mob.on_ground = true;
                // Settle flush on the block below.
                let floor = next.y.floor() + 1.0;
                if floor <= mob.position.y && !collides(mob.kind, mob.position.with_y(floor), terrain) {
                    mob.position.y = floor;
                }
            }
            mob.velocity.y = 0.0;
        } else {
            blocked = true;
        }
    }
    if blocked && speed > 0.0 && (mob.on_ground || wet) {
        mob.velocity.y = JUMP;
        mob.on_ground = false;
    }

    // The legs follow the ground actually covered, so the feet do not slide.
    let moved = (mob.position - before).with_y(0.0).length();
    let pace = if wet { 0.5 } else { (moved / dt.max(1e-4) / mob.kind.speed()).min(1.0) };
    mob.gait += (pace - mob.gait) * (dt * 8.0).min(1.0);
    let step = match mob.kind {
        // One whole hop, longer at a run.
        Kind::Rabbit => {
            if hurried {
                1.5
            } else {
                0.8
            }
        }
        _ => 2.0 * mob.kind.leg() * LEG_SWING.sin(),
    };
    mob.walk += if wet { dt * 3.5 } else { moved * std::f32::consts::PI / step };
}

fn swim(mob: &mut Mob, speed: f32, dt: f32, terrain: &impl Terrain) {
    mob.walk += (speed * 4.0 + 3.0) * dt;
    if !water_at(mob.position + Vec3::Y * 0.15, terrain) {
        // Stranded or thrown clear: drop back.
        mob.velocity.y -= GRAVITY * dt;
        let next = mob.position + Vec3::Y * mob.velocity.y * dt;
        if collides(mob.kind, next, terrain) {
            mob.velocity.y = 3.0;
        } else {
            mob.position = next;
        }
        return;
    }
    mob.velocity = Vec3::ZERO;
    let off = steer(mob, 3.0, dt);
    let rise = (mob.walk * 0.21).sin() * 0.3;
    let next = mob.position + (mob.forward() * speed * off.cos().max(0.2) + Vec3::Y * rise) * dt;
    let nose = next + mob.forward() * 0.6 + Vec3::Y * 0.15;
    if water_at(nose, terrain) && !collides(mob.kind, next, terrain) {
        mob.position = next;
    } else if mob.avoid_wait == 0.0 {
        // Pick one new way and finish turning before choosing again.
        mob.avoid_wait = 1.2;
        mob.heading = mob.yaw + 2.4;
        mob.think = mob.think.max(1.5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Ground up to y = 59: grass, or snow where the biome is snowy. Water
    /// replaces it for negative x.
    struct Land(Biome, HashMap<IVec3, Block>);

    impl Terrain for Land {
        fn block(&self, p: IVec3) -> Block {
            let ground = if self.0 == Biome::Snowfield { Block::Snow } else { Block::Grass };
            self.1.get(&p).copied().unwrap_or(if p.y >= 60 {
                Block::Air
            } else if p.x < 0 && p.y > 40 && p.y <= SEA_LEVEL {
                Block::Water
            } else if p.y == 59 {
                ground
            } else {
                Block::Stone
            })
        }

        fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
            self.1.extend(changes.iter().copied());
            changes.len()
        }

        fn biome(&self, _x: i32, _z: i32) -> Option<Biome> {
            Some(self.0)
        }
    }

    fn after(terrain: &Land, seconds: u32) -> Mobs {
        let mut mobs = Mobs::default();
        for _ in 0..seconds * 30 {
            mobs.update(1.0 / 30.0, terrain, Vec3::new(20.0, 60.0, 0.0), true);
        }
        mobs
    }

    #[test]
    fn each_animal_appears_where_it_belongs() {
        for (biome, land) in [
            (Biome::Plains, &[Kind::Pig, Kind::Cow, Kind::Deer, Kind::Rabbit][..]),
            (Biome::Snowfield, &[Kind::Bear, Kind::Rabbit][..]),
        ] {
            let mobs = after(&Land(biome, HashMap::new()), 30);
            for &kind in land {
                assert!(mobs.list.iter().any(|m| m.kind == kind), "{biome:?} has no {kind:?}");
            }
            for m in &mobs.list {
                assert!(land.contains(&m.kind) || m.kind == Kind::Fish, "{:?} in {biome:?}", m.kind);
                // Fish stay in water; the rest do not sink into the ground.
                if m.kind == Kind::Fish {
                    assert!(m.position.x < 0.0 && m.position.y < 52.0, "{}", m.position);
                } else {
                    assert!(m.position.y >= 40.0, "{:?} {}", m.kind, m.position);
                }
            }
        }
    }

    #[test]
    fn animals_turn_smoothly_even_in_water() {
        let terrain = Land(Biome::Plains, HashMap::new());
        // A pig dropped in the water beside the shore, and a fish.
        let mut mobs = Mobs { spawn_wait: 1e9, ..Default::default() };
        mobs.list.push(Mob::new(Kind::Pig, Vec3::new(-1.5, 49.0, 0.5)));
        mobs.list.push(Mob::new(Kind::Fish, Vec3::new(-1.0, 47.0, 0.5)));
        let dt = 1.0 / 60.0;
        for _ in 0..1200 {
            let before: Vec<f32> = mobs.list.iter().map(|m| m.yaw).collect();
            mobs.update(dt, &terrain, Vec3::new(8.0, 60.0, 0.5), true);
            for (m, old) in mobs.list.iter().zip(before) {
                let turned = (m.yaw - old).abs();
                let turned = turned.min(std::f32::consts::TAU - turned);
                assert!(turned <= 7.0 * dt + 1e-4, "{:?} spun {turned}", m.kind);
            }
        }
    }

    #[test]
    fn hits_hurt_and_only_the_bear_bites_back() {
        let terrain = Land(Biome::Snowfield, HashMap::new());
        let player = Vec3::new(10.0, 60.0, 0.5);
        let mut mobs = Mobs { spawn_wait: 1e9, ..Default::default() };
        mobs.list.push(Mob::new(Kind::Bear, Vec3::new(11.5, 60.0, 0.5)));
        let update = |mobs: &mut Mobs, survival| {
            (0..60).map(|_| mobs.update(1.0 / 30.0, &terrain, player, survival)).sum::<f32>()
        };
        mobs.list[0].moving = false;
        mobs.list[0].think = 1e9;
        assert_eq!(update(&mut mobs, true), 0.0, "a calm bear leaves the player alone");

        mobs.list[0].position = Vec3::new(11.5, 60.0, 0.5);
        let eye = player + Vec3::Y * 0.8;
        let (index, _) = mobs.raycast(eye, Vec3::X, 5.0).expect("bear in reach");
        mobs.strike(index, player);
        assert!(update(&mut mobs, true) >= BEAR_BITE);

        for _ in 0..8 {
            if !mobs.list.is_empty() {
                mobs.strike(0, player);
            }
        }
        assert!(mobs.list[0].dying.is_some() && mobs.raycast(eye, Vec3::X, 9.0).is_none(), "falls over first");
        for _ in 0..60 {
            mobs.update(1.0 / 30.0, &terrain, player, true);
        }
        assert!(mobs.list.is_empty());
        assert_eq!(mobs.died[0].0, Kind::Bear);
    }

    #[test]
    fn deer_hear_the_player_and_a_gunshot_clears_the_area() {
        let terrain = Land(Biome::Plains, HashMap::new());
        let player = Vec3::new(10.0, 60.0, 0.5);
        let mut mobs = Mobs { spawn_wait: 1e9, ..Default::default() };
        mobs.list.push(Mob::new(Kind::Deer, Vec3::new(18.0, 60.0, 0.5)));
        mobs.list.push(Mob::new(Kind::Cow, Vec3::new(10.0, 60.0, 30.5)));
        for (stir, runs) in [(3.0, false), (9.0, true)] {
            mobs.stir = stir;
            mobs.update(1.0 / 30.0, &terrain, player, true);
            assert_eq!(mobs.list[0].scared > 0.0, runs, "stir {stir}");
        }
        mobs.bang(player);
        assert!(mobs.list.iter().all(|m| m.scared >= BANG_FLIGHT - 0.1), "even the cow runs");
        mobs.list.clear();
        mobs.spawn_wait = 0.0;
        for _ in 0..600 {
            mobs.update(1.0 / 30.0, &terrain, player, true);
        }
        assert!(mobs.list.iter().all(|m| m.position.distance(player) > 30.0), "nothing comes near for a while");
    }

    #[test]
    fn lava_and_cactus_kill_animals() {
        for hazard in [Block::Lava, Block::Cactus] {
            let mut terrain = Land(Biome::Plains, HashMap::new());
            let at = IVec3::new(10, 60, 0);
            terrain.set_blocks(&[(at, hazard)]);
            let mut mobs = Mobs { spawn_wait: 1e9, ..Default::default() };
            // In the lava, or pressed against the cactus.
            let x = if hazard == Block::Lava { 10.5 } else { 9.6 };
            mobs.list.push(Mob::new(Kind::Pig, Vec3::new(x, 60.0, 0.5)));
            mobs.list[0].think = 1e9;
            for _ in 0..30 {
                mobs.update(1.0 / 30.0, &terrain, Vec3::new(20.0, 60.0, 0.0), true);
            }
            assert!(mobs.list.is_empty() || mobs.list[0].health < 10.0, "{hazard:?}");
        }
    }
}
