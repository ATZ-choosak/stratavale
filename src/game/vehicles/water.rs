//! Where the water lies and what vehicles do to it.

use glam::{IVec3, Vec3};

use super::Terrain;

/// How far below the top of its cell still water is drawn.
const LIP: f32 = 0.12;

/// The height of the water's surface above or just under `point`.
pub fn surface_at(point: Vec3, terrain: &impl Terrain) -> Option<f32> {
    let wet = |c: IVec3| terrain.block(c).is_water();
    let mut cell = point.floor().as_ivec3();
    if !wet(cell) {
        cell -= IVec3::Y;
        if !wet(cell) {
            return None;
        }
    }
    for _ in 0..8 {
        if !wet(cell + IVec3::Y) {
            break;
        }
        cell += IVec3::Y;
    }
    Some(cell.y as f32 + 1.0 - LIP)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SplashKind {
    /// The crests that open out behind a moving hull.
    Wake,
    /// Foam and spray thrown up by a screw.
    Churn,
    /// A blade going into the water.
    Oar,
    /// A slow ring round a hull at rest.
    Ring,
    /// Something heavy dropping in.
    Plunge,
}

/// A disturbance of the water, for drawing.
#[derive(Clone, Copy, Debug)]
pub struct Splash {
    pub kind: SplashKind,
    /// On the surface, where there is one.
    pub at: Vec3,
    pub heading: f32,
    pub strength: f32,
}

impl Splash {
    pub fn new(kind: SplashKind, at: Vec3, heading: f32, strength: f32, terrain: &impl Terrain) -> Self {
        let at = surface_at(at, terrain).map_or(at, |y| at.with_y(y));
        Self { kind, at, heading, strength }
    }
}
