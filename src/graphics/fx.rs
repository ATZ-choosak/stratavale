//! Small geometry rebuilt every frame: block cracks, debris, rain and snow,
//! and the player's hand.

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Mat4, Quat, Vec3};

use crate::game::drops::Drop;
use crate::graphics::model::{self, Describe, Rig};
use crate::graphics::{pack, texture};
use crate::noise;
use crate::world::block::{Block, Tool};
use crate::world::chunk::SEA_LEVEL;

mod couplings;
mod goods;
mod items;
mod sealife;
mod vehicles;
mod wake;
mod weapons;
pub use couplings::couplings;
pub use items::{asset_name, block_model, chest_lid, sources};
pub use vehicles::vehicle;
pub use wake::Wake;

/// The `data[2]` of a vertex textured from the model atlas.
pub const SKIN_KIND: f32 = 2.0;
/// The same for one showing a block face, whose layer is in `data[3]`.
pub const TILE_KIND: f32 = 3.0;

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
    /// Waves and spray left on the water.
    pub wake: Wake,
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
        self.wake.update(dt);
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
        self.wake.clear();
    }

    pub fn append(&self, out: &mut Vec<FxVertex>, light: Vec3) {
        self.wake.append(out, light);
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

/// What hangs in the water round the eye: motes in the light, and bubbles
/// from a diver's `mouth`.
pub fn drifting(out: &mut Vec<FxVertex>, eye: Vec3, time: f32, light: Vec3, mouth: Option<Vec3>) {
    const REACH: i32 = 9;
    let facing = |at: Vec3| {
        let away = (eye - at).normalize_or(Vec3::X);
        let side = away.cross(Vec3::Y).normalize_or(Vec3::X);
        (side, side.cross(away))
    };
    let cell = eye.floor().as_ivec3();
    for i in 0..260 {
        // Motes are strewn over a box that repeats, so they stay where they
        // are as the eye moves through them.
        let h = noise::hash(0xD21F, i, 0, 0);
        let r = |shift: u32| ((h >> shift) % 1024) as f32 / 1024.0;
        let span = (REACH * 2) as f32;
        let drift =
            Vec3::new((time * 0.3 + r(5) * 9.0).sin() * 0.5, -time * 0.06, (time * 0.24 + r(15) * 9.0).cos() * 0.5);
        let at = Vec3::new(r(0), r(10), r(20)) * span + drift - eye;
        let at = Vec3::from(at.to_array().map(|v| v.rem_euclid(span) - span / 2.0)) + eye;
        let far = at.distance(eye);
        if far > REACH as f32 || far < 0.6 || at.y > SEA_LEVEL as f32 + 0.8 {
            continue;
        }
        let (side, up) = facing(at);
        let size = 0.008 + 0.012 * r(30);
        let alpha = (150.0 * (1.0 - far / REACH as f32)) as u8;
        let color = tint([190, 236, 226], light.max(Vec3::splat(0.35)), alpha);
        quad(
            out,
            [
                at - side * size - up * size,
                at + side * size - up * size,
                at + side * size + up * size,
                at - side * size + up * size,
            ],
            color,
            0.0,
            0.0,
        );
    }
    // Strings of bubbles rise here and there from the bottom.
    let mut bubble = |at: Vec3, size: f32| {
        if at.y > SEA_LEVEL as f32 + 0.8 || at.distance(eye) < 0.25 {
            return;
        }
        let (side, up) = facing(at);
        let light = light.max(Vec3::splat(0.4));
        for (offset, size, color) in [
            (Vec3::ZERO, size, tint([150, 214, 232], light, 120)),
            ((side + up) * size * 0.35, size * 0.35, tint([250, 255, 255], light, 220)),
        ] {
            let (at, w, h) = (at + offset, side * size, up * size);
            quad(out, [at - w - h, at + w - h, at + w + h, at - w + h], color, 0.0, 0.0);
        }
    };
    for (dx, dz) in (-3..=3).flat_map(|dz| (-3..=3).map(move |dx| (dx, dz))) {
        let (x, z) = (cell.x.div_euclid(6) + dx, cell.z.div_euclid(6) + dz);
        let h = noise::hash(0xB0BB, x, 0, z);
        if !h.is_multiple_of(5) {
            continue;
        }
        let foot = Vec3::new(x as f32 * 6.0 + (h >> 8) as f32 % 6.0, 0.0, z as f32 * 6.0 + (h >> 16) as f32 % 6.0);
        for i in 0..5 {
            let rise = (time * 1.4 + i as f32 * 4.3 + (h >> 24) as f32 % 20.0).rem_euclid(22.0);
            let sway = (time * 2.0 + i as f32 * 2.0).sin() * 0.12;
            bubble(foot + Vec3::new(sway, eye.y - 11.0 + rise, sway * 0.6), 0.03 + 0.012 * (i % 3) as f32);
        }
    }
    // A breath every few seconds.
    if let Some(mouth) = mouth {
        let since = time.rem_euclid(3.6);
        for i in 0..7 {
            let age = since - i as f32 * 0.11;
            if !(0.0..1.6).contains(&age) {
                continue;
            }
            let spread = Vec3::new((i as f32 * 2.4).cos(), 0.0, (i as f32 * 2.4).sin()) * (0.06 + age * 0.12);
            bubble(mouth + spread + Vec3::Y * (age * 1.5 - 0.3), 0.018 + 0.006 * (i % 3) as f32);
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
        let corners = [a, b, c, d].map(|p| transform.transform_point3(p));
        match pack::layer(block, face_y) {
            Some(layer) => {
                let color = tint([255; 3], light * *shade, 255);
                quad(out, corners, color, TILE_KIND, f32::from(layer));
            }
            None => quad(out, corners, tint(block.appearance(face_y).0, light * *shade, 255), 0.0, 0.0),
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
    items::draw_arm(out, arm, light, v(rest.x + 0.3, -1.5, -0.25));

    if pose.swim > 0.02 {
        // The left arm mirrors the stroke, rising from below as it starts.
        let hidden = (1.0 - pose.swim) * 0.6;
        let other = Mat4::from_translation(v(-rest.x - reach.x, rest.y + reach.y - hidden, rest.z + reach.z))
            * Mat4::from_rotation_x(spread.x)
            * Mat4::from_rotation_y(-spread.y)
            * Mat4::from_rotation_z(-spread.z)
            * Mat4::from_rotation_y(-0.34)
            * Mat4::from_rotation_x(0.4);
        items::draw_arm(out, other, light, v(-rest.x - 0.3, -1.5, -0.25));
    }

    let Some(block) = pose.held else { return };
    grip(out, arm, light, block);
}

/// Seats the held thing in the fist: the end of the arm is at z = -0.17 and its
/// top at y = 0.007, so things are sunk a little into it rather than resting
/// above.
fn grip(out: &mut Vec<FxVertex>, arm: Mat4, light: Vec3, block: Block) {
    let v = Vec3::new;
    // Upright in the world whatever the arm does.
    let upright = |at: Vec3| arm * Mat4::from_translation(at) * Mat4::from_rotation_x(-0.4);
    let named = |prefix: &str| format!("{prefix}/{}", asset_name(block));
    if block == Block::Torch {
        // Held round its lower end, the stick passing through the hand.
        let at = upright(v(-0.012, -0.05, -0.135)) * Mat4::from_rotation_z(0.12);
        model::draw_at(out, "items/torch", at, light);
    } else if block.is_bucket() {
        let at = upright(v(-0.02, -0.072, -0.17)) * Mat4::from_rotation_y(0.45);
        model::draw_at(out, &named("items"), at, light);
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
        items::draw_grip(out, arm, light);
    } else if block.is_goods() {
        // Rests on top of the fist.
        let at = upright(v(-0.02, 0.055, -0.16)) * Mat4::from_rotation_y(-0.35);
        fitted(out, at, if block.is_vehicle() { 0.26 } else { 0.2 }, light, block);
    } else if block.is_material() {
        let at = upright(v(-0.012, 0.03, -0.155)) * Mat4::from_rotation_y(0.6);
        model::draw_at(out, &named("items"), at, light);
    } else if block.is_plant() {
        // The stem runs down into the fist.
        let at = upright(v(-0.01, -0.035, -0.14)) * Mat4::from_rotation_y(-0.35);
        flat_card(out, at, 0.0135, -0.5, light, block);
    } else if block.is_meat() {
        // Gripped by the bone, the meat above the fist.
        let at = upright(v(-0.015, -0.005, -0.145)) * Mat4::from_rotation_y(0.5) * Mat4::from_rotation_z(0.15);
        model::draw_at(out, &named("items"), at, light);
    } else {
        let at = upright(v(-0.022, 0.052, -0.16)) * Mat4::from_rotation_y(0.62);
        cube(out, at, 0.088, light, block);
    }
}

/// A block as it is held: with its own model if it has one.
fn cube(out: &mut Vec<FxVertex>, at: Mat4, half: f32, light: Vec3, block: Block) {
    if !fitted(out, at, half * 2.0, light, block) {
        textured_cube(out, at, half, light, block);
    }
}

/// The model of a block or item with its middle at `at`, a whole block being
/// `size` across. False if it has none.
fn fitted(out: &mut Vec<FxVertex>, at: Mat4, size: f32, light: Vec3, block: Block) -> bool {
    let Some(shape) = shape_of(block) else { return false };
    let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
    for (part, place) in &shape {
        for &corner in part.faces.iter().flat_map(|f| &f.corners) {
            let corner = place.transform_point3(corner);
            low = low.min(corner);
            high = high.max(corner);
        }
    }
    let longest = (high - low).max_element().max(if block.is_goods() { 0.01 } else { 1.0 });
    // Long things are let out a little, or they would be too small to make out.
    let room = if longest > 1.2 { 1.35 } else { 1.0 };
    let scale = Mat4::from_scale(Vec3::splat(size * room / longest));
    let middle = at * scale * Mat4::from_translation(-(low + high) / 2.0);
    for (part, place) in shape {
        model::draw_part(out, part, middle * place, light);
    }
    true
}

/// The model a block or item is seen as by itself. None for plain cubes and
/// for the flowers and grass, which are flat pictures in the world too.
fn model_name(block: Block) -> Option<String> {
    let block = block.base();
    Some(match block {
        Block::Cart => "vehicles/cart".into(),
        Block::Boat => "vehicles/boat".into(),
        Block::Motorboat => "vehicles/motorboat".into(),
        Block::Balloon => "vehicles/balloon".into(),
        Block::Bow => "weapons/bow".into(),
        Block::Musket => "weapons/musket".into(),
        Block::Arrow => "weapons/arrow".into(),
        Block::Torch => "items/torch".into(),
        _ if block.is_shaped() || block == Block::Cactus => block_model(block),
        _ if block.is_item() => format!("items/{}", asset_name(block)),
        _ => return None,
    })
}

/// The parts of the model a block or item is seen as by itself, in the hand
/// or as an icon, and where each goes.
pub fn shape_of(block: Block) -> Option<Vec<(&'static model::Part, Mat4)>> {
    let whole = model::model(&model_name(block)?)?;
    let placed = whole.parts.iter().filter_map(|part| {
        // Two-cell things are laid out at full length.
        let offset = match (block.base(), part.name.as_str()) {
            (Block::Bed, "foot") => Vec3::new(-0.5, 0.0, 0.0),
            (Block::Bed, "head") => Vec3::new(0.5, 0.0, 0.0),
            (Block::Door, "top") => Vec3::Y,
            // A cactus on its own has neither arm nor flower.
            (Block::Cactus, "arm" | "flower") => return None,
            // Vehicles are new and empty.
            (Block::Cart | Block::Boat | Block::Motorboat, "cargo") => return None,
            _ => Vec3::ZERO,
        };
        Some((part, Mat4::from_translation(offset)))
    });
    Some(placed.collect())
}

/// How the model of `block` is turned to have its picture taken from above
/// the corner between +x and +z.
pub fn shown(block: Block) -> Mat4 {
    if !block.is_item() && block != Block::Torch || block.is_vehicle() {
        return Mat4::IDENTITY;
    }
    // The camera sees heights squashed; things shown face on are drawn out.
    let facing = Mat4::from_scale(Vec3::new(1.0, 1.42, 1.0)) * Mat4::from_rotation_y(0.5);
    let lean = match block {
        Block::Musket | Block::Arrow => 0.8,
        Block::WateringCan => 0.0,
        _ if block.tool().is_some() => -0.7,
        Block::Stick | Block::Torch | Block::Wrench => -0.7,
        _ => 0.0,
    };
    facing * Mat4::from_rotation_z(lean)
}

/// A tool or weapon with its grip at `at` and its handle rising along +y.
fn tool_model(out: &mut Vec<FxVertex>, at: Mat4, light: Vec3, block: Block) {
    if matches!(block.tool(), Some((Tool::Bow | Tool::Gun, _))) {
        weapons::carried(out, at, light, block);
    } else {
        model::draw_at(out, &format!("items/{}", asset_name(block)), at, light);
    }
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
    let sized = |to: f32, built: f32| Mat4::from_scale(Vec3::splat(to / built));
    let name = format!("items/{}", asset_name(block));
    if block == Block::Torch {
        let at = lowered(half * 1.2) * sized(half * 2.6, items::TORCH_LENGTH);
        model::draw_at(out, "items/torch", at, light);
    } else if block.is_bucket() {
        model::draw_at(out, &name, lowered(half) * sized(half * 0.9, items::BUCKET_SIZE), light);
    } else if block.is_meat() {
        let by = if block == Block::RawFish { 0.0 } else { half };
        model::draw_at(out, &name, lowered(by) * sized(half * 0.8, items::MEAT_SIZE), light);
    } else if block.tool().is_some() || block == Block::Stick {
        let size = Vec3::splat(half * 6.0);
        let place = at * Mat4::from_rotation_z(-0.5) * Mat4::from_scale(size);
        tool_model(out, place * Mat4::from_translation(Vec3::new(0.0, -0.12, 0.0)), light, block);
    } else if block.is_plant() {
        flat_card(out, at, half * 2.6 / texture::PLANT_CELLS as f32, -1.3, light, block);
    } else if block.is_item() {
        fitted(out, at, half * 2.4, light, block);
    } else {
        cube(out, at, half, light, block);
    }
}

/// An arrow in flight, its point leading.
pub fn arrow(out: &mut Vec<FxVertex>, position: Vec3, velocity: Vec3, light: Vec3) {
    let along = velocity.normalize_or(Vec3::X);
    let at = Mat4::from_translation(position) * Mat4::from_quat(Quat::from_rotation_arc(Vec3::X, along));
    weapons::draw_arrow(out, at * Mat4::from_translation(Vec3::new(-0.34, 0.0, 0.0)), light);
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
