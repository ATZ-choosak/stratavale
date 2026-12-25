//! Waves on the water round the player: the wave equation on a fine grid, so
//! hulls and oars push real water and the crests travel, cross, bounce off the
//! banks and rock whatever else floats.

use glam::{IVec3, Vec2, Vec3};

use super::Terrain;
use super::vehicles::{Splash, SplashKind};

/// Cells along each side of the square.
pub const GRID: usize = 256;
/// Blocks across one cell.
pub const CELL: f32 = 0.25;
/// How far the centre may drift from the player before the square moves.
const SLACK: f32 = 8.0;
/// Square of the wave speed in cells per step; below 0.5 it stays stable.
const SPEED: f32 = 0.07;
const DAMPING: f32 = 0.99;

pub struct Ripples {
    height: Vec<f32>,
    before: Vec<f32>,
    /// Scratch for the next step.
    next: Vec<f32>,
    foam: Vec<f32>,
    wet: Vec<bool>,
    /// World position of the first cell's corner, in blocks.
    pub origin: Vec2,
    /// Height of the water surface the square lies on.
    pub level: f32,
    /// Seconds until the banks are looked over again.
    survey_wait: f32,
    /// Whether anything is moving; a still square need not be worked out.
    pub active: bool,
}

impl Default for Ripples {
    fn default() -> Self {
        let zero = vec![0.0; GRID * GRID];
        Self {
            height: zero.clone(),
            before: zero.clone(),
            next: zero.clone(),
            foam: zero,
            wet: vec![false; GRID * GRID],
            origin: Vec2::ZERO,
            level: f32::MIN,
            survey_wait: 0.0,
            active: false,
        }
    }
}

impl Ripples {
    /// The square's cell holding a point of the world, if it is inside.
    fn cell(&self, x: f32, z: f32) -> Option<usize> {
        let (i, j) = (((x - self.origin.x) / CELL).floor(), ((z - self.origin.y) / CELL).floor());
        let inside = |v: f32| v >= 1.0 && v < (GRID - 1) as f32;
        (inside(i) && inside(j)).then(|| j as usize * GRID + i as usize)
    }

    /// How far the surface stands above rest at a point.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        self.cell(x, z).map_or(0.0, |c| self.height[c])
    }

    /// Height, foam and wetness of every cell, for drawing.
    pub fn cells(&self) -> impl Iterator<Item = [f32; 4]> + '_ {
        let fields = self.height.iter().zip(&self.foam).zip(&self.wet);
        fields.map(|((&h, &f), &w)| [h, f, w as u32 as f32, 0.0])
    }

    /// Keeps the square round `focus`, on the water at `level`.
    pub fn follow(&mut self, focus: Vec3, level: f32, dt: f32, terrain: &impl Terrain) {
        let half = GRID as f32 * CELL / 2.0;
        let centre = self.origin + Vec2::splat(half);
        let far = (focus.x - centre.x).abs().max((focus.z - centre.y).abs()) > SLACK;
        let moved_level = (level - self.level).abs() > 0.5;
        self.survey_wait -= dt;
        if far || moved_level {
            // Whole blocks, so the cells keep their places in the world.
            let origin = Vec2::new((focus.x - half).round(), (focus.z - half).round());
            let shift = ((origin - self.origin) / CELL).round();
            let carry = !moved_level;
            for field in [&mut self.height, &mut self.before, &mut self.foam] {
                let old = field.clone();
                for j in 0..GRID as i32 {
                    for i in 0..GRID as i32 {
                        let (x, z) = (i + shift.x as i32, j + shift.y as i32);
                        let held = carry && (0..GRID as i32).contains(&x) && (0..GRID as i32).contains(&z);
                        field[(j * GRID as i32 + i) as usize] =
                            if held { old[(z * GRID as i32 + x) as usize] } else { 0.0 };
                    }
                }
            }
            self.origin = origin;
            self.level = level;
            self.survey_wait = 0.0;
        }
        if self.survey_wait <= 0.0 {
            self.survey_wait = 1.0;
            let per_block = (1.0 / CELL) as usize;
            let y = (self.level - 0.3).floor() as i32;
            let (ox, oz) = (self.origin.x as i32, self.origin.y as i32);
            for bz in 0..GRID / per_block {
                for bx in 0..GRID / per_block {
                    let p = IVec3::new(ox + bx as i32, y, oz + bz as i32);
                    let wet = terrain.block(p).is_water() && !terrain.block(p + IVec3::Y).is_water();
                    for j in 0..per_block {
                        let row = (bz * per_block + j) * GRID + bx * per_block;
                        self.wet[row..row + per_block].fill(wet);
                    }
                }
            }
        }
    }

    /// Calls `f` with each wet cell under an ellipse and how far inside it is,
    /// 1 at the middle. `ahead` is the long axis.
    fn stamp(&mut self, at: Vec2, ahead: Vec2, long: f32, wide: f32, mut f: impl FnMut(&mut f32, &mut f32, f32)) {
        let reach = long.max(wide);
        let low = ((at - Vec2::splat(reach) - self.origin) / CELL).floor();
        let high = ((at + Vec2::splat(reach) - self.origin) / CELL).ceil();
        for j in low.y.max(1.0) as usize..(high.y.max(0.0) as usize).min(GRID - 1) {
            for i in low.x.max(1.0) as usize..(high.x.max(0.0) as usize).min(GRID - 1) {
                let p = self.origin + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * CELL - at;
                let (along, across) = (p.dot(ahead) / long, p.perp_dot(ahead) / wide);
                let d = along * along + across * across;
                let c = j * GRID + i;
                if d < 1.0 && self.wet[c] {
                    f(&mut self.height[c], &mut self.foam[c], 1.0 - d);
                    self.active = true;
                }
            }
        }
    }

    /// A hull that was at `from` and is now at `to`: the water it has moved
    /// into goes up and out, and fills in behind.
    pub fn displace(&mut self, from: Vec3, to: Vec3, heading: f32, long: f32, wide: f32) {
        let ahead = Vec2::new(heading.cos(), heading.sin());
        let flat = |p: Vec3| Vec2::new(p.x, p.z);
        // Sinking pushes water away too.
        let drop = (from.y - to.y).clamp(-0.1, 0.1);
        let moved = flat(to).distance(flat(from));
        if moved < 1e-4 && drop.abs() < 1e-3 {
            return;
        }
        const DRAUGHT: f32 = 0.45;
        self.stamp(flat(from), ahead, long, wide, |h, _, w| *h += DRAUGHT * w);
        self.stamp(flat(to), ahead, long, wide, |h, _, w| *h -= (DRAUGHT + drop) * w);
    }

    /// A blade, a screw or something heavy striking the water.
    pub fn splash(&mut self, splash: &Splash) {
        let at = Vec2::new(splash.at.x, splash.at.z);
        let s = splash.strength.min(1.5);
        let (radius, push, froth) = match splash.kind {
            SplashKind::Oar => (0.45, 0.14 * s, 0.7),
            SplashKind::Churn => (0.4, 0.07 * s, 0.35),
            SplashKind::Wake => (0.5, 0.0, 0.1 * s),
            SplashKind::Ring => (splash.strength, 0.012, 0.0),
            SplashKind::Plunge => (1.0, 0.35 * s, 1.0),
        };
        self.stamp(at, Vec2::X, radius, radius, |h, foam, w| {
            *h -= push * w;
            *foam = (*foam + froth * w).min(1.0);
        });
    }

    /// One sixtieth of a second.
    pub fn step(&mut self) {
        if !self.active {
            return;
        }
        let mut busy = false;
        for j in 1..GRID - 1 {
            for i in 1..GRID - 1 {
                let c = j * GRID + i;
                if !self.wet[c] {
                    self.next[c] = 0.0;
                    continue;
                }
                let here = self.height[c];
                // A bank gives back what reaches it.
                let at = |n: usize| if self.wet[n] { self.height[n] } else { here };
                let pull = at(c - 1) + at(c + 1) + at(c - GRID) + at(c + GRID) - 4.0 * here;
                let h = ((here + (here - self.before[c]) * DAMPING + pull * SPEED) * 0.999).clamp(-0.28, 0.28);
                self.next[c] = h;
                self.foam[c] *= 0.965;
                busy |= h.abs() > 0.002 || self.foam[c] > 0.02;
            }
        }
        std::mem::swap(&mut self.before, &mut self.height);
        std::mem::swap(&mut self.height, &mut self.next);
        self.active = busy;
        if !busy {
            for field in [&mut self.height, &mut self.before, &mut self.foam] {
                field.fill(0.0);
            }
        }
    }
}
