//! The bandits of the camps. They are not saved: a camp fills again until it
//! has once been cleared.

use std::collections::HashSet;

use glam::{IVec3, Vec3};

use super::mobs::ray_box;
use super::session::Arrow;
use super::terrain::raycast_until;
use super::{Person, Terrain, fresh_id};
use crate::noise::hash;
use crate::world::block::Block;
use crate::world::camp::{Camp, WATCH};

/// How near the player must be for a camp to be manned, and how far away for
/// it to be forgotten.
const WAKE: f32 = 64.0;
const SLEEP: f32 = 100.0;
/// Half width and height of a bandit.
const SIZE: (f32, f32) = (0.3, 1.75);
pub const HEALTH: f32 = 20.0;
const PACE: f32 = 3.2;
/// How far they see someone upright, and someone creeping.
const SIGHT: f32 = 20.0;
const CREPT: f32 = 8.0;
/// How far from the fire they will give chase.
const LEASH: f32 = 30.0;
const KNIFE_HARM: f32 = 3.0;
const ARROW_HARM: f32 = 2.5;
const ARROW_SPEED: f32 = 24.0;
const ARROW_FALL: f32 = 16.0;
/// Raiders belong to no camp on the map; this marks them.
pub const RAIDERS: (i32, i32) = (i32::MIN, 0);
/// Where a bandit with nothing to do strolls to, from the fire.
const BEATS: [(i32, i32); 7] = [(0, 4), (-3, -2), (3, -2), (0, 7), (0, -3), (-3, 4), (3, 4)];

#[derive(Clone, Debug)]
pub struct Bandit {
    pub id: u32,
    pub camp: Camp,
    pub archer: bool,
    /// Centre of the feet.
    pub position: Vec3,
    pub yaw: f32,
    pub stride: f32,
    pub gait: f32,
    pub health: f32,
    /// Seconds left of the red flash, and since death.
    pub hurt: f32,
    pub dying: Option<f32>,
    /// Where they belong, and where they are strolling to.
    post: Vec3,
    beat: Vec3,
    idle: f32,
    /// Seconds they go on hunting after losing sight.
    alert: f32,
    wait: f32,
}

impl Bandit {
    /// One that another machine moves.
    pub fn told(id: u32, camp: Camp, archer: bool, position: Vec3) -> Self {
        Self {
            id,
            camp,
            archer,
            position,
            yaw: 0.0,
            stride: 0.0,
            gait: 0.0,
            health: HEALTH,
            hurt: 0.0,
            dying: None,
            post: position,
            beat: position,
            idle: 0.0,
            alert: 0.0,
            wait: 0.0,
        }
    }

    pub fn raider(&self) -> bool {
        self.camp.cell == RAIDERS
    }

    pub fn hit(&self, origin: Vec3, direction: Vec3) -> Option<f32> {
        let (half, height) = SIZE;
        let (lo, hi) = (Vec3::new(half, 0.0, half), Vec3::new(half, height, half));
        ray_box(origin, direction, self.position - lo, self.position + hi)
    }
}

/// What a moment of fighting did.
#[derive(Default)]
pub struct Blows {
    /// The hurt done to each person.
    pub harm: Vec<f32>,
    /// A bow was loosed, and from where.
    pub loosed: Vec<Vec3>,
}

#[derive(Default)]
pub struct Bandits {
    pub list: Vec<Bandit>,
    pub arrows: Vec<Arrow>,
    shots: u64,
}

impl Bandits {
    fn man(&mut self, camp: Camp) {
        for (at, archer) in WATCH {
            self.join(camp, (camp.centre + at).as_vec3() + Vec3::new(0.5, 0.0, 0.5), archer);
        }
    }

    fn join(&mut self, camp: Camp, post: Vec3, archer: bool) {
        self.list.push(Bandit {
            id: fresh_id(),
            camp,
            archer,
            position: post,
            yaw: 0.0,
            stride: 0.0,
            gait: 0.0,
            health: HEALTH,
            hurt: 0.0,
            dying: None,
            post,
            beat: post,
            idle: 1.0,
            alert: 0.0,
            wait: 1.0,
        });
    }

    /// Sends a band from `from` against `target`. The last is an archer.
    pub fn raid(&mut self, target: IVec3, from: &[Vec3]) {
        let camp = Camp { cell: RAIDERS, centre: target };
        for (i, &at) in from.iter().enumerate() {
            self.join(camp, at, i + 1 == from.len());
            // Straight for what they came to rob.
            let last = self.list.len() - 1;
            self.list[last].beat = (target.as_vec3() + Vec3::new(0.5, 1.0, 0.5)).with_y(at.y);
        }
    }

    /// Raiders back where they came from are away for good.
    pub fn escape(&mut self) {
        let home = |b: &Bandit| (b.post - b.position).with_y(0.0).length() < 1.0;
        self.list.retain(|b| !(b.raider() && b.dying.is_none() && home(b)));
    }

    /// Turns the raiders for home.
    pub fn flee(&mut self) {
        for b in self.list.iter_mut().filter(|b| b.raider()) {
            b.beat = b.post;
            b.alert = 0.0;
        }
    }

    /// The nearest living bandit a ray meets within `reach`.
    pub fn raycast(&self, origin: Vec3, direction: Vec3, reach: f32) -> Option<(usize, f32)> {
        self.list
            .iter()
            .enumerate()
            .filter(|(_, b)| b.dying.is_none())
            .filter_map(|(i, b)| b.hit(origin, direction).map(|d| (i, d)))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Wounds a bandit. Returns the camp if that was its last one standing.
    pub fn harm(&mut self, index: usize, damage: f32) -> Option<Camp> {
        let bandit = &mut self.list[index];
        if bandit.dying.is_some() {
            return None;
        }
        bandit.health -= damage;
        bandit.hurt = 0.25;
        let camp = bandit.camp;
        // A cry brings the others.
        for other in self.list.iter_mut().filter(|b| b.camp == camp) {
            other.alert = 12.0;
        }
        if self.list[index].health > 0.0 {
            return None;
        }
        self.list[index].dying = Some(0.0);
        self.list.iter().all(|b| b.camp != camp || b.dying.is_some()).then_some(camp)
    }

    /// Calms everyone, as when the player is carried off.
    pub fn calm(&mut self) {
        self.arrows.clear();
        for bandit in &mut self.list {
            bandit.alert = 0.0;
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        terrain: &impl Terrain,
        cleared: &HashSet<(i32, i32)>,
        people: &[Person],
    ) -> Blows {
        let mut blows = Blows { harm: vec![0.0; people.len()], loosed: Vec::new() };
        let far = |c: &Camp| {
            let flat = |p: &Person| (c.centre.as_vec3() - p.at).with_y(0.0).length();
            people.iter().map(flat).fold(f32::INFINITY, f32::min)
        };
        self.list.retain(|b| far(&b.camp) < SLEEP && b.dying.is_none_or(|t| t < 2.0));
        for camp in people.iter().flat_map(|p| terrain.camps(p.at.x as i32, p.at.z as i32, WAKE as i32)) {
            let manned = self.list.iter().any(|b| b.camp.cell == camp.cell);
            if !manned && !cleared.contains(&camp.cell) && far(&camp) < WAKE && terrain.loaded(camp.centre) {
                self.man(camp);
            }
        }

        for b in &mut self.list {
            b.hurt = (b.hurt - dt).max(0.0);
            if let Some(dead) = &mut b.dying {
                *dead += dt;
                continue;
            }
            if !terrain.loaded(b.position.floor().as_ivec3()) {
                continue;
            }
            // The nearest of those worth fighting, or else anyone.
            let fair = people.iter().any(|p| p.survival);
            let far = |p: &Person| p.at.distance_squared(b.position);
            let foe = people.iter().enumerate().filter(|(_, p)| p.survival || !fair);
            let Some((who, foe)) = foe.min_by(|x, y| far(x.1).total_cmp(&far(y.1))) else { continue };
            let (player, sneaking, hostile) = (foe.at, foe.sneaking, foe.survival);
            let eye = b.position + Vec3::Y * 1.5;
            let to = player + Vec3::Y * 1.2 - eye;
            let distance = to.length();
            let sight = if sneaking { CREPT } else { SIGHT };
            let sees = hostile
                && distance < sight.max(if b.alert > 0.0 { SIGHT * 1.5 } else { 0.0 })
                && raycast_until(eye, to / distance.max(0.01), distance, terrain, Block::is_solid).is_none();
            b.alert = if sees { 6.0 } else { (b.alert - dt).max(0.0) };
            b.wait -= dt;

            let home = (b.camp.centre.as_vec3() - player).with_y(0.0).length() < LEASH;
            let flat = (player - b.position).with_y(0.0).length();
            // The one in the tower stays up there.
            let perched = b.post.y > b.camp.centre.y as f32 + 3.0;
            let hunting = b.alert > 0.0 && hostile && home;
            let goal = if hunting {
                let close = if b.archer { 9.0 } else { 0.9 };
                b.yaw = (player.z - b.position.z).atan2(player.x - b.position.x);
                (flat > close && !perched).then_some(player)
            } else {
                // Strolling about the camp, stopping now and then.
                if (b.beat - b.position).with_y(0.0).length() <= 0.4 && !b.raider() {
                    b.idle -= dt;
                    if b.idle <= 0.0 {
                        self.shots += 1;
                        let roll = hash(self.shots, 11, 13, 17);
                        let (x, z) = BEATS[roll as usize % BEATS.len()];
                        b.idle = 1.0 + (roll >> 16) as f32 % 4.0;
                        b.beat = (b.camp.centre + IVec3::new(x, 1, z)).as_vec3() + Vec3::new(0.5, 0.0, 0.5);
                    }
                }
                if perched {
                    b.yaw += dt * 0.4;
                }
                Some(b.beat)
            };
            let pace = if hunting || b.raider() { PACE } else { PACE * 0.35 };
            let step = goal.map(|g| (g - b.position).with_y(0.0)).filter(|d| d.length() > 0.3 && !perched);
            if let Some(way) = step {
                let way = way.normalize();
                b.yaw = way.z.atan2(way.x);
                let next = b.position + way * pace * dt;
                if !collides(next, terrain) {
                    b.position = next;
                } else if !collides(next + Vec3::Y * 1.02, terrain) {
                    b.position = next + Vec3::Y * 1.02;
                } else if !hunting && !b.raider() {
                    // Something in the way: think of somewhere else.
                    b.beat = b.position;
                }
                b.stride = (b.stride + dt * pace * 3.0).rem_euclid(std::f32::consts::TAU);
            }
            b.gait += (if step.is_some() { 1.0 } else { 0.0 } - b.gait) * (dt * 8.0).min(1.0);
            let below = b.position - Vec3::Y * 6.0 * dt;
            if !collides(below, terrain) {
                b.position = below;
            }

            if !sees || b.wait > 0.0 {
                continue;
            }
            if b.archer {
                b.wait = 2.4;
                self.shots += 1;
                let roll = |salt| (hash(self.shots, salt, 3, 5) % 1000) as f32 / 1000.0 - 0.5;
                // Aimed a little high for the drop, and not too well.
                let time = distance / ARROW_SPEED;
                let aim = to + Vec3::Y * 0.5 * ARROW_FALL * time * time;
                let stray = Vec3::new(roll(1), roll(2), roll(3)) * 0.09;
                let velocity = (aim.normalize() + stray).normalize() * ARROW_SPEED;
                self.arrows.push(Arrow { id: fresh_id(), position: eye, velocity, age: 0.0 });
                blows.loosed.push(eye);
            } else if flat < 1.5 && (player.y - b.position.y).abs() < 1.6 {
                b.wait = 1.2;
                blows.harm[who] += KNIFE_HARM;
            }
        }

        let body = (Vec3::new(0.35, 0.0, 0.35), Vec3::new(0.35, 1.8, 0.35));
        self.arrows.retain_mut(|arrow| {
            arrow.age += dt;
            arrow.velocity.y -= ARROW_FALL * dt;
            let step = arrow.velocity * dt;
            let (along, length) = (step.normalize_or_zero(), step.length());
            let struck = people.iter().position(|p| {
                let met = ray_box(arrow.position, along, p.at - body.0, p.at + body.1);
                p.survival && met.is_some_and(|d| d <= length)
            });
            if let Some(who) = struck {
                blows.harm[who] += ARROW_HARM;
                return false;
            }
            if raycast_until(arrow.position, along, length, terrain, Block::is_solid).is_some() {
                return false;
            }
            arrow.position += step;
            arrow.age < 5.0
        });
        blows
    }
}

fn collides(position: Vec3, terrain: &impl Terrain) -> bool {
    let (half, height) = SIZE;
    let lo = (position - Vec3::new(half, 0.0, half)).floor().as_ivec3();
    let hi = (position + Vec3::new(half, height, half)).floor().as_ivec3();
    (lo.y..=hi.y).any(|y| (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| terrain.block(IVec3::new(x, y, z)).is_solid())))
}
