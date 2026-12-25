//! Models of things held, dropped and placed, and the first-person arm.

use super::*;
use crate::graphics::pack;
use crate::world::block::Crop;
use crate::world::shapes;

/// The sizes the built-in models are made at; drawing scales them.
pub(super) const TORCH_LENGTH: f32 = 0.36;
pub(super) const BUCKET_SIZE: f32 = 0.105;
pub(super) const MEAT_SIZE: f32 = 0.082;
const SLEEVE_LENGTH: f32 = 0.3;

/// The part of a file's name that stands for `block`.
pub fn asset_name(block: Block) -> String {
    block.name().to_lowercase().replace(' ', "_")
}

/// The model of a crop at one stage, or of any other block with a shape of its
/// own.
pub fn block_model(block: Block) -> String {
    match block.crop() {
        Some((crop, stage)) => format!("blocks/{}_{}", crop.name().to_lowercase().replace(' ', "_"), stage + 1),
        None => format!("blocks/{}", asset_name(block)),
    }
}

/// A tool with its grip at `at` and its handle rising along +y, about 0.6
/// long. The head faces +x.
fn tool(rig: &mut Rig, at: Mat4, block: Block) {
    const WOOD: [u8; 3] = [138, 100, 66];
    const WRAP: [u8; 3] = [74, 52, 38];
    const CORD: [u8; 3] = [186, 164, 118];
    let head = block.appearance(0).0;
    let dark = head.map(|c| (c as f32 * 0.72) as u8);
    let edge = head.map(|c| (c as f32 * 1.25).min(255.0) as u8);
    rig.joint("body", at);
    let mut part = |centre: [f32; 3], half: [f32; 3], lean: f32, color: [u8; 3]| {
        let at = at * Mat4::from_translation(Vec3::from(centre)) * Mat4::from_rotation_z(lean);
        rig.cuboid(at, Vec3::from(half), |_| color);
    };
    if block == Block::Stick {
        part([0.0, 0.12, 0.0], [0.017, 0.24, 0.017], 0.0, WOOD);
        return;
    }
    let Some((tool, _)) = block.tool() else { return };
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
        Tool::Can | Tool::Bow | Tool::Gun => {}
    }
}

/// A stick standing on `at`, with a flame that keeps its own light.
fn torch(rig: &mut Rig, at: Mat4) {
    let length = TORCH_LENGTH;
    let w = length * 0.075;
    rig.joint("body", at);
    rig.boxed(at, [0.0, length * 0.4, 0.0], [w, length * 0.4, w], [146, 104, 64]);
    rig.boxed(at, [0.0, length * 0.8, 0.0], [w * 1.25, length * 0.06, w * 1.25], [70, 46, 34]);
    rig.joint("glow", at);
    rig.boxed(at, [0.0, length * 0.93, 0.0], [w * 1.15, length * 0.1, w * 1.15], [255, 160, 44]);
    rig.boxed(at, [0.0, length * 1.06, 0.0], [w * 0.65, length * 0.07, w * 0.65], [255, 232, 140]);
}

/// A pail standing on `at`: a floor, four walls, what is in it and a handle.
fn bucket(rig: &mut Rig, at: Mat4, block: Block) {
    const METAL: [u8; 3] = [176, 186, 200];
    const DARK: [u8; 3] = [122, 132, 148];
    const RIM: [u8; 3] = [218, 224, 234];
    let (s, thin) = (BUCKET_SIZE, BUCKET_SIZE * 0.12);
    rig.joint("body", at);
    rig.boxed(at, [0.0, thin, 0.0], [s * 0.66, thin, s * 0.66], DARK);
    // Two rows of walls, the upper one wider.
    for (y, r) in [(s * 0.5, s * 0.72), (s * 1.15, s * 0.82)] {
        let half = s * 0.34;
        rig.boxed(at, [r, y, 0.0], [thin, half, r], METAL);
        rig.boxed(at, [-r, y, 0.0], [thin, half, r], METAL);
        rig.boxed(at, [0.0, y, r], [r, half, thin], DARK);
        rig.boxed(at, [0.0, y, -r], [r, half, thin], DARK);
    }
    let r = s * 0.9;
    for (x, z, hx, hz) in [(r, 0.0, thin, r), (-r, 0.0, thin, r), (0.0, r, r, thin), (0.0, -r, r, thin)] {
        rig.boxed(at, [x, s * 1.52, z], [hx, thin * 0.7, hz], RIM);
    }
    for side in [-1.0, 1.0] {
        rig.boxed(at, [side * r, s * 1.85, 0.0], [thin * 0.5, s * 0.34, thin * 0.5], DARK);
    }
    rig.boxed(at, [0.0, s * 2.18, 0.0], [r, thin * 0.5, thin * 0.5], DARK);
    let inside = match block {
        Block::WaterBucket => Some(("water", [64, 140, 230])),
        Block::LavaBucket => Some(("glow", [250, 122, 28])),
        _ => None,
    };
    if let Some((name, color)) = inside {
        rig.joint(name, at);
        rig.boxed(at, [0.0, s * 1.3, 0.0], [s * 0.76, thin * 0.5, s * 0.76], color);
    }
}

/// A joint on the bone, standing on the bottom of the bone, or a fish centred
/// on `at`.
fn meat(rig: &mut Rig, at: Mat4, block: Block) {
    let s = MEAT_SIZE;
    let color = block.appearance(0).0;
    rig.joint("body", at);
    if block == Block::RawFish {
        rig.boxed(at, [0.0, 0.0, 0.0], [s * 1.1, s * 0.45, s * 0.28], color);
        rig.boxed(at, [s * 1.35, 0.0, 0.0], [s * 0.3, s * 0.55, s * 0.08], [236, 190, 170]);
        rig.boxed(at, [-s * 0.75, s * 0.12, s * 0.29], [s * 0.1, s * 0.1, 0.004], [30, 24, 30]);
        return;
    }
    let bone = [250, 244, 228];
    rig.boxed(at, [0.0, s * 0.1, 0.0], [s * 0.15, s * 0.6, s * 0.15], bone);
    rig.boxed(at, [0.0, s * 1.3, 0.0], [s * 0.72, s * 0.65, s * 0.55], color);
    rig.boxed(at, [0.0, s * 1.55, 0.0], [s * 0.75, s * 0.1, s * 0.58], [244, 214, 200]);
    rig.boxed(at, [0.0, s * 2.12, 0.0], [s * 0.15, s * 0.2, s * 0.15], bone);
    rig.boxed(at, [0.0, s * 2.4, 0.0], [s * 0.27, s * 0.13, s * 0.2], bone);
}

fn material(rig: &mut Rig, at: Mat4, block: Block) {
    rig.joint("body", at);
    rig.boxed(at, [0.0, 0.0, 0.0], [0.085, 0.028, 0.045], block.appearance(0).0);
}

/// The first-person arm: `hand` carries the forearm, `sleeve` is stretched to
/// the shoulder.
fn arm(rig: &mut Rig, hand: Mat4, sleeve: Mat4) {
    const SLEEVE: [u8; 3] = [92, 98, 66];
    const STITCH: [u8; 3] = [64, 68, 46];
    const CUFF: [u8; 3] = [112, 78, 50];
    const SKIN: [u8; 3] = [186, 136, 102];
    rig.joint("sleeve", sleeve);
    rig.cuboid(Mat4::IDENTITY, Vec3::new(0.088, 0.085, SLEEVE_LENGTH * 0.5), |_| SLEEVE);
    rig.joint("hand", hand);
    for (y, z, size, color) in [
        (-0.06, 0.215, [0.186, 0.18, 0.07], STITCH),
        (-0.06, 0.17, [0.172, 0.164, 0.05], CUFF),
        (-0.062, -0.005, [0.148, 0.138, 0.33], SKIN),
    ] {
        let at = hand * Mat4::from_translation(Vec3::new(0.0, y, z));
        rig.cuboid(at, Vec3::from(size) * 0.5, |_| color);
    }
}

/// Fingers round the front of a handle and a thumb over them.
fn closed_hand(rig: &mut Rig, at: Mat4) {
    rig.joint("body", at);
    rig.boxed(at, [-0.012, -0.028, -0.17], [0.078, 0.05, 0.028], [176, 126, 94]);
    rig.boxed(at, [-0.07, 0.012, -0.135], [0.024, 0.024, 0.05], [192, 142, 108]);
}

pub(super) fn draw_arm(out: &mut Vec<FxVertex>, at: Mat4, light: Vec3, shoulder: Vec3) {
    let elbow = at.transform_point3(Vec3::new(0.0, -0.06, 0.2));
    let along = shoulder - elbow;
    let sleeve = Mat4::from_translation(elbow + along * 0.5)
        * Mat4::from_quat(Quat::from_rotation_arc(Vec3::Z, along.normalize_or(Vec3::Z)))
        * Mat4::from_scale(Vec3::new(1.0, 1.0, (along.length() + 0.06) / SLEEVE_LENGTH));
    model::draw(out, "player/arm", light, |rig| arm(rig, at, sleeve));
}

/// A box of a plant, painted from the cactus picture if it is cactus.
fn plant_part(rig: &mut Rig, part: &shapes::Part, color: [u8; 3]) {
    let (lo, hi) = (Vec3::from(part.lo), Vec3::from(part.hi));
    let (centre, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let cactus = color == shapes::CACTUS;
    rig.cuboid(Mat4::from_translation(centre), half, |p| {
        if cactus {
            let p = p + centre;
            let layer = pack::layer(Block::Cactus, 0).unwrap_or_default();
            let n = pack::SIZE as f32;
            let across = ((p.x + p.z) * n).floor().rem_euclid(n) as usize;
            let down = ((1.0 - p.y) * n).floor().rem_euclid(n) as usize;
            let [r, g, b, _] = pack::get().face(layer, across, down);
            [r, g, b]
        } else {
            color
        }
    });
}

fn crop(rig: &mut Rig, crop: Crop, stage: u8) {
    let mut swaying = 0;
    for part in shapes::crop(crop, stage, 12345) {
        // Each swaying box is a part of its own, so its own top moves.
        if part.sways {
            rig.joint(&format!("sway{swaying}"), Mat4::IDENTITY);
            swaying += 1;
        } else {
            rig.joint("body", Mat4::IDENTITY);
        }
        plant_part(rig, &part, part.color);
    }
}

/// The cactus in pieces, which the world puts together as each one needs.
fn cactus(rig: &mut Rig) {
    for (name, parts) in shapes::cactus() {
        rig.joint(name, Mat4::IDENTITY);
        for part in parts {
            plant_part(rig, &part, part.color);
        }
    }
}

fn chest(rig: &mut Rig) {
    const PLANK: [u8; 3] = [160, 112, 64];
    const SEAM: [u8; 3] = [96, 64, 38];
    const POST: [u8; 3] = [104, 70, 42];
    const IRON: [u8; 3] = [78, 80, 92];
    const STUD: [u8; 3] = [168, 172, 184];
    const BRASS: [u8; 3] = [216, 176, 82];
    let at = Mat4::from_translation(Vec3::new(0.5, 0.0, 0.5));
    // Boards with dark seams between them; the lid's run a shade lighter.
    let boards = |middle: f32, lift: u8| {
        move |p: Vec3| {
            let seam = ((p.y + middle) * 32.0).floor() as i32 % 6 == 0;
            let color = if seam { SEAM } else { PLANK };
            color.map(|c| c.saturating_add(lift))
        }
    };
    rig.joint("body", at);
    rig.cuboid(at * Mat4::from_translation(Vec3::Y * 0.29), Vec3::new(0.43, 0.29, 0.43), boards(0.29, 0));
    // The dark inside, seen when the lid is up.
    rig.boxed(at, [0.0, 0.582, 0.0], [0.36, 0.004, 0.36], [44, 30, 20]);
    for x in [-0.42, 0.42] {
        for z in [-0.42, 0.42] {
            rig.boxed(at, [x, 0.29, z], [0.035, 0.292, 0.035], POST);
        }
    }
    rig.joint("lid", at);
    rig.cuboid(at * Mat4::from_translation(Vec3::Y * 0.74), Vec3::new(0.44, 0.13, 0.44), boards(0.74, 12));
    for x in [-0.42, 0.42] {
        for z in [-0.42, 0.42] {
            rig.boxed(at, [x, 0.74, z], [0.04, 0.133, 0.04], IRON);
        }
    }
    // Two iron straps over the lid and a catch on every side.
    // The straps run from front to back, over the hinge.
    for z in [-0.24, 0.24] {
        rig.boxed(at, [0.0, 0.745, z], [0.447, 0.132, 0.035], IRON);
        rig.boxed(at, [0.0, 0.878, z], [0.018, 0.006, 0.018], STUD);
    }
    // One catch, on the front.
    rig.boxed(at, [0.45, 0.6, 0.0], [0.014, 0.095, 0.075], BRASS);
    rig.boxed(at, [0.466, 0.58, 0.0], [0.004, 0.03, 0.018], [52, 36, 22]);
}

/// Where the lid of a chest at `cell` turns: `lift` of the way up, hinged at
/// the back.
pub fn chest_lid(out: &mut Vec<FxVertex>, cell: Vec3, quarter: u8, lift: f32, light: Vec3) {
    let turn = Mat4::from_rotation_y(-(quarter as f32) * std::f32::consts::FRAC_PI_2);
    let at = Mat4::from_translation(cell + Vec3::new(0.5, 0.0, 0.5)) * turn;
    let hinge = Vec3::new(-0.44, 0.6, 0.0);
    let swing = Mat4::from_translation(hinge) * Mat4::from_rotation_z(lift * 1.9) * Mat4::from_translation(-hinge);
    model::draw(out, "blocks/chest", light, |rig| {
        rig.joint("body", at);
        rig.joint("lid", at * swing);
    });
}

/// A bed two cells long, its pillow toward +x.
fn bed(rig: &mut Rig) {
    const FRAME: [u8; 3] = [118, 80, 50];
    const SHEET: [u8; 3] = [226, 218, 200];
    const BLANKET: [u8; 3] = [170, 62, 54];
    const PILLOW: [u8; 3] = [244, 240, 228];
    let at = Mat4::from_translation(Vec3::splat(0.5));
    for (name, head) in [("foot", false), ("head", true)] {
        rig.joint(name, at);
        let end = if head { 0.45 } else { -0.45 };
        // Legs and a board at the outer end.
        for z in [-0.4, 0.4] {
            rig.boxed(at, [end, -0.36, z], [0.06, 0.14, 0.07], FRAME);
        }
        rig.boxed(at, [end, -0.12, 0.0], [0.05, if head { 0.3 } else { 0.18 }, 0.46], FRAME);
        rig.boxed(at, [0.0, -0.22, 0.0], [0.5, 0.06, 0.44], FRAME);
        rig.boxed(at, [0.0, -0.08, 0.0], [0.5, 0.09, 0.42], SHEET);
        if head {
            rig.boxed(at, [-0.22, 0.0, 0.0], [0.28, 0.03, 0.44], BLANKET);
            rig.boxed(at, [0.24, 0.05, 0.0], [0.17, 0.05, 0.3], PILLOW);
        } else {
            rig.boxed(at, [0.0, 0.0, 0.0], [0.5, 0.03, 0.44], BLANKET);
        }
    }
}

/// A plank door two cells tall, shut against the side of the cell its front
/// looks away from.
fn door(rig: &mut Rig) {
    const BOARD: [u8; 3] = [150, 106, 66];
    const RAIL: [u8; 3] = [106, 74, 46];
    const BRASS: [u8; 3] = [212, 172, 80];
    const PANE: [u8; 3] = [168, 208, 224];
    let at = Mat4::from_translation(Vec3::splat(0.5));
    for (name, upper) in [("bottom", false), ("top", true)] {
        rig.joint(name, at);
        rig.boxed(at, [-0.42, 0.0, 0.0], [0.07, 0.5, 0.49], BOARD);
        for z in [-0.42, 0.42] {
            rig.boxed(at, [-0.42, 0.0, z], [0.085, 0.5, 0.06], RAIL);
        }
        let y = if upper { 0.44 } else { -0.44 };
        rig.boxed(at, [-0.42, y, 0.0], [0.085, 0.06, 0.4], RAIL);
        if upper {
            rig.boxed(at, [-0.42, 0.05, 0.0], [0.08, 0.2, 0.24], PANE);
            rig.boxed(at, [-0.42, 0.05, 0.0], [0.09, 0.02, 0.25], RAIL);
        } else {
            rig.boxed(at, [-0.42, 0.4, 0.3], [0.13, 0.045, 0.045], BRASS);
        }
    }
}

/// The parts machines are built from, each filling one cell, its front +x.
fn part(rig: &mut Rig, block: Block) {
    const IRON: [u8; 3] = [104, 108, 120];
    const DARK: [u8; 3] = [56, 58, 68];
    const COPPER: [u8; 3] = [204, 132, 78];
    const BRASS: [u8; 3] = [206, 164, 84];
    const TYRE: [u8; 3] = [54, 50, 50];
    const PLANK: [u8; 3] = [150, 108, 68];
    const YELLOW: [u8; 3] = [222, 176, 56];
    const RED: [u8; 3] = [168, 64, 52];
    let at = Mat4::from_translation(Vec3::splat(0.5));
    rig.joint("body", at);
    // Better engines are built the same, of better metal.
    let (body, trim) = match block {
        Block::EngineCopper => (COPPER, BRASS),
        Block::EngineIron => ([188, 196, 210], [96, 150, 210]),
        _ => (IRON, BRASS),
    };
    match block {
        Block::Engine | Block::EngineCopper | Block::EngineIron => {
            rig.boxed(at, [0.0, -0.3, 0.0], [0.45, 0.2, 0.36], DARK);
            rig.boxed(at, [0.0, 0.02, 0.0], [0.38, 0.14, 0.28], body);
            for x in [-0.24, 0.0, 0.24] {
                rig.boxed(at, [x, 0.26, 0.0], [0.09, 0.11, 0.17], body);
                rig.boxed(at, [x, 0.39, 0.0], [0.06, 0.03, 0.12], trim);
            }
            for side in [-0.34, 0.34] {
                rig.boxed(at, [0.0, 0.03, side], [0.3, 0.035, 0.035], COPPER);
            }
            rig.boxed(at, [0.45, -0.2, 0.0], [0.05, 0.16, 0.16], BRASS);
        }
        Block::DriveWheel => {
            for i in 0..12 {
                let turn = at * Mat4::from_rotation_z(i as f32 * std::f32::consts::TAU / 12.0);
                rig.boxed(turn, [0.0, 0.41, 0.0], [0.135, 0.075, 0.17], TYRE);
                rig.boxed(turn, [0.0, 0.3, 0.0], [0.1, 0.045, 0.13], PLANK);
            }
            for i in 0..4 {
                let turn = at * Mat4::from_rotation_z(i as f32 * std::f32::consts::FRAC_PI_4);
                rig.boxed(turn, [0.0, 0.0, 0.0], [0.04, 0.28, 0.07], PLANK);
            }
            rig.boxed(at, [0.0, 0.0, 0.0], [0.11, 0.11, 0.2], IRON);
        }
        Block::Propeller => {
            rig.boxed(at, [0.15, 0.0, 0.0], [0.34, 0.07, 0.07], DARK);
            rig.boxed(at, [-0.24, 0.0, 0.0], [0.1, 0.12, 0.12], IRON);
            for i in 0..3 {
                let turn = at * Mat4::from_rotation_x(i as f32 * std::f32::consts::TAU / 3.0);
                let blade = turn * Mat4::from_translation(Vec3::new(-0.24, 0.27, 0.0)) * Mat4::from_rotation_y(0.5);
                rig.boxed(blade, [0.0, 0.0, 0.0], [0.025, 0.19, 0.11], BRASS);
            }
        }
        Block::DriverSeat => {
            rig.boxed(at, [0.0, -0.38, 0.0], [0.4, 0.12, 0.4], PLANK);
            rig.boxed(at, [0.02, -0.18, 0.0], [0.34, 0.08, 0.34], RED);
            rig.boxed(at, [-0.36, 0.14, 0.0], [0.08, 0.32, 0.34], RED);
            rig.boxed(at, [0.36, 0.0, 0.0], [0.035, 0.22, 0.035], IRON);
            rig.boxed(at, [0.36, 0.24, 0.0], [0.03, 0.03, 0.17], DARK);
        }
        Block::PassengerSeat => {
            const BLUE: [u8; 3] = [62, 108, 140];
            rig.boxed(at, [0.0, -0.38, 0.0], [0.4, 0.12, 0.4], PLANK);
            rig.boxed(at, [0.02, -0.18, 0.0], [0.34, 0.08, 0.34], BLUE);
            rig.boxed(at, [-0.36, 0.1, 0.0], [0.08, 0.28, 0.34], BLUE);
        }
        // A turntable on a stub axle: wheels beside it follow it round.
        Block::Pivot => {
            rig.boxed(at, [0.0, -0.36, 0.0], [0.4, 0.14, 0.4], DARK);
            rig.boxed(at, [0.0, -0.06, 0.0], [0.16, 0.16, 0.16], IRON);
            rig.boxed(at, [0.0, 0.16, 0.0], [0.32, 0.07, 0.32], [92, 140, 108]);
            rig.boxed(at, [0.0, 0.0, 0.0], [0.07, 0.07, 0.49], BRASS);
            rig.boxed(at, [0.22, 0.25, 0.0], [0.16, 0.025, 0.045], YELLOW);
        }
        Block::LiftPost => {
            rig.boxed(at, [0.0, 0.0, 0.0], [0.17, 0.5, 0.17], IRON);
            for y in [-0.3, 0.1] {
                rig.boxed(at, [0.0, y, 0.0], [0.2, 0.08, 0.2], YELLOW);
            }
        }
        _ => {
            // The lift: a striped table on crossed arms.
            for (y, tall) in [(-0.44, 0.06), (0.42, 0.08)] {
                for i in 0..8 {
                    let x = -0.42 + 0.12 * i as f32;
                    let color = if i % 2 == 0 { YELLOW } else { DARK };
                    rig.boxed(at, [x, y, 0.0], [0.06, tall, 0.48], color);
                }
            }
            for z in [-0.36, 0.36] {
                for lean in [-0.72, 0.72] {
                    let arm = at * Mat4::from_translation(Vec3::new(0.0, 0.0, z)) * Mat4::from_rotation_z(lean);
                    rig.boxed(arm, [0.0, 0.0, 0.0], [0.05, 0.5, 0.04], IRON);
                }
            }
            rig.boxed(at, [0.0, 0.0, 0.0], [0.07, 0.07, 0.42], BRASS);
        }
    }
}

/// Every model of this file and its neighbours, as built by code.
pub fn sources() -> Vec<(String, Describe)> {
    let one = Mat4::IDENTITY;
    let mut list: Vec<(String, Describe)> = Vec::new();
    for block in Block::ITEMS {
        let name = format!("items/{}", asset_name(block));
        let held = |describe: Describe| (name.clone(), describe);
        if block == Block::Stick || block.tool().is_some_and(|(t, _)| !matches!(t, Tool::Bow | Tool::Gun)) {
            list.push(held(Box::new(move |rig| tool(rig, one, block))));
        } else if block.is_bucket() {
            list.push(held(Box::new(move |rig| bucket(rig, one, block))));
        } else if block.is_meat() {
            list.push(held(Box::new(move |rig| meat(rig, one, block))));
        } else if block.is_material() {
            list.push(held(Box::new(move |rig| material(rig, one, block))));
        } else if block.is_goods() && !block.is_vehicle() && block != Block::Arrow {
            list.push(held(Box::new(move |rig| goods::good(rig, block))));
        }
    }
    list.push(("items/torch".to_string(), Box::new(move |rig| torch(rig, one))));
    // As it stands in the world, filling its cell from the lower corner.
    let middle = Mat4::from_translation(Vec3::new(0.5, 0.0, 0.5)) * Mat4::from_scale(Vec3::splat(0.66 / 0.4));
    list.push(("blocks/torch".to_string(), Box::new(move |rig| torch(rig, middle))));
    list.push(("blocks/cactus".to_string(), Box::new(cactus)));
    list.push(("blocks/chest".to_string(), Box::new(chest)));
    list.push(("blocks/door".to_string(), Box::new(door)));
    list.push(("blocks/bed".to_string(), Box::new(bed)));
    for block in Block::ITEMS.into_iter().filter(|b| b.is_sea_life()) {
        list.push((block_model(block), Box::new(move |rig| sealife::sea_life(rig, block))));
    }
    for block in Block::ITEMS.into_iter().filter(|b| b.is_part()).chain([Block::LiftPost]) {
        list.push((block_model(block), Box::new(move |rig| part(rig, block))));
    }
    for &kind in Crop::ALL {
        for stage in 0..crate::world::block::STAGES {
            list.push((block_model(kind.block(stage)), Box::new(move |rig| crop(rig, kind, stage))));
        }
    }
    list.push(("player/arm".to_string(), Box::new(move |rig| arm(rig, one, one))));
    list.push(("player/grip".to_string(), Box::new(move |rig| closed_hand(rig, one))));
    list.extend(weapons::sources());
    list.extend(vehicles::sources());
    list
}

pub(super) fn draw_grip(out: &mut Vec<FxVertex>, at: Mat4, light: Vec3) {
    model::draw(out, "player/grip", light, |rig| closed_hand(rig, at));
}
