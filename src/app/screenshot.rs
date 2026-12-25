//! Renders one frame off screen to a PNG, without opening a window.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::time::{Duration, Instant};

use glam::{IVec3, Vec3};

use crate::app::cli::Options;
use crate::game::mobs::{Kind, Mob};
use crate::game::sky::{Environment, Weather};
use crate::game::vehicles::{Craft, Part, Vehicle, surface_at};
use crate::game::{CHEST_SLOTS, Hold};
use crate::game::{Mode, Person, Session, Stack};
use crate::graphics::fx::Debris;
use crate::graphics::renderer::{self, Renderer};
use crate::graphics::scene;
use crate::storage::settings::Settings;
use crate::ui::{self, CreateForm, Screen, UiState};
use crate::world::block::Block;
use crate::world::{MeshEvent, World};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;

/// Loads meshes until the world stops changing.
pub(super) fn settle(world: &mut World, renderer: &mut Renderer, at: Vec3) -> Result<(), String> {
    let start = Instant::now();
    let mut quiet = Instant::now();
    while !world.fully_loaded(at) || quiet.elapsed() < Duration::from_millis(400) {
        for event in world.update(at) {
            quiet = Instant::now();
            match event {
                MeshEvent::Upload(pos, mesh) => renderer.set_chunk(pos, &mesh),
                MeshEvent::Remove(pos) => renderer.remove_chunk(pos),
            }
        }
        if start.elapsed() > Duration::from_secs(120) {
            return Err("timed out loading the world".into());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}

/// A stone terrace in front of the player with water and lava poured on it, a
/// half-mined block and a swinging hand: everything that is hard to see at rest.
fn stage(world: &mut World, session: &mut Session) {
    let feet = session.player.position.floor().as_ivec3();
    let floor = feet.y - 1;
    let mut changes = Vec::new();
    for dx in -2..=16 {
        for dz in -10..=10_i32 {
            for y in floor - 1..floor + 9 {
                let rim = dx == 16 || dz.abs() == 10;
                let block = match y - floor {
                    -1 => Block::Stone,
                    0 => Block::Stone,
                    1 if rim => Block::Sandstone,
                    _ => Block::Air,
                };
                changes.push((IVec3::new(feet.x + dx, y, feet.z + dz), block));
            }
        }
    }
    let at = |dx: i32, dy: i32, dz: i32| IVec3::new(feet.x + dx, floor + dy, feet.z + dz);
    // A pond on the left.
    for dx in 6..=14 {
        for dz in -9..=-3 {
            changes.push((at(dx, 0, dz), Block::Water));
        }
    }
    for dy in 1..=4 {
        changes.push((at(10, dy, 2), Block::Wood));
    }
    world.set_blocks(&changes);

    let sources = [(at(13, 3, -6), Block::Water), (at(9, 4, 5), Block::Lava), (at(12, 1, 8), Block::Lumen)];
    world.set_blocks(&sources);
    for (p, _) in sources {
        session.fluids.wake(p, world);
    }
    for _ in 0..60 {
        session.fluids.tick(1.0, world);
    }
    // A loaded cart behind its cow, and a boat on the pond.
    let mut cart = Vehicle::new(Craft::Cart, at(5, 1, 3).as_vec3() + Vec3::new(0.5, 0.0, 0.5), -2.2);
    cart.ox = true;
    cart.cargo[0] = Some(Stack { block: Block::Corn, count: 24 });
    cart.cargo[1] = Some(Stack { block: Block::Wood, count: 60 });
    let boat = Vehicle::new(Craft::Boat, at(7, 0, -5).as_vec3() + Vec3::new(0.5, 0.78, 0.5), 1.2);
    let motor = Vehicle::new(Craft::Motorboat, at(7, 0, -8).as_vec3() + Vec3::new(0.0, 0.78, 0.5), 0.0);
    // And a balloon just off the ground.
    let mut balloon = Vehicle::new(Craft::Balloon, at(1, 3, -12).as_vec3() + Vec3::new(0.5, 0.0, 0.5), 0.4);
    balloon.revs = 1.0;
    // A built buggy on the terrace.
    let mut buggy = Vehicle::new(Craft::Built, at(11, 1, 0).as_vec3(), -2.4);
    for x in [-1.0, 0.0, 1.0] {
        for z in [-0.5, 0.5] {
            buggy.parts.push(Part { at: Vec3::new(x, 1.0, z), block: Block::Planks });
        }
    }
    for (x, z) in [(-1.0, -1.5), (-1.0, 1.5), (1.0, -1.5), (1.0, 1.5)] {
        buggy.parts.push(Part { at: Vec3::new(x, 0.5, z), block: Block::DriveWheel });
        buggy.parts.push(Part { at: Vec3::new(x, 1.0, z * 0.34), block: Block::Planks });
    }
    buggy.parts.push(Part { at: Vec3::new(0.0, 2.0, 0.5), block: Block::DriverSeat });
    buggy.parts.push(Part { at: Vec3::new(-1.0, 2.0, 0.5), block: Block::Engine });
    buggy.parts.push(Part { at: Vec3::new(-2.0, 1.0, -0.5), block: Block::Propeller });
    buggy.riders.push((0, Kind::Pig));
    crate::game::vehicles::couple_all(&mut buggy);
    session.vehicles = vec![cart, boat, motor, buggy, balloon];
    let animals = [
        (Kind::Pig, 5, -1),
        (Kind::Cow, 7, 2),
        (Kind::Bear, 6, 5),
        (Kind::Fish, 9, -5),
        (Kind::Deer, 4, 2),
        (Kind::Rabbit, 3, -2),
    ];
    for (kind, dx, dz) in animals {
        let mut mob = Mob::new(kind, at(dx, 1, dz).as_vec3() + Vec3::new(0.5, 0.0, 0.5));
        mob.yaw = 2.4;
        session.mobs.list.push(mob);
    }
    let plants = [Block::TallGrass, Block::RedFlower, Block::YellowFlower, Block::BlueFlower];
    for (i, plant) in plants.into_iter().cycle().take(8).enumerate() {
        let spot = at(4 + (i % 2) as i32, 1, -4 + i as i32);
        world.set_blocks(&[(spot - IVec3::Y, Block::Grass), (spot, plant)]);
    }
    for dy in 1..=3 {
        for dz in 7..=9 {
            world.set_blocks(&[(at(5, dy, dz), Block::Leaves)]);
        }
    }
    for (block, dz) in [(Block::Stone, -2), (Block::Wood, 2), (Block::WaterBucket, 3), (Block::RedFlower, -3)] {
        session.drops.spawn(at(2, 1, dz), block);
    }
    // The blocks that have shapes of their own.
    world.set_blocks(&[(at(4, 1, -1), Block::Chest), (at(3, 1, -3), Block::Torch)]);
    let crops = [Block::CornRipe, Block::PumpkinRipe, Block::RiceRipe, Block::CottonRipe];
    for (i, crop) in crops.into_iter().enumerate() {
        let spot = at(4, 1, 1 + i as i32);
        world.set_blocks(&[(spot - IVec3::Y, Block::FarmWet), (spot, crop)]);
    }
    for dy in 1..=3 {
        world.set_blocks(&[(at(8, dy, 0), Block::Cactus)]);
    }
    let target = at(3, 1, 0);
    world.set_blocks(&[(target, Block::Dirt)]);
    session.player.yaw = 0.0;
    session.player.pitch = -0.36;
    session.mining = Some((target, 0.75));
    session.swing = 0.35;
}

pub fn capture(options: &Options, path: &Path) -> Result<(), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let (adapter, device, queue) = pollster::block_on(Renderer::request_device(&instance, None))?;
    println!("adapter: {}", adapter.get_info().name);

    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(device, queue, format, WIDTH, HEIGHT);
    let mut world = World::new(options.seed, options.distance);
    let shadows = options.shadows.unwrap_or(Settings::default().shadows);
    let settings = Settings { distance: options.distance, shadows, ..Settings::default() };

    let (x, y, z) = world.generator.find_spawn();
    let spawn = Vec3::new(x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5);
    let ui_mode = match options.ui.as_deref() {
        Some("hud" | "backpack" | "dead") => Mode::Survival,
        _ => Mode::Creative,
    };
    let mut session = Session::new(ui_mode, spawn);

    // Without --demo the camera floats free; with it, the player stands there.
    let eye = options.camera.unwrap_or(spawn + Vec3::Y * 9.0);
    let direction = {
        let (yaw, pitch) = (options.yaw.to_radians(), options.pitch.to_radians());
        Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos())
    };
    let focus = if options.demo { spawn } else { eye };
    let start = Instant::now();
    settle(&mut world, &mut renderer, focus)?;
    if options.demo {
        session.player.teleport(spawn + Vec3::Y * 12.0);
        stage(&mut world, &mut session);
        settle(&mut world, &mut renderer, focus)?;
    }
    if options.ui.as_deref() == Some("friends") {
        for (i, (name, held)) in
            [("Mali", Some(Block::Torch)), ("Noon", Some(Block::IronPick)), ("Ice", None)].into_iter().enumerate()
        {
            let mut friend = session.as_seen();
            friend.id = crate::game::command::PlayerId(i as u8 + 1);
            friend.name = name.into();
            friend.position += Vec3::new(3.6, 0.2, -1.6 + i as f32 * 1.6);
            friend.yaw = std::f32::consts::PI - 0.3 + 0.3 * i as f32;
            (friend.held, friend.swing) = (held, 1.0);
            session.peers.push(friend);
        }
    }
    println!("loaded view distance {} in {:.2}s", world.radius, start.elapsed().as_secs_f32());

    session.vitals.warmth = options.warmth;
    if let Some(block) = options.hold {
        session.inventory.slots[session.inventory.selected] = Some(Stack { block, count: 1 });
        session.swing = 1.0;
    }
    if options.swim {
        session.swim = 1.0;
        session.swim_phase = 1.8;
    }
    let mut environment = Environment::new(options.time, options.weather);
    environment.day = options.day;
    environment.settle();
    session.air.day = options.day;
    renderer.set_shadow_quality(settings.shadows);
    if options.weather == Weather::Storm {
        environment.strike(options.seed);
        // Just after the flash, so the dark storm sky shows behind the bolt.
        if let Some(bolt) = &mut environment.bolt {
            bolt.age = 0.1;
        }
    }
    // Fills any colony or camp in view with its people.
    for _ in 0..90 {
        session.folk.update(1.0 / 30.0, &world, &[eye], environment.sky().daylight);
        let onlooker = Person { at: eye, survival: false, stir: 0.0, sneaking: false };
        session.bandits.update(1.0 / 30.0, &world, &Default::default(), &[onlooker]);
    }
    // And the sea with its own, if that is where the camera is.
    if world.block(eye.floor().as_ivec3()).is_water() {
        for _ in 0..600 {
            session.mobs.update(1.0 / 30.0, &world, eye, false);
        }
    }
    // Sails the boats a moment so their wakes show.
    let mut debris = Debris::default();
    if options.demo {
        let mut splashes = Vec::new();
        // Enough strokes for the waves to spread, with the square kept here.
        for step in 0..70 {
            session.ripples.follow(eye, level_near(&session.vehicles, &world), 1.0 / 60.0, &world);
            session.ripples.step();
            for v in session.vehicles.iter_mut().filter(|v| v.kind.is_boat()) {
                let from = v.position;
                v.fuel = 1.0;
                v.drive(1.0, 0.0, if v.kind == Craft::Boat { 2.5 } else { 4.0 }, 1.0 / 60.0, &world, &mut splashes);
                session.ripples.displace(from, v.position, v.yaw, v.size().0 * 1.7, v.size().0);
            }
            for splash in splashes.drain(..) {
                session.ripples.splash(&splash);
                debris.wake.add(splash);
            }
            if step % 2 == 0 {
                debris.wake.update(1.0 / 30.0);
            }
        }
    }
    let scene = scene::compose(scene::Inputs {
        world: &world,
        session: &session,
        environment: &environment,
        debris: &debris,
        settings: &settings,
        time: 3.0,
        flare: scene::sun_on_lens(
            &world,
            if options.demo { session.player.eye() } else { eye },
            environment.sky().sun_direction,
        ),
        flurry: scene::snowy(&world, focus.x.floor() as i32, focus.z.floor() as i32) as u32 as f32,
        headlamp: options.lamp,
        camera: (!options.demo).then_some((eye, direction)),
        perspective: options.view,
    });

    // Optionally draw an interface screen over the view, for checking layouts.
    let interface = match options.ui.as_deref() {
        None => Vec::new(),
        Some(name) => {
            let screen = match name {
                "title" => Screen::Title,
                "worlds" => Screen::Worlds,
                "create" => Screen::Create,
                "join" => Screen::Join,
                "settings" => Screen::Settings,
                "controls" => Screen::Controls,
                "crafting" => Screen::Crafting,
                "achievements" => Screen::Achievements,
                "pause" | "lan" => Screen::Paused,
                "creative" | "creative-food" | "creative-gear" | "creative-build" | "creative-eggs" | "backpack" => {
                    Screen::Inventory
                }
                "hud" | "friends" => Screen::Playing,
                "cargo" | "chest" => Screen::Cargo,
                "trade" | "board" => Screen::Trade,
                "colony" => Screen::Colony,
                "dead" => Screen::Dead,
                other => return Err(format!("unknown screen {other}")),
            };
            // A stall or the board of the village looked at.
            let near = world.generator.villages_around(eye.x as i32, eye.z as i32, 100);
            if let (Screen::Trade, Some(&village)) = (screen, near.first()) {
                let role = (name == "trade").then_some(crate::game::folk::Role::Seeds);
                session.trading = Some(crate::game::Trading { village, role, bounty: None });
                session.coins = 120;
                session.inventory.add(Block::Hide);
            }
            if name == "colony" {
                use crate::game::colony::{Colony, Job, Settler};
                let mut colony = Colony::new(IVec3::ZERO, 3);
                for (job, hungry) in [(Job::Farmer, 0), (Job::Hunter, 0), (Job::Miner, 0), (Job::Cook, 1)] {
                    colony.settlers.push(Settler { bed: IVec3::ZERO, job, hungry });
                }
                colony.plots = vec![(Block::Stone, 24)];
                colony.chests = vec![IVec3::ONE];
                let mut chest = [None; CHEST_SLOTS];
                chest[0] = Some(Stack { block: Block::SmokedMeat, count: 22 });
                chest[1] = Some(Stack { block: Block::CoalOre, count: 9 });
                session.chests.insert(IVec3::ONE, chest);
                session.colony = Some(colony);
                session.free_beds = vec![IVec3::ZERO];
            }
            session.hold_open = match name {
                "cargo" if !session.vehicles.is_empty() => Some(Hold::Vehicle(0)),
                "chest" => Some(Hold::Chest(IVec3::ZERO)),
                _ => None,
            };
            if name == "chest" {
                let mut chest = [None; CHEST_SLOTS];
                for (slot, block) in
                    [Block::Planks, Block::IronIngot, Block::Arrow, Block::SmokedMeat].iter().enumerate()
                {
                    chest[slot] = Some(Stack { block: *block, count: 12 });
                }
                session.chests.insert(IVec3::ZERO, chest);
            }
            if ui_mode == Mode::Survival {
                for block in [Block::Dirt, Block::Dirt, Block::Stone, Block::Wood, Block::Grass] {
                    session.inventory.add(block);
                }
                session.vitals.health = 13.0;
                session.vitals.air = 6.0;
            }
            let worlds = [("Green valley".to_string(), Mode::Survival), ("Test".to_string(), Mode::Creative)];
            let mut lan = ui::Lan { name: "Mali".into(), ..Default::default() };
            match name {
                "join" => {
                    lan.found = vec![crate::net::Found {
                        address: "192.168.1.5:27430".into(),
                        world: "Green valley".into(),
                        players: 2,
                        fits: true,
                    }];
                }
                "lan" => {
                    lan.address = Some("192.168.1.5".into());
                    lan.players = ["Mali", "Noon", "Player"].map(String::from).to_vec();
                }
                "friends" => {
                    lan.labels = scene::labels(&world, &session, &scene.view, WIDTH as f32 / HEIGHT as f32);
                }
                _ => {}
            }
            let state = UiState {
                screen,
                lan: &lan,
                session: &session,
                settings: &settings,
                worlds: &worlds,
                page: 0,
                armed: None,
                form: &CreateForm { name: "My island".into(), ..CreateForm::default() },
                mouse: (-1.0, -1.0),
                dragging: None,
                craft: ui::CraftView { category: crate::game::craft::Category::Tools, selected: 6, ready_only: false },
                missing_pick: None,
                item_tab: match name {
                    "creative-food" => ui::ItemTab::Food,
                    "creative-gear" => ui::ItemTab::Gear,
                    "creative-build" => ui::ItemTab::Build,
                    "creative-eggs" => ui::ItemTab::Eggs,
                    _ => ui::ItemTab::Blocks,
                },
                rebinding: None,
                time: 3.0,
                weather: options.weather,
                time_name: environment.phase_name(),
                hurt: if name == "hud" { 0.8 } else { 0.0 },
                crosshair: true,
                message: "",
            };
            ui::draw(&state, WIDTH, HEIGHT).vertices
        }
    };

    let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screenshot"),
        size: wgpu::Extent3d { width: WIDTH, height: HEIGHT, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let target = texture.create_view(&Default::default());
    let drawn = renderer.render(
        &target,
        &renderer::Frame {
            view: scene.view,
            sky: scene.sky,
            outline: scene.outline,
            fx: &scene.fx,
            entities: &scene.entities,
            hand: &scene.hand,
            ui: &interface,
            waves: session.ripples.active.then_some(&session.ripples),
        },
    );
    println!("drew {drawn} chunks");
    save_png(&renderer, &texture, path)
}

fn save_png(renderer: &Renderer, texture: &wgpu::Texture, path: &Path) -> Result<(), String> {
    // 1280 * 4 bytes is already a multiple of the required row alignment.
    let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (WIDTH * HEIGHT * 4) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = renderer.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(WIDTH * 4), rows_per_image: None },
        },
        texture.size(),
    );
    renderer.queue.submit([encoder.finish()]);

    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| result.expect("map screenshot buffer"));
    renderer.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).map_err(|e| e.to_string())?;

    let pixels = slice.get_mapped_range().map_err(|e| e.to_string())?;
    let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut png = png::Encoder::new(BufWriter::new(file), WIDTH, HEIGHT);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut w| w.write_image_data(&pixels)).map_err(|e| e.to_string())?;
    println!("saved {}", path.display());
    Ok(())
}

/// The water under the first boat.
fn level_near(vehicles: &[Vehicle], world: &World) -> f32 {
    let boats = vehicles.iter().filter(|v| v.kind.is_boat());
    boats.filter_map(|v| surface_at(v.position + Vec3::Y * 0.15, world)).next().unwrap_or_default()
}
