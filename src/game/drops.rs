//! Broken blocks lying on the ground until the player walks up to them.

use glam::{IVec3, Vec3};

use crate::game::{Inventory, Terrain, fresh_id};
use crate::noise;
use crate::world::block::Block;

/// Seconds before a fresh drop can be picked up, so it is seen to fall.
const PICKUP_DELAY: f32 = 0.45;
/// A thrown item is left alone for longer, so it gets away.
const THROWN_DELAY: f32 = 1.6;
/// Drops slide toward the player from this far, and are taken at this distance.
const PULL: f32 = 2.2;
const TAKE: f32 = 0.7;
const LIFETIME: f32 = 300.0;
const HALF: f32 = 0.13;

#[derive(Clone)]
pub struct Drop {
    pub id: u32,
    pub block: Block,
    /// Centre of the item.
    pub position: Vec3,
    velocity: Vec3,
    pub age: f32,
    /// Seconds before it can be picked up.
    delay: f32,
}

impl Drop {
    /// One that another machine moves.
    pub fn told(id: u32, block: Block, position: Vec3, age: f32) -> Self {
        Self { id, block, position, velocity: Vec3::ZERO, age, delay: 0.0 }
    }
}

#[derive(Default)]
pub struct Drops {
    pub list: Vec<Drop>,
    /// Where items fell into lava, since last drained.
    pub burnt: Vec<Vec3>,
    /// What was picked up and by whom, since last drained.
    pub taken: Vec<(usize, Block)>,
    count: u64,
}

impl Drops {
    pub fn spawn(&mut self, cell: IVec3, block: Block) {
        self.count += 1;
        let h = noise::hash(self.count, cell.x, cell.y, cell.z);
        let r = |shift: u32| ((h >> shift) % 1000) as f32 / 1000.0 - 0.5;
        self.list.push(Drop {
            id: fresh_id(),
            block,
            position: cell.as_vec3() + Vec3::new(0.5 + r(0) * 0.3, 0.35, 0.5 + r(10) * 0.3),
            velocity: Vec3::new(r(20) * 2.0, 2.6, r(30) * 2.0),
            age: 0.0,
            delay: PICKUP_DELAY,
        });
    }

    /// Sends an item flying from `from`.
    pub fn throw(&mut self, from: Vec3, velocity: Vec3, block: Block) {
        self.count += 1;
        self.list.push(Drop { id: fresh_id(), block, position: from, velocity, age: 0.0, delay: THROWN_DELAY });
    }

    /// Moves every item and puts those someone reaches into their inventory.
    pub fn update(&mut self, dt: f32, terrain: &impl Terrain, people: &mut [(Vec3, &mut Inventory)]) {
        let burnt = &mut self.burnt;
        let taken = &mut self.taken;
        let solid = |p: Vec3| terrain.block(p.floor().as_ivec3()).is_solid();
        let chest = |feet: Vec3| feet + Vec3::Y * 0.7;
        self.list.retain_mut(|item| {
            if !terrain.loaded(item.position.floor().as_ivec3()) {
                return true;
            }
            item.age += dt;
            let here = terrain.block(item.position.floor().as_ivec3());
            if here.is_lava() {
                burnt.push(item.position);
                return false;
            }
            if item.age > LIFETIME {
                return false;
            }

            let far = |at: Vec3| (chest(at) - item.position).length_squared();
            let near = (0..people.len()).min_by(|&a, &b| far(people[a].0).total_cmp(&far(people[b].0)));
            let away = near.map_or(Vec3::splat(PULL), |i| chest(people[i].0) - item.position);
            let distance = away.length();
            let pulled = item.age > item.delay && distance < PULL;
            if let Some(i) = near.filter(|_| pulled && distance < TAKE)
                && people[i].1.add(item.block)
            {
                taken.push((i, item.block));
                return false;
            }
            if solid(item.position) {
                // A block was put on top of it: climb out.
                item.position.y += 3.0 * dt;
                item.velocity = Vec3::ZERO;
                return true;
            }
            if pulled {
                item.velocity = item.velocity.lerp(away.normalize_or_zero() * 6.0, (dt * 10.0).min(1.0));
            } else if here.is_water() {
                // Bob up to the surface and drift.
                item.velocity = item.velocity.lerp(Vec3::Y * 0.8, (dt * 5.0).min(1.0));
            } else {
                item.velocity.y -= 16.0 * dt;
            }

            for axis in [0, 1, 2] {
                let mut next = item.position;
                next[axis] += item.velocity[axis] * dt;
                let mut edge = next;
                edge[axis] += HALF * item.velocity[axis].signum();
                if solid(edge) {
                    if axis == 1 {
                        item.velocity.x *= 0.5;
                        item.velocity.z *= 0.5;
                    }
                    item.velocity[axis] = 0.0;
                } else {
                    item.position = next;
                }
            }
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Mode;

    struct Ground;

    impl Terrain for Ground {
        fn block(&self, p: IVec3) -> Block {
            if p.y < 10 { Block::Stone } else { Block::Air }
        }

        fn set_blocks(&mut self, _: &[(IVec3, Block)]) -> usize {
            0
        }
    }

    #[test]
    fn a_drop_rests_on_the_ground_until_the_player_comes() {
        let (mut drops, mut inventory) = (Drops::default(), Inventory::new(Mode::Survival));
        drops.spawn(IVec3::new(0, 10, 0), Block::Dirt);
        let held = |i: &Inventory| i.slots.iter().flatten().any(|s| s.block == Block::Dirt);
        for _ in 0..120 {
            drops.update(1.0 / 60.0, &Ground, &mut [(Vec3::new(20.0, 10.0, 0.5), &mut inventory)]);
        }
        assert!((drops.list[0].position.y - 10.13).abs() < 0.1, "{}", drops.list[0].position);
        assert!(!held(&inventory));
        for _ in 0..120 {
            drops.update(1.0 / 60.0, &Ground, &mut [(Vec3::new(1.5, 10.0, 0.5), &mut inventory)]);
        }
        assert!(drops.list.is_empty() && held(&inventory));
    }
}
