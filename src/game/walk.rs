//! Finding the way on foot, block by block, up and down single steps.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use glam::IVec3;

use super::Terrain;

/// The most cells looked into before giving up.
const SEARCH: usize = 4000;

/// Whether someone can stand with their feet in `p`. Doors count as open, since
/// walkers open them.
fn stands(p: IVec3, terrain: &impl Terrain) -> bool {
    let clear = |p: IVec3| {
        let b = terrain.block(p);
        !b.is_solid() || b.door_state().is_some()
    };
    clear(p) && clear(p + IVec3::Y) && terrain.block(p - IVec3::Y).is_solid()
}

/// The cells to step through from `from` to `to`, the first one next to `from`.
/// None if there is no way.
pub fn path(from: IVec3, to: IVec3, terrain: &impl Terrain) -> Option<Vec<IVec3>> {
    let guess = |p: IVec3| {
        let d = (to - p).abs();
        d.x + d.y + d.z
    };
    let mut open = BinaryHeap::new();
    // Each cell reached, with the cost so far and where it was reached from.
    let mut reached: HashMap<[i32; 3], (i32, IVec3)> = HashMap::new();
    reached.insert(from.to_array(), (0, from));
    open.push((Reverse(guess(from)), from.to_array()));
    while let Some((_, at)) = open.pop() {
        let at = IVec3::from(at);
        if at == to {
            let mut way = Vec::new();
            let mut step = to;
            while step != from {
                way.push(step);
                step = reached[&step.to_array()].1;
            }
            way.reverse();
            return Some(way);
        }
        if reached.len() > SEARCH {
            break;
        }
        let cost = reached[&at.to_array()].0;
        for side in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
            let Some(next) = [0, 1, -1].map(|dy| at + side + IVec3::Y * dy).into_iter().find(|&n| {
                // Stepping up needs room overhead.
                stands(n, terrain) && (n.y <= at.y || !terrain.block(at + IVec3::Y * 2).is_solid())
            }) else {
                continue;
            };
            let step = cost + 1 + (next.y != at.y) as i32;
            if reached.get(&next.to_array()).is_none_or(|&(c, _)| step < c) {
                reached.insert(next.to_array(), (step, at));
                open.push((Reverse(step + guess(next)), next.to_array()));
            }
        }
    }
    None
}
