//! Animals and the player's own body, built from textured boxes. Models face
//! +x in their own space.

use glam::{IVec3, Mat4, Vec3};

use crate::game::Gear;
use crate::game::bandits::Bandit;
use crate::game::folk::{Role, Villager};
use crate::game::mobs::{Kind, LEG_SWING, Mob};
use crate::graphics::fx::{self, FxVertex};
use crate::graphics::model::{self, Describe, Rig};
use crate::noise;
use crate::world::block::Block;

mod sea;

const EYE: [u8; 3] = [28, 24, 30];
const WHITE: [u8; 3] = [240, 240, 244];

fn cell_noise(p: Vec3, scale: f32, salt: i32) -> f32 {
    let c = (p * scale + Vec3::splat(100.0)).floor().as_ivec3();
    (noise::hash(salt as u64, c.x, c.y, c.z) % 1000) as f32 / 1000.0
}

fn shade(c: [u8; 3], f: f32) -> [u8; 3] {
    c.map(|v| (v as f32 * f).min(255.0) as u8)
}

/// Adds the boxes of one creature.
struct Builder<'a, 'b> {
    rig: &'a mut Rig<'b>,
}

impl Builder<'_, '_> {
    /// A box centred at `at` within `parent`. `coat` colours it by the point
    /// on its surface, measured from the box's own centre.
    fn part(&mut self, parent: Mat4, at: [f32; 3], size: [f32; 3], coat: impl Fn(Vec3) -> [u8; 3]) {
        let transform = parent * Mat4::from_translation(Vec3::from(at));
        self.rig.cuboid(transform, Vec3::from(size) * 0.5, coat);
    }

    fn plain(&mut self, parent: Mat4, at: [f32; 3], size: [f32; 3], color: [u8; 3]) {
        self.part(parent, at, size, |_| color);
    }

    /// An eye with a white and a pupil, on a face looking along +x.
    fn eye(&mut self, parent: Mat4, x: f32, y: f32, z: f32) {
        self.plain(parent, [x, y, z], [0.02, 0.075, 0.085], WHITE);
        self.plain(parent, [x + 0.006, y - 0.006, z - z.signum() * 0.014], [0.02, 0.058, 0.048], EYE);
    }

    /// A leg hanging from `hip` and swung by `angle`, with a foot of another colour.
    #[allow(clippy::too_many_arguments)]
    fn leg(
        &mut self,
        name: &str,
        parent: Mat4,
        hip: [f32; 3],
        angle: f32,
        size: [f32; 3],
        coat: [u8; 3],
        foot: [u8; 3],
    ) {
        let pivot = parent * Mat4::from_translation(Vec3::from(hip)) * Mat4::from_rotation_z(angle);
        self.rig.joint(name, pivot);
        let [w, length, d] = size;
        let toe = length * 0.2;
        self.part(pivot, [0.0, -(length - toe) / 2.0, 0.0], [w, length - toe, d], |p| {
            shade(coat, if cell_noise(p, 9.0, 3) < 0.25 { 0.9 } else { 1.0 })
        });
        self.plain(pivot, [0.012, -length + toe / 2.0, 0.0], [w + 0.025, toe, d + 0.012], foot);
    }
}

/// Which way the four legs are named, in the order they are given.
const LEGS: [&str; 4] = ["leg_front_right", "leg_front_left", "leg_back_right", "leg_back_left"];

fn creature_name(kind: Kind) -> String {
    format!("mobs/{kind:?}").to_lowercase()
}

/// Every model in the game, as built by code.
pub fn all() -> Vec<(String, Describe)> {
    let mut list = fx::sources();
    for kind in Kind::ALL {
        let rest = Mob::new(kind, Vec3::ZERO);
        list.push((creature_name(kind), Box::new(move |rig| animal(rig, &rest, 0.0))));
    }
    let standing = Figure {
        position: Vec3::ZERO,
        yaw: 0.0,
        pitch: 0.0,
        stride: 0.0,
        gait: 0.0,
        swing: 1.0,
        held: None,
        hurt: 0.0,
        time: 0.0,
        flying: false,
        swim: 0.0,
        stroke: 0.0,
        gear: Gear { mask: true, tank: true, fins: true, suit: true },
        shirt: 0,
    };
    list.push((
        "player/diving".to_string(),
        Box::new(move |rig| {
            // Only to find where things go; none of the body is kept.
            let limbs = model::unseen(|rig| body(rig, &standing));
            sea::gear(rig, &limbs, standing.gear);
        }),
    ));
    for (shirt, (name, _)) in (0..).zip(SHIRTS) {
        let figure = Figure { shirt, ..standing };
        list.push((
            name.to_string(),
            Box::new(move |rig| {
                body(rig, &figure);
            }),
        ));
    }
    for role in Role::ALL {
        list.push((folk_name(role), Box::new(move |rig| person(rig, role, Mat4::IDENTITY, 0.0))));
    }
    for archer in [false, true] {
        let name = bandit_name(archer).to_string();
        list.push((name, Box::new(move |rig| outlaw(rig, archer, Mat4::IDENTITY, 0.0))));
    }
    list
}

fn folk_name(role: Role) -> String {
    format!("folk/{role:?}").to_lowercase()
}

/// One of the village people.
pub fn villager(out: &mut Vec<FxVertex>, who: &Villager, light: Vec3) {
    if who.asleep {
        let (foot, ahead) = who.bed;
        let lie = lying(foot, ahead.as_vec3());
        let first = out.len();
        model::draw(out, &folk_name(who.role), light, |rig| person(rig, who.role, Mat4::IDENTITY, 0.0));
        lay(&mut out[first..], lie);
        return;
    }
    let base = Mat4::from_translation(who.position) * Mat4::from_rotation_y(-who.yaw);
    let swing = who.stride.sin() * 0.55 * who.gait;
    model::draw(out, &folk_name(who.role), light, |rig| person(rig, who.role, base, swing));
}

/// Turns someone standing at the origin onto a bed: feet at its foot, the back
/// on the mattress and the head toward `ahead`.
fn lying(foot: IVec3, ahead: Vec3) -> Mat4 {
    let feet = foot.as_vec3() + Vec3::new(0.5, 0.74, 0.5) - ahead * 0.35;
    let yaw = (-ahead.z).atan2(-ahead.x);
    Mat4::from_translation(feet) * Mat4::from_rotation_y(-yaw) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2)
}

/// The player asleep on the bed with its foot at `foot`.
pub fn sleeper(out: &mut Vec<FxVertex>, foot: IVec3, ahead: Vec3, light: Vec3, shirt: u8) {
    let figure = Figure {
        position: Vec3::ZERO,
        yaw: 0.0,
        pitch: 0.0,
        stride: 0.0,
        gait: 0.0,
        swing: 1.0,
        held: None,
        hurt: 0.0,
        time: 0.0,
        flying: false,
        swim: 0.0,
        stroke: 0.0,
        gear: Gear::default(),
        shirt,
    };
    let first = out.len();
    player(out, &figure, light);
    lay(&mut out[first..], lying(foot, ahead));
}

fn lay(vertices: &mut [FxVertex], at: Mat4) {
    for v in vertices {
        v.position = at.transform_point3(Vec3::from(v.position)).to_array();
    }
}

/// One of the camp's men, with a knife or a bow. A dead one falls backwards.
pub fn bandit(out: &mut Vec<FxVertex>, who: &Bandit, light: Vec3) {
    let dead = who.dying.unwrap_or(0.0);
    let fall = (dead / 0.4).min(1.0);
    let base = Mat4::from_translation(who.position + Vec3::Y * 0.15 * fall)
        * Mat4::from_rotation_y(-who.yaw)
        * Mat4::from_rotation_z(fall * fall * std::f32::consts::FRAC_PI_2);
    let light = if who.hurt > 0.0 { light.max(Vec3::splat(0.35)) * Vec3::new(1.5, 0.45, 0.45) } else { light };
    let swing = who.stride.sin() * 0.7 * who.gait;
    model::draw(out, bandit_name(who.archer), light, |rig| outlaw(rig, who.archer, base, swing));
}

fn bandit_name(archer: bool) -> &'static str {
    if archer { "folk/archer" } else { "folk/bandit" }
}

/// Dark leathers, a red mask and a weapon in the right hand.
fn outlaw(rig: &mut Rig, archer: bool, base: Mat4, swing: f32) {
    let tunic = if archer { [74, 82, 58] } else { [82, 60, 52] };
    dressed(rig, [tunic, [150, 46, 40], [52, 42, 38]], false, base, swing);
    let mut b = Builder { rig };
    let head = base * Mat4::from_translation(Vec3::new(0.0, 1.46, 0.0));
    b.rig.resume("head");
    b.plain(head, [0.185, -0.1, 0.0], [0.03, 0.15, 0.38], [150, 46, 40]);
    let arm = base * Mat4::from_translation(Vec3::new(0.0, 1.18, 0.3)) * Mat4::from_rotation_z(-swing * 0.7);
    b.rig.resume("arm_right");
    if archer {
        for (at, size) in [([0.12, -0.52, 0.0], [0.06, 0.7, 0.05]), ([0.04, -0.52, 0.0], [0.012, 0.66, 0.012])] {
            b.plain(arm, at, size, [138, 100, 62]);
        }
    } else {
        b.plain(arm, [0.1, -0.52, 0.0], [0.09, 0.06, 0.06], [70, 50, 38]);
        b.plain(arm, [0.3, -0.52, 0.0], [0.32, 0.075, 0.025], [196, 200, 210]);
    }
}

/// Long tunics and broad hats, coloured by their work.
fn person(rig: &mut Rig, role: Role, base: Mat4, swing: f32) {
    let colours: [[u8; 3]; 3] = match role {
        Role::Seeds => [[104, 140, 72], [196, 172, 108], [214, 186, 112]],
        Role::Greens => [[120, 160, 80], [228, 220, 200], [196, 110, 70]],
        Role::Armourer => [[96, 82, 78], [130, 82, 52], [72, 64, 66]],
        Role::Outfitter => [[170, 80, 64], [228, 220, 200], [120, 84, 56]],
        Role::Engineer => [[70, 96, 130], [222, 176, 56], [222, 176, 56]],
        Role::Builder => [[176, 120, 64], [90, 70, 50], [230, 200, 90]],
        Role::Broker => [[110, 80, 130], [206, 164, 84], [66, 50, 84]],
        Role::Neighbour => [[86, 112, 150], [190, 178, 150], [186, 158, 98]],
    };
    let apron = matches!(role, Role::Armourer | Role::Engineer | Role::Builder | Role::Greens);
    dressed(rig, colours, apron, base, swing);
}

/// The body everyone shares: tunic, trim and hat in their colours.
fn dressed(rig: &mut Rig, [tunic, trim, hat]: [[u8; 3]; 3], apron: bool, base: Mat4, swing: f32) {
    const SKIN: [u8; 3] = [214, 164, 122];
    const HAIR: [u8; 3] = [62, 44, 34];
    const BOOT: [u8; 3] = [70, 50, 38];
    let mut b = Builder { rig };
    b.rig.joint("body", base);
    // Tunic to the knees, with a belt and a collar.
    b.plain(base, [0.0, 0.9, 0.0], [0.3, 0.68, 0.46], tunic);
    b.plain(base, [0.0, 0.84, 0.0], [0.32, 0.07, 0.48], BOOT);
    b.plain(base, [0.0, 1.22, 0.0], [0.32, 0.06, 0.3], trim);
    if apron {
        b.plain(base, [0.165, 0.84, 0.0], [0.02, 0.5, 0.32], trim);
    }
    for (name, side) in [("arm_left", -1.0), ("arm_right", 1.0)] {
        let arm = base
            * Mat4::from_translation(Vec3::new(0.0, 1.18, side * 0.3))
            * Mat4::from_rotation_z(-swing * side * 0.7);
        b.rig.joint(name, arm);
        b.plain(arm, [0.0, -0.22, 0.0], [0.15, 0.46, 0.14], tunic);
        b.plain(arm, [0.0, -0.51, 0.0], [0.12, 0.13, 0.11], SKIN);
    }
    for (name, side) in [("leg_left", -1.0), ("leg_right", 1.0)] {
        b.leg(name, base, [0.0, 0.58, side * 0.12], swing * side, [0.17, 0.58, 0.18], [92, 78, 62], BOOT);
    }
    let head = base * Mat4::from_translation(Vec3::new(0.0, 1.46, 0.0));
    b.rig.joint("head", head);
    b.plain(head, [0.0, 0.0, 0.0], [0.36, 0.36, 0.36], SKIN);
    b.plain(head, [-0.13, 0.03, 0.0], [0.14, 0.34, 0.39], HAIR);
    for side in [-1.0, 1.0] {
        b.eye(head, 0.183, 0.01, side * 0.085);
    }
    b.plain(head, [0.19, -0.05, 0.0], [0.04, 0.09, 0.06], [196, 140, 104]);
    b.plain(head, [0.0, 0.19, 0.0], [0.58, 0.05, 0.58], hat);
    b.plain(head, [0.0, 0.26, 0.0], [0.32, 0.12, 0.32], hat);
}

/// One animal.
pub fn mob(out: &mut Vec<FxVertex>, mob: &Mob, light: Vec3, time: f32) {
    let dead = mob.dying.unwrap_or(0.0);
    let red = mob.hurt > 0.0 || (mob.dying.is_some() && dead < 0.8);
    let light = if red { light.max(Vec3::splat(0.35)) * Vec3::new(1.5, 0.45, 0.45) } else { light };
    model::draw(out, &creature_name(mob.kind), light, |rig| animal(rig, mob, time));
}

fn animal(rig: &mut Rig, mob: &Mob, time: f32) {
    let dead = mob.dying.unwrap_or(0.0);

    // A dead animal tips onto its side, lies a moment, then sinks away.
    let fall = (dead / 0.45).min(1.0);
    let fall = fall * fall;
    let half = mob.kind.size().0;
    let sink = (dead - 1.0).max(0.0) * 0.8;
    let base = Mat4::from_translation(mob.position + Vec3::Y * (half * 0.65 * fall - sink))
        * Mat4::from_rotation_y(-mob.yaw)
        * Mat4::from_rotation_x(fall * std::f32::consts::FRAC_PI_2);
    if mob.kind.is_swimmer() && mob.kind != Kind::Fish {
        let middle = Mat4::from_translation(Vec3::Y * mob.kind.size().1 / 2.0);
        let tilted = base * middle * Mat4::from_rotation_z(mob.head_pitch) * middle.inverse();
        return sea::swimmer(&mut Builder { rig }, mob, tilted, time);
    }

    let mut b = Builder { rig };
    let breath = (time * 2.0 + mob.position.x).sin() * 0.008;
    let swing = mob.walk.sin() * LEG_SWING * mob.gait;
    // The body dips a little as the legs spread.
    let bounce = -(mob.walk.sin().abs()) * 0.035 * mob.gait + breath;
    let body = base * Mat4::from_translation(Vec3::Y * bounce);
    let head_at = |x: f32, y: f32| {
        body * Mat4::from_translation(Vec3::new(x, y, 0.0))
            * Mat4::from_rotation_y(mob.head_yaw)
            * Mat4::from_rotation_z(mob.head_pitch)
    };
    // Legs as (x, z, swing): opposite corners step together.
    let legs = |x: f32, z: f32| [(x, z, swing), (x, -z, -swing), (-x, z, -swing), (-x, -z, swing)];
    let wag = (time * 3.0 + mob.position.z).sin();
    // The rabbit and the fish place their own bodies.
    if !matches!(mob.kind, Kind::Rabbit | Kind::Fish) {
        b.rig.joint("body", body);
    }

    match mob.kind {
        Kind::Pig => {
            let pink = [236, 154, 164];
            let rose = [214, 112, 128];
            let hide = move |p: Vec3| {
                if p.y < -0.12 {
                    [244, 180, 184]
                } else if cell_noise(p, 5.0, 11) < 0.14 {
                    [196, 122, 128]
                } else {
                    pink
                }
            };
            b.part(body, [-0.02, 0.56, 0.0], [0.82, 0.5, 0.6], hide);
            b.part(body, [-0.04, 0.84, 0.0], [0.6, 0.07, 0.44], hide);
            let head = head_at(0.4, 0.66);
            b.rig.joint("head", head);
            b.part(head, [0.15, 0.02, 0.0], [0.38, 0.42, 0.46], |_| pink);
            b.plain(head, [0.39, -0.05, 0.0], [0.11, 0.18, 0.26], rose);
            for side in [-1.0, 1.0] {
                b.plain(head, [0.45, -0.05, side * 0.06], [0.015, 0.06, 0.045], [110, 50, 64]);
                b.eye(head, 0.342, 0.09, side * 0.14);
                let ear = head
                    * Mat4::from_translation(Vec3::new(0.1, 0.23, side * 0.17))
                    * Mat4::from_rotation_x(side * 0.35);
                b.plain(ear, [0.0, 0.05, 0.0], [0.1, 0.14, 0.12], rose);
                b.plain(ear, [0.052, 0.04, 0.0], [0.01, 0.08, 0.06], [244, 180, 184]);
            }
            // A curly tail.
            let tail = body * Mat4::from_translation(Vec3::new(-0.43, 0.7, 0.0)) * Mat4::from_rotation_x(wag * 0.3);
            b.rig.joint("tail", tail);
            b.plain(tail, [-0.04, 0.0, 0.0], [0.09, 0.05, 0.05], rose);
            b.plain(tail, [-0.08, 0.05, 0.02], [0.05, 0.09, 0.05], rose);
            b.plain(tail, [-0.05, 0.09, -0.01], [0.06, 0.04, 0.05], rose);
            for (name, (x, z, angle)) in LEGS.into_iter().zip(legs(0.28, 0.19)) {
                b.leg(name, body, [x, 0.34, z], angle, [0.17, 0.34, 0.17], [222, 134, 146], [122, 74, 74]);
            }
        }
        Kind::Cow => {
            let brown = [122, 82, 58];
            let cream = [236, 232, 224];
            // Large irregular patches.
            let hide = move |p: Vec3| {
                let patch = cell_noise(p, 3.3, 5) * 0.7 + cell_noise(p, 8.0, 6) * 0.3;
                if patch > 0.62 { cream } else { brown }
            };
            b.part(body, [-0.04, 0.84, 0.0], [1.08, 0.62, 0.66], hide);
            b.part(body, [0.28, 1.17, 0.0], [0.34, 0.08, 0.5], hide);
            b.plain(body, [-0.26, 0.5, 0.0], [0.3, 0.14, 0.34], [232, 168, 170]);
            for (x, z) in [(-0.34, -0.08), (-0.34, 0.08), (-0.18, -0.08), (-0.18, 0.08)] {
                b.plain(body, [x, 0.41, z], [0.05, 0.07, 0.05], [216, 138, 144]);
            }
            let head = head_at(0.5, 1.04);
            b.rig.joint("head", head);
            b.part(head, [0.06, 0.0, 0.0], [0.24, 0.3, 0.34], hide);
            b.part(head, [0.24, 0.02, 0.0], [0.34, 0.42, 0.44], hide);
            b.plain(head, [0.27, 0.215, 0.0], [0.2, 0.02, 0.14], cream);
            b.plain(head, [0.44, -0.11, 0.0], [0.11, 0.2, 0.36], [224, 176, 164]);
            for side in [-1.0, 1.0] {
                b.plain(head, [0.5, -0.09, side * 0.09], [0.015, 0.06, 0.05], [104, 64, 60]);
                b.eye(head, 0.412, 0.08, side * 0.13);
                b.plain(head, [0.18, 0.27, side * 0.16], [0.09, 0.12, 0.08], [226, 214, 178]);
                b.plain(head, [0.2, 0.37, side * 0.2], [0.06, 0.1, 0.06], [240, 232, 204]);
                b.part(head, [0.14, 0.11, side * 0.28], [0.1, 0.11, 0.14], |_| brown);
            }
            let tail = body * Mat4::from_translation(Vec3::new(-0.6, 1.08, 0.0)) * Mat4::from_rotation_x(wag * 0.25);
            b.rig.joint("tail", tail);
            b.plain(tail, [0.0, -0.26, 0.0], [0.07, 0.52, 0.07], brown);
            b.plain(tail, [0.0, -0.58, 0.0], [0.11, 0.16, 0.11], [52, 36, 30]);
            for (name, (x, z, angle)) in LEGS.into_iter().zip(legs(0.38, 0.21)) {
                b.leg(name, body, [x, 0.55, z], angle, [0.19, 0.55, 0.19], brown, [62, 48, 42]);
            }
        }
        Kind::Bear => {
            let fur = [236, 238, 232];
            let shadow = [208, 212, 212];
            let coat = move |p: Vec3| {
                let tuft = cell_noise(p, 12.0, 8);
                if tuft < 0.22 || p.y < -0.22 {
                    shadow
                } else if tuft > 0.88 {
                    [250, 250, 244]
                } else {
                    fur
                }
            };
            b.part(body, [-0.08, 0.82, 0.0], [1.22, 0.7, 0.8], coat);
            b.part(body, [0.26, 1.2, 0.0], [0.52, 0.2, 0.68], coat);
            b.part(body, [-0.46, 1.19, 0.0], [0.4, 0.1, 0.6], coat);
            b.plain(body, [-0.74, 0.96, 0.0], [0.12, 0.16, 0.18], shadow);
            let head = head_at(0.56, 1.0);
            b.rig.joint("head", head);
            b.part(head, [0.22, 0.0, 0.0], [0.44, 0.46, 0.5], coat);
            b.plain(head, [0.52, -0.09, 0.0], [0.22, 0.2, 0.28], shadow);
            b.plain(head, [0.635, -0.03, 0.0], [0.05, 0.09, 0.14], EYE);
            b.plain(head, [0.632, -0.15, 0.0], [0.012, 0.02, 0.15], [120, 90, 96]);
            for side in [-1.0, 1.0] {
                b.eye(head, 0.442, 0.07, side * 0.14);
                b.plain(head, [0.16, 0.29, side * 0.19], [0.1, 0.14, 0.15], fur);
                b.plain(head, [0.214, 0.29, side * 0.19], [0.01, 0.08, 0.08], [214, 170, 176]);
            }
            for (name, (x, z, angle)) in LEGS.into_iter().zip(legs(0.42, 0.25)) {
                b.leg(name, body, [x, 0.53, z], angle, [0.29, 0.53, 0.27], shadow, fur);
            }
        }
        Kind::Deer => {
            let tan = [166, 118, 76];
            let pale = [226, 206, 176];
            let dark = [92, 62, 42];
            let hide = move |p: Vec3| {
                if p.y < -0.13 {
                    pale
                } else if cell_noise(p, 11.0, 12) < 0.18 {
                    [150, 104, 68]
                } else {
                    tan
                }
            };
            b.part(body, [-0.04, 0.82, 0.0], [0.8, 0.4, 0.42], hide);
            // The white patch it shows as it runs.
            b.plain(body, [-0.45, 0.86, 0.0], [0.04, 0.24, 0.3], WHITE);
            b.plain(body, [-0.48, 0.97, 0.0], [0.08, 0.14, 0.08], tan);
            let neck = body * Mat4::from_translation(Vec3::new(0.32, 0.92, 0.0)) * Mat4::from_rotation_z(-0.5);
            b.part(neck, [0.0, 0.2, 0.0], [0.2, 0.44, 0.22], hide);
            let head = head_at(0.52, 1.28);
            b.rig.joint("head", head);
            b.part(head, [0.08, 0.02, 0.0], [0.3, 0.24, 0.26], |_| tan);
            b.plain(head, [0.27, -0.03, 0.0], [0.14, 0.13, 0.16], pale);
            b.plain(head, [0.345, 0.0, 0.0], [0.02, 0.06, 0.09], EYE);
            for side in [-1.0, 1.0] {
                b.eye(head, 0.232, 0.06, side * 0.08);
                let ear = head
                    * Mat4::from_translation(Vec3::new(0.0, 0.15, side * 0.14))
                    * Mat4::from_rotation_x(side * 0.7);
                b.plain(ear, [0.0, 0.07, 0.0], [0.06, 0.16, 0.09], tan);
                // Antlers: a beam with two tines.
                let antler = head
                    * Mat4::from_translation(Vec3::new(0.02, 0.14, side * 0.07))
                    * Mat4::from_rotation_x(side * 0.3);
                b.plain(antler, [0.0, 0.16, 0.0], [0.04, 0.34, 0.04], dark);
                b.plain(antler, [0.07, 0.18, 0.0], [0.13, 0.035, 0.035], dark);
                b.plain(antler, [-0.05, 0.3, 0.0], [0.09, 0.035, 0.035], dark);
            }
            for (name, (x, z, angle)) in LEGS.into_iter().zip(legs(0.3, 0.14)) {
                b.leg(name, body, [x, 0.66, z], angle, [0.1, 0.66, 0.1], tan, dark);
            }
        }
        Kind::Rabbit => {
            let fur = [176, 160, 140];
            let pale = [232, 226, 214];
            let coat = move |p: Vec3| {
                if p.y < -0.06 {
                    pale
                } else if cell_noise(p, 18.0, 13) < 0.25 {
                    [152, 136, 118]
                } else {
                    fur
                }
            };
            // It goes in hops.
            let air = mob.walk.sin().abs();
            // Nose up on the way up and down on the way down.
            let tip = (mob.walk.sin() * mob.walk.cos()).signum() * mob.walk.cos().abs() * 0.3;
            let hop = base
                * Mat4::from_translation(Vec3::Y * (air * 0.24 * mob.gait + breath))
                * Mat4::from_rotation_z(tip * mob.gait);
            b.rig.joint("body", hop);
            b.part(hop, [-0.04, 0.17, 0.0], [0.3, 0.2, 0.22], coat);
            b.plain(hop, [-0.22, 0.22, 0.0], [0.09, 0.09, 0.09], WHITE);
            let head = hop
                * Mat4::from_translation(Vec3::new(0.13, 0.27, 0.0))
                * Mat4::from_rotation_y(mob.head_yaw)
                * Mat4::from_rotation_z(mob.head_pitch * 0.5);
            b.rig.joint("head", head);
            b.part(head, [0.05, 0.02, 0.0], [0.17, 0.16, 0.17], coat);
            b.plain(head, [0.14, -0.005, 0.0], [0.015, 0.03, 0.045], [180, 104, 110]);
            for side in [-1.0, 1.0] {
                b.eye(head, 0.137, 0.05, side * 0.05);
                let ear = head
                    * Mat4::from_translation(Vec3::new(0.01, 0.09, side * 0.045))
                    * Mat4::from_rotation_x(side * 0.18)
                    * Mat4::from_rotation_z(0.25);
                b.plain(ear, [0.0, 0.09, 0.0], [0.035, 0.2, 0.055], fur);
                b.plain(ear, [0.019, 0.09, 0.0], [0.006, 0.15, 0.028], [214, 160, 160]);
                b.rig.resume("body");
                b.plain(hop, [-0.1, 0.035, side * 0.1], [0.18, 0.07, 0.07], fur);
                b.plain(hop, [0.1, 0.05, side * 0.07], [0.06, 0.1, 0.05], pale);
                b.rig.resume("head");
            }
        }
        Kind::Fish => {
            let orange = [240, 138, 58];
            let scales = move |p: Vec3| {
                if (p.x - 0.04).abs() < 0.03 || (p.x + 0.1).abs() < 0.025 {
                    WHITE
                } else if p.y < -0.05 {
                    [250, 196, 130]
                } else if cell_noise(p, 16.0, 9) < 0.3 {
                    [214, 104, 40]
                } else {
                    orange
                }
            };
            let flex = mob.walk.sin();
            b.rig.joint("body", base);
            b.part(base, [0.04, 0.15, 0.0], [0.32, 0.2, 0.11], scales);
            b.plain(base, [0.23, 0.14, 0.0], [0.08, 0.13, 0.085], [250, 184, 100]);
            b.plain(base, [0.275, 0.12, 0.0], [0.012, 0.025, 0.05], [130, 50, 40]);
            b.plain(base, [0.0, 0.29, 0.0], [0.16, 0.09, 0.02], [250, 206, 120]);
            // The tail bends from the back of the body.
            let tail = base * Mat4::from_translation(Vec3::new(-0.12, 0.15, 0.0)) * Mat4::from_rotation_y(flex * 0.5);
            b.rig.joint("tail", tail);
            b.part(tail, [-0.07, 0.0, 0.0], [0.14, 0.11, 0.06], |_| orange);
            let fin = tail * Mat4::from_translation(Vec3::new(-0.14, 0.0, 0.0)) * Mat4::from_rotation_y(flex * 0.4);
            b.rig.joint("tail_fin", fin);
            b.plain(fin, [-0.05, 0.0, 0.0], [0.1, 0.22, 0.02], [250, 206, 120]);
            for (name, side) in [("fin_left", -1.0), ("fin_right", 1.0)] {
                b.rig.resume("body");
                b.plain(base, [0.215, 0.19, side * 0.046], [0.045, 0.045, 0.015], WHITE);
                b.plain(base, [0.222, 0.19, side * 0.055], [0.022, 0.028, 0.006], EYE);
                let side_fin = base
                    * Mat4::from_translation(Vec3::new(0.08, 0.1, side * 0.058))
                    * Mat4::from_rotation_x(side * (0.5 + flex * 0.35));
                b.rig.joint(name, side_fin);
                b.plain(side_fin, [-0.04, 0.0, side * 0.035], [0.08, 0.02, 0.07], [250, 206, 120]);
            }
        }
        _ => {}
    }
}

/// How the player's body is posed.
#[derive(Clone, Copy)]
pub struct Figure {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// Leg angle of the walk, and how strongly it shows.
    pub stride: f32,
    pub gait: f32,
    pub swing: f32,
    pub held: Option<Block>,
    pub hurt: f32,
    pub time: f32,
    pub flying: bool,
    /// How far into the swimming pose, and where in the stroke.
    pub swim: f32,
    pub stroke: f32,
    pub gear: Gear,
    /// Which of `SHIRTS` they wear.
    pub shirt: u8,
}

/// The bodies players can have, told apart by their shirts.
const SHIRTS: [(&str, [u8; 3]); 4] = [
    ("player/body", [42, 118, 120]),
    ("player/body_rust", [164, 70, 46]),
    ("player/body_moss", [96, 128, 52]),
    ("player/body_plum", [112, 70, 126]),
];

/// The whole player, for the third-person views.
pub fn player(out: &mut Vec<FxVertex>, f: &Figure, light: Vec3) {
    let light = if f.hurt > 0.3 { light * Vec3::new(1.5, 0.5, 0.5) } else { light };
    let mut limbs = None;
    let (name, _) = SHIRTS[usize::from(f.shirt) % SHIRTS.len()];
    model::draw(out, name, light, |rig| limbs = Some(body(rig, f)));
    let Some(limbs) = limbs else { return };
    model::draw(out, "player/diving", light, |rig| sea::gear(rig, &limbs, f.gear));
    if let Some(block) = f.held {
        fx::held_item(out, limbs.hand, 0.13, light, block);
    }
}

/// Places the parts of the body and returns where they are.
fn body(rig: &mut Rig, f: &Figure) -> sea::Limbs {
    let shirt = SHIRTS[usize::from(f.shirt) % SHIRTS.len()].1;
    const CUFF: [u8; 3] = [232, 164, 64];
    const SKIN: [u8; 3] = [204, 150, 114];
    const HAIR: [u8; 3] = [74, 48, 36];
    const TROUSERS: [u8; 3] = [58, 62, 92];
    const BOOTS: [u8; 3] = [78, 56, 44];
    let mut hand = Mat4::IDENTITY;
    let (mut legs, mut arms) = (Vec::new(), Vec::new());
    // Swimming tips the body forward about its middle, level with the water.
    let lean = -f.swim * (1.25 - f.pitch.clamp(-0.6, 0.6) * 0.8);
    let middle = Vec3::new(0.0, 0.9, 0.0);
    let base = Mat4::from_translation(f.position + middle)
        * Mat4::from_rotation_y(-f.yaw)
        * Mat4::from_rotation_z(lean)
        * Mat4::from_translation(-middle);
    let mut b = Builder { rig };

    // Legs flutter in the water, walk out of it.
    let kick = (f.stroke * 2.0).sin() * 0.45 * f.swim;
    let step = f.stride.sin() * 0.65 * f.gait * (1.0 - f.swim) + kick;
    let hover = if f.flying { 0.12 } else { 0.0 };
    for (name, z, angle) in [("leg_right", 0.13, step - hover), ("leg_left", -0.13, -step - hover * 1.6)] {
        b.leg(name, base, [0.0, 0.72, z], angle, [0.22, 0.72, 0.23], TROUSERS, BOOTS);
        legs.push(base * Mat4::from_translation(Vec3::new(0.0, 0.72, z)) * Mat4::from_rotation_z(angle));
    }
    b.rig.joint("torso", base);
    b.part(base, [0.0, 1.06, 0.0], [0.26, 0.68, 0.5], |p| {
        if p.y < -0.27 {
            [60, 44, 36]
        } else if p.x > 0.1 && p.z.abs() < 0.035 {
            CUFF
        } else {
            shirt
        }
    });

    // The right arm strikes; both sway with the walk and with breathing.
    let breathe = (f.time * 1.7).sin() * 0.03;
    let strike = if f.swing < 1.0 { (f.swing * std::f32::consts::PI).sin() * 1.15 } else { 0.0 };
    for side in [-1.0, 1.0] {
        let right = side > 0.0;
        let walking = -side * step * 0.8 + if right { strike + if f.held.is_some() { 0.3 } else { 0.0 } } else { 0.0 };
        // In the water both arms reach past the head and sweep down and out.
        let sweep = (1.0 - f.stroke.cos()) * 0.5;
        let angle = walking * (1.0 - f.swim) + (2.9 - sweep * 1.9) * f.swim;
        let spread = 0.04 + breathe + sweep * 0.9 * f.swim;
        let shoulder = base
            * Mat4::from_translation(Vec3::new(0.0, 1.34, side * 0.35))
            * Mat4::from_rotation_x(-side * spread)
            * Mat4::from_rotation_z(angle);
        arms.push(shoulder);
        b.rig.joint(if right { "arm_right" } else { "arm_left" }, shoulder);
        b.plain(shoulder, [0.0, -0.17, 0.0], [0.19, 0.42, 0.19], shirt);
        b.plain(shoulder, [0.0, -0.38, 0.0], [0.205, 0.06, 0.205], CUFF);
        b.plain(shoulder, [0.0, -0.53, 0.0], [0.17, 0.26, 0.17], SKIN);
        if right {
            hand = shoulder * Mat4::from_translation(Vec3::new(0.13, -0.66, 0.0));
        }
    }

    // The head stays up to see where it is going.
    let head =
        base * Mat4::from_translation(Vec3::new(0.0, 1.4, 0.0)) * Mat4::from_rotation_z(f.pitch * 0.8 - lean * 0.85);
    b.rig.joint("head", head);
    b.part(head, [0.0, 0.22, 0.0], [0.42, 0.42, 0.42], |p| {
        // Hair over the top, back and sides of the head.
        let hair = p.y > 0.11 || p.x < -0.06 && p.y > -0.1 || p.x < -0.19;
        if hair { shade(HAIR, 0.85 + 0.3 * cell_noise(p, 14.0, 2)) } else { SKIN }
    });
    for side in [-1.0, 1.0] {
        b.eye(head, 0.212, 0.22, side * 0.1);
    }
    b.plain(head, [0.213, 0.11, 0.0], [0.012, 0.025, 0.11], [150, 90, 80]);
    sea::Limbs { hand, torso: base, head, legs: [legs[0], legs[1]], arms: [arms[0], arms[1]] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_builds_above_its_feet() {
        for kind in Kind::ALL {
            let mut out = Vec::new();
            mob(&mut out, &Mob::new(kind, Vec3::new(3.0, 20.0, 3.0)), Vec3::ONE, 0.0);
            assert!(!out.is_empty() && out.iter().all(|v| v.position[1] > 19.9), "{kind:?}");
        }
    }
}

#[cfg(test)]
mod part_tests {
    use super::*;

    /// A part placed twice shows as two animals, one inside the other.
    #[test]
    fn every_part_of_a_body_is_drawn_once() {
        for kind in Kind::ALL {
            let mut animal = Mob::new(kind, Vec3::ZERO);
            (animal.walk, animal.gait) = (1.5, 1.0);
            let mut out = Vec::new();
            mob(&mut out, &animal, Vec3::ONE, 0.0);
            assert_eq!(out.len(), model::vertices(&creature_name(kind)), "{kind:?}");
        }
        for archer in [false, true] {
            let mut out = Vec::new();
            model::draw(&mut out, bandit_name(archer), Vec3::ONE, |rig| outlaw(rig, archer, Mat4::IDENTITY, 0.3));
            assert_eq!(out.len(), model::vertices(bandit_name(archer)), "archer {archer}");
        }
    }
}
