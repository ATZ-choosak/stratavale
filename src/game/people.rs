//! Who is about in the world, as its creatures see them.

use std::sync::atomic::{AtomicU32, Ordering};

use glam::Vec3;

/// Someone the creatures of the world can notice.
#[derive(Clone, Copy, Debug)]
pub struct Person {
    /// Centre of the feet.
    pub at: Vec3,
    /// Whether they can be hurt.
    pub survival: bool,
    /// How far their movements carry this moment.
    pub stir: f32,
    pub sneaking: bool,
}

/// The one nearest to a point, and their place in the list.
pub fn nearest(people: &[Person], to: Vec3) -> Option<(usize, Person)> {
    let far = |p: &Person| p.at.distance_squared(to);
    people.iter().copied().enumerate().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)))
}

/// A number no other thing in this run of the game has, so that something
/// seen over the network can be told apart from its neighbours.
pub fn fresh_id() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
