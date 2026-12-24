//! Command line options.

use std::path::PathBuf;

use glam::Vec3;

use crate::game::sky;
use crate::graphics::scene;
use crate::world::block::Block;

pub const USAGE: &str = "usage: stratavale [--seed N] [--distance 3..24] [--sounds FOLDER] [--bench]
                  [--export-textures FOLDER] [--export-models FOLDER]
                  [--screenshot FILE.png [--camera X,Y,Z] [--yaw DEG] [--pitch DEG] [--lamp] [--time 0..1] [--weather NAME] [--demo] [--view back|front] [--ui NAME]
                  [--hold ITEM] [--warmth -1..1] [--swim] [--day N] [--shadows 0..4]]";

pub struct Options {
    pub seed: u64,
    /// View radius in chunks.
    pub distance: i32,
    pub screenshot: Option<PathBuf>,
    /// Time frames instead of playing.
    pub bench: bool,
    pub camera: Option<Vec3>,
    pub yaw: f32,
    pub pitch: f32,
    pub lamp: bool,
    /// Interface screen to include in a screenshot.
    pub ui: Option<String>,
    pub time: f32,
    pub weather: sky::Weather,
    /// Build a test scene with water and lava before the screenshot.
    pub demo: bool,
    pub view: scene::Perspective,
    /// Folder to write every sound into, instead of playing.
    pub sounds: Option<PathBuf>,
    /// Folder to write the block and item pictures into, instead of playing.
    pub textures: Option<PathBuf>,
    /// Folder to write the models and their pictures into, instead of playing.
    pub models: Option<PathBuf>,
    /// Item in the hand, for checking how it looks.
    pub hold: Option<Block>,
    /// Body temperature, to see the edge effects.
    pub warmth: f32,
    pub swim: bool,
    /// Day number, which sets the moon.
    pub day: u32,
    /// Shadow quality, if not the default.
    pub shadows: Option<i32>,
}

pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options {
        seed: 1337,
        distance: 10,
        screenshot: None,
        bench: false,
        camera: None,
        yaw: 0.0,
        pitch: -15.0,
        lamp: false,
        ui: None,
        time: 0.14,
        weather: sky::Weather::Clear,
        demo: false,
        view: scene::Perspective::First,
        sounds: None,
        textures: None,
        models: None,
        hold: None,
        warmth: 0.0,
        swim: false,
        day: 0,
        shadows: None,
    };
    while let Some(flag) = args.next() {
        if flag == "--bench" {
            options.bench = true;
            continue;
        }
        if flag == "--demo" {
            options.demo = true;
            continue;
        }
        if flag == "--swim" {
            options.swim = true;
            continue;
        }
        if flag == "--lamp" {
            options.lamp = true;
            continue;
        }
        let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
        let bad = || format!("bad value for {flag}: {value}");
        match flag.as_str() {
            "--seed" => options.seed = value.parse().map_err(|_| bad())?,
            "--distance" => options.distance = value.parse::<i32>().map_err(|_| bad())?.clamp(3, 24),
            "--screenshot" => options.screenshot = Some(PathBuf::from(&value)),
            "--sounds" => options.sounds = Some(PathBuf::from(&value)),
            "--export-textures" => options.textures = Some(PathBuf::from(&value)),
            "--export-models" => options.models = Some(PathBuf::from(&value)),
            "--hold" => {
                let named = |b: &Block| b.name().eq_ignore_ascii_case(&value);
                options.hold = Some(Block::ITEMS.into_iter().find(named).ok_or_else(bad)?);
            }
            "--warmth" => options.warmth = value.parse().map_err(|_| bad())?,
            "--day" => options.day = value.parse().map_err(|_| bad())?,
            "--shadows" => options.shadows = Some(value.parse().ok().filter(|q| (0..5).contains(q)).ok_or_else(bad)?),
            "--yaw" => options.yaw = value.parse().map_err(|_| bad())?,
            "--pitch" => options.pitch = value.parse().map_err(|_| bad())?,
            "--time" => options.time = value.parse().map_err(|_| bad())?,
            "--weather" => options.weather = sky::Weather::from_name(&value).ok_or_else(bad)?,
            "--ui" => options.ui = Some(value.clone()),
            "--view" => {
                options.view = match value.as_str() {
                    "back" => scene::Perspective::Behind,
                    "front" => scene::Perspective::Front,
                    _ => return Err(bad()),
                }
            }
            "--camera" => {
                let parts: Vec<f32> =
                    value.split(',').map(|s| s.trim().parse().map_err(|_| bad())).collect::<Result<_, _>>()?;
                let [x, y, z] = parts[..] else { return Err(bad()) };
                options.camera = Some(Vec3::new(x, y, z));
            }
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    Ok(options)
}
