//! The cart and the rowing boat. Built with +x forward, standing on y = 0.

use super::*;
use crate::game::vehicles::{Craft, Vehicle};

const PLANK: [u8; 3] = [150, 104, 64];
const PLANK_LIGHT: [u8; 3] = [170, 122, 78];
const BEAM: [u8; 3] = [104, 70, 44];
const IRON: [u8; 3] = [92, 94, 104];
const SACK: [u8; 3] = [184, 164, 118];

/// Radius of a cart wheel.
const WHEEL: f32 = 0.42;

/// One cart or boat. `rowed` swings the oars when someone is aboard.
pub fn vehicle(out: &mut Vec<FxVertex>, v: &Vehicle, rowed: bool, light: Vec3) {
    // It shudders under a blow.
    let shake = if v.knocks > 0 { (v.knock_time * 40.0).sin() * 0.04 * (v.knock_time - 1.6).max(0.0) } else { 0.0 };
    let at = Mat4::from_translation(v.position) * Mat4::from_rotation_y(-v.yaw) * Mat4::from_rotation_x(shake);
    // Broken ones look weathered.
    let light = if v.health <= 0.0 { light * 0.55 } else { light };
    match v.kind {
        Craft::Cart => cart(out, at, v, light),
        Craft::Boat => boat(out, at, v, rowed, light),
    }
}

fn cart(out: &mut Vec<FxVertex>, at: Mat4, v: &Vehicle, light: Vec3) {
    let mut add = |centre: [f32; 3], half: [f32; 3], color: [u8; 3]| box_at(out, at, centre, half, light, color);
    // Floor, sides and ends of the bed.
    add([0.0, 0.56, 0.0], [0.74, 0.04, 0.56], PLANK);
    for z in [-0.58, 0.58] {
        add([0.0, 0.7, z], [0.76, 0.09, 0.035], PLANK_LIGHT);
        add([0.0, 0.91, z], [0.76, 0.09, 0.035], PLANK);
        for x in [-0.72, 0.0, 0.72] {
            add([x, 0.8, z * 1.07], [0.035, 0.24, 0.02], BEAM);
        }
    }
    add([-0.76, 0.78, 0.0], [0.035, 0.18, 0.58], PLANK);
    add([0.76, 0.72, 0.0], [0.035, 0.12, 0.58], PLANK);
    // The driver's bench.
    add([0.16, 0.82, 0.0], [0.13, 0.03, 0.55], BEAM);
    add([0.0, WHEEL, 0.0], [0.05, 0.05, 0.74], BEAM);
    // Shafts and yoke for the cow.
    for z in [-0.42, 0.42] {
        add([1.28, 0.62, z], [0.56, 0.035, 0.035], BEAM);
    }
    add([1.82, 0.66, 0.0], [0.045, 0.045, 0.48], BEAM);
    if v.loaded() {
        add([-0.45, 0.76, -0.2], [0.2, 0.17, 0.2], SACK);
        add([-0.42, 0.73, 0.27], [0.18, 0.14, 0.18], SACK);
        add([-0.45, 0.95, -0.2], [0.07, 0.04, 0.07], BEAM);
    }
    for z in [-0.72, 0.72] {
        let hub = at * Mat4::from_translation(Vec3::new(0.0, WHEEL, z)) * Mat4::from_rotation_z(-v.travel / WHEEL);
        for i in 0..12 {
            let turn = hub * Mat4::from_rotation_z(i as f32 * std::f32::consts::TAU / 12.0);
            box_at(out, turn, [0.0, WHEEL - 0.04, 0.0], [0.115, 0.04, 0.045], light, BEAM);
        }
        for i in 0..4 {
            let turn = hub * Mat4::from_rotation_z(i as f32 * std::f32::consts::FRAC_PI_4);
            box_at(out, turn, [0.0, 0.0, 0.0], [0.028, WHEEL - 0.07, 0.025], light, PLANK_LIGHT);
        }
        box_at(out, hub, [0.0, 0.0, 0.0], [0.08, 0.08, 0.07], light, IRON);
    }
}

fn boat(out: &mut Vec<FxVertex>, at: Mat4, v: &Vehicle, rowed: bool, light: Vec3) {
    // The floor sits above the waterline so no water shows inside.
    box_at(out, at, [-0.05, 0.22, 0.0], [0.68, 0.05, 0.4], light, PLANK);
    box_at(out, at, [-0.05, 0.1, 0.0], [0.6, 0.07, 0.08], light, BEAM);
    for side in [-1.0, 1.0] {
        box_at(out, at, [-0.08, 0.3, side * 0.45], [0.68, 0.1, 0.045], light, PLANK);
        box_at(out, at, [-0.08, 0.44, side * 0.49], [0.7, 0.05, 0.045], light, PLANK_LIGHT);
        // The bow narrows to a point.
        let bow = at * Mat4::from_translation(Vec3::new(0.84, 0.36, side * 0.23)) * Mat4::from_rotation_y(side * 0.82);
        box_at(out, bow, [0.0, -0.05, 0.0], [0.34, 0.11, 0.045], light, PLANK);
        box_at(out, bow, [0.0, 0.09, 0.0], [0.35, 0.05, 0.05], light, PLANK_LIGHT);
    }
    box_at(out, at, [0.73, 0.215, 0.0], [0.12, 0.048, 0.34], light, PLANK);
    box_at(out, at, [0.93, 0.21, 0.0], [0.11, 0.046, 0.18], light, PLANK);
    box_at(out, at, [1.08, 0.42, 0.0], [0.05, 0.13, 0.05], light, BEAM);
    box_at(out, at, [-0.77, 0.34, 0.0], [0.045, 0.16, 0.5], light, BEAM);
    box_at(out, at, [-0.45, 0.4, 0.0], [0.13, 0.03, 0.43], light, PLANK_LIGHT);
    if v.loaded() {
        box_at(out, at, [0.45, 0.38, 0.0], [0.17, 0.12, 0.2], light, SACK);
    }
    // Oars pull as the boat moves and rest when it is left.
    let stroke = if rowed { v.travel * 2.4 } else { 0.0 };
    for side in [-1.0, 1.0] {
        let oar = at
            * Mat4::from_translation(Vec3::new(-0.05, 0.52, side * 0.5))
            * Mat4::from_rotation_y(side * stroke.sin() * 0.55)
            * Mat4::from_rotation_x(side * (0.25 + 0.18 * stroke.cos().max(0.0) - 0.18));
        box_at(out, oar, [0.0, 0.0, side * 0.3], [0.022, 0.022, 0.55], light, BEAM);
        box_at(out, oar, [0.0, -0.01, side * 0.98], [0.09, 0.014, 0.18], light, PLANK_LIGHT);
    }
}
