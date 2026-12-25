//! How warm it is where the player stands.

use glam::{IVec3, Vec3};

use super::Terrain;
use super::season::Season;
use super::sky::Weather;
use crate::world::block::Block;
use crate::world::chunk::HEIGHT;
use crate::world::worldgen::Biome;

/// The state of the sky, as far as the body cares.
#[derive(Clone, Copy)]
pub struct Air {
    /// 0 at night to 1 in full day.
    pub daylight: f32,
    pub weather: Weather,
    /// How much is falling, 0..1.
    pub rain: f32,
    /// Days gone by, which gives the season.
    pub day: u32,
}

impl Air {
    pub fn season(self) -> Season {
        Season::of(self.day)
    }
}

impl Default for Air {
    fn default() -> Self {
        Self { daylight: 1.0, weather: Weather::Clear, rain: 0.0, day: 0 }
    }
}

/// What surrounds the player right now.
#[derive(Clone, Copy, Default, Debug)]
pub struct Surroundings {
    /// -1 freezing to 1 sweltering.
    pub warmth: f32,
    pub rained_on: bool,
}

/// Whether anything within `reach` blocks matches.
fn near(terrain: &impl Terrain, at: IVec3, reach: i32, wanted: impl Fn(Block) -> bool) -> bool {
    let span = || -reach..=reach;
    span().any(|y| span().any(|z| span().any(|x| wanted(terrain.block(at + IVec3::new(x, y, z))))))
}

pub fn surroundings(terrain: &impl Terrain, position: Vec3, air: Air, holding_torch: bool) -> Surroundings {
    let at = (position + Vec3::Y).floor().as_ivec3();
    let biome = terrain.biome(at.x, at.z);
    let covered = (at.y + 1..HEIGHT).any(|y| terrain.block(IVec3::new(at.x, y, at.z)).is_solid());
    let desert = matches!(biome, Some(Biome::Desert | Biome::Badlands));

    let mut warmth = match biome {
        Some(Biome::Desert | Biome::Badlands) => -0.35 + 1.25 * air.daylight,
        Some(Biome::Savanna) => 0.3 * air.daylight,
        Some(Biome::Jungle) => 0.3,
        Some(Biome::Taiga) => -0.3,
        Some(Biome::Snowfield) => -0.8,
        Some(Biome::Mountains) if position.y > 88.0 => -0.65,
        Some(Biome::Mountains) if position.y > 74.0 => -0.3,
        _ => 0.0,
    };
    let falling = air.weather != Weather::Clear && !desert;
    if falling {
        warmth -= if air.weather == Weather::Snow { 0.55 } else { 0.2 } * air.rain;
    }
    warmth += air.season().warmth(air.daylight);
    // A roof keeps off the worst of either.
    if covered {
        warmth *= if desert { 0.35 } else { 0.7 };
    }
    let holds_off_cold = holding_torch || near(terrain, at, 2, |b| b == Block::Torch);
    if holds_off_cold && warmth < 0.0 {
        warmth = (warmth + 0.4).min(0.0);
    }
    if near(terrain, at, 2, Block::is_lava) {
        warmth += 0.9;
    }
    let snowing = air.weather == Weather::Snow;
    Surroundings {
        warmth: warmth.clamp(-1.0, 1.0),
        rained_on: falling && !snowing && !covered && air.rain > 0.5 && biome != Some(Biome::Snowfield),
    }
}

/// Whether a box of `half` width and `height` at `feet` touches a cactus.
pub fn pricked(terrain: &impl Terrain, feet: Vec3, half: f32, height: f32) -> bool {
    let reach = half + 0.05;
    let lo = (feet - Vec3::new(reach, 0.05, reach)).floor().as_ivec3();
    let hi = (feet + Vec3::new(reach, height, reach)).floor().as_ivec3();
    (lo.y..=hi.y)
        .any(|y| (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| terrain.block(IVec3::new(x, y, z)) == Block::Cactus)))
}
