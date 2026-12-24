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
    let loaded = v.loaded();
    match v.kind {
        Craft::Cart => model::draw(out, "vehicles/cart", light, |rig| cart(rig, at, v.travel / WHEEL, loaded)),
        Craft::Boat => {
            let stroke = if rowed { v.travel * 2.4 } else { 0.0 };
            model::draw(out, "vehicles/boat", light, |rig| boat(rig, at, stroke, loaded));
        }
    }
}

pub(super) fn sources() -> Vec<(String, Describe)> {
    let one = Mat4::IDENTITY;
    let cart: Describe = Box::new(move |rig| cart(rig, one, 0.0, true));
    let boat: Describe = Box::new(move |rig| boat(rig, one, 0.0, true));
    vec![("vehicles/cart".to_string(), cart), ("vehicles/boat".to_string(), boat)]
}

fn cart(rig: &mut Rig, at: Mat4, roll: f32, loaded: bool) {
    rig.joint("body", at);
    let mut add = |centre: [f32; 3], half: [f32; 3], color: [u8; 3]| rig.boxed(at, centre, half, color);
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
    if loaded {
        rig.joint("cargo", at);
        rig.boxed(at, [-0.45, 0.76, -0.2], [0.2, 0.17, 0.2], SACK);
        rig.boxed(at, [-0.42, 0.73, 0.27], [0.18, 0.14, 0.18], SACK);
        rig.boxed(at, [-0.45, 0.95, -0.2], [0.07, 0.04, 0.07], BEAM);
    }
    for (name, z) in [("wheel_left", -0.72), ("wheel_right", 0.72)] {
        let hub = at * Mat4::from_translation(Vec3::new(0.0, WHEEL, z)) * Mat4::from_rotation_z(-roll);
        rig.joint(name, hub);
        for i in 0..12 {
            let turn = hub * Mat4::from_rotation_z(i as f32 * std::f32::consts::TAU / 12.0);
            rig.boxed(turn, [0.0, WHEEL - 0.04, 0.0], [0.115, 0.04, 0.045], BEAM);
        }
        for i in 0..4 {
            let turn = hub * Mat4::from_rotation_z(i as f32 * std::f32::consts::FRAC_PI_4);
            rig.boxed(turn, [0.0, 0.0, 0.0], [0.028, WHEEL - 0.07, 0.025], PLANK_LIGHT);
        }
        rig.boxed(hub, [0.0, 0.0, 0.0], [0.08, 0.08, 0.07], IRON);
    }
}

fn boat(rig: &mut Rig, at: Mat4, stroke: f32, loaded: bool) {
    rig.joint("hull", at);
    // The floor sits above the waterline so no water shows inside.
    rig.boxed(at, [-0.05, 0.22, 0.0], [0.68, 0.05, 0.4], PLANK);
    rig.boxed(at, [-0.05, 0.1, 0.0], [0.6, 0.07, 0.08], BEAM);
    for side in [-1.0, 1.0] {
        rig.boxed(at, [-0.08, 0.3, side * 0.45], [0.68, 0.1, 0.045], PLANK);
        rig.boxed(at, [-0.08, 0.44, side * 0.49], [0.7, 0.05, 0.045], PLANK_LIGHT);
        // The bow narrows to a point.
        let bow = at * Mat4::from_translation(Vec3::new(0.84, 0.36, side * 0.23)) * Mat4::from_rotation_y(side * 0.82);
        rig.boxed(bow, [0.0, -0.05, 0.0], [0.34, 0.11, 0.045], PLANK);
        rig.boxed(bow, [0.0, 0.09, 0.0], [0.35, 0.05, 0.05], PLANK_LIGHT);
    }
    rig.boxed(at, [0.73, 0.215, 0.0], [0.12, 0.048, 0.34], PLANK);
    rig.boxed(at, [0.93, 0.21, 0.0], [0.11, 0.046, 0.18], PLANK);
    rig.boxed(at, [1.08, 0.42, 0.0], [0.05, 0.13, 0.05], BEAM);
    rig.boxed(at, [-0.77, 0.34, 0.0], [0.045, 0.16, 0.5], BEAM);
    rig.boxed(at, [-0.45, 0.4, 0.0], [0.13, 0.03, 0.43], PLANK_LIGHT);
    // Oars pull as the boat moves and rest when it is left.
    for (name, side) in [("oar_left", -1.0), ("oar_right", 1.0)] {
        let oar = at
            * Mat4::from_translation(Vec3::new(-0.05, 0.52, side * 0.5))
            * Mat4::from_rotation_y(side * stroke.sin() * 0.55)
            * Mat4::from_rotation_x(side * (0.25 + 0.18 * stroke.cos().max(0.0) - 0.18));
        rig.joint(name, oar);
        rig.boxed(oar, [0.0, 0.0, side * 0.3], [0.022, 0.022, 0.55], BEAM);
        rig.boxed(oar, [0.0, -0.01, side * 0.98], [0.09, 0.014, 0.18], PLANK_LIGHT);
    }
    if loaded {
        rig.joint("cargo", at);
        rig.boxed(at, [0.45, 0.38, 0.0], [0.17, 0.12, 0.2], SACK);
    }
}
