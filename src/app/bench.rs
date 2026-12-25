//! Times frames off screen, so a change to speed can be measured.

use std::time::Instant;

use glam::Vec3;

use crate::app::cli::Options;
use crate::app::screenshot::settle;
use crate::game::sky::{Environment, Weather};
use crate::game::{Mode, Session};
use crate::graphics::fx::Debris;
use crate::graphics::renderer::{self, Renderer};
use crate::graphics::scene;
use crate::storage::settings::Settings;
use crate::world::World;

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
/// Frames timed in each case, after a few to warm up.
const FRAMES: usize = 240;
const WARM_UP: usize = 30;

/// Average and slowest-hundredth of a set of times, in milliseconds.
fn summary(mut times: Vec<f32>) -> (f32, f32) {
    times.sort_by(f32::total_cmp);
    let average = times.iter().sum::<f32>() / times.len() as f32;
    (average, times[times.len() * 99 / 100])
}

pub fn run(options: &Options) -> Result<(), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let (adapter, device, queue) = pollster::block_on(Renderer::request_device(&instance, None))?;
    println!("adapter: {}, {WIDTH}x{HEIGHT}", adapter.get_info().name);
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(device, queue, format, WIDTH, HEIGHT);
    let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bench"),
        size: wgpu::Extent3d { width: WIDTH, height: HEIGHT, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let target = texture.create_view(&Default::default());

    let mut world = World::new(options.seed, options.distance);
    let (x, y, z) = world.generator.find_spawn();
    let spawn = Vec3::new(x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5);
    let start = Instant::now();
    settle(&mut world, &mut renderer, spawn)?;
    println!(
        "view distance {}: loaded in {:.2}s, {:.2}M triangles",
        options.distance,
        start.elapsed().as_secs_f32(),
        renderer.triangles() as f32 / 1e6
    );

    let session = Session::new(Mode::Creative, spawn);
    let cases = [
        ("shadows off", 0, Weather::Clear),
        ("shadows low", 1, Weather::Clear),
        ("shadows high", 2, Weather::Clear),
        ("shadows ultra", 4, Weather::Clear),
        ("storm, high", 2, Weather::Storm),
    ];
    println!("{:<14} {:>8} {:>8} {:>6} {:>8}", "case", "frame ms", "1% ms", "fps", "cpu ms");
    for (name, shadows, weather) in cases {
        let settings = Settings { distance: options.distance, shadows, ..Settings::default() };
        renderer.set_shadow_quality(shadows);
        let mut environment = Environment::new(options.time, weather);
        let (mut frames, mut cpu) = (Vec::new(), Vec::new());
        for i in 0..WARM_UP + FRAMES {
            // Turn all the way round, so every direction is counted.
            let yaw = i as f32 / FRAMES as f32 * std::f32::consts::TAU;
            let direction = Vec3::new(yaw.cos(), -0.2, yaw.sin()).normalize();
            // Walking pace, to and fro.
            let along = (i as f32 * 5.0 / 60.0) % 16.0;
            let eye = spawn + Vec3::new((along - 8.0).abs(), 3.0, 0.0);
            environment.update(1.0 / 60.0, true, options.seed);
            let started = Instant::now();
            let scene = scene::compose(scene::Inputs {
                world: &world,
                session: &session,
                environment: &environment,
                debris: &Debris::default(),
                settings: &settings,
                time: i as f32 / 60.0,
                flare: scene::sun_on_lens(&world, eye, environment.sky().sun_direction),
                flurry: 0.0,
                headlamp: false,
                camera: Some((eye, direction)),
                perspective: scene::Perspective::First,
            });
            renderer.render(
                &target,
                &renderer::Frame {
                    view: scene.view,
                    sky: scene.sky,
                    outline: scene.outline,
                    fx: &scene.fx,
                    entities: &scene.entities,
                    hand: &scene.hand,
                    ui: &[],
                    waves: None,
                },
            );
            let submitted = started.elapsed().as_secs_f32() * 1000.0;
            renderer
                .device
                .poll(wgpu::PollType::Wait { submission_index: None, timeout: None })
                .map_err(|e| e.to_string())?;
            if i >= WARM_UP {
                cpu.push(submitted);
                frames.push(started.elapsed().as_secs_f32() * 1000.0);
            }
        }
        let ((frame, slow), (cpu, _)) = (summary(frames), summary(cpu));
        println!("{name:<14} {frame:>8.2} {slow:>8.2} {:>6.0} {cpu:>8.2}", 1000.0 / frame);
    }
    Ok(())
}
