//! The animals of the sea, and the sea people.

use super::*;

const TAU: f32 = std::f32::consts::TAU;

/// One swimmer. `base` is where its belly rests, tilted the way it swims.
pub(super) fn swimmer(b: &mut Builder, mob: &Mob, base: Mat4, time: f32) {
    let flex = mob.walk.sin();
    match mob.kind {
        Kind::ReefFish => {
            // A little damsel: violet in front, gold behind.
            let coat = |p: Vec3| if p.x > -0.02 + p.y * 0.4 { [126, 70, 196] } else { [250, 202, 62] };
            b.rig.joint("body", base);
            b.part(base, [0.02, 0.12, 0.0], [0.24, 0.17, 0.08], coat);
            b.plain(base, [0.155, 0.115, 0.0], [0.05, 0.1, 0.065], [150, 92, 214]);
            b.plain(base, [-0.02, 0.225, 0.0], [0.15, 0.05, 0.015], [98, 52, 168]);
            b.plain(base, [-0.03, 0.02, 0.0], [0.1, 0.04, 0.015], [250, 202, 62]);
            eyes(b, base, [0.13, 0.145], 0.034, 0.028);
            fish_tail(b, base, [-0.1, 0.12], flex, 0.1, 0.15, [250, 214, 96]);
        }
        Kind::Tang => {
            let coat = |p: Vec3| {
                let sweep = (p.y - 0.03 + (p.x * 5.0).sin() * 0.03).abs() < 0.035 && p.x < 0.1;
                if sweep { [18, 26, 62] } else { [44, 108, 232] }
            };
            b.rig.joint("body", base);
            b.part(base, [0.0, 0.16, 0.0], [0.34, 0.24, 0.07], coat);
            b.plain(base, [0.19, 0.15, 0.0], [0.06, 0.13, 0.055], [58, 126, 240]);
            b.plain(base, [-0.01, 0.3, 0.0], [0.3, 0.04, 0.015], [18, 26, 62]);
            b.plain(base, [-0.03, 0.025, 0.0], [0.24, 0.035, 0.015], [18, 26, 62]);
            eyes(b, base, [0.16, 0.19], 0.036, 0.03);
            fish_tail(b, base, [-0.16, 0.16], flex, 0.11, 0.22, [252, 216, 56]);
        }
        Kind::Angelfish => {
            let coat = |p: Vec3| {
                let band = ((p.x + 0.2) * 9.0).rem_euclid(1.0) < 0.36;
                if band { [34, 36, 48] } else { [250, 226, 130] }
            };
            b.rig.joint("body", base);
            b.part(base, [0.0, 0.2, 0.0], [0.28, 0.26, 0.06], coat);
            b.plain(base, [0.165, 0.19, 0.0], [0.06, 0.12, 0.05], [236, 240, 240]);
            // Long trailing fins above and below.
            for (y, h, x) in [(0.36, 0.08, 0.0), (0.42, 0.08, -0.08), (0.48, 0.06, -0.15)] {
                b.plain(base, [x, y, 0.0], [0.14, h, 0.015], [250, 206, 90]);
            }
            for (y, h, x) in [(0.05, 0.06, -0.03), (0.026, 0.05, -0.11)] {
                b.plain(base, [x, y, 0.012], [0.12, h, 0.012], [250, 206, 90]);
            }
            eyes(b, base, [0.14, 0.23], 0.032, 0.03);
            fish_tail(b, base, [-0.14, 0.2], flex, 0.09, 0.17, [236, 240, 240]);
        }
        Kind::Seahorse => {
            let coat = |p: Vec3| {
                if (p.y * 22.0).rem_euclid(1.0) < 0.3 { [214, 118, 48] } else { [246, 168, 70] }
            };
            let sway = base * Mat4::from_rotation_z(flex * 0.06);
            b.rig.joint("body", sway);
            b.part(sway, [0.0, 0.32, 0.0], [0.12, 0.2, 0.1], coat);
            b.part(sway, [-0.01, 0.2, 0.0], [0.09, 0.08, 0.08], coat);
            b.part(sway, [0.0, 0.14, 0.0], [0.06, 0.07, 0.06], coat);
            b.part(sway, [0.03, 0.09, 0.0], [0.07, 0.05, 0.05], coat);
            b.part(sway, [0.075, 0.115, 0.0], [0.035, 0.05, 0.045], coat);
            b.part(sway, [0.02, 0.45, 0.0], [0.09, 0.1, 0.08], coat);
            // The head, its long snout and little crown.
            b.part(sway, [0.05, 0.52, 0.0], [0.13, 0.1, 0.09], coat);
            b.plain(sway, [0.15, 0.505, 0.0], [0.1, 0.04, 0.04], [250, 196, 110]);
            for x in [-0.01, 0.03, 0.07] {
                b.plain(sway, [x, 0.59, 0.0], [0.02, 0.05, 0.03], [250, 214, 120]);
            }
            eyes(b, sway, [0.075, 0.535], 0.046, 0.03);
            let fin = sway * Mat4::from_translation(Vec3::new(-0.06, 0.34, 0.0)) * Mat4::from_rotation_y(flex * 0.8);
            b.rig.joint("fin", fin);
            b.plain(fin, [-0.045, 0.0, 0.0], [0.09, 0.12, 0.012], [252, 220, 140]);
        }
        Kind::Turtle => turtle(b, mob, base),
        Kind::Jellyfish => jellyfish(b, mob, base, time),
        Kind::Ray => ray(b, mob, base),
        Kind::Dolphin => {
            let coat = |p: Vec3| if p.y < -0.1 { [214, 224, 230] } else { [92, 124, 150] };
            let bend = (mob.walk * 0.7).sin();
            b.rig.joint("body", base);
            b.part(base, [0.05, 0.3, 0.0], [0.8, 0.4, 0.38], coat);
            b.part(base, [0.52, 0.3, 0.0], [0.2, 0.32, 0.3], coat);
            b.part(base, [0.66, 0.31, 0.0], [0.14, 0.24, 0.24], coat);
            b.plain(base, [0.8, 0.25, 0.0], [0.2, 0.09, 0.12], [120, 150, 172]);
            b.plain(base, [0.79, 0.2, 0.0], [0.17, 0.03, 0.1], [226, 232, 236]);
            for (x, y, w) in [(0.02, 0.54, 0.22), (-0.03, 0.61, 0.15), (-0.08, 0.67, 0.08)] {
                b.plain(base, [x, y, 0.0], [w, 0.08, 0.04], [74, 102, 128]);
            }
            eyes(b, base, [0.6, 0.31], 0.152, 0.035);
            flippers(b, base, [0.3, 0.17, 0.18], [0.16, 0.035, 0.26], 0.35 + bend * 0.12, [74, 102, 128]);
            // It beats its tail up and down, not from side to side.
            let tail = base * Mat4::from_translation(Vec3::new(-0.34, 0.31, 0.0)) * Mat4::from_rotation_z(bend * 0.3);
            b.rig.joint("tail", tail);
            b.part(tail, [-0.14, 0.0, 0.0], [0.32, 0.27, 0.24], coat);
            b.plain(tail, [-0.36, 0.0, 0.0], [0.2, 0.15, 0.13], [92, 124, 150]);
            let fluke = tail * Mat4::from_translation(Vec3::new(-0.45, 0.0, 0.0)) * Mat4::from_rotation_z(bend * 0.35);
            b.rig.joint("fluke", fluke);
            b.plain(fluke, [-0.06, 0.0, 0.0], [0.16, 0.035, 0.3], [74, 102, 128]);
            b.plain(fluke, [-0.12, 0.0, 0.0], [0.12, 0.03, 0.5], [74, 102, 128]);
        }
        Kind::Shark => shark(b, mob, base),
        Kind::Whale => whale(b, mob, base),
        _ => merfolk(b, mob, base, time),
    }
}

/// An eye on each side of a narrow head.
fn eyes(b: &mut Builder, at: Mat4, [x, y]: [f32; 2], out: f32, size: f32) {
    for side in [-1.0, 1.0] {
        b.plain(at, [x, y, side * out], [size * 1.4, size * 1.4, 0.012], WHITE);
        b.plain(at, [x + size * 0.15, y, side * (out + 0.004)], [size * 0.8, size * 0.9, 0.012], EYE);
    }
}

fn fish_tail(b: &mut Builder, base: Mat4, [x, y]: [f32; 2], flex: f32, long: f32, tall: f32, color: [u8; 3]) {
    let tail = base * Mat4::from_translation(Vec3::new(x, y, 0.0)) * Mat4::from_rotation_y(flex * 0.6);
    b.rig.joint("tail", tail);
    b.plain(tail, [-long * 0.3, 0.0, 0.0], [long * 0.6, tall * 0.45, 0.03], color);
    b.plain(tail, [-long * 0.85, 0.0, 0.0], [long * 0.5, tall, 0.018], shade(color, 0.88));
}

/// A pair of fins held out from the sides and slanted down by `droop`.
fn flippers(b: &mut Builder, base: Mat4, at: [f32; 3], size: [f32; 3], droop: f32, color: [u8; 3]) {
    for (name, side) in [("fin_left", -1.0), ("fin_right", 1.0)] {
        let root = Vec3::new(at[0], at[1], side * at[2]);
        let fin = base * Mat4::from_translation(root) * Mat4::from_rotation_x(side * droop);
        b.rig.joint(name, fin);
        b.plain(fin, [0.0, 0.0, side * size[2] * 0.3], [size[0], size[1], size[2] * 0.6], color);
        b.plain(
            fin,
            [-size[0] * 0.25, 0.0, side * size[2] * 0.78],
            [size[0] * 0.65, size[1] * 0.8, size[2] * 0.44],
            shade(color, 0.9),
        );
    }
}

fn turtle(b: &mut Builder, mob: &Mob, base: Mat4) {
    let skin = [112, 150, 92];
    let shell = |p: Vec3| {
        let (x, z) = ((p.x * 6.0 + 10.0).fract(), (p.z * 6.0 + 10.0).fract());
        if x < 0.16 || z < 0.16 { [66, 58, 34] } else { [140, 104, 54] }
    };
    let stroke = (mob.walk * 0.45).sin();
    b.rig.joint("body", base);
    b.plain(base, [0.0, 0.13, 0.0], [0.74, 0.08, 0.6], [216, 200, 140]);
    b.part(base, [0.0, 0.2, 0.0], [0.86, 0.1, 0.72], shell);
    b.part(base, [-0.01, 0.28, 0.0], [0.66, 0.09, 0.54], shell);
    b.part(base, [-0.02, 0.34, 0.0], [0.4, 0.06, 0.32], shell);
    b.plain(base, [-0.45, 0.16, 0.0], [0.1, 0.05, 0.08], skin);
    b.plain(base, [0.47, 0.2, 0.0], [0.14, 0.11, 0.13], skin);
    b.part(
        base,
        [0.6, 0.23, 0.0],
        [0.18, 0.16, 0.18],
        |p| {
            if cell_noise(p, 18.0, 5) < 0.3 { [84, 118, 70] } else { skin }
        },
    );
    b.plain(base, [0.7, 0.2, 0.0], [0.04, 0.06, 0.1], [196, 184, 120]);
    eyes(b, base, [0.63, 0.26], 0.092, 0.03);
    for (name, side) in [("fin_front_left", -1.0), ("fin_front_right", 1.0)] {
        let root = base
            * Mat4::from_translation(Vec3::new(0.27, 0.17, side * 0.32))
            * Mat4::from_rotation_y(side * (0.45 + stroke * 0.2))
            * Mat4::from_rotation_x(side * stroke * 0.5);
        b.rig.joint(name, root);
        b.plain(root, [0.0, 0.0, side * 0.16], [0.17, 0.045, 0.34], skin);
        b.plain(root, [-0.05, 0.0, side * 0.4], [0.12, 0.035, 0.18], [92, 128, 76]);
    }
    for (name, side) in [("fin_back_left", -1.0), ("fin_back_right", 1.0)] {
        let root = base
            * Mat4::from_translation(Vec3::new(-0.33, 0.15, side * 0.25))
            * Mat4::from_rotation_y(side * (0.7 - stroke * 0.25));
        b.rig.joint(name, root);
        b.plain(root, [-0.05, 0.0, side * 0.09], [0.13, 0.04, 0.22], skin);
    }
}

fn jellyfish(b: &mut Builder, mob: &Mob, base: Mat4, time: f32) {
    // The bell squeezes and lets go.
    let beat = (time * 2.2 + mob.position.x).sin();
    let bell = base
        * Mat4::from_translation(Vec3::Y * (0.72 + beat * 0.03))
        * Mat4::from_scale(Vec3::new(1.0 - beat * 0.09, 1.0 + beat * 0.12, 1.0 - beat * 0.09));
    b.rig.joint("bell", bell);
    b.plain(bell, [0.0, 0.0, 0.0], [0.5, 0.1, 0.5], [226, 132, 214]);
    b.plain(bell, [0.0, 0.09, 0.0], [0.42, 0.1, 0.42], [238, 160, 230]);
    b.plain(bell, [0.0, 0.16, 0.0], [0.26, 0.06, 0.26], [250, 198, 244]);
    for (x, z) in [(0.12, 0.0), (-0.12, 0.0), (0.0, 0.12), (0.0, -0.12)] {
        b.plain(bell, [x, 0.142, z], [0.07, 0.012, 0.07], [255, 236, 170]);
        b.plain(bell, [x * 2.1, -0.02, z * 2.1], [0.05, 0.09, 0.05], [196, 104, 206]);
    }
    for i in 0..6 {
        let around = i as f32 / 6.0 * TAU;
        let (x, z) = (around.cos() * 0.16, around.sin() * 0.16);
        let trail = (time * 1.8 + i as f32 * 1.3 + mob.position.z).sin() * 0.16;
        let arm = base
            * Mat4::from_translation(Vec3::new(x, 0.68, z))
            * Mat4::from_rotation_z(trail)
            * Mat4::from_rotation_x(trail * 0.7);
        b.rig.joint(&format!("arm{i}"), arm);
        let long = if i % 2 == 0 { 0.58 } else { 0.42 };
        b.part(arm, [0.0, -long / 2.0, 0.0], [0.035, long, 0.035], |p| {
            if (p.y * 12.0).rem_euclid(1.0) < 0.35 { [255, 214, 246] } else { [214, 140, 226] }
        });
    }
}

fn ray(b: &mut Builder, mob: &Mob, base: Mat4) {
    let back = |p: Vec3| {
        if p.y < -0.02 {
            [236, 236, 228]
        } else if cell_noise(p, 9.0, 41) < 0.14 {
            [232, 236, 226]
        } else {
            [58, 78, 104]
        }
    };
    let beat = (mob.walk * 0.45).sin();
    b.rig.joint("body", base);
    b.part(base, [0.0, 0.14, 0.0], [0.7, 0.12, 0.36], back);
    b.part(base, [0.38, 0.14, 0.0], [0.12, 0.1, 0.26], back);
    for side in [-1.0, 1.0] {
        b.plain(base, [0.47, 0.13, side * 0.12], [0.1, 0.05, 0.04], [46, 62, 86]);
        b.plain(base, [0.3, 0.21, side * 0.13], [0.06, 0.04, 0.05], [46, 62, 86]);
        b.plain(base, [0.325, 0.215, side * 0.13], [0.02, 0.025, 0.035], EYE);
    }
    for (inner, outer, side) in [("wing_left", "tip_left", -1.0), ("wing_right", "tip_right", 1.0)] {
        let wing = base
            * Mat4::from_translation(Vec3::new(0.0, 0.14, side * 0.17))
            * Mat4::from_rotation_x(-side * beat * 0.4);
        b.rig.joint(inner, wing);
        b.part(wing, [-0.02, 0.0, side * 0.15], [0.58, 0.075, 0.32], back);
        let lag = (mob.walk * 0.45 - 0.9).sin();
        let tip = wing
            * Mat4::from_translation(Vec3::new(-0.05, 0.0, side * 0.3))
            * Mat4::from_rotation_x(-side * lag * 0.45);
        b.rig.joint(outer, tip);
        b.part(tip, [-0.02, 0.0, side * 0.12], [0.38, 0.05, 0.26], back);
        b.part(tip, [-0.08, 0.0, side * 0.31], [0.18, 0.045, 0.14], back);
    }
    let tail = base
        * Mat4::from_translation(Vec3::new(-0.34, 0.14, 0.0))
        * Mat4::from_rotation_y((mob.walk * 0.4).sin() * 0.2);
    b.rig.joint("tail", tail);
    b.plain(tail, [-0.2, 0.0, 0.0], [0.42, 0.045, 0.045], [58, 78, 104]);
    b.plain(tail, [-0.58, 0.0, 0.0], [0.38, 0.025, 0.025], [40, 54, 76]);
}

fn shark(b: &mut Builder, mob: &Mob, base: Mat4) {
    let coat = |p: Vec3| if p.y < -0.08 { [226, 230, 230] } else { [106, 122, 136] };
    let fin = [86, 100, 114];
    let sway = (mob.walk * 0.6).sin();
    b.rig.joint("body", base);
    b.part(base, [0.05, 0.36, 0.0], [0.9, 0.5, 0.44], coat);
    b.part(base, [0.62, 0.38, 0.0], [0.3, 0.4, 0.38], coat);
    b.part(base, [0.86, 0.42, 0.0], [0.24, 0.26, 0.3], coat);
    b.plain(base, [1.0, 0.44, 0.0], [0.08, 0.14, 0.18], [118, 134, 148]);
    // The mouth and its teeth.
    b.plain(base, [0.8, 0.25, 0.0], [0.24, 0.05, 0.26], [146, 60, 62]);
    for i in 0..5 {
        b.plain(base, [0.915, 0.262, -0.1 + i as f32 * 0.05], [0.02, 0.05, 0.026], [250, 250, 244]);
    }
    for side in [-1.0, 1.0] {
        b.plain(base, [0.84, 0.44, side * 0.152], [0.05, 0.05, 0.015], EYE);
        for x in [0.38, 0.45, 0.52] {
            b.plain(base, [x, 0.38, side * 0.222], [0.02, 0.16, 0.012], [70, 82, 94]);
        }
    }
    for (x, y, w) in [(0.06, 0.66, 0.34), (0.01, 0.75, 0.25), (-0.04, 0.84, 0.16), (-0.08, 0.91, 0.08)] {
        b.plain(base, [x, y, 0.0], [w, 0.1, 0.05], fin);
    }
    flippers(b, base, [0.3, 0.2, 0.2], [0.26, 0.045, 0.4], 0.45, fin);
    let tail = base * Mat4::from_translation(Vec3::new(-0.38, 0.38, 0.0)) * Mat4::from_rotation_y(sway * 0.32);
    b.rig.joint("tail", tail);
    b.part(tail, [-0.18, 0.0, 0.0], [0.4, 0.34, 0.28], coat);
    b.plain(tail, [-0.46, 0.01, 0.0], [0.24, 0.19, 0.15], [106, 122, 136]);
    let fluke = tail
        * Mat4::from_translation(Vec3::new(-0.56, 0.02, 0.0))
        * Mat4::from_rotation_y((mob.walk * 0.6 - 0.8).sin() * 0.4);
    b.rig.joint("fluke", fluke);
    for (x, y, h) in [(-0.02, 0.06, 0.2), (-0.09, 0.2, 0.18), (-0.15, 0.33, 0.14), (-0.07, -0.1, 0.16)] {
        b.plain(fluke, [x, y, 0.0], [0.13, h, 0.04], fin);
    }
}

fn whale(b: &mut Builder, mob: &Mob, base: Mat4) {
    let hide = [52, 74, 100];
    let coat = move |p: Vec3| {
        if p.y < -0.32 {
            // Long grooves run down the throat.
            if (p.z * 7.0).rem_euclid(1.0) < 0.25 { [170, 182, 188] } else { [216, 224, 226] }
        } else if cell_noise(p, 3.0, 23) < 0.12 {
            [74, 98, 124]
        } else {
            hide
        }
    };
    let bend = (mob.walk * 0.3).sin();
    b.rig.joint("body", base);
    b.part(base, [0.2, 0.95, 0.0], [2.6, 1.6, 1.7], coat);
    b.part(base, [1.75, 0.9, 0.0], [0.7, 1.4, 1.5], coat);
    b.part(base, [2.25, 0.82, 0.0], [0.5, 1.1, 1.2], coat);
    b.plain(base, [2.1, 0.62, 0.0], [0.84, 0.05, 1.3], [30, 42, 60]);
    b.plain(base, [1.2, 1.78, 0.0], [0.3, 0.06, 0.26], [40, 58, 82]);
    for side in [-1.0, 1.0] {
        b.plain(base, [1.72, 0.78, side * 0.756], [0.12, 0.12, 0.02], WHITE);
        b.plain(base, [1.74, 0.78, side * 0.764], [0.07, 0.08, 0.02], EYE);
    }
    b.plain(base, [-0.75, 1.82, 0.0], [0.34, 0.16, 0.12], [40, 58, 82]);
    flippers(b, base, [1.0, 0.42, 0.8], [0.5, 0.1, 1.1], 0.4 + bend * 0.2, [44, 64, 88]);
    let tail = base * Mat4::from_translation(Vec3::new(-1.05, 1.0, 0.0)) * Mat4::from_rotation_z(bend * 0.14);
    b.rig.joint("tail", tail);
    b.part(tail, [-0.4, 0.0, 0.0], [1.0, 1.15, 1.15], coat);
    let stem = tail * Mat4::from_translation(Vec3::new(-0.85, 0.0, 0.0)) * Mat4::from_rotation_z(bend * 0.16);
    b.rig.joint("stem", stem);
    b.plain(stem, [-0.35, 0.05, 0.0], [0.9, 0.62, 0.6], hide);
    let fluke = stem * Mat4::from_translation(Vec3::new(-0.75, 0.05, 0.0)) * Mat4::from_rotation_z(bend * 0.25);
    b.rig.joint("fluke", fluke);
    b.plain(fluke, [-0.1, 0.0, 0.0], [0.5, 0.18, 0.7], [44, 64, 88]);
    b.plain(fluke, [-0.3, 0.0, 0.0], [0.42, 0.13, 1.5], [44, 64, 88]);
    b.plain(fluke, [-0.46, 0.0, 0.0], [0.26, 0.1, 2.0], [38, 56, 78]);
}

/// The sea people swim upright, their long tails below them.
fn merfolk(b: &mut Builder, mob: &Mob, base: Mat4, time: f32) {
    let skin = [126, 186, 178];
    let gold = [226, 186, 92];
    let scales = |p: Vec3| {
        let row = (p.y * 16.0).floor();
        let odd = (p.z * 14.0 + row * 0.5).rem_euclid(1.0) < 0.35;
        if odd { [48, 158, 150] } else { [30, 116, 128] }
    };
    let sway = (mob.walk * 0.5).sin();
    b.rig.joint("body", base);
    b.part(
        base,
        [0.0, 0.92, 0.0],
        [0.2, 0.36, 0.34],
        |p| if p.y > -0.02 && p.y < 0.13 { [206, 112, 142] } else { skin },
    );
    b.plain(base, [0.0, 0.73, 0.0], [0.22, 0.05, 0.36], gold);
    b.plain(base, [0.105, 1.07, 0.0], [0.02, 0.05, 0.16], gold);
    for (name, side) in [("arm_left", -1.0), ("arm_right", 1.0)] {
        let arm = base
            * Mat4::from_translation(Vec3::new(0.0, 1.05, side * 0.21))
            * Mat4::from_rotation_x(-side * (0.35 + (time * 1.6).sin() * 0.12))
            * Mat4::from_rotation_z(0.25 + side * sway * 0.25);
        b.rig.joint(name, arm);
        b.plain(arm, [0.0, -0.2, 0.0], [0.1, 0.44, 0.1], skin);
        b.plain(arm, [0.0, -0.3, 0.0], [0.115, 0.05, 0.115], gold);
        b.plain(arm, [-0.07, -0.26, 0.0], [0.06, 0.16, 0.02], [70, 176, 166]);
    }
    let head =
        base * Mat4::from_translation(Vec3::new(0.0, 1.12, 0.0)) * Mat4::from_rotation_y((time * 0.7).sin() * 0.25);
    b.rig.joint("head", head);
    b.part(head, [0.0, 0.16, 0.0], [0.3, 0.3, 0.3], |p| {
        let hair = p.y > 0.09 || p.x < -0.04;
        if hair { shade([196, 84, 108], 0.85 + 0.3 * cell_noise(p, 12.0, 3)) } else { skin }
    });
    b.plain(head, [-0.13, -0.08, 0.0], [0.08, 0.3, 0.28], [176, 70, 96]);
    b.plain(head, [0.0, 0.33, 0.0], [0.26, 0.05, 0.26], gold);
    for (x, z) in [(0.1, 0.0), (0.0, 0.1), (0.0, -0.1)] {
        b.plain(head, [x, 0.38, z], [0.04, 0.08, 0.04], gold);
    }
    b.plain(head, [0.13, 0.35, 0.0], [0.03, 0.05, 0.05], [244, 246, 250]);
    for side in [-1.0, 1.0] {
        b.eye(head, 0.15, 0.17, side * 0.07);
        b.plain(head, [-0.02, 0.15, side * 0.18], [0.1, 0.12, 0.06], [70, 176, 166]);
    }
    let tail = base * Mat4::from_translation(Vec3::new(0.0, 0.72, 0.0)) * Mat4::from_rotation_z(-0.18 + sway * 0.16);
    b.rig.joint("tail", tail);
    b.part(tail, [0.0, -0.14, 0.0], [0.2, 0.3, 0.3], scales);
    b.part(tail, [-0.01, -0.36, 0.0], [0.16, 0.18, 0.22], scales);
    let fin = tail
        * Mat4::from_translation(Vec3::new(-0.01, -0.43, 0.0))
        * Mat4::from_rotation_z(-0.1 + (mob.walk * 0.5 - 0.9).sin() * 0.3);
    b.rig.joint("tail_fin", fin);
    b.part(fin, [0.0, -0.06, 0.0], [0.1, 0.14, 0.13], scales);
    b.plain(fin, [0.0, -0.14, 0.0], [0.04, 0.08, 0.34], [74, 190, 176]);
    b.plain(fin, [0.0, -0.2, 0.0], [0.03, 0.05, 0.46], [110, 214, 196]);
}

/// Where the parts of the body are, for what is worn on them.
pub(super) struct Limbs {
    pub hand: Mat4,
    pub torso: Mat4,
    pub head: Mat4,
    pub legs: [Mat4; 2],
    pub arms: [Mat4; 2],
}

/// Diving gear as worn over the body.
pub(super) fn gear(rig: &mut Rig, limbs: &Limbs, worn: Gear) {
    const RUBBER: [u8; 3] = [34, 40, 58];
    const TRIM: [u8; 3] = [66, 176, 190];
    let mut b = Builder { rig };
    if worn.suit {
        let torso = limbs.torso;
        b.rig.joint("suit", torso);
        b.part(torso, [0.0, 1.06, 0.0], [0.29, 0.7, 0.53], |p| {
            if p.x > 0.12 && p.z.abs() < 0.03 || p.y.abs() < 0.03 { TRIM } else { RUBBER }
        });
        for (name, leg) in ["suit_leg_right", "suit_leg_left"].into_iter().zip(limbs.legs) {
            b.rig.joint(name, leg);
            b.plain(leg, [0.0, -0.3, 0.0], [0.245, 0.56, 0.25], RUBBER);
            b.plain(leg, [0.0, -0.57, 0.0], [0.255, 0.05, 0.26], TRIM);
        }
        for (name, arm) in ["suit_arm_left", "suit_arm_right"].into_iter().zip(limbs.arms) {
            b.rig.joint(name, arm);
            b.plain(arm, [0.0, -0.27, 0.0], [0.215, 0.64, 0.215], RUBBER);
            b.plain(arm, [0.0, -0.58, 0.0], [0.225, 0.05, 0.225], TRIM);
        }
    }
    if worn.tank {
        let at = limbs.torso;
        b.rig.joint("tank", at);
        b.plain(at, [-0.25, 1.06, 0.0], [0.2, 0.56, 0.26], [244, 190, 60]);
        b.plain(at, [-0.25, 1.06, 0.0], [0.26, 0.56, 0.2], [244, 190, 60]);
        b.plain(at, [-0.25, 1.38, 0.0], [0.1, 0.1, 0.1], [168, 176, 188]);
        b.plain(at, [-0.25, 1.18, 0.0], [0.27, 0.05, 0.27], RUBBER);
        b.plain(at, [-0.25, 0.92, 0.0], [0.27, 0.05, 0.27], RUBBER);
        for side in [-1.0, 1.0] {
            b.plain(at, [0.0, 1.1, side * 0.17], [0.31, 0.64, 0.06], RUBBER);
        }
    }
    if worn.mask {
        let head = limbs.head;
        b.rig.joint("mask", head);
        b.plain(head, [0.235, 0.24, 0.0], [0.06, 0.18, 0.38], RUBBER);
        for side in [-1.0, 1.0] {
            b.plain(head, [0.27, 0.25, side * 0.09], [0.012, 0.12, 0.14], [126, 206, 226]);
            b.plain(head, [0.0, 0.25, side * 0.22], [0.44, 0.06, 0.02], RUBBER);
        }
        b.plain(head, [-0.22, 0.25, 0.0], [0.02, 0.06, 0.44], RUBBER);
        b.plain(head, [0.12, 0.36, 0.25], [0.05, 0.5, 0.05], [236, 122, 52]);
        b.plain(head, [0.2, 0.1, 0.21], [0.12, 0.05, 0.1], [236, 122, 52]);
    }
    if worn.fins {
        for (name, leg) in ["flipper_right", "flipper_left"].into_iter().zip(limbs.legs) {
            b.rig.joint(name, leg);
            b.plain(leg, [0.02, -0.66, 0.0], [0.3, 0.12, 0.27], [38, 92, 180]);
            b.plain(leg, [0.32, -0.7, 0.0], [0.36, 0.035, 0.3], [52, 124, 220]);
            b.plain(leg, [0.55, -0.7, 0.0], [0.14, 0.03, 0.36], [80, 150, 236]);
        }
    }
}
