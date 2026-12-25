//! Window, input handling, menus, saving and the game loop.

pub mod bench;
pub mod cli;
mod frame;
mod input;
mod lan;
pub mod screenshot;
mod sound;
mod worlds;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec3;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use crate::app::cli::Options;
use crate::audio::Audio;
use crate::game::climate::Air;
use crate::game::command::{Action as Deed, Command};
use crate::game::craft::RECIPES;
use crate::game::player::{Input, Player};
use crate::game::sky::{Environment, Weather};
use crate::game::{Buttons, HOTBAR, Mode, SLOTS, Session};
use crate::graphics::fx::Debris;
use crate::graphics::renderer::{self, Renderer};
use crate::graphics::scene;
use crate::net::{Calling, Search};
use crate::storage::keys::Bind;
use crate::storage::save::{self, Store, WorldMeta};
use crate::storage::settings::{Setting, Settings};
use crate::ui::ItemTab;
use crate::ui::{self, Action, CraftView, CreateForm, Drag, Field, Lan, Screen, UiState, WORLDS_PER_PAGE};
use crate::world::chunk::HEIGHT;
use crate::world::worldgen::{Biome, TERRAIN};
use crate::world::{MeshEvent, World};

/// Radians of turn per mouse count at the middle speed setting.
const MOUSE_SENSITIVITY: f32 = 0.0022;
/// Two presses of Space within this many seconds toggle creative flight.
const DOUBLE_TAP: f32 = 0.3;
const AUTOSAVE_SECONDS: f32 = 60.0;
// The number keys always choose from the hotbar.
const HOTBAR_KEYS: [KeyCode; HOTBAR] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

struct Graphics {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
}

impl Graphics {
    fn configure(&self) {
        self.surface.configure(&self.renderer.device, &self.config);
    }
}

struct App {
    graphics: Option<Graphics>,
    audio: Audio,
    /// Counts sounds, to vary their pitch.
    variation: u64,
    /// The lightning already given its thunder.
    last_bolt: u64,
    store: Store,
    settings: Settings,
    world: World,
    seed: u64,
    spawn: Vec3,
    session: Session,
    environment: Environment,
    debris: Debris,
    net: lan::Net,
    /// A game being called, and those found near by.
    calling: Option<Calling>,
    search: Option<Search>,
    /// What the screens show about playing together.
    lan: Lan,
    /// Folder of the world being played, unless it is someone else's.
    current: Option<PathBuf>,
    world_name: String,
    screen: Screen,
    settings_return: Screen,
    worlds: Vec<(PathBuf, WorldMeta)>,
    page: usize,
    armed: Option<usize>,
    form: CreateForm,
    message: String,
    /// False until the player has been lifted clear of the terrain.
    placed: bool,
    input: Input,
    buttons: Buttons,
    mouse: (f32, f32),
    wheel: f32,
    frame: Option<ui::Frame>,
    dragging: Option<Drag>,
    craft: CraftView,
    /// The tab of the creative catalogue last looked at.
    item_tab: ItemTab,
    /// Time not yet turned into game steps.
    owed: f32,
    /// Where the player stood before the latest step, to draw in between.
    previous: Vec3,
    /// The action waiting for its new key.
    rebinding: Option<Bind>,
    /// Terrain rules of the loaded world.
    terrain: u32,
    /// Eased strength of the lens flare and of the snowfall of cold country.
    flare: f32,
    flurry: f32,
    captured: bool,
    headlamp: bool,
    perspective: scene::Perspective,
    last_space: Option<Instant>,
    started: Instant,
    last_frame: Instant,
    since_save: f32,
    frames: u32,
    last_title: Instant,
    error: Option<String>,
}

fn spawn_point(world: &World) -> Vec3 {
    let (x, y, z) = world.generator.find_spawn();
    Vec3::new(x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5)
}

fn mode_of(meta: &WorldMeta) -> (String, Mode) {
    (meta.name.clone(), meta.mode)
}

impl App {
    /// The app on its title screen, before any window exists.
    fn new(store: Store, fallback_seed: u64) -> Self {
        let settings = store.settings();
        let worlds = store.list();
        // The title screen shows the world played last.
        let seed = worlds.first().map_or(fallback_seed, |w| w.1.seed);
        let terrain = worlds.first().map_or(TERRAIN, |w| w.1.terrain);
        let world = World::with_terrain(seed, settings.distance, terrain);
        let spawn = spawn_point(&world);
        let now = Instant::now();
        Self {
            graphics: None,
            audio: Audio::default(),
            variation: 0,
            last_bolt: 0,
            store,
            settings,
            world,
            seed,
            spawn,
            session: Session::new(Mode::Creative, spawn),
            environment: Environment::new(0.1, Weather::Clear),
            debris: Debris::default(),
            net: lan::Net::default(),
            calling: None,
            search: None,
            lan: Lan::default(),
            current: None,
            world_name: String::new(),
            screen: Screen::Title,
            settings_return: Screen::Title,
            worlds,
            page: 0,
            armed: None,
            form: CreateForm::default(),
            message: String::new(),
            placed: false,
            input: Input::default(),
            buttons: Buttons::default(),
            mouse: (-1.0, -1.0),
            wheel: 0.0,
            frame: None,
            dragging: None,
            craft: CraftView::default(),
            item_tab: ItemTab::default(),
            owed: 0.0,
            previous: spawn,
            rebinding: None,
            terrain,
            flare: 0.0,
            flurry: 0.0,
            captured: false,
            headlamp: false,
            perspective: scene::Perspective::First,
            last_space: None,
            started: now,
            last_frame: now,
            since_save: 0.0,
            frames: 0,
            last_title: now,
            error: None,
        }
    }
}

pub fn run(options: Options) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(Store::default_location(), options.seed);
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

fn present_mode(vsync: bool) -> wgpu::PresentMode {
    if vsync { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync }
}

fn create_graphics(event_loop: &ActiveEventLoop, vsync: bool) -> Result<Graphics, String> {
    let attributes =
        Window::default_attributes().with_title("Stratavale").with_inner_size(LogicalSize::new(1280.0, 720.0));
    let window = Arc::new(event_loop.create_window(attributes).map_err(|e| e.to_string())?);

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
    let (adapter, device, queue) = pollster::block_on(Renderer::request_device(&instance, Some(&surface)))?;

    let size = window.inner_size();
    let (width, height) = (size.width.max(1), size.height.max(1));
    let mut config =
        surface.get_default_config(&adapter, width, height).ok_or("the graphics adapter cannot draw to this window")?;
    // The shader outputs linear colour, so ask for an sRGB surface.
    let formats = surface.get_capabilities(&adapter).formats;
    if let Some(format) = formats.into_iter().find(|f| f.remove_srgb_suffix() != *f) {
        config.format = format;
    }
    config.present_mode = present_mode(vsync);
    // Fewer queued frames means the camera answers the mouse sooner.
    config.desired_maximum_frame_latency = 1;
    surface.configure(&device, &config);

    let renderer = Renderer::new(device, queue, config.format, width, height);
    Ok(Graphics { window, surface, config, renderer })
}

impl App {
    fn set_captured(&mut self, captured: bool) {
        let Some(graphics) = &self.graphics else { return };
        let window = &graphics.window;
        if captured {
            // Windows only supports Confined; other systems prefer Locked.
            let grabbed = window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
            self.captured = grabbed.is_ok();
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            self.captured = false;
        }
        window.set_cursor_visible(!self.captured);
    }

    fn set_screen(&mut self, screen: Screen) {
        // Lets a chest drop its lid.
        if self.screen == Screen::Cargo && screen != Screen::Cargo {
            self.command(Deed::CloseHold);
        }
        if self.is_guest() && self.session.draw > 0.0 {
            self.command(Deed::LowerWeapon);
        }
        self.screen = screen;
        // Keys and buttons held on the old screen must not carry over.
        self.input = Input::default();
        self.buttons = Buttons::default();
        self.dragging = None;
        self.rebinding = None;
        self.armed = None;
        self.frame = None;
        self.session.mining = None;
        self.session.lower_weapon();
        self.set_captured(screen == Screen::Playing);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.graphics.is_some() {
            return;
        }
        match create_graphics(event_loop, self.settings.vsync) {
            Ok(graphics) => {
                graphics.window.request_redraw();
                self.graphics = Some(graphics);
                self.audio = Audio::open(&self.store.sound_list());
            }
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(g) = &mut self.graphics
                    && size.width > 0
                    && size.height > 0
                {
                    g.config.width = size.width;
                    g.config.height = size.height;
                    g.configure();
                    g.renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::Focused(false) => {
                if self.screen == Screen::Playing {
                    self.set_screen(Screen::Paused);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = (position.x as f32, position.y as f32);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.mouse_button(button, state == ElementState::Pressed, event_loop);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if self.screen == Screen::Playing {
                    // Touchpads report pixels; gather them into whole notches.
                    self.wheel += match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                    };
                    let notches = self.wheel.trunc();
                    self.wheel -= notches;
                    self.session.inventory.scroll(-notches as i32);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if matches!(self.screen, Screen::Create | Screen::Join) {
                    self.type_key(&event, event_loop);
                } else if let PhysicalKey::Code(code) = event.physical_key {
                    self.key(code, event.state.is_pressed(), event.repeat);
                }
            }
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event
            && self.captured
        {
            // Applied at once, with no filtering or smoothing.
            let speed = MOUSE_SENSITIVITY * self.settings.sensitivity as f32 / 10.0;
            self.session.player.turn(dx as f32 * speed, dy as f32 * speed);
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        // A minimised window is not asked to draw, but others may be waiting
        // for the world it runs.
        if self.is_live() && self.last_frame.elapsed().as_millis() > 40 {
            self.redraw();
        }
        if let Some(g) = &self.graphics {
            g.window.request_redraw();
        }
    }

    /// Covers both the Quit button and closing the window.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::block::Block;
    use std::time::Duration;

    fn play_until_loaded(app: &mut App) {
        let start = Instant::now();
        while !app.placed {
            app.world.update(app.session.player.position);
            app.simulate(0.01);
            assert!(start.elapsed() < Duration::from_secs(60), "world did not load");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn the_game_moves_in_whole_steps_whatever_the_frame_rate() {
        let mut fell = Vec::new();
        for (frames, dt) in [(30, 1.0 / 30.0), (144, 1.0 / 144.0)] {
            let dir = std::env::temp_dir().join(format!("stratavale-steps-{frames}-{}", std::process::id()));
            let mut app = App::new(Store::new(dir.clone()), 5);
            app.form.mode = Mode::Survival;
            app.create_world();
            play_until_loaded(&mut app);
            let up = app.session.player.position + Vec3::Y * 30.0;
            app.session.player.teleport(up);
            for _ in 0..frames {
                app.advance(dt);
            }
            fell.push(up.y - app.session.player.position.y);
            let _ = std::fs::remove_dir_all(dir);
        }
        // A second of falling, give or take one step.
        assert!((fell[0] - fell[1]).abs() < 1.0 && fell[0] > 5.0, "{fell:?}");
    }

    #[test]
    fn someone_joins_over_the_network_and_finds_their_things_again() {
        let root = |who: &str| std::env::temp_dir().join(format!("stratavale-lan-{who}-{}", std::process::id()));
        let mut here = App::new(Store::new(root("here")), 1);
        here.form.type_text("Shared");
        here.form.focus = Field::Seed;
        here.form.type_text("12345");
        here.form.mode = Mode::Survival;
        here.create_world();
        play_until_loaded(&mut here);
        let mark = here.session.player.position.floor().as_ivec3() + glam::IVec3::new(0, 9, 0);
        here.world.set_blocks(&[(mark, Block::Lumen)]);
        // Only on this machine, so that no firewall asks about it.
        let host = crate::net::Host::open_at("Shared", ([127, 0, 0, 1], 0).into()).unwrap();
        let address = format!("127.0.0.1:{}", host.port());
        here.host_with(host);

        let mut there = App::new(Store::new(root("there")), 2);
        there.lan.name = "Mali".into();
        let frame = |app: &mut App| {
            app.attend();
            app.world.update(app.session.player.position);
            app.advance(1.0 / 60.0);
        };
        let until = |here: &mut App, there: &mut App, what: &str, done: &dyn Fn(&App, &App) -> bool| {
            let start = Instant::now();
            while !done(here, there) {
                frame(here);
                frame(there);
                assert!(start.elapsed() < Duration::from_secs(60), "{what}: {} {}", here.message, there.message);
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        for visit in 0..2 {
            there.join(&address);
            until(&mut here, &mut there, "getting in", &|h, t| {
                t.placed && h.session.guests.iter().any(|g| g.settled) && !t.session.peers.is_empty()
            });
            assert_eq!((there.seed, there.screen), (12345, Screen::Playing));
            assert_eq!(there.world.block(mark), Block::Lumen);
            assert_eq!(there.lan.players, ["Mali", "Player"]);
            // The host opens a menu, and the world goes on.
            here.set_screen(if visit == 0 { Screen::Paused } else { Screen::Playing });
            if visit == 0 {
                here.session.guests[0].inventory.add(Block::Pearl);
            }
            until(&mut here, &mut there, "the pearl", &|_, t| t.session.inventory.count(Block::Pearl) == 1);
            there.leave_world();
            assert_eq!((there.screen, there.is_guest()), (Screen::Title, false));
            until(&mut here, &mut there, "leaving", &|h, _| h.session.guests.is_empty());
        }
        // The host closing the game sends everyone home.
        there.join(&address);
        until(&mut here, &mut there, "getting in again", &|_, t| t.placed && t.is_guest());
        here.leave_world();
        assert_eq!((here.screen, here.is_live()), (Screen::Title, false));
        until(&mut here, &mut there, "being sent home", &|_, t| !t.is_guest());
        assert_eq!((there.screen, there.message.as_str()), (Screen::Title, "The game was closed"));

        let saved = here.worlds[0].0.clone();
        here.store.delete(&saved).unwrap();
        assert!(!saved.exists());
        for who in ["here", "there"] {
            let _ = std::fs::remove_dir_all(root(who));
        }
    }

    #[test]
    fn a_world_can_be_created_left_and_continued() {
        let root = std::env::temp_dir().join(format!("stratavale-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);

        let mut app = App::new(Store::new(root.clone()), 1);
        app.form.type_text("Home base");
        app.form.focus = Field::Seed;
        app.form.type_text("12345");
        app.form.mode = Mode::Creative;
        app.create_world();
        assert_eq!((app.screen, app.seed, app.message.as_str()), (Screen::Playing, 12345, ""));
        play_until_loaded(&mut app);

        let at = app.session.player.position.floor().as_ivec3() + glam::IVec3::new(2, 8, 0);
        assert_eq!(app.world.set_blocks(&[(at, Block::Lumen)]), 1);
        app.session.inventory.selected = 4;
        app.session.player.yaw = 1.25;
        let position = app.session.player.position;
        app.leave_world();
        assert_eq!((app.screen, app.worlds.len()), (Screen::Title, 1));

        // A fresh start, as after closing the game.
        let mut again = App::new(Store::new(root.clone()), 1);
        assert_eq!(again.seed, 12345);
        let dir = again.worlds[0].0.clone();
        again.load(dir);
        assert_eq!(again.world_name, "Home base");
        assert_eq!(again.session.mode, Mode::Creative);
        assert_eq!(again.session.inventory.selected, 4);
        assert_eq!(again.session.player.yaw, 1.25);
        assert!(again.session.player.position.distance(position) < 0.5);
        play_until_loaded(&mut again);
        assert_eq!(again.world.block(at), Block::Lumen);

        std::fs::remove_dir_all(root).expect("remove test saves");
    }
}
