//! The bow and the flintlock musket: their models, and how both arms work
//! them in first person. Each model is built with +x along the shot and +y up.

use super::*;

const WOOD: [u8; 3] = [126, 82, 48];
const WOOD_DARK: [u8; 3] = [88, 56, 34];
const WOOD_LIGHT: [u8; 3] = [160, 110, 66];
const STEEL: [u8; 3] = [118, 124, 138];
const STEEL_DARK: [u8; 3] = [66, 70, 82];
const STEEL_LIGHT: [u8; 3] = [186, 192, 204];
const BRASS: [u8; 3] = [196, 158, 78];
const BORE: [u8; 3] = [18, 16, 18];
const FLINT: [u8; 3] = [62, 56, 52];
const CORD: [u8; 3] = [222, 212, 186];
const WRAP: [u8; 3] = [74, 52, 38];
const FEATHER: [u8; 3] = [228, 226, 214];

const SLEEVE: [u8; 3] = [92, 98, 66];
const CUFF: [u8; 3] = [112, 78, 50];
const SKIN: [u8; 3] = [186, 136, 102];
const KNUCKLE: [u8; 3] = [170, 120, 90];

/// Where the string of an undrawn bow lies, and how far a draw pulls it back.
const BRACE: f32 = -0.13;
const PULL: f32 = 0.3;
/// Along the musket: the muzzle, and where each hand holds it.
const MUZZLE: f32 = 0.9;
const SUPPORT: Vec3 = Vec3::new(0.34, -0.035, 0.0);
const TRIGGER_HAND: Vec3 = Vec3::new(-0.11, -0.035, 0.0);

/// Draws boxes within one frame of reference.
struct Parts<'a> {
    out: &'a mut Vec<FxVertex>,
    at: Mat4,
    light: Vec3,
}

impl Parts<'_> {
    fn add(&mut self, centre: [f32; 3], half: [f32; 3], color: [u8; 3]) {
        self.turned(centre, half, Quat::IDENTITY, color);
    }

    /// A box leaning `lean` radians in the plane of the shot and up.
    fn lean(&mut self, centre: [f32; 3], half: [f32; 3], lean: f32, color: [u8; 3]) {
        self.turned(centre, half, Quat::from_rotation_z(lean), color);
    }

    fn turned(&mut self, centre: [f32; 3], half: [f32; 3], turn: Quat, color: [u8; 3]) {
        let at = self.at * Mat4::from_rotation_translation(turn, Vec3::from(centre));
        cuboid(self.out, at, Vec3::from(half), self.light, |_| color);
    }

    /// A square rod from one point to another.
    fn rod(&mut self, from: Vec3, to: Vec3, thick: f32, color: [u8; 3]) {
        let along = to - from;
        let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y));
        let at = self.at * Mat4::from_rotation_translation(turn, (from + to) * 0.5);
        cuboid(self.out, at, Vec3::new(thick, along.length() * 0.5, thick), self.light, |_| color);
    }
}

/// How the parts of the musket stand.
struct Gun {
    /// The hammer drawn back, ready to strike.
    cocked: bool,
    /// Where the ramrod is when out of its groove: how far past the muzzle.
    ramrod: Option<f32>,
}

fn musket(p: &mut Parts, gun: &Gun) {
    // An eight-sided barrel: two square bars, one turned over the other.
    let middle = (MUZZLE - 0.04) * 0.5;
    let length = (MUZZLE + 0.04) * 0.5;
    p.add([middle, 0.034, 0.0], [length, 0.021, 0.021], STEEL);
    let turned = Quat::from_rotation_x(std::f32::consts::FRAC_PI_4);
    p.turned([middle, 0.034, 0.0], [length - 0.002, 0.02, 0.02], turned, STEEL_DARK);
    // Muzzle ring, bore and sights.
    p.add([MUZZLE - 0.015, 0.034, 0.0], [0.016, 0.028, 0.028], STEEL_DARK);
    p.add([MUZZLE + 0.002, 0.034, 0.0], [0.002, 0.012, 0.012], BORE);
    p.add([MUZZLE - 0.05, 0.068, 0.0], [0.012, 0.01, 0.004], BRASS);
    for side in [-0.011, 0.011] {
        p.add([0.09, 0.064, side], [0.012, 0.009, 0.005], STEEL_DARK);
    }

    // The stock runs under the barrel, held on by brass bands.
    p.add([0.36, -0.002, 0.0], [0.3, 0.022, 0.029], WOOD);
    p.add([0.67, 0.0, 0.0], [0.012, 0.022, 0.027], WOOD_DARK);
    for x in [0.23, 0.47, 0.66] {
        p.add([x, 0.018, 0.0], [0.012, 0.042, 0.033], BRASS);
    }
    p.add([0.0, 0.004, 0.0], [0.095, 0.036, 0.033], WOOD);
    // Wrist and butt drop away behind the lock.
    p.lean([-0.14, -0.022, 0.0], [0.07, 0.026, 0.024], 0.24, WOOD_LIGHT);
    p.lean([-0.27, -0.064, 0.0], [0.085, 0.042, 0.026], 0.26, WOOD);
    p.lean([-0.36, -0.096, 0.0], [0.06, 0.062, 0.028], 0.2, WOOD);
    p.lean([-0.425, -0.11, 0.0], [0.01, 0.07, 0.031], 0.2, BRASS);
    p.add([-0.33, -0.07, 0.029], [0.04, 0.018, 0.002], BRASS);

    // Trigger and its guard.
    p.lean([0.0, -0.052, 0.0], [0.005, 0.02, 0.005], -0.35, STEEL_LIGHT);
    p.add([0.0, -0.082, 0.0], [0.05, 0.005, 0.009], BRASS);
    p.lean([0.055, -0.062, 0.0], [0.005, 0.024, 0.009], 0.45, BRASS);
    p.lean([-0.055, -0.062, 0.0], [0.005, 0.024, 0.009], -0.45, BRASS);

    // The flintlock on the right side: plate, pan, steel and hammer.
    p.add([0.0, 0.018, 0.036], [0.085, 0.023, 0.005], STEEL);
    p.add([0.035, 0.038, 0.046], [0.022, 0.006, 0.008], BRASS);
    p.lean([0.055, 0.066, 0.046], [0.007, 0.028, 0.009], -0.25, STEEL_LIGHT);
    let (tip, lean) =
        if gun.cocked { (Vec3::new(-0.052, 0.095, 0.046), 0.55) } else { (Vec3::new(0.02, 0.07, 0.046), -0.6) };
    p.rod(Vec3::new(-0.03, 0.026, 0.044), tip, 0.008, STEEL_DARK);
    p.lean(tip.into(), [0.018, 0.01, 0.009], lean, STEEL_DARK);
    p.lean([tip.x + 0.018, tip.y + 0.004, tip.z], [0.008, 0.006, 0.007], lean, FLINT);

    // The ramrod: in its groove under the barrel, or out over the muzzle.
    let (from, to) = match gun.ramrod {
        Some(out) => (Vec3::new(MUZZLE - 0.3 + out, 0.034, 0.0), Vec3::new(MUZZLE + 0.12 + out, 0.034, 0.0)),
        None => (Vec3::new(0.12, -0.03, 0.0), Vec3::new(MUZZLE - 0.04, -0.03, 0.0)),
    };
    p.rod(from, to, 0.007, WOOD_LIGHT);
    p.rod(to, to + Vec3::X * 0.025, 0.011, BRASS);
}

/// Where the string is drawn to, `draw` 0..1.
fn nock(draw: f32) -> Vec3 {
    Vec3::new(BRACE - PULL * draw, 0.0, 0.0)
}

fn arrow_on_string(p: &mut Parts, from: Vec3) {
    let tip = from + Vec3::X * 0.64;
    p.rod(from, tip, 0.007, WOOD_LIGHT);
    p.rod(tip, tip + Vec3::X * 0.03, 0.018, STEEL);
    p.rod(tip + Vec3::X * 0.03, tip + Vec3::X * 0.06, 0.009, STEEL_LIGHT);
    for turn in 0..3 {
        let turn = Quat::from_rotation_x(turn as f32 * std::f32::consts::TAU / 3.0);
        let centre = from + Vec3::X * 0.07 + turn * Vec3::new(0.0, 0.022, 0.0);
        p.turned(centre.into(), [0.05, 0.018, 0.002], turn, FEATHER);
    }
}

/// The bow with its string; the limbs bend further as it is drawn.
fn bow(p: &mut Parts, draw: f32, string: Vec3) {
    const STEPS: usize = 9;
    p.add([0.0, 0.0, 0.0], [0.022, 0.06, 0.024], WRAP);
    for y in [-0.066, 0.066] {
        p.add([0.0, y, 0.0], [0.025, 0.007, 0.027], BRASS);
    }
    for side in [-1.0, 1.0] {
        let point = |t: f32| {
            // Back toward the archer, then flicking forward at the tip.
            let bend = -(0.09 + 0.09 * draw) * t * t;
            let curl = (t - 0.8).max(0.0) * 0.22;
            Vec3::new(bend + curl, side * (0.07 + t * (0.4 - 0.05 * draw)), 0.0)
        };
        for i in 0..STEPS {
            let (a, b) = (point(i as f32 / STEPS as f32), point((i + 1) as f32 / STEPS as f32));
            let thick = 0.02 - 0.012 * i as f32 / STEPS as f32;
            p.rod(a, b, thick, if i % 4 == 3 { WOOD_DARK } else { WOOD_LIGHT });
        }
        let end = point(1.0);
        p.add(end.into(), [0.011, 0.014, 0.011], STEEL_DARK);
        p.rod(end, string, 0.0035, CORD);
    }
}

/// A bow or musket lying along a tool's handle (+y), for other players' eyes
/// and for drops.
pub(super) fn carried(out: &mut Vec<FxVertex>, at: Mat4, light: Vec3, block: Block) {
    let upright = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
    if block == Block::Musket {
        let at = at * upright * Mat4::from_rotation_x(std::f32::consts::PI) * Mat4::from_scale(Vec3::splat(0.75));
        musket(&mut Parts { out, at, light }, &Gun { cocked: true, ramrod: None });
    } else {
        bow(&mut Parts { out, at, light }, 0.0, nock(0.0));
    }
}

/// Where something sits in front of the eye and which way it points.
#[derive(Clone, Copy)]
struct Stance {
    at: Vec3,
    /// Turn to the left of straight ahead, lift of the front and roll.
    yaw: f32,
    pitch: f32,
    roll: f32,
}

impl Stance {
    fn mix(self, to: Stance, t: f32) -> Stance {
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        Stance {
            at: self.at.lerp(to.at, t),
            yaw: lerp(self.yaw, to.yaw),
            pitch: lerp(self.pitch, to.pitch),
            roll: lerp(self.roll, to.roll),
        }
    }

    fn matrix(self) -> Mat4 {
        Mat4::from_translation(self.at)
            * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2 + self.yaw)
            * Mat4::from_rotation_z(self.pitch)
            * Mat4::from_rotation_x(self.roll)
    }
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A sleeve from the shoulder, a bare forearm and a fist at `hand`.
fn arm(out: &mut Vec<FxVertex>, light: Vec3, hand: Vec3, shoulder: Vec3) {
    let mut p = Parts { out, at: Mat4::IDENTITY, light };
    let toward = (shoulder - hand).normalize_or(Vec3::Z);
    let wrist = hand + toward * 0.05;
    let elbow = hand + toward * 0.3;
    p.rod(wrist, elbow, 0.042, SKIN);
    p.rod(elbow - toward * 0.04, elbow + toward * 0.02, 0.062, CUFF);
    p.rod(elbow, shoulder, 0.072, SLEEVE);
    p.rod(hand - toward * 0.03, hand + toward * 0.06, 0.045, SKIN);
}

/// Fingers closed round whatever is at `grip`, `up` being across the fist.
fn fingers(p: &mut Parts, grip: Vec3, wide: f32) {
    let x = grip.x;
    p.add([x, grip.y - 0.018, grip.z], [wide, 0.022, 0.044], SKIN);
    for i in 0..4 {
        let along = x - wide + wide * (0.25 + 0.5 * i as f32);
        p.add([along, grip.y + 0.014, grip.z + 0.038], [wide * 0.21, 0.022, 0.012], KNUCKLE);
    }
    p.add([x, grip.y + 0.02, grip.z - 0.036], [wide * 0.75, 0.012, 0.012], KNUCKLE);
}

/// The musket and both arms. `shift` carries the bob and dips of the hand.
pub(super) fn musket_view(out: &mut Vec<FxVertex>, pose: &Pose, shift: Vec3, light: Vec3) {
    let v = Vec3::new;
    let aim = Stance { at: v(0.24, -0.27, -0.72), yaw: 0.1, pitch: 0.075, roll: -0.3 };
    let load = Stance { at: v(0.36, -0.5, -0.8), yaw: 1.2, pitch: 0.72, roll: -0.5 };
    // 0 just fired, 1 ready again.
    let t = pose.reload;
    let lowered = smooth(0.07, 0.2, t) * (1.0 - smooth(0.82, 0.96, t));
    let mut stance = aim.mix(load, lowered);
    stance.at += shift + v(0.0, 0.03, 0.17) * pose.kick;
    stance.pitch += 0.24 * pose.kick;
    stance.roll += 0.1 * pose.kick;

    // Two strokes of the ramrod: out of the muzzle and down again.
    let ramming = (0.46..0.74).contains(&t);
    let ramrod = ramming.then(|| 0.3 * ((t - 0.46) / 0.28 * std::f32::consts::TAU).sin().abs());
    let gun = Gun { cocked: !(0.0..0.8).contains(&t), ramrod };

    // The left hand: under the barrel, up to the muzzle, back to the lock.
    let muzzle = v(MUZZLE + 0.08, 0.06, -0.03);
    let rod_end = v(MUZZLE + 0.13 + ramrod.unwrap_or(0.0), 0.034, 0.0);
    let left = if ramming {
        rod_end
    } else {
        keyframes(
            t,
            &[
                (0.08, SUPPORT),
                (0.22, v(-0.05, -0.2, -0.1)),
                (0.3, muzzle + v(0.03, 0.04, 0.0)),
                (0.38, muzzle),
                (0.46, rod_end),
                (0.74, rod_end),
                (0.81, v(-0.03, 0.12, 0.05)),
                (0.95, SUPPORT),
            ],
        )
    };
    let at = stance.matrix();
    let mut p = Parts { out: &mut *out, at, light };
    musket(&mut p, &gun);
    // The powder flask, then a ball, carried to the muzzle.
    if (0.24..0.38).contains(&t) {
        p.lean((left + v(-0.03, 0.02, 0.0)).into(), [0.032, 0.05, 0.022], 1.1, BRASS);
    } else if (0.38..0.44).contains(&t) {
        p.add((left + v(-0.04, 0.0, 0.02)).into(), [0.018, 0.018, 0.018], STEEL_LIGHT);
    }
    fingers(&mut p, TRIGGER_HAND, 0.042);
    if left.distance(SUPPORT) < 0.02 {
        fingers(&mut p, SUPPORT, 0.06);
    }

    // The flash of powder at pan and muzzle.
    if pose.kick > 0.45 {
        let size = pose.kick;
        let mut flash = Parts { out: &mut *out, at, light: Vec3::ONE };
        for (turn, color) in [(0.0, [255, 190, 70]), (0.8, [255, 232, 150])] {
            let turn = Quat::from_rotation_x(turn + pose.time * 40.0);
            flash.turned([MUZZLE + 0.15, 0.034, 0.0], [0.15 * size, 0.1 * size, 0.014], turn, color);
            flash.turned([MUZZLE + 0.06, 0.034, 0.0], [0.09 * size, 0.014, 0.16 * size], turn, color);
        }
        flash.add([0.035, 0.07, 0.06], [0.025 * size; 3], [255, 210, 110]);
    }

    arm(out, light, at.transform_point3(TRIGGER_HAND), v(0.55, -0.85, -0.1) + shift);
    // Held at the muzzle, the arm comes in from the side, clear of the view.
    let shoulder = v(-0.28, -0.95, -0.55).lerp(v(-0.95, -0.7, -0.7), lowered);
    arm(out, light, at.transform_point3(left), shoulder + shift);
}

/// The bow, the arrow on it and both arms.
pub(super) fn bow_view(out: &mut Vec<FxVertex>, pose: &Pose, shift: Vec3, light: Vec3) {
    let v = Vec3::new;
    let rest = Stance { at: v(0.27, -0.27, -0.82), yaw: 0.35, pitch: 0.05, roll: 0.5 };
    let full = Stance { at: v(0.06, -0.14, -1.08), yaw: 0.07, pitch: 0.06, roll: 0.26 };
    let draw = pose.aim.clamp(0.0, 1.0);
    let mut stance = rest.mix(full, smooth(0.0, 0.45, draw));
    stance.at += shift;
    // Trembling at full draw; the bow tips forward after a shot.
    if draw >= 1.0 {
        stance.at.x += (pose.time * 37.0).sin() * 0.0025;
        stance.at.y += (pose.time * 29.0).sin() * 0.0025;
    }
    stance.pitch -= 0.3 * pose.recoil * pose.recoil;
    stance.at.z -= 0.06 * pose.recoil;

    // Fast at first and slower toward the end, as the weight comes on.
    let pulled = 1.0 - (1.0 - draw) * (1.0 - draw);
    let quiver = (pose.time * 95.0).sin() * 0.025 * pose.recoil * pose.recoil;
    let string = nock(pulled) + Vec3::X * quiver;
    let at = stance.matrix();
    let mut p = Parts { out: &mut *out, at, light };
    bow(&mut p, pulled, string);
    // The next arrow is set once the string has come to rest.
    let nocked = pose.nocked && pose.recoil < 0.35;
    if nocked {
        arrow_on_string(&mut p, string);
    }
    fingers(&mut p, Vec3::ZERO, 0.03);

    arm(out, light, at.transform_point3(v(-0.01, -0.02, 0.0)), v(-0.3, -0.85, -0.3) + shift);
    // The drawing hand comes to the string, and flies back off it.
    if draw > 0.0 {
        let hand = at.transform_point3(string + v(-0.04, -0.005, 0.015));
        arm(out, light, hand, v(0.95, -0.65, -0.55) + shift);
    } else if pose.recoil > 0.0 {
        let back = string + v(-PULL - 0.08 * (1.0 - pose.recoil), -0.08 * (1.0 - pose.recoil), 0.12);
        arm(out, light, at.transform_point3(back), v(0.95, -0.65, -0.55) + shift);
    }
}
