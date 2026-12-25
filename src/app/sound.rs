//! Turning what happens in the game into what is heard.

use super::*;
use crate::audio::{Ambience, Mood, Sound};
use crate::game::Cue;
use crate::game::mobs::Kind;
use crate::noise;
use crate::world::block::Block;

/// Furthest a noise in the world can be heard.
const EARSHOT: f32 = 32.0;

/// What a block sounds like.
fn material(block: Block) -> Sound {
    match block {
        Block::Grass | Block::DryGrass => Sound::Grass,
        Block::Dirt => Sound::Dirt,
        Block::Sand | Block::Gravel => Sound::Sand,
        Block::Snow => Sound::Snow,
        Block::Wood | Block::Cactus => Sound::Wood,
        b if b.is_leaves() || b.is_plant() => Sound::Leaves,
        _ => Sound::Stone,
    }
}

/// The sound, loudness and pitch of a cue.
fn voice(cue: Cue) -> (Sound, f32, f32) {
    match cue {
        Cue::Break(b) => (material(b), 0.9, 0.85),
        Cue::Place(b) => (material(b), 0.7, 1.1),
        Cue::Dig(b) => (material(b), 0.35, 1.3),
        Cue::Step(b) => (material(b), 0.22, 1.0),
        Cue::Land(b) => (material(b), 0.6, 0.7),
        Cue::Splash => (Sound::Splash, 0.8, 1.0),
        Cue::Stroke => (Sound::Splash, 0.2, 1.4),
        Cue::Fill => (Sound::Bucket, 0.8, 1.0),
        Cue::Pour => (Sound::Pour, 0.8, 1.0),
        Cue::Pickup => (Sound::Pickup, 0.7, 1.0),
        Cue::Hurt => (Sound::Hurt, 0.8, 1.0),
        Cue::Hit => (Sound::Thump, 0.8, 1.0),
        Cue::Twang => (Sound::Bow, 0.8, 1.0),
        Cue::Shot => (Sound::Gun, 1.0, 1.0),
        Cue::Thud => (Sound::Wood, 0.8, 1.5),
        Cue::Eat => (Sound::Eat, 0.7, 1.0),
        Cue::Chug => (Sound::Thump, 0.3, 0.55),
        Cue::Burn => (Sound::Fizz, 0.8, 1.0),
        Cue::Call(Kind::Pig) => (Sound::Pig, 0.8, 1.0),
        Cue::Call(Kind::Cow) => (Sound::Cow, 0.8, 1.0),
        Cue::Call(Kind::Bear) => (Sound::Bear, 0.9, 1.0),
        Cue::Call(Kind::Fish) => (Sound::Fish, 0.6, 1.0),
        Cue::Call(Kind::Deer) => (Sound::Deer, 0.7, 1.0),
        Cue::Call(Kind::Rabbit) => (Sound::Rabbit, 0.6, 1.0),
        Cue::Call(Kind::Dolphin) => (Sound::Rabbit, 0.8, 1.7),
        Cue::Call(Kind::Whale) => (Sound::Cow, 1.0, 0.4),
        Cue::Call(_) => (Sound::Fish, 0.5, 0.9),
    }
}

impl App {
    pub(super) fn click(&self) {
        self.audio.play(Sound::Click, 1.0, 0.0, 1.0, 0.0);
    }

    /// Plays what happened this frame and keeps the background up to date.
    pub(super) fn listen(&mut self, dt: f32) {
        let player = &self.session.player;
        let (eye, look) = (player.eye(), player.look_direction());
        let right = look.cross(Vec3::Y).normalize_or_zero();
        for (cue, at) in self.session.cues.drain(..) {
            let (sound, mut gain, pitch) = voice(cue);
            let mut pan = 0.0;
            if let Some(at) = at {
                let away = at - eye;
                let distance = away.length();
                if distance > EARSHOT {
                    continue;
                }
                gain *= (1.0 - distance / EARSHOT) / (1.0 + distance / 10.0);
                pan = away.normalize_or_zero().dot(right) * 0.7;
            }
            // No two knocks are quite alike.
            self.variation = self.variation.wrapping_add(1);
            let wobble = (noise::hash(self.variation, 1, 2, 3) % 100) as f32 / 100.0;
            let pitch = pitch * (0.9 + 0.2 * wobble);
            if matches!(cue, Cue::Step(_) | Cue::Land(_)) {
                self.audio.step(sound, gain, pan, pitch);
            } else {
                self.audio.play(sound, gain, pan, pitch, 0.0);
            }
        }

        // Thunder follows the flash, later the further away it struck.
        if let Some(bolt) = self.environment.bolt
            && bolt.seed != self.last_bolt
        {
            self.last_bolt = bolt.seed;
            let side = Vec3::new(bolt.angle.cos(), 0.0, bolt.angle.sin()).dot(right);
            let gain = 1.1 - bolt.distance / 160.0;
            self.audio.play(
                Sound::Thunder,
                gain,
                side * 0.5,
                0.85 + 0.3 * (bolt.seed % 7) as f32 / 7.0,
                bolt.distance / 60.0,
            );
        }

        let playing = self.screen == Screen::Playing;
        let ambience = if playing { self.ambience() } else { Ambience::default() };
        self.audio.set(self.settings.volume as f32 / 10.0, ambience);
        self.audio.music(self.mood(), self.settings.music as f32 / 10.0, dt);
    }

    fn mood(&self) -> Mood {
        if self.current.is_none() {
            return Mood::Menu;
        }
        match self.environment.phase_name() {
            "Sunrise" | "Morning" => Mood::Morning,
            "Noon" => Mood::Day,
            "Evening" => Mood::Evening,
            _ => Mood::Night,
        }
    }

    fn ambience(&self) -> Ambience {
        let env = &self.environment;
        let eye = self.session.player.eye();
        let head = eye.floor().as_ivec3();
        let column = self.world.column(head.x, head.z);
        // Under a roof the weather is faint; deep underground it is gone.
        let covered = (head.y + 1..HEIGHT).any(|y| self.world.block(glam::IVec3::new(head.x, y, head.z)).is_solid());
        let shelter = match covered {
            false => 1.0,
            true if (head.y as f32) < column.height as f32 - 6.0 => 0.04,
            true => 0.3,
        };
        let raining = matches!(env.weather, Weather::Rain | Weather::Storm)
            && !matches!(column.biome, Biome::Desert | Biome::Badlands);
        let height = ((eye.y - 70.0) / 60.0).clamp(0.0, 1.0);
        let snowing = if env.weather == Weather::Snow { env.rain } else { 0.0 };
        Ambience {
            rain: if raining { env.rain * (0.55 + 0.35 * env.storm) * shelter } else { 0.0 },
            wind: (0.06 + 0.25 * height + 0.7 * env.storm + 0.3 * snowing).min(1.0) * shelter,
            underwater: self.world.block(head).is_water(),
        }
    }
}
