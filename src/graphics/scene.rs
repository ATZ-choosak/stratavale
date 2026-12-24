//! Turns the game state into what the renderer draws this frame.

use glam::{IVec3, Vec3};

use crate::game::mobs::{Kind, Mob};
use crate::game::sky::{Environment, SkyState, Weather};
use crate::game::{DRAW_SECONDS, Mode, RELOAD_SECONDS, Session};
use crate::graphics::fx::{self, Debris, Fall, FxVertex};
use crate::graphics::models;
use crate::graphics::renderer::View;
use crate::storage::settings::Settings;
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
    let column = world.generator.column(x, z);
    column.biome == Biome::Snowfield || column.biome == Biome::Mountains && column.height >= column.snow_line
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

/// Height below which a column is sheltered from the weather.
fn shelter(world: &World, x: i32, z: i32) -> f32 {
    if !world.is_loaded(Vec3::new(x as f32, 0.0, z as f32)) {
        return HEIGHT as f32 * 2.0;
    }
    (0..HEIGHT)
        .rev()
        .find(|&y| {
            let block = world.block(IVec3::new(x, y, z));
            block != Block::Air && !block.needs_support()
        })
        .map_or(0.0, |y| (y + 1) as f32)
}

pub fn compose(input: Inputs) -> Scene {
    let Inputs { world, session, environment, debris, settings, time, headlamp, perspective, camera, .. } = input;
    let (flare, flurry) = (input.flare, input.flurry);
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
    debris.append(&mut effects, open_air);
    let snowing = environment.weather == Weather::Snow;
    let pour = fx::Downpour {
        strength: environment.rain,
        storm: environment.storm,
        snow: if snowing { 1.0 } else { 0.0 },
        flurry: FLURRY,
    };
    fx::precipitation(&mut effects, eye, time, pour, open_air, |x, z| {
        let column = world.generator.column(x, z);
        let fall = match column.biome {
            Biome::Desert => Fall::Nothing,
            _ if snowing => Fall::Snow,
            Biome::Snowfield => Fall::Snow,
            Biome::Mountains if column.height >= column.snow_line => Fall::Snow,
            _ => Fall::Rain,
        };
        let top = if fall == Fall::Nothing { 0.0 } else { shelter(world, x, z) };
        (top, fall)
    });

    if let Some(bolt) = environment.bolt {
        let (x, z) = (eye.x + bolt.angle.cos() * bolt.distance, eye.z + bolt.angle.sin() * bolt.distance);
        let height = world.generator.column(x as i32, z as i32).height;
        fx::lightning(&mut effects, eye, Vec3::new(x, height as f32 + 1.0, z), bolt.seed);
    }

    let mut hand = Vec::new();
    if camera.is_none() && first_person {
        // Dim the hand under cover, so it matches its surroundings.
        let head = player.eye().floor().as_ivec3();
        let covered = (head.y + 1..HEIGHT).any(|y| world.block(IVec3::new(head.x, y, head.z)).is_solid());
        let mut light = if covered { open_air * 0.45 } else { open_air };
        if session.inventory.selected_block() == Some(Block::Torch) {
            light = light.max(Vec3::new(1.0, 0.8, 0.55));
        }
        if headlamp {
            light = light.max(Vec3::splat(0.75));
        }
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
        fx::hand(&mut hand, &pose, light.max(Vec3::splat(0.18)));
    }

    let mut entities = Vec::new();
    for mob in &session.mobs.list {
        // Dimmer where something solid is overhead.
        let at = mob.position.floor().as_ivec3();
        let covered = (at.y + 2..HEIGHT).any(|y| world.block(IVec3::new(at.x, y, at.z)).is_opaque());
        let light = if covered { open_air * 0.45 } else { open_air };
        let far = mob.position.distance_squared(eye) > 22.0 * 22.0;
        models::mob(&mut entities, mob, light, time, far);
    }

    for (i, v) in session.vehicles.iter().enumerate() {
        let at = v.position.floor().as_ivec3();
        let covered = (at.y + 2..HEIGHT).any(|y| world.block(IVec3::new(at.x, y, at.z)).is_opaque());
        let light = if covered { open_air * 0.45 } else { open_air };
        let ridden = session.riding == Some(i);
        fx::vehicle(&mut entities, v, ridden, light.max(Vec3::splat(0.18)));
        if v.ox {
            // The cow walks between the shafts as the wheels turn.
            let mut cow = Mob::new(Kind::Cow, v.position + v.forward() * 1.8);
            cow.yaw = v.yaw;
            cow.heading = v.yaw;
            cow.walk = v.travel * 4.0;
            cow.gait = (v.speed.abs() / 3.0).min(1.0);
            models::mob(&mut entities, &cow, light, time, false);
        }
    }
    for arrow in &session.arrows {
        // Not while it is still at the eye.
        if arrow.age > 0.03 {
            fx::arrow(&mut entities, arrow.position, arrow.velocity, open_air.max(Vec3::splat(0.25)));
        }
    }
    for drop in &session.drops.list {
        fx::dropped(&mut entities, drop, open_air.max(Vec3::splat(0.25)));
    }
    if camera.is_none() && !first_person {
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
        };
        let head = player.eye().floor().as_ivec3();
        let covered = (head.y + 1..HEIGHT).any(|y| world.block(IVec3::new(head.x, y, head.z)).is_opaque());
        let light = if covered { open_air * 0.45 } else { open_air };
        let light = if headlamp { light.max(Vec3::splat(0.75)) } else { light };
        models::player(&mut entities, &figure, light.max(Vec3::splat(0.18)));
    }

    Scene { view, sky, outline, fx: effects, hand, entities }
}
