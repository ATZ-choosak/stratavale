//! Flowing water and lava. Only cells near a change are simulated, so still
//! seas and lava pools cost nothing until something disturbs them.

use std::collections::{HashMap, HashSet};

use glam::IVec3;

use crate::game::Terrain;
use crate::world::block::{Block, Fluid};

const WATER_DELAY: f32 = 0.2;
const LAVA_DELAY: f32 = 0.8;
/// Most cells handled in one step, so a flood cannot stall a frame.
const BUDGET: usize = 1500;

const SIDES: [IVec3; 4] = [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z];

#[derive(Default)]
struct Queue {
    cells: HashSet<IVec3>,
    timer: f32,
}

#[derive(Default)]
pub struct Fluids {
    water: Queue,
    lava: Queue,
}

fn can_enter(block: Block, fluid: Fluid, level: u8) -> bool {
    block == Block::Air
        || block.needs_support() && !block.is_sea_life()
        || block.fluid().is_some_and(|(f, l)| f == fluid && l > level)
}

/// Records a change; if two cells want the same spot the stronger flow wins.
fn propose(changes: &mut HashMap<IVec3, Block>, p: IVec3, block: Block) {
    let strength = |b: Block| match b.fluid() {
        Some((_, level)) => 20 - level,
        None if b == Block::Air => 0,
        None => 30,
    };
    let entry = changes.entry(p).or_insert(block);
    if strength(block) > strength(*entry) {
        *entry = block;
    }
}

/// Works out what one fluid cell does next.
fn step(p: IVec3, terrain: &impl Terrain, changes: &mut HashMap<IVec3, Block>) {
    let Some((fluid, level)) = terrain.block(p).fluid() else { return };

    // Water cools lava into rock.
    if fluid == Fluid::Lava && SIDES.iter().chain(&[IVec3::Y, IVec3::NEG_Y]).any(|&d| terrain.block(p + d).is_water()) {
        propose(changes, p, if level == 0 { Block::Slate } else { Block::Stone });
        return;
    }

    let same = |q: IVec3| terrain.block(q).fluid().and_then(|(f, l)| (f == fluid).then_some(l));
    let below = terrain.block(p - IVec3::Y);

    if level > 0 {
        let wanted = if same(p + IVec3::Y).is_some() {
            Some(1)
        } else {
            // Fed by neighbours that are sources or resting on the ground.
            let feeder = SIDES
                .iter()
                .filter_map(|&d| {
                    let l = same(p + d)?;
                    (l == 0 || terrain.block(p + d - IVec3::Y).is_solid()).then_some(l + 1)
                })
                .min();
            let sources = SIDES.iter().filter(|&&d| same(p + d) == Some(0)).count();
            if fluid == Fluid::Water && sources >= 2 && (below.is_solid() || below.fluid() == Some((fluid, 0))) {
                Some(0)
            } else {
                feeder.filter(|&l| l <= fluid.reach())
            }
        };
        match wanted {
            None => return propose(changes, p, Block::Air),
            Some(l) if l != level => return propose(changes, p, Block::of_fluid(fluid, l)),
            Some(_) => {}
        }
    }

    // Fall first; spread sideways from sources or when resting on the ground.
    if can_enter(below, fluid, 1) {
        propose(changes, p - IVec3::Y, Block::of_fluid(fluid, 1));
        if level > 0 {
            return;
        }
    } else if level > 0 && !below.is_solid() {
        return;
    }
    let next = level + 1;
    if next <= fluid.reach() {
        for d in SIDES {
            if can_enter(terrain.block(p + d), fluid, next) {
                propose(changes, p + d, Block::of_fluid(fluid, next));
            }
        }
    }
}

impl Fluids {
    /// Call after a block changes so nearby fluid reacts.
    pub fn wake(&mut self, p: IVec3, terrain: &impl Terrain) {
        for d in SIDES.iter().chain(&[IVec3::ZERO, IVec3::Y, IVec3::NEG_Y]) {
            self.schedule(p + *d, terrain.block(p + *d));
        }
    }

    fn schedule(&mut self, p: IVec3, block: Block) {
        match block.fluid() {
            Some((Fluid::Water, _)) => self.water.cells.insert(p),
            Some((Fluid::Lava, _)) => self.lava.cells.insert(p),
            None => false,
        };
    }

    /// Queues saved fluid cells, whose chunks may not be loaded yet.
    pub fn restore(&mut self, cells: impl IntoIterator<Item = (IVec3, Block)>) {
        for (p, block) in cells {
            self.schedule(p, block);
        }
    }

    pub fn tick(&mut self, dt: f32, terrain: &mut impl Terrain) {
        let mut due = Vec::new();
        for (queue, delay) in [(&mut self.water, WATER_DELAY), (&mut self.lava, LAVA_DELAY)] {
            queue.timer += dt;
            if queue.timer < delay {
                continue;
            }
            queue.timer = 0.0;
            // Cells in unloaded areas stay queued until their chunks exist.
            let ready: Vec<IVec3> = queue
                .cells
                .iter()
                .copied()
                .filter(|&p| SIDES.iter().all(|&d| terrain.loaded(p + d)))
                .take(BUDGET)
                .collect();
            for p in &ready {
                queue.cells.remove(p);
            }
            due.extend(ready);
        }
        if due.is_empty() {
            return;
        }

        // All cells read the same state, then change together.
        let mut changes = HashMap::new();
        for p in due {
            step(p, terrain, &mut changes);
        }
        changes.retain(|&p, b| terrain.block(p) != *b);
        let list: Vec<(IVec3, Block)> = changes.into_iter().collect();
        terrain.set_blocks(&list);
        for (p, _) in list {
            self.wake(p, terrain);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stone floor at y = 9 with air above, plus changes.
    #[derive(Default)]
    struct Flat(HashMap<IVec3, Block>);

    impl Terrain for Flat {
        fn block(&self, p: IVec3) -> Block {
            self.0.get(&p).copied().unwrap_or(if p.y < 10 { Block::Stone } else { Block::Air })
        }
        fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
            self.0.extend(changes.iter().copied());
            changes.len()
        }
    }

    fn pour(world: &mut Flat, fluids: &mut Fluids, p: IVec3, block: Block) {
        world.set_blocks(&[(p, block)]);
        fluids.wake(p, world);
    }

    fn run(world: &mut Flat, fluids: &mut Fluids) {
        for _ in 0..200 {
            fluids.tick(1.0, world);
        }
    }

    const AT: IVec3 = IVec3::new(0, 10, 0);

    #[test]
    fn water_spreads_seven_blocks_then_drains_away() {
        let (mut world, mut fluids) = (Flat::default(), Fluids::default());
        pour(&mut world, &mut fluids, AT, Block::Water);
        run(&mut world, &mut fluids);
        assert_eq!(world.block(AT + IVec3::X * 3), Block::Water3);
        assert_eq!(world.block(AT + IVec3::X * 7), Block::Water7);
        assert_eq!(world.block(AT + IVec3::X * 8), Block::Air);

        pour(&mut world, &mut fluids, AT, Block::Air);
        run(&mut world, &mut fluids);
        assert!(world.0.values().all(|&b| b == Block::Air), "water left behind");
    }

    #[test]
    fn water_falls_before_it_spreads() {
        let (mut world, mut fluids) = (Flat::default(), Fluids::default());
        let high = AT + IVec3::Y * 4;
        pour(&mut world, &mut fluids, high, Block::Water);
        run(&mut world, &mut fluids);
        assert!(world.block(AT).is_water());
        assert!(world.block(AT + IVec3::X * 3).is_water());
        // Falling columns do not fan out in mid-air.
        assert_eq!(world.block(AT + IVec3::new(3, 2, 0)), Block::Air);
    }

    #[test]
    fn lava_is_shorter_and_water_turns_it_to_rock() {
        let (mut world, mut fluids) = (Flat::default(), Fluids::default());
        pour(&mut world, &mut fluids, AT, Block::Lava);
        run(&mut world, &mut fluids);
        assert_eq!(world.block(AT + IVec3::X * 3), Block::Lava3);
        assert_eq!(world.block(AT + IVec3::X * 4), Block::Air);

        pour(&mut world, &mut fluids, AT + IVec3::Y, Block::Water);
        run(&mut world, &mut fluids);
        assert_eq!(world.block(AT), Block::Slate);
        assert!(!world.0.values().any(|b| b.is_lava()));
    }

    #[test]
    fn two_sources_fill_the_gap_between_them() {
        let (mut world, mut fluids) = (Flat::default(), Fluids::default());
        pour(&mut world, &mut fluids, AT, Block::Water);
        pour(&mut world, &mut fluids, AT + IVec3::X * 2, Block::Water);
        run(&mut world, &mut fluids);
        assert_eq!(world.block(AT + IVec3::X), Block::Water);
    }
}
