//! Small geometry rebuilt every frame: block cracks, debris, rain and snow,
//! and the player's hand.

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Mat4, Vec3};

use crate::game::drops::Drop;
use crate::graphics::texture;
use crate::noise;
use crate::world::block::Block;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct FxVertex {
    pub position: [f32; 3],
    pub color: [u8; 4],
    /// u, v, kind (1 = crack), amount.
    pub data: [f32; 4],
}

/// Triangles for the six faces of a box whose corners are numbered by bits:
/// 1 = +x, 2 = +y, 4 = +z.
pub(crate) const BOX_FACES: [([usize; 4], f32); 6] = [
    ([0, 4, 6, 2], 0.7),
    ([1, 3, 7, 5], 0.82),
    ([0, 1, 5, 4], 0.55),
    ([2, 6, 7, 3], 1.0),
    ([0, 2, 3, 1], 0.66),
    ([4, 5, 7, 6], 0.9),
];

pub(crate) fn tint(color: [u8; 3], light: Vec3, alpha: u8) -> [u8; 4] {
    let c = |i: usize| (color[i] as f32 * light[i]).clamp(0.0, 255.0) as u8;
    [c(0), c(1), c(2), alpha]
}

pub(crate) fn quad(out: &mut Vec<FxVertex>, corners: [Vec3; 4], color: [u8; 4], kind: f32, amount: f32) {
    const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    for i in [0, 1, 2, 0, 2, 3] {
        out.push(FxVertex { position: corners[i].to_array(), color, data: [UV[i][0], UV[i][1], kind, amount] });
    }
}

/// A box from -half to +half, moved by `transform`. `color_of` picks each face.
fn cuboid(out: &mut Vec<FxVertex>, transform: Mat4, half: Vec3, light: Vec3, color_of: impl Fn(usize) -> [u8; 3]) {
    let corner = |i: usize| {
        let sign = |bit: usize| if i & bit != 0 { 1.0 } else { -1.0 };
        transform.transform_point3(half * Vec3::new(sign(1), sign(2), sign(4)))
    };
    for (face, (indices, shade)) in BOX_FACES.iter().enumerate() {
        quad(out, indices.map(corner), tint(color_of(face), light * *shade, 255), 0.0, 0.0);
    }
}

/// Cracks over the block being mined, `progress` 0..1.
pub fn crack(out: &mut Vec<FxVertex>, cell: IVec3, progress: f32) {
    let lo = cell.as_vec3() - Vec3::splat(0.002);
    let corner = |i: usize| {
        let pick = |bit: usize| if i & bit != 0 { 1.004 } else { 0.0 };
        lo + Vec3::new(pick(1), pick(2), pick(4))
    };
    for (indices, _) in BOX_FACES {
        quad(out, indices.map(corner), [0, 0, 0, 255], 1.0, progress);
    }
}

struct Chip {
    position: Vec3,
    velocity: Vec3,
    life: f32,
    color: [u8; 3],
    size: f32,
}

/// Bits that fly off a broken block.
#[derive(Default)]
pub struct Debris {
    chips: Vec<Chip>,
}

impl Debris {
    pub fn burst(&mut self, cell: IVec3, block: Block) {
        self.burst_color(cell, block.appearance(0).0);
    }

    pub fn burst_color(&mut self, cell: IVec3, color: [u8; 3]) {
        for i in 0..24 {
            let r = |k: i32| (noise::hash(i as u64, cell.x * 31 + k, cell.y, cell.z) % 1000) as f32 / 1000.0;
            let offset = Vec3::new(r(1), r(2), r(3));
            self.chips.push(Chip {
                position: cell.as_vec3() + offset * 0.8 + Vec3::splat(0.1),
                velocity: (offset - Vec3::splat(0.5)) * 3.5 + Vec3::Y * 2.0,
                life: 0.4 + 0.5 * r(4),
                color,
                size: 0.04 + 0.05 * r(5),
            });
        }
    }

    pub fn update(&mut self, dt: f32, block_at: &impl Fn(IVec3) -> Block) {
        for chip in &mut self.chips {
            chip.life -= dt;
            chip.velocity.y -= 18.0 * dt;
            let next = chip.position + chip.velocity * dt;
            if block_at(next.floor().as_ivec3()).is_solid() {
                chip.velocity = Vec3::ZERO;
            } else {
                chip.position = next;
            }
        }
        self.chips.retain(|c| c.life > 0.0);
    }

    pub fn clear(&mut self) {
        self.chips.clear();
    }

    pub fn append(&self, out: &mut Vec<FxVertex>, light: Vec3) {
        for chip in &self.chips {
            let half = Vec3::splat(chip.size);
            cuboid(out, Mat4::from_translation(chip.position), half, light, |_| chip.color);
        }
    }
}

/// What falls on one column of the world.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fall {
    Rain,
    Snow,
    Nothing,
}

/// How hard it is coming down.
#[derive(Clone, Copy)]
pub struct Downpour {
    /// 0..1, fading the weather in and out.
    pub strength: f32,
    /// Extra drops and speed for a thunderstorm, 0..1.
    pub storm: f32,
    /// Extra flakes for a snowfall, 0..1.
    pub snow: f32,
}

/// Streaks of rain or flakes of snow around the viewer. `column` gives the
/// height precipitation stops at and what falls there.
pub fn precipitation(
    out: &mut Vec<FxVertex>,
    eye: Vec3,
    time: f32,
    pour: Downpour,
    light: Vec3,
    column: impl Fn(i32, i32) -> (f32, Fall),
) {
    if pour.strength <= 0.01 {
        return;
    }
    const REACH: i32 = 11;
    let (cx, cz) = (eye.x.floor() as i32, eye.z.floor() as i32);
    for z in cz - REACH..=cz + REACH {
        for x in cx - REACH..=cx + REACH {
            let (top, fall) = column(x, z);
            if fall == Fall::Nothing {
                continue;
            }
            let drops = 2 + (3.0 * pour.storm.max(pour.snow)).round() as i32;
            for drop in 0..drops {
                let h = noise::hash(77, x, drop, z);
                let r = |shift: u32| ((h >> shift) % 1000) as f32 / 1000.0;
                // Fade the weather in by adding more drops.
                if r(30) > pour.strength {
                    continue;
                }
                let speed = if fall == Fall::Rain { 16.0 + 8.0 * pour.storm } else { 2.2 };
                let cycle = (r(0) - time * speed / 24.0).rem_euclid(1.0);
                let y = eye.y - 10.0 + cycle * 24.0;
                if y < top {
                    continue;
                }
                let mut at = Vec3::new(x as f32 + r(10), y, z as f32 + r(20));
                let to_eye = Vec3::new(eye.x - at.x, 0.0, eye.z - at.z).normalize_or_zero();
                let side = Vec3::new(to_eye.z, 0.0, -to_eye.x);
                let (width, height, color) = if fall == Fall::Rain {
                    (0.012, 0.6, tint([150, 180, 220], light, 140))
                } else {
                    at.x += (time * 1.3 + r(0) * 20.0).sin() * 0.3;
                    (0.035, 0.07, tint([245, 250, 255], light, 225))
                };
                // Wind slants the rain in a storm.
                let slant = if fall == Fall::Rain { 0.45 * pour.storm } else { 0.0 };
                let (w, up) = (side * width, Vec3::new(slant, 1.0, slant * 0.4) * height);
                quad(out, [at - w, at + w, at + w + up, at - w + up], color, 0.0, 0.0);
            }
        }
    }
}

/// A jagged bolt from the clouds down to `ground`, with a few forks.
pub fn lightning(out: &mut Vec<FxVertex>, eye: Vec3, ground: Vec3, seed: u64) {
    let across = (ground - eye).with_y(0.0).cross(Vec3::Y).normalize_or_zero();
    let jitter = |i: i32, k: i32| (noise::hash(seed, i, k, 0) % 1000) as f32 / 1000.0 - 0.5;
    let mut branch = |from: Vec3, to: Vec3, width: f32, salt: i32| {
        const STEPS: i32 = 14;
        let mut last = from;
        for i in 1..=STEPS {
            let mut next = from.lerp(to, i as f32 / STEPS as f32);
            if i < STEPS {
                next += across * jitter(i, salt) * 6.0 + Vec3::Y * jitter(i, salt + 1) * 2.0;
            }
            // A soft glow behind a white core.
            for (scale, color) in [(3.2, [150, 170, 255, 90]), (1.0, [255, 255, 255, 255])] {
                let side = across * width * scale;
                quad(out, [last - side, last + side, next + side, next - side], color, 0.0, 0.0);
            }
            last = next;
        }
    };
    let top = ground.with_y(ground.y.max(eye.y) + 75.0);
    branch(top, ground, 0.22, 1);
    for fork in 0..3 {
        let start = top.lerp(ground, 0.25 + 0.18 * fork as f32);
        let end = start + across * jitter(fork, 40) * 34.0 - Vec3::Y * 14.0;
        branch(start, end, 0.09, 10 + fork * 3);
    }
}

/// What the first-person arm is doing.
pub struct Pose {
    pub held: Option<Block>,
    /// Progress of a swing; 1 at rest.
    pub swing: f32,
    /// The swing is putting a block down rather than striking.
    pub placing: bool,
    /// 0 lowered, 1 raised.
    pub equip: f32,
    pub bob: (f32, f32),
    /// Upward speed of the player, so the arm trails a jump or fall.
    pub lift: f32,
    pub time: f32,
}

/// The value along a path of (time, value) points, easing between them.
fn keyframes(t: f32, points: &[(f32, Vec3)]) -> Vec3 {
    for pair in points.windows(2) {
        let [(t0, a), (t1, b)] = [pair[0], pair[1]];
        if t <= t1 {
            let k = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return a.lerp(b, k * k * (3.0 - 2.0 * k));
        }
    }
    points[points.len() - 1].1
}

/// A cube showing the block's own texture.
fn textured_cube(out: &mut Vec<FxVertex>, transform: Mat4, half: f32, light: Vec3, block: Block) {
    let corner = |i: usize| {
        let sign = |bit: usize| if i & bit != 0 { 1.0 } else { -1.0 };
        Vec3::new(sign(1), sign(2), sign(4)) * half
    };
    let n = texture::FACE_CELLS;
    for (face, (indices, shade)) in BOX_FACES.iter().enumerate() {
        let face_y = match face {
            3 => 1,
            2 => -1,
            _ => 0,
        };
        let [mut a, mut b, mut c, mut d] = indices.map(corner);
        // Order the corners top-left, top-right, bottom-right, bottom-left.
        if face_y == 0 {
            let mut all = [a, b, c, d];
            all.sort_by(|p, q| q.y.total_cmp(&p.y));
            let across = |p: Vec3| p.x - p.z;
            let (top, bottom) = all.split_at_mut(2);
            top.sort_by(|p, q| across(*p).total_cmp(&across(*q)));
            bottom.sort_by(|p, q| across(*q).total_cmp(&across(*p)));
            [a, b, c, d] = all;
        }
        let at = |i: usize, j: usize| {
            let (i, j) = (i as f32 / n as f32, j as f32 / n as f32);
            transform.transform_point3(a.lerp(b, i).lerp(d.lerp(c, i), j))
        };
        for j in 0..n {
            for i in 0..n {
                let color = tint(texture::cube(block, face_y, i, j), light * *shade, 255);
                quad(out, [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], color, 0.0, 0.0);
            }
        }
    }
}

/// The first-person arm and whatever it holds, in camera space (-z ahead).
pub fn hand(out: &mut Vec<FxVertex>, pose: &Pose, light: Vec3) {
    // Offsets (x, y, z) and turns (pitch, yaw, roll) over one swing: draw
    // back, strike down and across, recover.
    let v = Vec3::new;
    let (shift, turn) = if pose.swing >= 1.0 {
        (Vec3::ZERO, Vec3::ZERO)
    } else if pose.placing {
        (
            keyframes(pose.swing, &[(0.0, Vec3::ZERO), (0.35, v(-0.08, 0.05, -0.2)), (1.0, Vec3::ZERO)]),
            keyframes(pose.swing, &[(0.0, Vec3::ZERO), (0.35, v(-0.25, 0.1, 0.0)), (1.0, Vec3::ZERO)]),
        )
    } else {
        (
            keyframes(
                pose.swing,
                &[(0.0, Vec3::ZERO), (0.18, v(0.07, 0.09, 0.05)), (0.48, v(-0.3, -0.02, -0.22)), (1.0, Vec3::ZERO)],
            ),
            keyframes(
                pose.swing,
                &[(0.0, Vec3::ZERO), (0.18, v(0.3, -0.15, -0.15)), (0.48, v(-0.95, 0.4, 0.45)), (1.0, Vec3::ZERO)],
            ),
        )
    };
    // Slow breathing while idle, a trail while airborne, a dip when switching.
    let breathe = (pose.time * 1.7).sin() * 0.008;
    let trail = (-pose.lift * 0.008).clamp(-0.07, 0.07);
    let lowered = (1.0 - pose.equip) * (1.0 - pose.equip);
    let base = Mat4::from_translation(
        v(0.5 + pose.bob.0 * 0.8, -0.44 - pose.bob.1 * 0.7 + breathe + trail - 0.5 * lowered, -0.86) + shift,
    ) * Mat4::from_rotation_x(turn.x)
        * Mat4::from_rotation_y(turn.y)
        * Mat4::from_rotation_z(turn.z);
    let arm = base * Mat4::from_rotation_y(0.34) * Mat4::from_rotation_x(0.4);

    const SLEEVE: [u8; 3] = [42, 118, 120];
    const STITCH: [u8; 3] = [30, 88, 94];
    const CUFF: [u8; 3] = [232, 164, 64];
    const SKIN: [u8; 3] = [204, 150, 114];
    let mut part = |at: Mat4, size: [f32; 3], color: [u8; 3]| {
        cuboid(out, at, Vec3::from(size) * 0.5, light, |_| color);
    };
    let along = |x: f32, y: f32, z: f32| arm * Mat4::from_translation(v(x, y, z));

    part(along(0.0, -0.06, 0.4), [0.168, 0.162, 0.42], SLEEVE);
    part(along(0.0, -0.06, 0.34), [0.174, 0.168, 0.025], STITCH);
    part(along(0.0, -0.06, 0.182), [0.182, 0.176, 0.042], CUFF);
    part(along(0.0, -0.062, -0.005), [0.148, 0.138, 0.33], SKIN);

    let Some(block) = pose.held else { return };
    let at = along(-0.035, 0.085, -0.2) * Mat4::from_rotation_y(if block.is_flat() { -0.5 } else { 0.55 });
    held_item(out, at, 0.1, light, block);
}

/// The held block or item, centred on `at`; `half` is half a block's width.
pub fn held_item(out: &mut Vec<FxVertex>, at: Mat4, half: f32, light: Vec3, block: Block) {
    if !block.is_flat() {
        textured_cube(out, at, half, light, block);
        return;
    }
    let n = texture::PLANT_CELLS;
    let cell = half * 2.6 / n as f32;
    for py in 0..n {
        for px in 0..n {
            let Some(color) = texture::flat(block, px, py) else { continue };
            let (x, y) = (px as f32 * cell - half * 1.3, py as f32 * cell - half * 0.5);
            let corners = [(x, y), (x + cell, y), (x + cell, y + cell), (x, y + cell)];
            let corners = corners.map(|(x, y)| at.transform_point3(Vec3::new(x, y, 0.0)));
            quad(out, corners, tint(color, light, 255), 0.0, 0.0);
        }
    }
}

/// Blocks and items lying on the ground, turning and bobbing.
pub fn dropped(out: &mut Vec<FxVertex>, drop: &Drop, light: Vec3) {
    let lift = 0.06 + (drop.age * 2.5).sin() * 0.05;
    let at = Mat4::from_translation(drop.position + Vec3::Y * lift) * Mat4::from_rotation_y(drop.age * 1.8);
    held_item(out, at, 0.13, light, drop.block);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debris_falls_and_disappears() {
        let mut debris = Debris::default();
        debris.burst(IVec3::new(0, 20, 0), Block::Stone);
        let mut out = Vec::new();
        debris.append(&mut out, Vec3::ONE);
        assert_eq!(out.len(), 24 * 36);
        for _ in 0..100 {
            debris.update(0.02, &|_| Block::Air);
        }
        out.clear();
        debris.append(&mut out, Vec3::ONE);
        assert!(out.is_empty());
    }

    #[test]
    fn rain_stops_at_roofs_and_skips_dry_land() {
        const POUR: Downpour = Downpour { strength: 1.0, storm: 0.0, snow: 0.0 };
        let mut out = Vec::new();
        let eye = Vec3::new(0.0, 60.0, 0.0);
        precipitation(&mut out, eye, 1.0, POUR, Vec3::ONE, |_, _| (200.0, Fall::Rain));
        assert!(out.is_empty());
        precipitation(&mut out, eye, 1.0, POUR, Vec3::ONE, |_, _| (0.0, Fall::Nothing));
        assert!(out.is_empty());
        precipitation(&mut out, eye, 1.0, POUR, Vec3::ONE, |_, _| (58.0, Fall::Rain));
        assert!(!out.is_empty() && out.iter().all(|v| v.position[1] >= 58.0));
    }
}
