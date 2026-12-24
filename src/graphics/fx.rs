//! Small geometry rebuilt every frame: block cracks, debris, rain and snow,
//! and the player's hand.

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Mat4, Quat, Vec3};

use crate::game::drops::Drop;
use crate::graphics::texture;
use crate::noise;
use crate::world::block::{Block, Tool};

mod vehicles;
mod weapons;
pub use vehicles::vehicle;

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

    /// The puff of a musket fired from `at` toward `along`.
    pub fn smoke(&mut self, at: Vec3, along: Vec3) {
        for i in 0..28 {
            let r = |k: i32| (noise::hash(i as u64, k, 71, 5) % 1000) as f32 / 1000.0 - 0.5;
            let spread = Vec3::new(r(1), r(2), r(3));
            let grey = (190.0 + 80.0 * r(4)) as u8;
            self.chips.push(Chip {
                position: at + spread * 0.15,
                velocity: along * (2.0 + 6.0 * (r(5) + 0.5)) + spread * 2.0 + Vec3::Y * 2.0,
                life: 0.35 + 0.3 * (r(6) + 0.5),
                color: [grey; 3],
                size: 0.03 + 0.03 * (r(7) + 0.5),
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
    /// How thickly it snows where it always does, whatever the weather.
    pub flurry: f32,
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
    if pour.strength <= 0.01 && pour.flurry <= 0.0 {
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
                let strength = if fall == Fall::Snow { pour.strength.max(pour.flurry) } else { pour.strength };
                if r(30) > strength {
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
    /// How much the arms are swimming, and where in the stroke.
    pub swim: f32,
    pub stroke: f32,
    /// Progress through a mouthful; 0 when not eating.
    pub eating: f32,
    /// How far a bow is drawn and the snap of its string just loosed; the jolt
    /// of a musket just fired and how far loading has got, 1 when ready.
    pub aim: f32,
    pub recoil: f32,
    pub kick: f32,
    pub reload: f32,
    /// There is an arrow to put on the string.
    pub nocked: bool,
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
    let n = texture::HAND_CELLS;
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
                let color = tint(texture::cube(block, face_y, i, j, n), light * *shade, 255);
                quad(out, [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], color, 0.0, 0.0);
            }
        }
    }
}

/// The first-person arm and whatever it holds, in camera space (-z ahead).
/// Swimming brings the other arm into view.
pub fn hand(out: &mut Vec<FxVertex>, pose: &Pose, light: Vec3) {
    // Offsets (x, y, z) and turns (pitch, yaw, roll) over one swing: draw
    // back, strike down and across, recover.
    let v = Vec3::new;
    let (mut shift, mut turn) = if pose.swing >= 1.0 {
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
    // Eating brings the food up to the mouth and chews.
    if pose.eating > 0.0 {
        let up = (pose.eating * 5.0).min(1.0);
        let chew = (pose.eating * 28.0).sin() * 0.025;
        shift = shift.lerp(v(-0.4, 0.16 + chew, 0.12), up);
        turn = turn.lerp(v(0.25, 0.5, 0.2), up);
    }
    // Slow breathing while idle, a trail while airborne, a dip when switching.
    let breathe = (pose.time * 1.7).sin() * 0.008;
    let trail = (-pose.lift * 0.008).clamp(-0.07, 0.07) * (1.0 - pose.swim);
    let lowered = (1.0 - pose.equip) * (1.0 - pose.equip);
    let rest = v(0.5 + pose.bob.0 * 0.8, -0.44 - pose.bob.1 * 0.7 + breathe + trail - 0.5 * lowered, -0.86);

    if let Some(weapon @ (Block::Bow | Block::Musket)) = pose.held {
        // Both arms work these: they follow the bob, and sink to swim.
        let carried = shift * 0.6 + rest - v(0.5, -0.44, -0.86) - v(0.0, 0.3 * pose.swim, 0.0);
        if weapon == Block::Bow {
            weapons::bow_view(out, pose, carried, light);
        } else {
            weapons::musket_view(out, pose, carried, light);
        }
        return;
    }

    // Breaststroke: both hands reach forward, sweep apart and come back under.
    let (sin, cos) = pose.stroke.sin_cos();
    let sweep = pose.swim * (1.0 - cos) * 0.5;
    let reach = v(sweep * 0.22 - pose.swim * 0.08, pose.swim * (0.08 - sweep * 0.14), -pose.swim * sin * 0.24);
    let spread = v(pose.swim * sin * 0.12, -sweep * 0.75, sweep * 0.55);

    let base = Mat4::from_translation(rest + shift + reach)
        * Mat4::from_rotation_x(turn.x + spread.x)
        * Mat4::from_rotation_y(turn.y + spread.y)
        * Mat4::from_rotation_z(turn.z + spread.z);
    let arm = base * Mat4::from_rotation_y(0.34) * Mat4::from_rotation_x(0.4);
    draw_arm(out, arm, light, v(rest.x + 0.3, -1.5, -0.25));

    if pose.swim > 0.02 {
        // The left arm mirrors the stroke, rising from below as it starts.
        let hidden = (1.0 - pose.swim) * 0.6;
        let other = Mat4::from_translation(v(-rest.x - reach.x, rest.y + reach.y - hidden, rest.z + reach.z))
            * Mat4::from_rotation_x(spread.x)
            * Mat4::from_rotation_y(-spread.y)
            * Mat4::from_rotation_z(-spread.z)
            * Mat4::from_rotation_y(-0.34)
            * Mat4::from_rotation_x(0.4);
        draw_arm(out, other, light, v(-rest.x - 0.3, -1.5, -0.25));
    }

    let Some(block) = pose.held else { return };
    grip(out, arm, light, block);
}

fn draw_arm(out: &mut Vec<FxVertex>, arm: Mat4, light: Vec3, shoulder: Vec3) {
    const SLEEVE: [u8; 3] = [92, 98, 66];
    const STITCH: [u8; 3] = [64, 68, 46];
    const CUFF: [u8; 3] = [112, 78, 50];
    const SKIN: [u8; 3] = [186, 136, 102];
    let elbow = arm.transform_point3(Vec3::new(0.0, -0.06, 0.2));
    let along = shoulder - elbow;
    let sleeve = Mat4::from_translation(elbow + along * 0.5)
        * Mat4::from_quat(Quat::from_rotation_arc(Vec3::Z, along.normalize_or(Vec3::Z)));
    cuboid(out, sleeve, Vec3::new(0.088, 0.085, along.length() * 0.5 + 0.03), light, |_| SLEEVE);
    let mut part = |y: f32, z: f32, size: [f32; 3], color: [u8; 3]| {
        let at = arm * Mat4::from_translation(Vec3::new(0.0, y, z));
        cuboid(out, at, Vec3::from(size) * 0.5, light, |_| color);
    };
    part(-0.06, 0.215, [0.186, 0.18, 0.07], STITCH);
    part(-0.06, 0.17, [0.172, 0.164, 0.05], CUFF);
    part(-0.062, -0.005, [0.148, 0.138, 0.33], SKIN);
}

/// A tool with its grip at `at` and its handle rising along +y, about 0.6
/// long. The head faces +x.
fn tool_model(out: &mut Vec<FxVertex>, at: Mat4, light: Vec3, block: Block) {
    const WOOD: [u8; 3] = [138, 100, 66];
    const WRAP: [u8; 3] = [74, 52, 38];
    const CORD: [u8; 3] = [186, 164, 118];
    let head = block.appearance(0).0;
    let dark = head.map(|c| (c as f32 * 0.72) as u8);
    let edge = head.map(|c| (c as f32 * 1.25).min(255.0) as u8);
    let mut part = |centre: [f32; 3], half: [f32; 3], lean: f32, color: [u8; 3]| {
        let at = at * Mat4::from_translation(Vec3::from(centre)) * Mat4::from_rotation_z(lean);
        cuboid(out, at, Vec3::from(half), light, |_| color);
    };
    if block == Block::Stick {
        part([0.0, 0.12, 0.0], [0.017, 0.24, 0.017], 0.0, WOOD);
        return;
    }
    let Some((tool, _)) = block.tool() else { return };
    if matches!(tool, Tool::Bow | Tool::Gun) {
        weapons::carried(out, at, light, block);
        return;
    }
    if tool == Tool::Can {
        // A tin can carried by the handle over its top.
        part([0.0, 0.02, 0.0], [0.11, 0.016, 0.02], 0.0, WRAP);
        for x in [-0.095, 0.095] {
            part([x, -0.03, 0.0], [0.014, 0.05, 0.016], 0.0, dark);
        }
        part([0.0, -0.17, 0.0], [0.11, 0.095, 0.075], 0.0, head);
        part([0.0, -0.08, 0.0], [0.116, 0.014, 0.08], 0.0, edge);
        part([0.0, -0.255, 0.0], [0.116, 0.014, 0.08], 0.0, dark);
        part([0.17, -0.14, 0.0], [0.1, 0.018, 0.018], 0.62, dark);
        part([0.255, -0.078, 0.0], [0.02, 0.04, 0.04], 0.62, edge);
        return;
    }
    part([0.0, 0.13, 0.0], [0.021, 0.3, 0.023], 0.0, WOOD);
    part([0.0, -0.18, 0.0], [0.028, 0.022, 0.03], 0.0, WRAP);
    for y in [-0.07, -0.02, 0.03] {
        part([0.0, y, 0.0], [0.026, 0.018, 0.028], 0.0, WRAP);
    }
    for y in [0.335, 0.362] {
        part([0.0, y, 0.0], [0.028, 0.008, 0.03], 0.0, CORD);
    }
    match tool {
        Tool::Pick => {
            part([0.0, 0.41, 0.0], [0.04, 0.036, 0.034], 0.0, dark);
            for side in [-1.0, 1.0] {
                part([side * 0.085, 0.412, 0.0], [0.055, 0.028, 0.024], -side * 0.16, head);
                part([side * 0.17, 0.385, 0.0], [0.045, 0.021, 0.018], -side * 0.42, head);
                part([side * 0.232, 0.346, 0.0], [0.035, 0.012, 0.011], -side * 0.65, edge);
            }
        }
        Tool::Axe => {
            part([0.0, 0.39, 0.0], [0.038, 0.062, 0.034], 0.0, dark);
            part([0.07, 0.39, 0.0], [0.04, 0.055, 0.022], 0.0, head);
            part([0.128, 0.385, 0.0], [0.028, 0.092, 0.017], 0.0, head);
            part([0.165, 0.38, 0.0], [0.012, 0.11, 0.009], 0.0, edge);
            part([-0.052, 0.39, 0.0], [0.022, 0.032, 0.028], 0.0, dark);
        }
        Tool::Hoe => {
            part([0.0, 0.41, 0.0], [0.034, 0.03, 0.032], 0.0, dark);
            part([0.075, 0.42, 0.0], [0.055, 0.016, 0.018], 0.0, head);
            part([0.14, 0.37, 0.0], [0.015, 0.062, 0.075], 0.18, head);
            part([0.154, 0.305, 0.0], [0.01, 0.016, 0.077], 0.18, edge);
        }
        Tool::Can => {}
        Tool::Bow | Tool::Gun => {}
    }
}

/// Seats the held thing in the fist: the end of the arm is at z = -0.17 and its
/// top at y = 0.007, so things are sunk a little into it rather than resting
/// above.
fn grip(out: &mut Vec<FxVertex>, arm: Mat4, light: Vec3, block: Block) {
    let v = Vec3::new;
    // Upright in the world whatever the arm does.
    let upright = |at: Vec3| arm * Mat4::from_translation(at) * Mat4::from_rotation_x(-0.4);
    if block == Block::Torch {
        // Held round its lower end, the stick passing through the hand.
        let at = upright(v(-0.012, -0.05, -0.135)) * Mat4::from_rotation_z(0.12);
        torch_model(out, at, 0.36, light);
    } else if block.is_bucket() {
        let at = upright(v(-0.02, -0.072, -0.17)) * Mat4::from_rotation_y(0.45);
        bucket_model(out, at, 0.105, light, block);
    } else if block.tool().is_some() || block == Block::Stick {
        // Gripped low on the handle, the head up and leaning away, turned so
        // that its shape can be read.
        let can = block.tool().is_some_and(|(t, _)| t == Tool::Can);
        let at = if can {
            upright(v(-0.06, 0.07, -0.25)) * Mat4::from_rotation_y(1.95)
        } else {
            upright(v(-0.012, -0.03, -0.13))
                * Mat4::from_rotation_z(0.1)
                * Mat4::from_rotation_x(-0.38)
                * Mat4::from_rotation_y(1.2)
        };
        tool_model(out, at, light, block);
        // Fingers round the front of the handle and a thumb over them.
        let fist = |out: &mut Vec<FxVertex>, centre: [f32; 3], half: [f32; 3], color| {
            box_at(out, arm, centre, half, light, color)
        };
        fist(out, [-0.012, -0.028, -0.17], [0.078, 0.05, 0.028], [176, 126, 94]);
        fist(out, [-0.07, 0.012, -0.135], [0.024, 0.024, 0.05], [192, 142, 108]);
    } else if block.is_goods() {
        let at = upright(v(-0.012, -0.02, -0.15)) * Mat4::from_rotation_y(0.5);
        for layer in [-0.008, 0.0, 0.008] {
            flat_card(out, at * Mat4::from_translation(v(0.0, 0.0, layer)), 0.012, 0.0, light, block);
        }
    } else if block.is_material() {
        let at = upright(v(-0.012, 0.03, -0.155)) * Mat4::from_rotation_y(0.6);
        box_at(out, at, [0.0, 0.0, 0.0], [0.085, 0.028, 0.045], light, block.appearance(0).0);
    } else if block.is_plant() {
        // The stem runs down into the fist.
        let at = upright(v(-0.01, -0.035, -0.14)) * Mat4::from_rotation_y(-0.35);
        flat_card(out, at, 0.0135, -0.5, light, block);
    } else if block.is_meat() {
        // Gripped by the bone, the meat above the fist.
        let at = upright(v(-0.015, -0.005, -0.145)) * Mat4::from_rotation_y(0.5) * Mat4::from_rotation_z(0.15);
        meat_model(out, at, 0.082, light, block);
    } else {
        let at = upright(v(-0.022, 0.052, -0.16)) * Mat4::from_rotation_y(0.62);
        textured_cube(out, at, 0.088, light, block);
    }
}

fn box_at(out: &mut Vec<FxVertex>, at: Mat4, centre: [f32; 3], half: [f32; 3], light: Vec3, color: [u8; 3]) {
    cuboid(out, at * Mat4::from_translation(Vec3::from(centre)), Vec3::from(half), light, |_| color);
}

/// A stick of the given length standing on `at`, with a flame that keeps its
/// own light.
fn torch_model(out: &mut Vec<FxVertex>, at: Mat4, length: f32, light: Vec3) {
    let w = length * 0.075;
    box_at(out, at, [0.0, length * 0.4, 0.0], [w, length * 0.4, w], light, [146, 104, 64]);
    box_at(out, at, [0.0, length * 0.8, 0.0], [w * 1.25, length * 0.06, w * 1.25], light, [70, 46, 34]);
    box_at(out, at, [0.0, length * 0.93, 0.0], [w * 1.15, length * 0.1, w * 1.15], Vec3::ONE, [255, 160, 44]);
    box_at(out, at, [0.0, length * 1.06, 0.0], [w * 0.65, length * 0.07, w * 0.65], Vec3::ONE, [255, 232, 140]);
}

/// A pail standing on `at`: a floor, four walls, what is in it and a handle.
fn bucket_model(out: &mut Vec<FxVertex>, at: Mat4, size: f32, light: Vec3, block: Block) {
    const METAL: [u8; 3] = [176, 186, 200];
    const DARK: [u8; 3] = [122, 132, 148];
    const RIM: [u8; 3] = [218, 224, 234];
    let (s, thin) = (size, size * 0.12);
    box_at(out, at, [0.0, thin, 0.0], [s * 0.66, thin, s * 0.66], light, DARK);
    // Two rows of walls, the upper one wider.
    for (y, r) in [(s * 0.5, s * 0.72), (s * 1.15, s * 0.82)] {
        let half = s * 0.34;
        box_at(out, at, [r, y, 0.0], [thin, half, r], light, METAL);
        box_at(out, at, [-r, y, 0.0], [thin, half, r], light, METAL);
        box_at(out, at, [0.0, y, r], [r, half, thin], light, DARK);
        box_at(out, at, [0.0, y, -r], [r, half, thin], light, DARK);
    }
    let r = s * 0.9;
    for (x, z, hx, hz) in [(r, 0.0, thin, r), (-r, 0.0, thin, r), (0.0, r, r, thin), (0.0, -r, r, thin)] {
        box_at(out, at, [x, s * 1.52, z], [hx, thin * 0.7, hz], light, RIM);
    }
    let inside = match block {
        Block::WaterBucket => Some(([64, 140, 230], light)),
        Block::LavaBucket => Some(([250, 122, 28], Vec3::ONE)),
        _ => None,
    };
    if let Some((color, light)) = inside {
        box_at(out, at, [0.0, s * 1.3, 0.0], [s * 0.76, thin * 0.5, s * 0.76], light, color);
    }
    for side in [-1.0, 1.0] {
        box_at(out, at, [side * r, s * 1.85, 0.0], [thin * 0.5, s * 0.34, thin * 0.5], light, DARK);
    }
    box_at(out, at, [0.0, s * 2.18, 0.0], [r, thin * 0.5, thin * 0.5], light, DARK);
}

/// A joint on the bone, standing on the bottom of the bone, or a fish centred
/// on `at`.
fn meat_model(out: &mut Vec<FxVertex>, at: Mat4, size: f32, light: Vec3, block: Block) {
    let s = size;
    let color = block.appearance(0).0;
    if block == Block::RawFish {
        box_at(out, at, [0.0, 0.0, 0.0], [s * 1.1, s * 0.45, s * 0.28], light, color);
        box_at(out, at, [s * 1.35, 0.0, 0.0], [s * 0.3, s * 0.55, s * 0.08], light, [236, 190, 170]);
        box_at(out, at, [-s * 0.75, s * 0.12, s * 0.29], [s * 0.1, s * 0.1, 0.004], light, [30, 24, 30]);
        return;
    }
    let bone = [250, 244, 228];
    box_at(out, at, [0.0, s * 0.1, 0.0], [s * 0.15, s * 0.6, s * 0.15], light, bone);
    box_at(out, at, [0.0, s * 1.3, 0.0], [s * 0.72, s * 0.65, s * 0.55], light, color);
    box_at(out, at, [0.0, s * 1.55, 0.0], [s * 0.75, s * 0.1, s * 0.58], light, [244, 214, 200]);
    box_at(out, at, [0.0, s * 2.12, 0.0], [s * 0.15, s * 0.2, s * 0.15], light, bone);
    box_at(out, at, [0.0, s * 2.4, 0.0], [s * 0.27, s * 0.13, s * 0.2], light, bone);
}

/// A flat picture standing on `at`, its pixels `cell` wide; `from` is how far
/// below the origin its bottom edge sits, in halves of its width.
fn flat_card(out: &mut Vec<FxVertex>, at: Mat4, cell: f32, from: f32, light: Vec3, block: Block) {
    let n = texture::PLANT_CELLS;
    let half = cell * n as f32 / 2.0;
    for py in 0..n {
        for px in 0..n {
            let Some(color) = texture::flat(block, px, py) else { continue };
            let (x, y) = (px as f32 * cell - half, py as f32 * cell + half * from * 0.3);
            let corners = [(x, y), (x + cell, y), (x + cell, y + cell), (x, y + cell)];
            let corners = corners.map(|(x, y)| at.transform_point3(Vec3::new(x, y, 0.0)));
            quad(out, corners, tint(color, light, 255), 0.0, 0.0);
        }
    }
}

/// A block or item on its own, centred on `at`; `half` is half a block's width.
pub fn held_item(out: &mut Vec<FxVertex>, at: Mat4, half: f32, light: Vec3, block: Block) {
    let lowered = |by: f32| at * Mat4::from_translation(Vec3::new(0.0, -by, 0.0));
    if block == Block::Torch {
        torch_model(out, lowered(half * 1.2), half * 2.6, light);
    } else if block.is_bucket() {
        bucket_model(out, lowered(half), half * 0.9, light, block);
    } else if block.is_meat() {
        meat_model(out, lowered(if block == Block::RawFish { 0.0 } else { half }), half * 0.8, light, block);
    } else if block.tool().is_some() || block == Block::Stick {
        let size = Vec3::splat(half * 6.0);
        let place = at * Mat4::from_rotation_z(-0.5) * Mat4::from_scale(size);
        tool_model(out, place * Mat4::from_translation(Vec3::new(0.0, -0.12, 0.0)), light, block);
    } else if block.is_plant() || block.is_material() || block.is_goods() {
        flat_card(out, at, half * 2.6 / texture::PLANT_CELLS as f32, -1.3, light, block);
    } else {
        textured_cube(out, at, half, light, block);
    }
}

/// An arrow in flight, its point leading.
pub fn arrow(out: &mut Vec<FxVertex>, position: Vec3, velocity: Vec3, light: Vec3) {
    let along = velocity.normalize_or(Vec3::X);
    let at = Mat4::from_translation(position) * Mat4::from_quat(Quat::from_rotation_arc(Vec3::X, along));
    box_at(out, at, [0.0, 0.0, 0.0], [0.3, 0.012, 0.012], light, [162, 122, 78]);
    box_at(out, at, [0.34, 0.0, 0.0], [0.045, 0.028, 0.028], light, [164, 166, 174]);
    for (y, z) in [(0.045, 0.006), (0.006, 0.045)] {
        box_at(out, at, [-0.26, 0.0, 0.0], [0.07, y, z], light, [228, 226, 214]);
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
        const POUR: Downpour = Downpour { strength: 1.0, storm: 0.0, snow: 0.0, flurry: 0.0 };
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
