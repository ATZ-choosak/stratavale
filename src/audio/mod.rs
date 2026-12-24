//! Playing sounds: a small mixer feeding the computer's sound device.

pub mod music;
pub mod pack;
pub mod synth;

use std::path::Path;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};

use crate::noise;

pub use music::Mood;
use music::{Playlist, Song};
use pack::Pack;
pub use synth::Sound;

/// One-off sounds playing at once; further ones are dropped.
const MAX_VOICES: usize = 32;

/// The versions of one sound, one picked each time.
struct Clips {
    main: Vec<Vec<f32>>,
    /// Used underfoot; empty means `main`.
    step: Vec<Vec<f32>>,
}

struct Voice {
    sound: usize,
    step_sound: bool,
    version: usize,
    at: f32,
    step: f32,
    left: f32,
    right: f32,
    /// Samples still to wait before starting.
    wait: usize,
}

/// The steady background: target loudness of each, 0..1.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Ambience {
    pub rain: f32,
    pub wind: f32,
    /// Head under water: everything sounds dull.
    pub underwater: bool,
}

/// The pack's files for a sound where it has any, otherwise the made one.
fn load(sound: Sound, rate: f32, pack: &Pack) -> Clips {
    let name = format!("{sound:?}").to_lowercase();
    let mut main = pack.clips(&name, rate);
    let step = pack.clips(&format!("step_{name}"), rate);
    // A background loop is one long clip.
    if matches!(sound, Sound::Rain | Sound::Wind) && !main.is_empty() {
        main = vec![main.concat()];
    }
    main.retain(|c| c.len() > 1);
    if main.is_empty() {
        main.push(synth::make(sound, rate));
    }
    Clips { main, step }
}

struct Mixer {
    bank: Vec<Clips>,
    played: u64,
    rate: f32,
    voices: Vec<Voice>,
    volume: f32,
    ambience: Ambience,
    /// Current loudness and position of the rain and wind loops.
    loops: [(Sound, f32, usize); 2],
    muffle: [f32; 2],
    /// The piece playing and how far into it, with its current loudness.
    song: Option<(Song, usize)>,
    song_level: f32,
    /// Where the loudness is heading: 0 fades the piece away.
    song_target: f32,
    music_volume: f32,
}

impl Mixer {
    fn new(rate: f32, pack: &Pack) -> Self {
        Self {
            bank: Sound::ALL.iter().map(|&s| load(s, rate, pack)).collect(),
            played: 0,
            rate,
            voices: Vec::new(),
            volume: 1.0,
            ambience: Ambience::default(),
            loops: [(Sound::Rain, 0.0, 0), (Sound::Wind, 0.0, 0)],
            muffle: [0.0; 2],
            song: None,
            song_level: 0.0,
            song_target: 1.0,
            music_volume: 0.5,
        }
    }

    /// `pan` runs from -1 (left) to 1 (right).
    fn play(&mut self, sound: Sound, step_sound: bool, gain: f32, pan: f32, pitch: f32, delay: f32) {
        if self.voices.len() >= MAX_VOICES || gain <= 0.001 {
            return;
        }
        let clips = &self.bank[sound as usize];
        let step_sound = step_sound && !clips.step.is_empty();
        let count = if step_sound { clips.step.len() } else { clips.main.len() };
        self.played += 1;
        let version = noise::hash(self.played, 7, 11, 13) as usize % count;
        self.voices.push(Voice {
            step_sound,
            version,
            sound: sound as usize,
            at: 0.0,
            step: pitch.clamp(0.25, 4.0),
            left: gain * (1.0 - pan).min(1.0),
            right: gain * (1.0 + pan).min(1.0),
            wait: (delay * self.rate) as usize,
        });
    }

    /// The next moment of the music.
    fn music(&mut self) -> [f32; 2] {
        let Some((song, at)) = &mut self.song else { return [0.0; 2] };
        // Two seconds or so to fade.
        let slide = 0.5 / self.rate;
        self.song_level += (self.song_target - self.song_level).clamp(-slide, slide);
        let frame = song.get(*at).copied();
        *at += 1;
        let gain = self.song_level * self.music_volume;
        if frame.is_none() || (self.song_target == 0.0 && self.song_level <= 0.0) {
            self.song = None;
        }
        frame.map_or([0.0; 2], |f| f.map(|s| s * gain))
    }

    /// The next moment of sound, as left and right.
    fn frame(&mut self) -> [f32; 2] {
        let mut out = [0.0_f32; 2];
        let bank = &self.bank;
        self.voices.retain_mut(|v| {
            if v.wait > 0 {
                v.wait -= 1;
                return true;
            }
            let clips = &bank[v.sound];
            let samples = if v.step_sound { &clips.step[v.version] } else { &clips.main[v.version] };
            let i = v.at as usize;
            if i + 1 >= samples.len() {
                return false;
            }
            let s = samples[i] + (samples[i + 1] - samples[i]) * v.at.fract();
            out[0] += s * v.left;
            out[1] += s * v.right;
            v.at += v.step;
            true
        });

        // Fade the background over about a second.
        let slide = 1.5 / self.rate;
        for (sound, gain, at) in &mut self.loops {
            let target = if *sound == Sound::Rain { self.ambience.rain } else { self.ambience.wind };
            *gain += (target - *gain).clamp(-slide, slide);
            let samples = &self.bank[*sound as usize].main[0];
            let s = samples[*at] * *gain;
            *at = (*at + 1) % samples.len();
            out[0] += s;
            out[1] += s;
        }

        let music = self.music();
        for (channel, (held, music)) in out.iter_mut().zip(self.muffle.iter_mut().zip(music)) {
            *held += (*channel - *held) * 0.07;
            if self.ambience.underwater {
                *channel = *held;
            }
            // Loud moments are rounded off instead of crackling.
            *channel = (*channel * self.volume + music).tanh();
        }
        out
    }
}

/// The sound device. Without one, every call does nothing.
#[derive(Default)]
pub struct Audio {
    device: Option<(cpal::Stream, Arc<Mutex<Mixer>>)>,
    playlist: Playlist,
}

impl Audio {
    /// Opens the default output, or stays silent and says why.
    pub fn open(list: &Path) -> Self {
        let pack = Pack::load(list);
        match open_stream(&pack) {
            Ok(device) => Self { device: Some(device), playlist: Playlist::new(&pack) },
            Err(e) => {
                eprintln!("no sound: {e}");
                Self::default()
            }
        }
    }

    fn with(&self, f: impl FnOnce(&mut Mixer)) {
        if let Some((_, mixer)) = &self.device
            && let Ok(mut mixer) = mixer.lock()
        {
            f(&mut mixer);
        }
    }

    pub fn play(&self, sound: Sound, gain: f32, pan: f32, pitch: f32, delay: f32) {
        self.with(|m| m.play(sound, false, gain, pan, pitch, delay));
    }

    /// The underfoot version of a material.
    pub fn step(&self, sound: Sound, gain: f32, pan: f32, pitch: f32) {
        self.with(|m| m.play(sound, true, gain, pan, pitch, 0.0));
    }

    /// Keeps music suited to `mood` playing, at `volume` 0..1.
    pub fn music(&mut self, mood: Mood, volume: f32, dt: f32) {
        let changed = self.playlist.turn_to(mood);
        let Some((_, mixer)) = &self.device else { return };
        let Ok(mut mixer) = mixer.lock() else { return };
        mixer.music_volume = volume * 0.8;
        if changed {
            mixer.song_target = 0.0;
        }
        if mixer.song.is_none()
            && volume > 0.0
            && let Some(song) = self.playlist.next(dt, mixer.rate)
        {
            mixer.song = Some((song, 0));
            mixer.song_level = 0.0;
            mixer.song_target = 1.0;
        }
    }

    /// Sets the overall volume, 0..1, and the background.
    pub fn set(&self, volume: f32, ambience: Ambience) {
        self.with(|m| {
            m.volume = volume;
            m.ambience = ambience;
        });
    }
}

fn open_stream(pack: &Pack) -> Result<(cpal::Stream, Arc<Mutex<Mixer>>), String> {
    let device = cpal::default_host().default_output_device().ok_or("no output device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let mixer = Arc::new(Mutex::new(Mixer::new(config.sample_rate() as f32, pack)));
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, config, mixer.clone()),
        cpal::SampleFormat::I16 => build::<i16>(&device, config, mixer.clone()),
        cpal::SampleFormat::U16 => build::<u16>(&device, config, mixer.clone()),
        cpal::SampleFormat::I32 => build::<i32>(&device, config, mixer.clone()),
        other => Err(format!("unsupported sample format {other}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, mixer))
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
) -> Result<cpal::Stream, String> {
    let channels = config.channels as usize;
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let Ok(mut mixer) = mixer.lock() else { return };
                for frame in data.chunks_mut(channels) {
                    let [left, right] = mixer.frame();
                    for (i, out) in frame.iter_mut().enumerate() {
                        let s = match i {
                            0 if channels == 1 => (left + right) * 0.5,
                            0 => left,
                            1 => right,
                            _ => 0.0,
                        };
                        *out = T::from_sample(s);
                    }
                }
            },
            |e| eprintln!("sound: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_wait_play_on_their_side_and_end() {
        let mut mixer = Mixer::new(8_000.0, &Pack::default());
        mixer.play(Sound::Click, false, 1.0, -1.0, 1.0, 0.01);
        assert!((0..80).all(|_| mixer.frame() == [0.0, 0.0]), "delayed");
        let heard: Vec<[f32; 2]> = (0..800).map(|_| mixer.frame()).collect();
        assert!(heard.iter().any(|f| f[0].abs() > 0.05));
        assert!(heard.iter().all(|f| f[1] == 0.0), "panned hard left");
        assert!(mixer.voices.is_empty());
    }

    #[test]
    fn rain_fades_in_and_volume_zero_is_silent() {
        let mut mixer = Mixer::new(8_000.0, &Pack::default());
        mixer.ambience.rain = 1.0;
        let early: f32 = (0..400).map(|_| mixer.frame()[0].abs()).sum();
        (0..8_000).for_each(|_| {
            mixer.frame();
        });
        let late: f32 = (0..400).map(|_| mixer.frame()[0].abs()).sum();
        assert!(late > early * 3.0);
        mixer.volume = 0.0;
        assert_eq!(mixer.frame(), [0.0, 0.0]);
    }
}
