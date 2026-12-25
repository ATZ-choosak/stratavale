//! Models of what grows on the sea floor. Each stands in its cell, from the
//! lower corner. Parts named `flow` drift whole with the current, so stacked
//! kelp holds together.

use super::*;

fn shade(color: [u8; 3], by: f32) -> [u8; 3] {
    color.map(|c| (c as f32 * by).min(255.0) as u8)
}

fn block(rig: &mut Rig, centre: [f32; 3], half: [f32; 3], color: [u8; 3]) {
    rig.boxed(Mat4::IDENTITY, centre, half, color);
}

pub(super) fn sea_life(rig: &mut Rig, kind: Block) {
    let c = kind.appearance(0).0;
    match kind {
        Block::Kelp => kelp(rig, c),
        Block::SeaGrass => {
            rig.joint("body", Mat4::IDENTITY);
            for i in 0..11 {
                let roll = |n: i32| (noise::hash(0x5EA6, i, n, 3) % 1000) as f32 / 1000.0;
                let (x, z) = (0.12 + 0.76 * roll(1), 0.12 + 0.76 * roll(2));
                let tall = 0.2 + 0.24 * roll(3);
                let tone = shade(c, 0.75 + 0.5 * roll(4));
                rig.joint(&format!("sway{i}"), Mat4::IDENTITY);
                let wide = if roll(5) > 0.5 { [0.045, 0.012] } else { [0.012, 0.045] };
                block(rig, [x, tall, z], [wide[0], tall, wide[1]], tone);
            }
        }
        Block::RedCoral | Block::PinkCoral => branches(rig, c, kind == Block::PinkCoral),
        Block::GoldCoral => {
            // Organ pipes of differing heights, dark at the mouth.
            rig.joint("body", Mat4::IDENTITY);
            for i in 0..13 {
                let roll = |n: i32| (noise::hash(0x901D, i, n, 5) % 1000) as f32 / 1000.0;
                let (x, z) = (0.17 + 0.22 * (i % 4) as f32, 0.17 + 0.22 * (i / 4) as f32);
                let tall = 0.14 + 0.24 * roll(1);
                block(rig, [x, tall, z], [0.085, tall, 0.085], shade(c, 0.8 + 0.35 * roll(2)));
                block(rig, [x, tall * 2.0 + 0.002, z], [0.05, 0.006, 0.05], shade(c, 0.42));
            }
        }
        Block::BlueCoral => {
            // Sea fans, one across the other.
            rig.joint("body", Mat4::IDENTITY);
            for (turned, z) in [(false, 0.38), (true, 0.6)] {
                let mut slab = |x: f32, y: f32, hx: f32, hy: f32, tone: f32| {
                    let (at, half) = if turned { ([z, y, x], [0.03, hy, hx]) } else { ([x, y, z], [hx, hy, 0.03]) };
                    block(rig, at, half, shade(c, tone));
                };
                slab(0.5, 0.12, 0.05, 0.12, 0.6);
                slab(0.5, 0.32, 0.2, 0.09, 0.85);
                slab(0.5, 0.52, 0.33, 0.12, 1.0);
                slab(0.5, 0.73, 0.38, 0.1, 1.12);
                slab(0.5, 0.88, 0.24, 0.06, 1.3);
                for x in [0.3, 0.5, 0.7] {
                    slab(x, 0.56, 0.02, 0.28, 0.65);
                }
            }
        }
        Block::GlowPolyp => {
            rig.joint("body", Mat4::IDENTITY);
            for (x, z, tall) in
                [(0.5, 0.5, 0.3), (0.25, 0.34, 0.17), (0.74, 0.3, 0.2), (0.32, 0.74, 0.22), (0.72, 0.72, 0.13)]
            {
                block(rig, [x, tall / 2.0, z], [0.05, tall / 2.0, 0.05], [62, 92, 122]);
                rig.resume("glow");
                block(rig, [x, tall + 0.07, z], [0.13, 0.05, 0.13], c);
                block(rig, [x, tall + 0.14, z], [0.08, 0.04, 0.08], shade(c, 1.2));
                rig.resume("body");
            }
        }
        _ => clam(rig, c),
    }
}

fn kelp(rig: &mut Rig, c: [u8; 3]) {
    rig.joint("flow", Mat4::IDENTITY);
    block(rig, [0.5, 0.5, 0.5], [0.035, 0.5, 0.035], shade(c, 0.7));
    let bladder = [170, 156, 70];
    for (i, y) in [0.12, 0.37, 0.62, 0.87].into_iter().enumerate() {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let tone = shade(c, [1.0, 1.2, 0.9, 1.1][i]);
        let (near, far) = (0.5 + side * 0.14, 0.5 + side * 0.32);
        if i < 2 {
            block(rig, [near, y, 0.5], [0.11, 0.055, 0.014], tone);
            block(rig, [far, y + 0.05, 0.5], [0.1, 0.04, 0.014], shade(tone, 1.15));
            block(rig, [0.5 + side * 0.06, y, 0.5], [0.035, 0.035, 0.035], bladder);
        } else {
            block(rig, [0.5, y, near], [0.014, 0.055, 0.11], tone);
            block(rig, [0.5, y + 0.05, far], [0.014, 0.04, 0.1], shade(tone, 1.15));
            block(rig, [0.5, y, 0.5 + side * 0.06], [0.035, 0.035, 0.035], bladder);
        }
    }
}

/// Staghorn coral; the pink kind is lower and thicker, with pale tips.
fn branches(rig: &mut Rig, c: [u8; 3], stout: bool) {
    rig.joint("body", Mat4::IDENTITY);
    let r = if stout { 0.075 } else { 0.05 };
    let up = if stout { 0.8 } else { 1.0 };
    let tip = shade(c, 1.45);
    block(rig, [0.5, 0.05, 0.5], [0.2, 0.05, 0.2], shade(c, 0.6));
    block(rig, [0.5, 0.3 * up, 0.5], [r * 1.2, 0.3 * up, r * 1.2], shade(c, 0.85));
    block(rig, [0.5, 0.63 * up, 0.5], [r * 0.8, 0.05, r * 0.8], tip);
    for (i, (dx, dz)) in [(1.0_f32, 0.0_f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].into_iter().enumerate() {
        let y = (0.2 + 0.07 * i as f32) * up;
        let reach = 0.2 + 0.03 * (i % 3) as f32;
        let arm = [r * 0.8 + dx.abs() * reach / 2.0, r * 0.8, r * 0.8 + dz.abs() * reach / 2.0];
        block(rig, [0.5 + dx * reach / 2.0, y, 0.5 + dz * reach / 2.0], arm, c);
        let (x, z) = (0.5 + dx * reach, 0.5 + dz * reach);
        let tall = (0.17 + 0.05 * (i % 2) as f32) * up;
        block(rig, [x, y + tall, z], [r * 0.8, tall, r * 0.8], shade(c, 1.1));
        block(rig, [x, y + tall * 2.0 + 0.04, z], [r * 0.6, 0.04, r * 0.6], tip);
        // A twig off to the side.
        let (tx, tz) = (x + dz * 0.1, z - dx * 0.1);
        block(
            rig,
            [(x + tx) / 2.0, y + tall, (z + tz) / 2.0],
            [0.03 + dz.abs() * 0.06, 0.03, 0.03 + dx.abs() * 0.06],
            c,
        );
        block(rig, [tx, y + tall + 0.08, tz], [0.03, 0.09, 0.03], tip);
    }
}

/// An open shell with a pearl on its tongue.
fn clam(rig: &mut Rig, c: [u8; 3]) {
    let ridge = shade(c, 0.78);
    rig.joint("body", Mat4::IDENTITY);
    block(rig, [0.5, 0.09, 0.5], [0.38, 0.09, 0.32], c);
    block(rig, [0.5, 0.2, 0.5], [0.42, 0.04, 0.36], shade(c, 1.12));
    block(rig, [0.5, 0.245, 0.52], [0.34, 0.012, 0.28], [236, 132, 158]);
    let lid = Mat4::from_translation(Vec3::new(0.5, 0.24, 0.16)) * Mat4::from_rotation_x(-0.95);
    rig.boxed(lid, [0.0, 0.05, 0.34], [0.42, 0.04, 0.36], shade(c, 1.12));
    rig.boxed(lid, [0.0, 0.12, 0.32], [0.36, 0.04, 0.3], c);
    rig.boxed(lid, [0.0, 0.006, 0.35], [0.35, 0.01, 0.29], [250, 232, 238]);
    for i in 0..4 {
        let x = -0.3 + i as f32 * 0.2;
        rig.boxed(lid, [x, 0.13, 0.34], [0.035, 0.05, 0.32], ridge);
        block(rig, [0.5 + x, 0.13, 0.84], [0.05, 0.1, 0.03], ridge);
    }
    rig.joint("pearl", Mat4::IDENTITY);
    block(rig, [0.5, 0.33, 0.56], [0.075, 0.075, 0.075], [250, 246, 250]);
    block(rig, [0.5, 0.33, 0.56], [0.095, 0.045, 0.045], [240, 232, 242]);
    block(rig, [0.5, 0.33, 0.56], [0.045, 0.045, 0.095], [240, 232, 242]);
}
