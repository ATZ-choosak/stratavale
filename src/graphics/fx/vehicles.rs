//! The cart and the rowing boat. Built with +x forward, standing on y = 0.

use super::*;
use crate::game::vehicles;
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
    // Hulls and machines on water pitch and roll.
    let at = at * Mat4::from_rotation_z(v.pitch) * Mat4::from_rotation_x(v.roll);
    match v.kind {
        Craft::Cart => model::draw(out, "vehicles/cart", light, |rig| cart(rig, at, v.travel / WHEEL, loaded)),
        Craft::Boat => {
            let rowing = if rowed { v.oars } else { [0.0; 2] };
            let oars = Oars { pull: rowing, phase: v.stroke, backing: v.backing };
            model::draw(out, "vehicles/boat", light, |rig| boat(rig, at, &oars, loaded));
        }
        Craft::Motorboat => {
            model::draw(out, "vehicles/motorboat", light, |rig| motorboat(rig, at, v.spin, loaded));
        }
        Craft::Built => built(out, at, v, light),
        Craft::Balloon => {
            model::draw(out, "vehicles/balloon", light, |rig| balloon(rig, at, v.revs > 0.3));
        }
    }
}

/// A machine, block by block: wheels roll, screws spin, engines shake.
fn built(out: &mut Vec<FxVertex>, at: Mat4, v: &Vehicle, light: Vec3) {
    for (i, part) in v.parts.iter().enumerate() {
        let mut centre = at * Mat4::from_translation(part.at);
        // Steered wheels and their pivots turn with the wheel.
        let turned = match part.block.base() {
            Block::DriveWheel | Block::Pivot => vehicles::steered(v, i),
            _ => None,
        };
        if let Some(way) = turned {
            let angle = (v.turning * 0.4).clamp(-0.55, 0.55) * way;
            centre *= Mat4::from_rotation_y(-angle);
        }
        if !part.block.is_shaped() {
            textured_cube(out, centre, 0.5, light, part.block);
            continue;
        }
        let moved = match part.block.base() {
            Block::DriveWheel => Mat4::from_rotation_z(-v.travel / 0.48),
            Block::Propeller => Mat4::from_rotation_x(v.spin),
            Block::Engine | Block::EngineCopper | Block::EngineIron => {
                let shake = (v.spin * 3.0 + i as f32).sin() * 0.012 * v.revs;
                Mat4::from_translation(Vec3::Y * shake)
            }
            _ => Mat4::IDENTITY,
        };
        let facing = Mat4::from_rotation_y(-(part.block.quarter() as f32) * std::f32::consts::FRAC_PI_2);
        let cell = centre * facing * moved * Mat4::from_translation(Vec3::splat(-0.5));
        model::draw_at(out, &block_model(part.block), cell, light);
    }
}

pub(super) fn sources() -> Vec<(String, Describe)> {
    let one = Mat4::IDENTITY;
    let cart: Describe = Box::new(move |rig| cart(rig, one, 0.0, true));
    let still = Oars { pull: [0.0; 2], phase: 0.0, backing: 1.0 };
    let boat: Describe = Box::new(move |rig| boat(rig, one, &still, true));
    let motor: Describe = Box::new(move |rig| motorboat(rig, one, 0.0, true));
    let balloon: Describe = Box::new(move |rig| balloon(rig, one, true));
    vec![
        ("vehicles/balloon".to_string(), balloon),
        ("vehicles/cart".to_string(), cart),
        ("vehicles/boat".to_string(), boat),
        ("vehicles/motorboat".to_string(), motor),
    ]
}

fn balloon(rig: &mut Rig, at: Mat4, flame: bool) {
    rig.joint("basket", at);
    rig.boxed(at, [0.0, 0.08, 0.0], [0.66, 0.06, 0.66], BEAM);
    for side in [-0.66, 0.66] {
        rig.boxed(at, [side, 0.4, 0.0], [0.05, 0.3, 0.7], PLANK);
        rig.boxed(at, [0.0, 0.4, side], [0.62, 0.3, 0.05], PLANK_LIGHT);
        rig.boxed(at, [side, 0.72, 0.0], [0.07, 0.04, 0.72], BEAM);
        rig.boxed(at, [0.0, 0.72, side], [0.66, 0.04, 0.07], BEAM);
        for z in [-0.66, 0.66] {
            rig.boxed(at, [side, 1.65, z], [0.02, 0.95, 0.02], SACK);
        }
    }
    rig.boxed(at, [0.0, 2.3, 0.0], [0.18, 0.1, 0.18], IRON);
    for z in [-0.66, 0.66] {
        rig.boxed(at, [0.0, 2.3, z * 0.5], [0.03, 0.03, 0.35], IRON);
    }
    // The bag, ring by ring, in two colours.
    rig.joint("bag", at);
    let rings: [(f32, f32); 7] =
        [(2.85, 0.6), (3.25, 1.05), (3.75, 1.45), (4.35, 1.7), (4.95, 1.65), (5.45, 1.3), (5.82, 0.75)];
    for (i, (y, half)) in rings.into_iter().enumerate() {
        let tall = match i {
            0 | 1 => 0.2,
            2 => 0.3,
            3 | 4 => 0.3,
            5 => 0.2,
            _ => 0.17,
        };
        let color = if i % 2 == 0 { [190, 70, 56] } else { [224, 208, 170] };
        rig.boxed(at, [0.0, y, 0.0], [half, tall, half * 0.72], color);
        rig.boxed(at, [0.0, y, 0.0], [half * 0.72, tall - 0.01, half], color);
    }
    if flame {
        rig.joint("flame", at);
        rig.boxed(at, [0.0, 2.52, 0.0], [0.09, 0.14, 0.09], [255, 170, 40]);
        rig.boxed(at, [0.0, 2.68, 0.0], [0.05, 0.08, 0.05], [255, 232, 130]);
    }
}

/// How the oars are being worked.
#[derive(Clone, Copy)]
struct Oars {
    pull: [f32; 2],
    phase: f32,
    backing: f32,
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

fn boat(rig: &mut Rig, at: Mat4, oars: &Oars, loaded: bool) {
    hull(rig, at, loaded);
    // Blades sweep back through the water, then lift and swing forward.
    for ((name, side), pull) in [("oar_left", -1.0), ("oar_right", 1.0)].into_iter().zip(oars.pull) {
        let sweep = oars.phase.cos() * 0.6 * pull * oars.backing;
        let dip = 0.07 + pull * (0.14 + oars.phase.sin() * 0.22);
        let oar = at
            * Mat4::from_translation(Vec3::new(-0.05, 0.52, side * 0.5))
            * Mat4::from_rotation_y(side * sweep)
            * Mat4::from_rotation_x(side * dip);
        rig.joint(name, oar);
        rig.boxed(oar, [0.0, 0.0, side * 0.3], [0.022, 0.022, 0.55], BEAM);
        rig.boxed(oar, [0.0, -0.01, side * 0.98], [0.09, 0.014, 0.18], PLANK_LIGHT);
    }
}

/// The same hull with an engine hung on its stern.
fn motorboat(rig: &mut Rig, at: Mat4, spin: f32, loaded: bool) {
    hull(rig, at, loaded);
    rig.joint("motor", at);
    rig.boxed(at, [-0.93, 0.56, 0.0], [0.13, 0.12, 0.13], IRON);
    rig.boxed(at, [-0.93, 0.7, 0.0], [0.1, 0.025, 0.1], [196, 70, 52]);
    rig.boxed(at, [-0.9, 0.25, 0.0], [0.035, 0.22, 0.03], IRON);
    rig.boxed(at, [-0.74, 0.55, 0.14], [0.13, 0.018, 0.018], BEAM);
    let hub = at * Mat4::from_translation(Vec3::new(-0.97, 0.05, 0.0)) * Mat4::from_rotation_x(spin);
    rig.joint("screw", hub);
    rig.boxed(hub, [0.0, 0.0, 0.0], [0.06, 0.035, 0.035], IRON);
    rig.boxed(hub, [-0.03, 0.0, 0.0], [0.012, 0.15, 0.035], [196, 150, 80]);
    rig.boxed(hub, [-0.03, 0.0, 0.0], [0.012, 0.035, 0.15], [196, 150, 80]);
}

fn hull(rig: &mut Rig, at: Mat4, loaded: bool) {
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
    if loaded {
        rig.joint("cargo", at);
        rig.boxed(at, [0.45, 0.38, 0.0], [0.17, 0.12, 0.2], SACK);
    }
}
