//! Turns the game state into what the renderer draws this frame.

use std::collections::HashSet;

use glam::{IVec3, Vec3};

use crate::game::mobs::{Kind, Mob};
use crate::game::sky::{Environment, SkyState, Weather};
use crate::game::{DRAW_SECONDS, Mode, Nap, RELOAD_SECONDS, Session};
use crate::graphics::fx::{self, Debris, Fall, FxVertex};
use crate::graphics::models;
use crate::graphics::renderer::{View, on_screen};
use crate::storage::settings::Settings;
use crate::ui::Label;
use crate::world::World;
use crate::world::block::Block;
use crate::world::chunk::HEIGHT;
use crate::world::worldgen::Biome;

/// How thickly it snows in snowy country under a clear sky, 0..1.
const FLURRY: f32 = 0.32;

/// Where the camera sits; F3 goes round them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Perspective {
    #[default]
    First,
    Behind,
    Front,
}

impl Perspective {
    pub fn next(self) -> Self {
        match self {
            Perspective::First => Perspective::Behind,
            Perspective::Behind => Perspective::Front,
            Perspective::Front => Perspective::First,
        }
    }
}

/// The view of a sleeper: from whichever side of the bed is the more open,
/// drifting a little closer.
fn bedside(world: &World, nap: Nap) -> (Vec3, Vec3) {
    let ahead = nap.ahead.as_vec3();
    // Above the bed, which is itself solid.
    let middle = nap.foot.as_vec3() + Vec3::new(0.5, 1.3, 0.5) + ahead * 0.5;
    let side = Vec3::new(-ahead.z, 0.0, ahead.x);
    let eye = [-ahead, -side, side]
        .map(|toward| pull_back(world, middle, (toward * 0.85 - ahead * 0.25 + Vec3::Y * 0.6).normalize()))
        .into_iter()
        // Rounded, so that in the open the side wins.
        .max_by_key(|eye| (eye.distance(middle) * 5.0).round() as i32)
        .unwrap_or(middle + Vec3::Y);
    let eye = eye.lerp(middle, (nap.age * 0.05).min(0.2));
    (eye, (middle - Vec3::Y * 0.6 - eye).normalize_or(Vec3::NEG_Y))
}

/// Moves the camera back from the head, stopping short of walls.
fn pull_back(world: &World, from: Vec3, toward: Vec3) -> Vec3 {
    const FURTHEST: f32 = 4.0;
    let mut at = from;
    for i in 1..=(FURTHEST * 10.0) as i32 {
        let next = from + toward * i as f32 * 0.1;
        // Keep a little clearance so walls are not clipped into.
        if world.block((next + toward * 0.25).floor().as_ivec3()).is_solid() {
            break;
        }
        at = next;
    }
    at
}

/// How much of the sun reaches the eye, 0..1: nothing below the horizon,
/// under water or behind something solid.
pub fn sun_on_lens(world: &World, eye: Vec3, sun: Vec3) -> f32 {
    if sun.y <= 0.0 || world.block(eye.floor().as_ivec3()).is_water() {
        return 0.0;
    }
    let hidden = (1..220).map(|i| eye + sun * i as f32 * 0.6).take_while(|p| p.y < HEIGHT as f32).any(|p| {
        let block = world.block(p.floor().as_ivec3());
        world.is_loaded(p) && (block.is_opaque() || block.is_leaves())
    });
    if hidden { 0.0 } else { (sun.y * 6.0).min(1.0) }
}

/// Whether it snows in this column even under a clear sky.
pub fn snowy(world: &World, x: i32, z: i32) -> bool {
    let column = world.column(x, z);
    column.biome == Biome::Snowfield || column.biome == Biome::Mountains && column.height >= column.snow_line
}

/// The names of the other players in sight, and where they go on the screen.
pub fn labels(world: &World, session: &Session, view: &View, aspect: f32) -> Vec<Label> {
    let clear = |to: Vec3| {
        let way = to - view.eye;
        let steps = (way.length() * 2.0) as i32;
        (1..steps).all(|i| !world.block((view.eye + way * (i as f32 / steps as f32)).floor().as_ivec3()).is_opaque())
    };
    let named = session.others().into_iter().filter(|p| !p.dead && p.nap.is_none()).filter_map(|p| {
        let top = p.position + Vec3::Y * 2.1;
        let distance = top.distance(view.eye);
        if distance > 48.0 || !clear(p.position + Vec3::Y * 1.6) {
            return None;
        }
        Some(Label { name: p.name, at: on_screen(view, aspect, top)?, distance })
    });
    named.collect()
}

pub struct Scene {
    pub view: View,
    pub sky: SkyState,
    pub outline: Option<IVec3>,
    pub fx: Vec<FxVertex>,
    pub hand: Vec<FxVertex>,
    pub entities: Vec<FxVertex>,
}

pub struct Inputs<'a> {
    /// How much the sun shows, 0..1, worked out by the caller.
    pub flare: f32,
    /// Extra snow in the air of snowy country, 0..1.
    pub flurry: f32,
    pub world: &'a World,
    pub session: &'a Session,
    pub environment: &'a Environment,
    pub debris: &'a Debris,
    pub settings: &'a Settings,
    /// Seconds since the program started, for animation.
    pub time: f32,
    pub headlamp: bool,
    pub perspective: Perspective,
    /// A free camera (eye, direction) instead of the player's, without hand
    /// or block highlight.
    pub camera: Option<(Vec3, Vec3)>,
}

/// Effect colours are stored as screen colours, so convert the light too.
fn screen_light(linear: Vec3) -> Vec3 {
    linear.powf(1.0 / 2.2).min(Vec3::splat(1.1))
}

pub fn compose(input: Inputs) -> Scene {
    let Inputs { world, session, environment, debris, settings, time, headlamp, perspective, camera, .. } = input;
    let (flare, flurry) = (input.flare, input.flurry);
    // Asleep, the camera leaves the head to look on from beside the bed.
    let bedside = session.nap.filter(|_| camera.is_none()).map(|nap| bedside(world, nap));
    let camera = camera.or(bedside);
    let first_person = perspective == Perspective::First;
    let mut sky = environment.sky();
    // Snowy country has a pale, hazy sky even between snowfalls.
    let pale = Vec3::new(0.52, 0.57, 0.65) * (0.1 + 0.9 * sky.daylight);
    sky.zenith = sky.zenith.lerp(pale * 0.75, flurry * 0.45);
    sky.horizon = sky.horizon.lerp(pale, flurry * 0.6);
    sky.thickness = sky.thickness.max(0.22 * flurry);
    let player = &session.player;

    let (eye, direction) = camera.unwrap_or_else(|| {
        let direction = player.look_direction();
        let mut eye = player.eye();
        if settings.bobbing && first_person {
            let (side, up) = session.head_bob();
            eye += direction.cross(Vec3::Y).normalize_or_zero() * side + Vec3::Y * up;
        }
        // A short jolt after being hurt.
        let jolt = session.hurt_level().powi(2) * 0.07;
        eye += direction.cross(Vec3::Y).normalize_or_zero() * (time * 47.0).sin() * jolt
            + Vec3::Y * (time * 61.0).cos() * jolt;
        match perspective {
            Perspective::First => (eye, direction),
            Perspective::Behind => (pull_back(world, eye, -direction), direction),
            Perspective::Front => (pull_back(world, eye, direction), -direction),
        }
    });

    let view = View {
        eye,
        direction,
        underwater: world.block(eye.floor().as_ivec3()).is_water(),
        sight: if session.gear().mask { 96.0 } else { 54.0 },
        masked: session.gear().mask,
        headlamp,
        time,
        radius: world.radius,
        fov: settings.fov as f32,
        shadows: settings.shadows,
        clouds: settings.clouds,
        torch: (session.inventory.selected_block() == Some(Block::Torch) && camera.is_none())
            .then(|| player.eye() + player.look_direction() * 0.4),
        flare,
        heat: if session.mode == Mode::Survival { ((session.vitals.warmth - 0.3) * 2.0).clamp(0.0, 1.0) } else { 0.0 },
    };

    let open_air = screen_light(sky.ambient * 0.9 + sky.light_color * 0.45 + Vec3::splat(0.04));
    let mut effects = Vec::new();
    let mut outline = None;
    if camera.is_none()
        && let Some(hit) = session.target(world)
    {
        outline = Some(hit.block);
        if let Some((cell, progress)) = session.mining
            && cell == hit.block
        {
            fx::crack(&mut effects, cell, progress);
        }
    }
    if session.inventory.selected_block() == Some(Block::Wrench) {
        fx::couplings(&mut effects, &session.links, session.wiring, time);
    }
    debris.append(&mut effects, open_air);
    let snowing = environment.weather == Weather::Snow;
    let pour = fx::Downpour {
        strength: environment.rain,
        storm: environment.storm,
        snow: if snowing { 1.0 } else { 0.0 },
        flurry: FLURRY,
    };
    if view.underwater {
        let breathing = camera.is_none() && session.mode == Mode::Survival;
        fx::drifting(
            &mut effects,
            eye,
            time,
            open_air,
            breathing.then(|| player.eye() + player.look_direction() * 0.35),
        );
    } else {
        fx::precipitation(&mut effects, eye, time, pour, open_air, |x, z| {
            let column = world.column(x, z);
            let fall = match column.biome {
                Biome::Desert | Biome::Badlands => Fall::Nothing,
                _ if snowing => Fall::Snow,
                Biome::Snowfield => Fall::Snow,
                Biome::Mountains if column.height >= column.snow_line => Fall::Snow,
                _ => Fall::Rain,
            };
            let top =
                if fall == Fall::Nothing { 0.0 } else { world.cover(x, z).map_or(HEIGHT as f32 * 2.0, |y| y as f32) };
            (top, fall)
        });
    }

    if let Some(bolt) = environment.bolt {
        let (x, z) = (eye.x + bolt.angle.cos() * bolt.distance, eye.z + bolt.angle.sin() * bolt.distance);
        let height = world.generator.column(x as i32, z as i32).height;
        fx::lightning(&mut effects, eye, Vec3::new(x, height as f32 + 1.0, z), bolt.seed);
    }

    let lights = Lights {
        world,
        sky: sky.ambient * 0.9 + sky.light_color * 0.45 + Vec3::splat(0.04),
        torch: view.torch,
        headlamp: headlamp.then_some(eye),
    };
    let mut hand = Vec::new();
    if camera.is_none() && first_person {
        let light = lights.on(player.eye(), true);
        let bob = if settings.bobbing { session.head_bob() } else { (0.0, 0.0) };
        // The jolt fills the first moment of a reload.
        let since = RELOAD_SECONDS - session.reload;
        let pose = fx::Pose {
            aim: session.draw / DRAW_SECONDS,
            recoil: session.recoil,
            kick: if session.reload > 0.0 { (1.0 - since / 0.25).max(0.0) } else { 0.0 },
            reload: (since / RELOAD_SECONDS).min(1.0),
            nocked: session.mode != Mode::Survival || session.inventory.count(Block::Arrow) > 0,
            held: session.inventory.selected_block(),
            swing: session.swing,
            placing: session.placing,
            equip: session.equip,
            bob,
            lift: player.velocity.y,
            swim: session.swim,
            stroke: session.swim_phase,
            eating: session.eating,
            time,
        };
        fx::hand(&mut hand, &pose, light);
    }

    let mut entities = Vec::new();
    let lit = |feet: Vec3| lights.on(feet + Vec3::Y, false);
    for mob in &session.mobs.list {
        models::mob(&mut entities, mob, lit(mob.position), time);
    }

    for person in &session.folk.list {
        models::villager(&mut entities, person, lit(person.position));
    }
    for lid in &session.lids {
        fx::chest_lid(
            &mut entities,
            lid.at.as_vec3(),
            lid.quarter,
            lid.lift,
            lit(lid.at.as_vec3() + Vec3::new(0.5, 0.0, 0.5)),
        );
    }
    for bandit in &session.bandits.list {
        models::bandit(&mut entities, bandit, lit(bandit.position));
    }
    for (i, v) in session.vehicles.iter().enumerate() {
        let light = lit(v.position);
        let ridden = session.riding == Some(i);
        fx::vehicle(&mut entities, v, ridden, light);
        for &(seat, kind) in &v.riders {
            let mut rider = Mob::new(kind, v.part_point(usize::from(seat)) - Vec3::Y * 0.35);
            rider.yaw = v.yaw;
            models::mob(&mut entities, &rider, light, time);
        }
        if v.ox {
            // The cow walks between the shafts as the wheels turn.
            let mut cow = Mob::new(Kind::Cow, v.position + v.forward() * 1.8);
            cow.yaw = v.yaw;
            cow.heading = v.yaw;
            cow.walk = v.travel * 4.0;
            cow.gait = (v.speed.abs() / 3.0).min(1.0);
            models::mob(&mut entities, &cow, light, time);
        }
    }
    for arrow in session.arrows.iter().chain(&session.bandits.arrows) {
        // Not while it is still at the eye.
        if arrow.age > 0.03 {
            fx::arrow(&mut entities, arrow.position, arrow.velocity, lit(arrow.position - Vec3::Y));
        }
    }
    for drop in &session.drops.list {
        fx::dropped(&mut entities, drop, lit(drop.position - Vec3::Y * 0.5));
    }
    let in_bed = |nap: Nap| lit(nap.foot.as_vec3() + Vec3::new(0.5, 0.0, 0.5));
    for peer in session.others().into_iter().filter(|p| !p.dead) {
        let shirt = peer.id.0;
        if let Some(nap) = peer.nap {
            models::sleeper(&mut entities, nap.foot, nap.ahead.as_vec3(), in_bed(nap), shirt);
            continue;
        }
        let figure = models::Figure {
            position: peer.position,
            yaw: peer.yaw,
            pitch: peer.pitch,
            stride: peer.stride,
            gait: peer.gait,
            swing: peer.swing,
            held: peer.held,
            hurt: peer.hurt,
            time,
            flying: peer.flying,
            swim: peer.swim,
            stroke: peer.stroke,
            gear: peer.gear,
            shirt,
        };
        // A torch in the hand shows who holds it.
        let by_torch = if peer.held == Some(Block::Torch) { Vec3::new(0.95, 0.75, 0.52) } else { Vec3::ZERO };
        let light = lights.on(peer.position + Vec3::Y * 1.6, true).max(by_torch);
        models::player(&mut entities, &figure, light);
    }
    if let Some(nap) = session.nap {
        models::sleeper(&mut entities, nap.foot, nap.ahead.as_vec3(), in_bed(nap), session.id.0);
    } else if camera.is_none() && !first_person {
        let figure = models::Figure {
            position: player.position,
            yaw: player.yaw,
            pitch: player.pitch,
            stride: session.stride,
            gait: session.bob_amount,
            swing: session.swing,
            held: session.inventory.selected_block(),
            hurt: session.hurt_level(),
            time,
            flying: player.flying,
            swim: session.swim,
            stroke: session.swim_phase,
            gear: session.gear(),
            shirt: session.id.0,
        };
        models::player(&mut entities, &figure, lights.on(player.eye(), true));
    }

    Scene { view, sky, outline, fx: effects, hand, entities }
}

/// Everything that shines on what moves about, added up the way the shader
/// does it for the ground, so that people and animals match the place they
/// stand in.
struct Lights<'a> {
    world: &'a World,
    /// Light under the open sky.
    sky: Vec3,
    torch: Option<Vec3>,
    headlamp: Option<Vec3>,
}

impl Lights<'_> {
    /// The light on something whose middle is at `at`. `thorough` follows lamp
    /// light round corners too.
    fn on(&self, at: Vec3, thorough: bool) -> Vec3 {
        let cell = at.floor().as_ivec3();
        let shade = if self.world.roofed(cell + IVec3::Y) { 0.17 } else { 1.0 };
        let glow = lamps(self.world, at, thorough);
        let mut light = self.sky * shade + Vec3::new(1.25, 0.62, 0.26) * glow * glow;
        if let Some(torch) = self.torch {
            let reach = (1.0 - at.distance(torch) / 14.0).max(0.0);
            light += Vec3::new(1.25, 0.66, 0.28) * reach * reach;
        }
        if let Some(eye) = self.headlamp {
            let reach = (1.0 - at.distance(eye) / 30.0).max(0.0);
            light += Vec3::new(0.8, 0.76, 0.68) * reach * reach;
        }
        screen_light(light).max(Vec3::splat(0.18))
    }
}

/// How brightly lamps, torches and lava shine at a point, 0..1.
fn lamps(world: &World, at: Vec3, thorough: bool) -> f32 {
    const REACH: i32 = 14;
    let cell = at.floor().as_ivec3();
    let mut best = 0.0_f32;
    let mut hidden = false;
    for p in world.lamps_near(cell, REACH) {
        let way = p.as_vec3() + Vec3::splat(0.5) - at;
        // Light loses one level a block, counted along the grid.
        let level = f32::from(world.block(p).emission()) - way.abs().element_sum();
        if level <= best {
            continue;
        }
        let steps = (way.length() * 2.0) as i32;
        let shaded = (1..steps).any(|i| {
            let between = (at + way * (i as f32 / steps as f32)).floor().as_ivec3();
            between != p && between != cell && world.block(between).is_opaque()
        });
        if shaded {
            hidden = true;
        } else {
            best = level;
        }
    }
    if thorough && hidden {
        best = best.max(round_corners(world, cell, best as i32));
    }
    best / 15.0
}

/// The strongest lamp light that finds its way to a cell through the open,
/// if it is more than `known`.
fn round_corners(world: &World, from: IVec3, known: i32) -> f32 {
    const SIDES: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];
    let mut best = known;
    let mut seen = HashSet::from([from]);
    let mut edge = vec![from];
    for far in 0..15 {
        // Nothing shines brighter than 14.
        if 14 - far <= best || seen.len() > 3000 {
            break;
        }
        for &p in &edge {
            best = best.max(i32::from(world.block(p).emission()) - far);
        }
        let mut next = Vec::new();
        for p in edge.into_iter().flat_map(|p| SIDES.map(|d| p + d)) {
            let block = world.block(p);
            if !block.is_opaque() {
                if seen.insert(p) {
                    next.push(p);
                }
            } else if block.emission() > 0 {
                // A crystal shines though no light passes through it.
                best = best.max(i32::from(block.emission()) - far - 1);
            }
        }
        edge = next;
    }
    best as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamps_light_up_whoever_stands_by_them_even_round_a_corner() {
        let mut world = World::new(7, 2);
        let at = Vec3::new(8.5, 112.5, 8.5);
        let start = std::time::Instant::now();
        while !world.fully_loaded(at) {
            world.update(at);
            assert!(start.elapsed().as_secs() < 60, "the world did not load");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let light = |world: &World, thorough| {
            Lights { world, sky: Vec3::splat(0.02), torch: None, headlamp: None }.on(at, thorough)
        };
        let dark = light(&world, true);
        let torch = IVec3::new(11, 112, 8);
        world.set_blocks(&[(torch, Block::Torch)]);
        let lit = light(&world, true);
        assert!(lit.x > dark.x * 2.0, "{dark} {lit}");
        assert!(lit.x > lit.z, "the light of a fire is warm");
        // A wall between: only the light that comes round it is left.
        let wall: Vec<_> = (-1..=1).flat_map(|y| (-1..=1).map(move |z| IVec3::new(10, 112 + y, 8 + z))).collect();
        world.set_blocks(&wall.iter().map(|&p| (p, Block::Stone)).collect::<Vec<_>>());
        let round = light(&world, true);
        assert_eq!(light(&world, false), dark);
        assert!(round.x > dark.x && round.x < lit.x, "{dark} {round} {lit}");
    }
}
