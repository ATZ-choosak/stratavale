//! Stratavale: a small voxel exploration game.

mod app;
mod audio;
mod game;
mod graphics;
mod net;
mod noise;
mod storage;
mod ui;
mod world;

use std::process::ExitCode;

use app::{bench, cli, screenshot};

fn main() -> ExitCode {
    let options = match cli::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(e) => {
            eprintln!("{e}\n{}", cli::USAGE);
            return ExitCode::from(2);
        }
    };
    if let Some(folder) = &options.sounds {
        return match audio::synth::export(folder, 44_100) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(folder) = &options.textures {
        return match graphics::pack::export(folder) {
            Ok(written) => {
                println!("wrote {written} pictures into {}", folder.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(folder) = graphics::pack::find_folder() {
        graphics::pack::load(&folder);
    }
    // After the pictures, which some models are painted from.
    if let Some(folder) = &options.models {
        return match graphics::model::export(folder) {
            Ok(written) => {
                println!("wrote {written} models into {}", folder.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(folder) = graphics::model::find_folder() {
        graphics::model::load(&folder);
    }
    let result = match options.screenshot.clone() {
        Some(path) => screenshot::capture(&options, &path),
        None if options.bench => bench::run(&options),
        None => app::run(options),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
