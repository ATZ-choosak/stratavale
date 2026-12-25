//! The people of the villages. They are not saved: a village fills again with
//! the same folk whenever someone comes near.

use glam::{IVec3, Vec3};

use super::Terrain;
use super::mobs::ray_box;
use super::walk;
use crate::noise::hash;
use crate::world::village::{self, HOUSES, STALLS, Village};

/// How near the player must be for a village to be lived in, and how far
/// away for it to be forgotten.
const WAKE: f32 = 80.0;
const SLEEP: f32 = 110.0;
/// Half width and height of a person.
const SIZE: (f32, f32) = (0.3, 1.75);
const PACE: f32 = 1.3;

/// Shopkeepers in the order of the stalls, then everyone else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Seeds,
    Greens,
    Armourer,
    Outfitter,
    Engineer,
    Builder,
    Broker,
    Neighbour,
}

impl Role {
    pub const ALL: [Role; 8] = [
        Role::Seeds,
        Role::Greens,
        Role::Armourer,
        Role::Outfitter,
        Role::Engineer,
        Role::Builder,
        Role::Broker,
        Role::Neighbour,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Role::Seeds => "Seed seller",
            Role::Greens => "Greengrocer",
            Role::Armourer => "Armourer",
            Role::Outfitter => "Outfitter",
            Role::Engineer => "Engineer",
            Role::Builder => "Builder",
            Role::Broker => "Broker",
            Role::Neighbour => "Neighbour",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Villager {
    pub role: Role,
    pub village: Village,
    /// Centre of the feet.
    pub position: Vec3,
    pub yaw: f32,
    /// Angle of the walk and how much the legs swing.
    pub stride: f32,
    pub gait: f32,
    /// Lying in their own bed.
    pub asleep: bool,
    /// The foot of that bed and the way to the pillow.
    pub bed: (IVec3, IVec3),
    /// Where the work is, and the floor beside the bed.
    post: Vec3,
    beside: Vec3,
    target: Vec3,
    /// Cells still to walk through, the next one last, and where they lead.
    way: Vec<IVec3>,
    bound_for: Vec3,
    wait: f32,
    stuck: f32,
    /// The lower half of a door they opened and have yet to shut.
    opened: Option<IVec3>,
}

impl Villager {
    /// Distance along a ray to this person, if it meets them.
    pub fn hit(&self, origin: Vec3, direction: Vec3) -> Option<f32> {
        let (half, height) = SIZE;
        let (lo, hi) = (Vec3::new(half, 0.0, half), Vec3::new(half, height, half));
        ray_box(origin, direction, self.position - lo, self.position + hi)
    }
}

/// The middle of the cell above the ground at an offset from the centre.
fn stand(village: &Village, (x, z): (i32, i32)) -> Vec3 {
    (village.centre + IVec3::new(x, 1, z)).as_vec3() + Vec3::new(0.5, 0.0, 0.5)
}

#[derive(Default)]
pub struct Folk {
    pub list: Vec<Villager>,
    rolls: u64,
    /// Doors to swing: the lower half, and whether to open it.
    pub doors: Vec<(IVec3, bool)>,
}

impl Folk {
    fn roll(&mut self) -> f32 {
        self.rolls += 1;
        (hash(self.rolls, 61, 67, 71) % 10_000) as f32 / 10_000.0
    }

    /// Fills a colony with its shopkeepers and five neighbours.
    fn settle(&mut self, village: Village) {
        for i in 0..STALLS.len() + 5 {
            let role = *Role::ALL.get(i).unwrap_or(&Role::Neighbour);
            let (foot, ahead, beside) = village::bed(HOUSES[i % HOUSES.len()], i / HOUSES.len());
            let beside = (village.centre + beside).as_vec3() + Vec3::new(0.5, 0.0, 0.5);
            let post = match STALLS.get(i) {
                Some(stall) => stand(&village, (stall.at.0 - stall.front.0, stall.at.1 - stall.front.1)),
                None => stand(&village, ((i - STALLS.len()) as i32 * 4 - 8, -2)),
            };
            self.list.push(Villager {
                role,
                village,
                position: post,
                yaw: 0.0,
                stride: 0.0,
                gait: 0.0,
                asleep: false,
                bed: (village.centre + foot, ahead),
                post,
                beside,
                target: post,
                way: Vec::new(),
                bound_for: post,
                wait: 0.0,
                stuck: 0.0,
                opened: None,
            });
        }
    }

    pub fn update(&mut self, dt: f32, terrain: &impl Terrain, player: Vec3, daylight: f32) {
        let night = daylight < 0.3;
        let far = |v: &Village| (v.centre.as_vec3() - player).with_y(0.0).length();
        self.list.retain(|p| far(&p.village) < SLEEP);
        for village in terrain.villages(player.x as i32, player.z as i32, WAKE as i32) {
            let ready = terrain.loaded(village.centre);
            if ready && far(&village) < WAKE && !self.list.iter().any(|p| p.village.cell == village.cell) {
                let first = self.list.len();
                self.settle(village);
                // Found after dark, they are already abed.
                if night {
                    for person in &mut self.list[first..] {
                        person.asleep = true;
                        person.position = person.beside;
                    }
                }
            }
        }

        for i in 0..self.list.len() {
            let [a, b, c] = std::array::from_fn(|_| self.roll());
            let person = &mut self.list[i];
            if !terrain.loaded(person.position.floor().as_ivec3()) {
                continue;
            }
            person.wait -= dt;
            // Shuts the door behind them once well through.
            if let Some(door) = person.opened {
                let middle = door.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
                if (person.position - middle).with_y(0.0).length() > 1.1 {
                    if (player - middle).with_y(0.0).length() > 0.9 {
                        self.doors.push((door, false));
                    }
                    person.opened = None;
                }
            }
            let flat = |a: Vec3, b: Vec3| (a - b).with_y(0.0).length();
            if person.asleep {
                if night {
                    person.gait = 0.0;
                    continue;
                }
                person.asleep = false;
            }
            if night {
                person.target = person.beside;
            } else if person.role != Role::Neighbour {
                person.target = person.post;
            } else if person.wait <= 0.0 || person.target == person.beside {
                person.wait = 4.0 + c * 7.0;
                // Somewhere along the paths.
                let along = (a * 30.0) as i32 - 15;
                let spot = if b < 0.5 { (along, -2) } else { (0, -along.abs().max(8)) };
                person.target = stand(&person.village, spot);
            }

            // Works out the way once for each place they set out for.
            if person.bound_for != person.target || person.stuck > 2.0 {
                person.bound_for = person.target;
                person.stuck = 0.0;
                let from = (person.position + Vec3::Y * 0.1).floor().as_ivec3();
                person.way = walk::path(from, person.target.floor().as_ivec3(), terrain).unwrap_or_default();
                person.way.reverse();
            }
            let cell = |p: IVec3| p.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
            while person.way.last().is_some_and(|&p| (cell(p) - person.position).with_y(0.0).length() < 0.15) {
                person.way.pop();
            }
            let next_stop = person.way.last().map_or(person.target, |&p| cell(p));

            let to = (next_stop - person.position).with_y(0.0);
            let moving = to.length() > 0.12;
            if moving {
                let step = to.normalize() * PACE * dt;
                person.yaw = to.z.atan2(to.x);
                let next = person.position + step;
                if let Some(door) = shut_door(next, terrain) {
                    // Opens it first, and walks on when it has swung.
                    self.doors.push((door, true));
                    person.opened = Some(door);
                } else if !collides(next, terrain) {
                    person.position = next;
                    person.stuck = 0.0;
                } else if !collides(next + Vec3::Y, terrain) {
                    person.position = next + Vec3::Y;
                } else {
                    person.stuck += dt;
                }
                person.stride = (person.stride + dt * 6.5).rem_euclid(std::f32::consts::TAU);
            } else if night {
                person.asleep = true;
            } else if flat(player, person.position) < 5.0 {
                // Turns to whoever walks up.
                let look = player - person.position;
                person.yaw = look.z.atan2(look.x);
            }
            person.gait += (if moving { 1.0 } else { 0.0 } - person.gait) * (dt * 8.0).min(1.0);
            let below = person.position - Vec3::Y * 4.0 * dt;
            if !collides(below, terrain) {
                person.position = below;
            }
        }
    }
}

fn collides(position: Vec3, terrain: &impl Terrain) -> bool {
    let (half, height) = SIZE;
    let lo = (position - Vec3::new(half, 0.0, half)).floor().as_ivec3();
    let hi = (position + Vec3::new(half, height, half)).floor().as_ivec3();
    (lo.y..=hi.y).any(|y| (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| terrain.block(IVec3::new(x, y, z)).is_solid())))
}

/// The lower half of a shut door in the way of someone standing at `position`.
fn shut_door(position: Vec3, terrain: &impl Terrain) -> Option<IVec3> {
    let (half, _) = SIZE;
    let lo = (position - Vec3::new(half, 0.0, half)).floor().as_ivec3();
    let hi = (position + Vec3::new(half, 0.0, half)).floor().as_ivec3();
    (lo.z..=hi.z).flat_map(|z| (lo.x..=hi.x).map(move |x| IVec3::new(x, lo.y, z))).find_map(|cell| {
        let (_, open, top) = terrain.block(cell).door_state()?;
        (!open).then_some(if top { cell - IVec3::Y } else { cell })
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::world::block::Block;
    use crate::world::chunk::{ChunkPos, HEIGHT, SIZE};
    use crate::world::worldgen::WorldGen;

    /// The country as generated, with doors that swing.
    struct Land(HashMap<(i32, i32), crate::world::chunk::Chunk>, Village);

    impl Terrain for Land {
        fn block(&self, p: IVec3) -> Block {
            let pos = (p.x.div_euclid(SIZE), p.z.div_euclid(SIZE));
            match self.0.get(&pos) {
                Some(chunk) if (0..HEIGHT).contains(&p.y) => chunk.get(p.x.rem_euclid(SIZE), p.y, p.z.rem_euclid(SIZE)),
                _ => Block::Air,
            }
        }

        fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
            for &(p, block) in changes {
                let pos: ChunkPos = (p.x.div_euclid(SIZE), p.z.div_euclid(SIZE));
                if let Some(chunk) = self.0.get_mut(&pos) {
                    chunk.set(p.x.rem_euclid(SIZE), p.y, p.z.rem_euclid(SIZE), block);
                }
            }
            changes.len()
        }

        fn villages(&self, _: i32, _: i32, _: i32) -> Vec<Village> {
            vec![self.1]
        }
    }

    #[test]
    fn at_dusk_the_people_walk_to_their_beds() {
        let world = WorldGen::new(1337);
        let village = world.villages_around(0, 0, 600)[0];
        let (cx, cz) = (village.centre.x.div_euclid(SIZE), village.centre.z.div_euclid(SIZE));
        let chunks = (-3..=3).flat_map(|z| (-3..=3).map(move |x| (cx + x, cz + z)));
        let mut land = Land(chunks.map(|pos| (pos, world.generate(pos))).collect(), village);
        let mut folk = Folk::default();
        let player = village.centre.as_vec3();
        let mut run = |folk: &mut Folk, daylight: f32, seconds: u32| {
            for _ in 0..seconds * 30 {
                let before: Vec<Vec3> = folk.list.iter().map(|p| p.position).collect();
                folk.update(1.0 / 30.0, &land, player, daylight);
                for (person, was) in folk.list.iter().zip(before) {
                    assert!(person.position.distance(was) < 1.2, "jumped from {was} to {}", person.position);
                }
                for (door, open) in std::mem::take(&mut folk.doors) {
                    let Some((quarter, _, _)) = land.block(door).door_state() else { continue };
                    let halves =
                        [false, true].map(|up| (door + IVec3::Y * i32::from(up), Block::door(quarter, open, up)));
                    land.set_blocks(&halves);
                }
            }
        };
        run(&mut folk, 1.0, 20);
        assert!(!folk.list.is_empty() && folk.list.iter().all(|p| !p.asleep));
        run(&mut folk, 0.0, 90);
        let abed = folk.list.iter().filter(|p| p.asleep).count();
        assert_eq!(abed, folk.list.len(), "only {abed} of {} got to bed", folk.list.len());
    }
}
